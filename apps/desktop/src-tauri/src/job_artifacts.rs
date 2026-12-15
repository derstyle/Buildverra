//! Explicit local archive actions. Never execute arbitrary paths from the UI.
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri_plugin_opener::OpenerExt;

/// Only allow canonical Buildverra MSI filenames, not arbitrary paths.
pub(crate) fn self_build_version(filename: &str) -> Option<&str> {
    let version = filename.strip_prefix("Buildverra_")?.strip_suffix("_x64_en-US.msi")?;
    let parts: Vec<_> = version.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || p.len() > 5 || !p.bytes().all(|b| b.is_ascii_digit()) || (p.len() > 1 && p.starts_with('0')) || p.parse::<u16>().is_err()) {
        return None;
    }
    Some(version)
}
fn archive_location(run: u64, attempt: u64, filename: &str) -> Result<(PathBuf, PathBuf), String> {
    if run == 0 || attempt == 0 { return Err("Invalid run or attempt".into()); }
    let base = crate::commands::artifact_root()?.canonicalize().map_err(|e| e.to_string())?;
    let relative = if self_build_version(filename).is_some() {
        "Buildverra/self-build"
    } else if filename == "Buildverra-Artifact-Inspector-0.1.0.pyz" {
        "Buildverra-Lab/artifact-inspector"
    } else { return Err("Unsupported local artifact".into()); };
    let root = base.join(relative).canonicalize().map_err(|e| e.to_string())?;
    if !root.starts_with(&base) { return Err("Archive root is outside local archive".into()); }
    let folder = root.join(format!("run-{run}-attempt-{attempt}"))
        .canonicalize().map_err(|e| e.to_string())?;
    if folder.parent() != Some(root.as_path()) { return Err("Archive path is outside expected directory".into()); }
    let package = plain_file(&folder, filename)?;
    Ok((folder, package))
}
fn plain_file(folder: &Path, name: &str) -> Result<PathBuf, String> {
    let path = folder.join(name);
    let meta = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    if !meta.file_type().is_file() { return Err("Not a regular archive file".into()); }
    let resolved = path.canonicalize().map_err(|e| e.to_string())?;
    if resolved.parent() != Some(folder) { return Err("Archive file path is invalid".into()); }
    Ok(resolved)
}
fn verify(folder: &Path, package: &Path, filename: &str) -> Result<String, String> {
    let manifest = plain_file(folder, "SHA256SUMS.txt")?;
    if std::fs::metadata(&manifest).map_err(|e| e.to_string())?.len() > 1024 * 1024 {
        return Err("Checksum manifest too large".into());
    }
    let contents = std::fs::read_to_string(manifest).map_err(|e| e.to_string())?;
    let mut matching = contents.lines().filter_map(|line| {
        let (hash, name) = line.trim().split_once(char::is_whitespace)?;
        (name.trim().trim_start_matches('*') == filename).then_some(hash)
    });
    let expected = matching.next().ok_or("Missing package checksum")?;
    if matching.next().is_some() || expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid or ambiguous package checksum".into());
    }
    let mut file = std::fs::File::open(package).map_err(|e| e.to_string())?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        digest.update(&buffer[..n]);
    }
    if !format!("{:x}", digest.finalize()).eq_ignore_ascii_case(expected) {
        return Err("SHA-256 mismatch; installer was not started".into());
    }
    Ok(expected.to_ascii_lowercase())
}
#[tauri::command]
pub fn open_job_artifact_folder(app: tauri::AppHandle, run: u64, attempt: u64, filename: String) -> Result<(), String> {
    let (folder, _) = archive_location(run, attempt, &filename)?;
    app.opener().open_path(folder.to_string_lossy().into_owned(), None::<&str>).map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn install_job_msi(app: tauri::AppHandle, state: tauri::State<'_, crate::AppState>, run: u64, attempt: u64, filename: String) -> Result<(), String> {
    #[cfg(not(windows))]
    { let _ = (app, state, run, attempt, filename); return Err("Windows installer only".into()); }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        static INSTALL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _guard = INSTALL.try_lock().map_err(|_| "Update already in progress".to_string())?;
        if self_build_version(&filename).is_none() {
            return Err("This artifact is not a supported Windows installer".into());
        }
        let client = state.client.lock().await.clone_connection();
        let runners = client.list_runners().await?;
        if runners.iter().any(|r| r.current_job.is_some() || r.container_id.is_some() || !(r.state == "offline" && r.pid.is_none() || r.state == "online" && r.config.mode == "app" && r.pid.is_some())) {
            return Err("Active or unsupported runner state. Finish jobs before updating.".into());
        }
        let (package, expected) = tauri::async_runtime::spawn_blocking(move || {
            let (folder, package) = archive_location(run, attempt, &filename)?;
            let expected = verify(&folder, &package, &filename)?;
            Ok::<_, String>((package, expected))
        }).await.map_err(|e| e.to_string())??;
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).ok_or("Windows system directory unavailable")?;
        let ps = root.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
        let msi = root.join("System32").join("msiexec.exe");
        if !ps.is_file() || !msi.is_file() { return Err("Windows Installer or PowerShell is unavailable".into()); }
        let exe = std::env::current_exe().map_err(|e|e.to_string())?;
        // Obtain the daemon PID before shutdown and wait for the real processes
        // in a separate helper. No policy bypass, forced kill or machine reboot.
        let body = client.request("POST","/daemon/update-shutdown",None).await?;
        let response: serde_json::Value = serde_json::from_str(&body).map_err(|e|e.to_string())?;
        let daemon_pid = response["pid"].as_u64().filter(|v| *v > 0 && *v <= u32::MAX as u64).ok_or("Update shutdown returned no PID")?;
        let package_string = package.to_string_lossy();
        let package_path = package_string.strip_prefix(r"\\?\").unwrap_or(&package_string);
        // Fixed script; all variable paths are passed as process environment data,
        // never interpolated into executable PowerShell source.
        let script = r#"
$ErrorActionPreference = 'Stop'
try {
    foreach ($processId in @([int]$env:BV_UPDATE_APP_PID,[int]$env:BV_UPDATE_DAEMON_PID)) {
        $p = Get-Process -Id $processId -ErrorAction SilentlyContinue
        if ($null -ne $p -and -not $p.WaitForExit(30000)) { throw 'Buildverra did not exit; installer not started.' }
    }
    if ((Get-FileHash -LiteralPath $env:BV_UPDATE_PACKAGE -Algorithm SHA256).Hash -ne $env:BV_UPDATE_HASH) {
        throw 'Package checksum changed; installer not started.'
    }
    $args = @('/i', ('"' + $env:BV_UPDATE_PACKAGE + '"'), '/passive', '/norestart')
    $result = Start-Process -FilePath $env:BV_UPDATE_MSIEXEC -ArgumentList $args -Wait -PassThru
    if ($result.ExitCode -eq 0) { Start-Process -FilePath $env:BV_UPDATE_EXE }
    elseif ($result.ExitCode -eq 3010) { throw 'Update installed; a Windows restart is required. No restart was forced.' }
    else { throw ('Windows Installer exit code: ' + $result.ExitCode + '. No automatic retry.') }
} catch {
    Add-Type -AssemblyName System.Windows.Forms
    [void][System.Windows.Forms.MessageBox]::Show($_.Exception.Message,'Buildverra update')
    exit 1
}
"#;
        std::process::Command::new(ps)
            .args(["-NoLogo","-NoProfile","-NonInteractive","-Command",script])
            .env("BV_UPDATE_APP_PID",std::process::id().to_string())
            .env("BV_UPDATE_DAEMON_PID",daemon_pid.to_string())
            .env("BV_UPDATE_PACKAGE",package_path)
            .env("BV_UPDATE_HASH",expected)
            .env("BV_UPDATE_MSIEXEC",msi)
            .env("BV_UPDATE_EXE",exe)
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .spawn().map_err(|e|format!("Could not start update helper: {e}. Reopen Buildverra to restart the daemon."))?;
        app.exit(0);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versioned_msi_names_accept_future_versions_and_reject_paths() {
        for version in ["0.0.9", "0.0.10", "0.1.100", "1.2.3"] {
            let name = format!("Buildverra_{version}_x64_en-US.msi");
            assert_eq!(self_build_version(&name), Some(version));
        }
        for name in ["../Buildverra_0.0.9_x64_en-US.msi", "Buildverra_0.0.9_x64_en-US.msi.exe", "Buildverra_0.0.09_x64_en-US.msi", "Buildverra_0.0.9/evil_x64_en-US.msi", "Buildverra_0.0_x64_en-US.msi", "Buildverra_0.0.99999_x64_en-US.msi"] {
            assert_eq!(self_build_version(name), None);
        }
    }
    #[test]
    fn checksum_rejects_modified_file() {
        let folder = std::env::temp_dir().join(format!("bv-verify-test-{}",std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let package = folder.join("sample.msi");
        std::fs::write(&package,b"abc").unwrap();
        let folder = folder.canonicalize().unwrap();
        std::fs::write(folder.join("SHA256SUMS.txt"),"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  sample.msi\n").unwrap();
        assert!(verify(&folder,&package,"sample.msi").is_ok());
        std::fs::write(&package,b"changed").unwrap();
        assert!(verify(&folder,&package,"sample.msi").is_err());
        let _ = std::fs::remove_dir_all(folder);
    }
}
