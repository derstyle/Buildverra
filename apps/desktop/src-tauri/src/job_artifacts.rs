//! Explicit local archive actions. Never execute arbitrary paths from the UI.
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri_plugin_opener::OpenerExt;

fn archive_location(run: u64, attempt: u64, filename: &str) -> Result<(PathBuf, PathBuf), String> {
    if run == 0 || attempt == 0 { return Err("Invalid run or attempt".into()); }
    let base = crate::commands::artifact_root()?.canonicalize().map_err(|e| e.to_string())?;
    let relative = match filename {
        "Buildverra_0.0.6_x64_en-US.msi" | "Buildverra_0.0.7_x64_en-US.msi" |
        "Buildverra_0.0.8_x64_en-US.msi" => "Buildverra/self-build",
        "Buildverra-Artifact-Inspector-0.1.0.pyz" => "Buildverra-Lab/artifact-inspector",
        _ => return Err("Unsupported local artifact".into()),
    };
    let folder = base.join(relative).join(format!("run-{run}-attempt-{attempt}"))
        .canonicalize().map_err(|e| e.to_string())?;
    if !folder.starts_with(&base) { return Err("Archive path is outside local archive".into()); }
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
fn verify(folder: &Path, package: &Path, filename: &str) -> Result<(), String> {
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
    Ok(())
}
#[tauri::command]
pub fn open_job_artifact_folder(app: tauri::AppHandle, run: u64, attempt: u64, filename: String) -> Result<(), String> {
    let (folder, _) = archive_location(run, attempt, &filename)?;
    app.opener().open_path(folder.to_string_lossy().into_owned(), None::<&str>).map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn install_job_msi(app: tauri::AppHandle, state: tauri::State<'_, crate::AppState>, run: u64, attempt: u64, filename: String) -> Result<(), String> {
    if !matches!(filename.as_str(), "Buildverra_0.0.6_x64_en-US.msi" | "Buildverra_0.0.7_x64_en-US.msi" | "Buildverra_0.0.8_x64_en-US.msi") {
        return Err("This artifact is not a supported Windows installer".into());
    }
    let client = state.client.lock().await.clone_connection();
    let runners = client.list_runners().await?;
    if runners.iter().any(|r| !matches!(r.state.as_str(), "offline" | "online")) {
        return Err("A runner is active or transitioning. Finish the job before installing.".into());
    }
    let package = tauri::async_runtime::spawn_blocking(move || {
        let (folder, package) = archive_location(run, attempt, &filename)?;
        verify(&folder, &package, &filename)?;
        Ok::<_, String>(package)
    }).await.map_err(|e| e.to_string())??;
    // Do not stop or kill jobs, bypass Windows security, or silently install.
    // Open the regular Windows Installer wizard after explicit user action.
    app.opener().open_path(package.to_string_lossy().into_owned(), None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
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
