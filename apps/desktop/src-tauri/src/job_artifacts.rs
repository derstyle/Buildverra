//! Explicit local archive actions. Never execute arbitrary paths from the UI.
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri_plugin_opener::OpenerExt;
#[cfg(windows)]
static INSTALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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
        let _guard = INSTALL_LOCK.try_lock().map_err(|_| "Update already in progress".to_string())?;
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


// Shared repository package contract. A build receipt is descriptive, not a
// substitute for checksum, Windows trust verification or release approval.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
struct PackageReceipt {
    owner: String,
    repo: String,
    job_name: String,
    version: String,
    filename: String,
    release_status: String,
}
fn safe_component(s: &str) -> bool {
    !s.is_empty() && s.len() <= 100 && !s.starts_with('.') && !s.ends_with('.')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b,b'-'|b'_'|b'.'))
}
fn run_attempt(s: &str) -> Option<(u64,u64)> {
    let (a,b)=s.strip_prefix("run-")?.split_once("-attempt-")?;
    let (run,attempt)=(a.parse::<u64>().ok()?,b.parse::<u64>().ok()?);
    (run>0 && attempt>0 && run.to_string()==a && attempt.to_string()==b).then_some((run,attempt))
}
fn child_dir(parent: &Path, name: &str) -> Option<PathBuf> {
    let path=parent.join(name);
    if !std::fs::symlink_metadata(&path).ok()?.file_type().is_dir() {return None;}
    let path=path.canonicalize().ok()?;
    (path.parent()==Some(parent)).then_some(path)
}
#[derive(Clone, Debug)]
struct RepoPackage {
    receipt: PackageReceipt,
    run: u64,
    attempt: u64,
    folder: PathBuf,
    bytes: u64,
    held: bool,
}
// Local developer-preview adapters are deliberately narrow. A receipt or a
// filename alone can never authorize execution. Future adapters require review.
const RF_PREVIEWS: &[(&str,&str,&str)] = &[
    ("0.9.23","renderfarm_0923","3b237672a8062755a628c53b2e2680d6a1c8896a"),
    ("0.9.24","renderfarm_0924","ef4df9152b23e5b538964e3e10753e7c813a5ee6"),
];
fn no_hold(folder:&Path)->bool {
    matches!(std::fs::symlink_metadata(folder.join("RELEASE-HOLD.txt")),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
}
fn rf_preview_pin(receipt:&PackageReceipt)->Option<&'static str>{
    if !receipt.owner.eq_ignore_ascii_case("derstyle") || !receipt.repo.eq_ignore_ascii_case("RenderFarm-Studio"){return None;}
    RF_PREVIEWS.iter().find_map(|&(version,job,pin)|{
        (receipt.version==version && receipt.job_name==job && receipt.filename==format!("RenderFarm_Studio_Windows_{version}.zip")).then_some(pin)
    })
}
fn rf_preview_allowed(p:&RepoPackage)->bool{
    let Some(pin)=rf_preview_pin(&p.receipt) else{return false;};
    if !no_hold(&p.folder){return false;}
    let Ok(source)=plain_file(&p.folder,"Source-Commit.txt") else{return false;};
    matches!(std::fs::metadata(&source),Ok(m) if m.len()<=128) &&
        std::fs::read_to_string(source).map(|s|s.trim()==pin).unwrap_or(false)
}
impl RepoPackage {
    fn json(&self)->serde_json::Value {
        let path=self.folder.join(&self.receipt.filename);
        let display=path.to_string_lossy();
        serde_json::json!({"run_id":self.run.to_string(),"attempt":self.attempt.to_string(),
            "name":format!("{} {}",self.receipt.repo,self.receipt.version),"bytes":self.bytes,
            "path":display.strip_prefix(r"\\?\").unwrap_or(&display),
            "owner":self.receipt.owner,"repo":self.receipt.repo,"job_name":self.receipt.job_name,
            "version":self.receipt.version,"review_only":self.held,"local_preview_install":rf_preview_allowed(self),
            "package_kind":if self.receipt.filename.starts_with("RenderFarm_Studio_Source_") && self.receipt.filename.ends_with(".zip") {"source"} else if self.receipt.filename.ends_with(".zip") {"zip"} else {"msi"}})
    }
}
fn read_package(folder: PathBuf, receipt: PackageReceipt, run:u64, attempt:u64, legacy:bool)->Option<RepoPackage> {
    // Pinned RenderFarm ZIPs are never production-approved. Only the dedicated
    // local-preview installer may execute an allowlisted Windows archive.
    let rf_zip=legacy && receipt.owner.eq_ignore_ascii_case("derstyle") && receipt.repo.eq_ignore_ascii_case("RenderFarm-Studio") && receipt.filename.ends_with(".zip");
    if !safe_component(&receipt.filename) || !(receipt.filename.to_ascii_lowercase().ends_with(".msi")||rf_zip)
        || !safe_component(&receipt.job_name) || !safe_component(&receipt.version) {return None;}
    let package=plain_file(&folder,&receipt.filename).ok()?;
    plain_file(&folder,"SHA256SUMS.txt").ok()?;
    let bytes=std::fs::metadata(package).ok()?.len();
    // Fail closed on any hold marker, including one that cannot be read.
    let marker=folder.join("RELEASE-HOLD.txt");
    let held=legacy || receipt.release_status!="approved" ||
        !matches!(std::fs::symlink_metadata(marker),Err(e) if e.kind()==std::io::ErrorKind::NotFound);
    Some(RepoPackage{receipt,run,attempt,folder,bytes,held})
}
fn repo_packages_at(base:&Path,owner:&str,repo:&str)->Vec<RepoPackage> {
    let mut out=Vec::new();
    if let Some(root)=child_dir(base,"repositories").and_then(|p|child_dir(&p,owner)).and_then(|p|child_dir(&p,repo)) {
        if let Ok(entries)=std::fs::read_dir(&root) {
            for entry in entries.flatten() {
                let name=entry.file_name().to_string_lossy().into_owned();
                let Some((run,attempt))=run_attempt(&name) else {continue;};
                let Some(run_dir)=child_dir(&root,&name) else {continue;};
                let Ok(jobs)=std::fs::read_dir(&run_dir) else {continue;};
                for job in jobs.flatten() {
                    let name=job.file_name().to_string_lossy().into_owned();
                    if !safe_component(&name) {continue;}
                    let Some(folder)=child_dir(&run_dir,&name) else {continue;};
                    let Ok(receipt_file)=plain_file(&folder,"package.json") else {continue;};
                    if !matches!(std::fs::metadata(&receipt_file),Ok(m) if m.len()<=16384) {continue;}
                    let Ok(bytes)=std::fs::read(receipt_file) else {continue;};
                    let Ok(receipt)=serde_json::from_slice::<PackageReceipt>(&bytes) else {continue;};
                    if !receipt.owner.eq_ignore_ascii_case(owner) || !receipt.repo.eq_ignore_ascii_case(repo) || receipt.job_name!=name {continue;}
                    if let Some(p)=read_package(folder,receipt,run,attempt,false) {out.push(p);}
                }
            }
        }
    }
    // Read-only migration adapter for the already completed Postverra review builds.
    // These have an explicit security hold; never route them to the installer.
    if owner.eq_ignore_ascii_case("derstyle") && repo.eq_ignore_ascii_case("Postverra") {
        if let Some(root)=child_dir(base,"Postverra").and_then(|p|child_dir(&p,"local-build")) {
            if let Ok(entries)=std::fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let name=entry.file_name().to_string_lossy().into_owned();
                    let Some((version,tail))=name.rsplit_once("-run-") else {continue;};
                    let Some((run,attempt))=run_attempt(&format!("run-{tail}")) else {continue;};
                    if !safe_component(version) {continue;}
                    let Some(folder)=child_dir(&root,&name) else {continue;};
                    let receipt=PackageReceipt{owner:owner.into(),repo:repo.into(),job_name:"local-build".into(),version:version.into(),filename:"Postverra.msi".into(),release_status:"review".into()};
                    if let Some(p)=read_package(folder,receipt,run,attempt,true) {out.push(p);}
                }
            }
        }
    }
    if owner.eq_ignore_ascii_case("derstyle") && repo.eq_ignore_ascii_case("RenderFarm-Studio") {
        if let Some(root)=child_dir(base,"RenderFarm-Studio").and_then(|p|child_dir(&p,"windows")){
            if let Ok(entries)=std::fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let name=entry.file_name().to_string_lossy().into_owned();
                    let Some((run,attempt))=run_attempt(&name) else {continue;};
                    let Some(folder)=child_dir(&root,&name) else {continue;};
                    // Only the known pinned archive format. Never infer trust from filename.
                    for &(version,job,_) in RF_PREVIEWS {
                        for kind in ["Windows","Source"] {
                            let filename=format!("RenderFarm_Studio_{kind}_{version}.zip");
                            let receipt=PackageReceipt{owner:owner.into(),repo:repo.into(),job_name:job.into(),version:version.into(),filename,release_status:"review".into()};
                            if let Some(p)=read_package(folder.clone(),receipt,run,attempt,true) {out.push(p);}
                        }
                    }
                }
            }
        }
    }
    out.sort_by_key(|p|std::cmp::Reverse((p.run,p.attempt)));
    out
}
fn repo_packages(owner:&str,repo:&str)->Result<Vec<RepoPackage>,String> {
    if !safe_component(owner)||!safe_component(repo) {return Err("Invalid repository".into());}
    let base=crate::commands::artifact_root()?;
    if !base.exists(){return Ok(vec![]);}
    let base=base.canonicalize().map_err(|e|e.to_string())?;
    Ok(repo_packages_at(&base,owner,repo))
}
fn find_repo_package(owner:&str,repo:&str,run:u64,attempt:u64,job_name:&str,filename:&str)->Result<RepoPackage,String>{
    let mut matches=repo_packages(owner,repo)?.into_iter().filter(|p|p.run==run&&p.attempt==attempt&&p.receipt.job_name==job_name&&p.receipt.filename==filename);
    let p=matches.next().ok_or("Package not found in repository archive")?;
    if matches.next().is_some(){return Err("Ambiguous package receipt".into());}
    Ok(p)
}
#[tauri::command]
pub async fn repository_artifacts(owner:String,repo:String)->Result<Vec<serde_json::Value>,String>{
    tauri::async_runtime::spawn_blocking(move||Ok::<_,String>(repo_packages(&owner,&repo)?.iter().map(RepoPackage::json).collect())).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub fn open_repository_artifact_folder(app:tauri::AppHandle,owner:String,repo:String,run:u64,attempt:u64,job_name:String,filename:String)->Result<(),String>{
    let p=find_repo_package(&owner,&repo,run,attempt,&job_name,&filename)?;
    app.opener().open_path(p.folder.to_string_lossy().into_owned(),None::<&str>).map_err(|e|e.to_string())
}
#[cfg(windows)]
async fn check_project_install(state:&crate::AppState,runner_id:&str,owner:&str,repo:&str,run:u64,attempt:u64,job_name:&str,renderfarm:bool)->Result<(),String>{
    let client=state.client.lock().await.clone_connection();
    let runners=client.list_runners().await?;
    if runners.iter().any(|r|r.current_job.is_some() || !matches!(r.state.as_str(),"online"|"offline") && r.pid.is_some()) {
        return Err("Finish active jobs and resolve active runner errors before installing.".into());
    }
    let runner=runners.iter().find(|r|r.config.id==runner_id).ok_or("Project runner not found")?;
    if !matches!(runner.state.as_str(),"online"|"offline") {return Err("Resolve this runner's status before installing.".into());}
    let actual=format!("{}/{}",runner.config.repo_owner,runner.config.repo_name);
    let source=runner.config.project.as_ref().and_then(|b|b.pointer("/recipe/source")).and_then(|v|v.as_str()).unwrap_or(&actual);
    if !source.eq_ignore_ascii_case(&format!("{owner}/{repo}")) {return Err("Package is not for this runner's project.".into());}
    if renderfarm && (!actual.eq_ignore_ascii_case("derstyle/Buildverra-Lab") ||
        runner.config.project.as_ref().and_then(|b|b.pointer("/recipe/label")).and_then(|v|v.as_str())!=Some("renderfarm-local") ||
        !runner.config.labels.iter().any(|v|v=="renderfarm-local")) {
        return Err("RenderFarm preview requires its dedicated reviewed project runner.".into());
    }
    let prefix=format!("https://github.com/{actual}/actions/runs/").to_ascii_lowercase();
    let history=client.get_runner_history(runner_id).await?;
    let matched=history.iter().any(|entry|{
        let matches_url=entry.run_url.as_deref().map(|u|u.to_ascii_lowercase()).and_then(|u|u.strip_prefix(&prefix).and_then(|s|s.split('/').next()).and_then(|s|s.parse::<u64>().ok()))==Some(run);
        if !matches_url || entry.job_name!=job_name {return false;}
        if let Some(latest)=&entry.latest_attempt {
            latest.succeeded && u64::from(latest.attempt)==attempt && latest.runner_name==runner.config.name
        } else {entry.succeeded && attempt==1}
    });
    if !matched {return Err("No matching successful local job/attempt in this runner's history. Rebuild in this runner before installing.".into());}
    Ok(())
}
#[tauri::command]
pub async fn install_repository_msi(state:tauri::State<'_,crate::AppState>,runner_id:String,owner:String,repo:String,run:u64,attempt:u64,job_name:String,filename:String)->Result<(),String>{
    #[cfg(not(windows))]
    {let _=(state,runner_id,owner,repo,run,attempt,job_name,filename);return Err("Windows installer only".into());}
    #[cfg(windows)]
    {
        let _guard=INSTALL_LOCK.try_lock().map_err(|_|"Installation already active".to_string())?;
        check_project_install(&state,&runner_id,&owner,&repo,run,attempt,&job_name,false).await?;
        if !filename.to_ascii_lowercase().ends_with(".msi"){return Err("Only MSI packages use Windows Installer.".into());}
        let (package,expected)=tauri::async_runtime::spawn_blocking(move||{
            let p=find_repo_package(&owner,&repo,run,attempt,&job_name,&filename)?;
            if p.held{return Err("Review only: package has no release approval or is under a security hold.".into());}
            let package=plain_file(&p.folder,&filename)?;
            let expected=verify(&p.folder,&package,&filename)?;
            Ok::<_,String>((package,expected))
        }).await.map_err(|e|e.to_string())??;
        let root=std::env::var_os("SystemRoot").map(PathBuf::from).ok_or("Windows system directory unavailable")?;
        let ps=root.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
        let msi=root.join("System32").join("msiexec.exe");
        if !ps.is_file() || !msi.is_file(){return Err("Windows Installer or PowerShell unavailable".into());}
        let package=package.to_string_lossy();
        let package=package.strip_prefix(r"\\?\").unwrap_or(&package);
        // Keep Windows installer UI and all OS security policies intact.
        // No shutdown, forced process termination or self-update handoff for other projects.
        let script=r#"
$ErrorActionPreference='Stop'
if ((Get-FileHash -LiteralPath $env:BV_PACKAGE -Algorithm SHA256).Hash -ne $env:BV_HASH) { throw 'Checksum mismatch' }
if (Test-Path -LiteralPath (Join-Path (Split-Path -Parent $env:BV_PACKAGE) 'RELEASE-HOLD.txt')) { throw 'Release hold' }
$sig=Get-AuthenticodeSignature -LiteralPath $env:BV_PACKAGE
if ($sig.Status -ne 'Valid') { throw ('Trusted Windows signature required: ' + $sig.Status) }
$r=Start-Process -FilePath $env:BV_MSIEXEC -ArgumentList @('/i',('"' + $env:BV_PACKAGE + '"'),'/norestart') -Wait -PassThru
if ($r.ExitCode -ne 0) { throw ('Windows Installer exit code: ' + $r.ExitCode) }
"#;
        let mut cmd=tokio::process::Command::new(ps);
        let result=cmd.args(["-NoLogo","-NoProfile","-NonInteractive","-Command",script]).env("BV_PACKAGE",package).env("BV_HASH",expected).env("BV_MSIEXEC",msi).creation_flags(0x08000000).output().await.map_err(|e|e.to_string())?;
        if !result.status.success(){return Err(format!("Installation not completed: {}",String::from_utf8_lossy(&result.stderr)));}
        Ok(())
    }
}
#[cfg(test)]
mod repository_package_tests {
    use super::*;
    #[test]
    fn run_keys_and_paths_are_strict() {
        assert_eq!(run_attempt("run-123-attempt-2"),Some((123,2)));
        for s in ["run-0-attempt-1","run-01-attempt-1","run-1-attempt-0","run-1-attempt-2/.."]{assert_eq!(run_attempt(s),None);}
        for s in ["../evil","a/b","a\\b","x.","C:"]{assert!(!safe_component(s));}
    }
}

// Explicit local-test installation, not production release authorization.
// The installer is the pinned product's own update entrypoint, never a path
// or command provided by a workflow receipt. Preserve Windows security policy.
#[tauri::command]
pub async fn install_renderfarm_preview(state:tauri::State<'_,crate::AppState>,runner_id:String,owner:String,repo:String,run:u64,attempt:u64,job_name:String,filename:String,confirmed:bool)->Result<(),String>{
    #[cfg(not(windows))]
    {let _=(state,runner_id,owner,repo,run,attempt,job_name,filename,confirmed);return Err("Windows installer only".into());}
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if !confirmed {return Err("Explicit local test confirmation required.".into());}
        let _guard=INSTALL_LOCK.try_lock().map_err(|_|"Installation already active".to_string())?;
        check_project_install(&state,&runner_id,&owner,&repo,run,attempt,&job_name,true).await?;
        let (package,expected,version)=tauri::async_runtime::spawn_blocking(move||{
            let p=find_repo_package(&owner,&repo,run,attempt,&job_name,&filename)?;
            if !rf_preview_allowed(&p){return Err("Not a pinned RenderFarm Windows preview or local test is on hold.".into());}
            let package=plain_file(&p.folder,&filename)?;
            let expected=verify(&p.folder,&package,&filename)?;
            Ok::<_,String>((package,expected,p.receipt.version))
        }).await.map_err(|e|e.to_string())??;
        let root=std::env::var_os("SystemRoot").map(PathBuf::from).ok_or("Windows system directory unavailable")?;
        let ps=root.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
        let cmd=root.join("System32").join("cmd.exe");
        if !ps.is_file() || !cmd.is_file(){return Err("Windows PowerShell or Command Prompt unavailable".into());}
        let package=package.to_string_lossy();
        let package=package.strip_prefix(r"\\?\").unwrap_or(&package);
        let script=r#"
$ErrorActionPreference='Stop'
$stage=Join-Path ([System.IO.Path]::GetTempPath()) ('Buildverra-RF-'+[Guid]::NewGuid().ToString('N'))
[void][System.IO.Directory]::CreateDirectory($stage)
try {
    if (Test-Path -LiteralPath (Join-Path (Split-Path -Parent $env:BV_RF_PACKAGE) 'RELEASE-HOLD.txt')) {throw 'Release hold'}
    $archive=Join-Path $stage 'verified.zip'
    [System.IO.File]::Copy($env:BV_RF_PACKAGE,$archive,$false)
    if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $env:BV_RF_HASH) {throw 'Checksum mismatch'}
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip=[System.IO.Compression.ZipFile]::OpenRead($archive)
    $prefix='RenderFarm-Studio-'+$env:BV_RF_VERSION
    $dest=Join-Path $stage 'payload'
    [void][System.IO.Directory]::CreateDirectory($dest)
    $payload=Join-Path $dest $prefix
    $seen=[System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    try {
        if ($zip.Entries.Count -lt 1 -or $zip.Entries.Count -gt 10000) {throw 'Unexpected ZIP entry count'}
        [long]$total=0
        foreach ($entry in $zip.Entries) {
            $name=$entry.FullName.Replace('\','/')
            if ($name.EndsWith('/')) {throw 'Unexpected directory entry; rebuild verified archive'}
            $parts=$name.Split('/')
            if ($parts.Length -lt 2 -or $parts[0] -cne $prefix) {throw 'Unexpected archive layout'}
            foreach ($part in $parts) {
                if ($part -eq '.' -or $part -eq '..' -or [string]::IsNullOrWhiteSpace($part) -or $part.EndsWith('.') -or $part.EndsWith(' ') -or $part.IndexOfAny([System.IO.Path]::GetInvalidFileNameChars()) -ge 0 -or $part -match '^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(\.|$)') {throw 'Unsafe archive path'}
            }
            if (-not $seen.Add($name)) {throw 'Duplicate archive path'}
            $total += $entry.Length
            if ($entry.Length -gt 134217728 -or $total -gt 536870912) {throw 'Archive exceeds extraction limit'}
            $target=[System.IO.Path]::GetFullPath((Join-Path $dest ($parts -join '\')))
            if (-not $target.StartsWith($payload+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Archive path escapes payload'}
            [void][System.IO.Directory]::CreateDirectory([System.IO.Path]::GetDirectoryName($target))
            $inputStream=$entry.Open()
            try {
                $outputStream=[System.IO.File]::Open($target,[System.IO.FileMode]::CreateNew)
                try {$inputStream.CopyTo($outputStream)} finally {$outputStream.Dispose()}
            } finally {$inputStream.Dispose()}
        }
    } finally {$zip.Dispose()}
    foreach ($required in @('INSTALL_WINDOWS.cmd','install.py','service_manager.py','farm_setup.py')) {
        if (-not (Test-Path -LiteralPath (Join-Path $payload $required) -PathType Leaf)) {throw 'Incomplete RenderFarm installer'}
    }
    # The visible product installer manages preflight, existing installation,
    # running render jobs, shortcut preservation, restart and its own errors.
    $launch=[System.Diagnostics.ProcessStartInfo]::new()
    $launch.FileName=$env:BV_RF_CMD
    $launch.Arguments='/d /c INSTALL_WINDOWS.cmd'
    $launch.WorkingDirectory=$payload
    $launch.UseShellExecute=$true
    $result=[System.Diagnostics.Process]::Start($launch)
    try {
        $result.WaitForExit()
        if ($result.ExitCode -ne 0) {throw ('RenderFarm installer exit code '+$result.ExitCode)}
    } finally {$result.Dispose()}
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}
"#;
        let mut process=tokio::process::Command::new(ps);
        let result=process.args(["-NoLogo","-NoProfile","-NonInteractive","-Command",script])
            .env("BV_RF_PACKAGE",package).env("BV_RF_HASH",expected).env("BV_RF_VERSION",version).env("BV_RF_CMD",cmd)
            .creation_flags(0x08000000).output().await.map_err(|e|e.to_string())?;
        if !result.status.success(){return Err(format!("Preview installation not completed: {}",String::from_utf8_lossy(&result.stderr)));}
        Ok(())
    }
}

#[cfg(test)]
mod preview_adapter_tests {
    use super::*;
    #[test]
    fn only_pinned_product_windows_package_is_eligible() {
        let mut receipt=PackageReceipt{owner:"derstyle".into(),repo:"RenderFarm-Studio".into(),job_name:"renderfarm_0924".into(),version:"0.9.24".into(),filename:"RenderFarm_Studio_Windows_0.9.24.zip".into(),release_status:"review".into()};
        assert_eq!(rf_preview_pin(&receipt),Some("ef4df9152b23e5b538964e3e10753e7c813a5ee6"));
        receipt.filename="RenderFarm_Studio_Source_0.9.24.zip".into();
        assert_eq!(rf_preview_pin(&receipt),None);
        receipt.filename="RenderFarm_Studio_Windows_0.9.24.zip".into();
        receipt.repo="Other".into();
        assert_eq!(rf_preview_pin(&receipt),None);
        receipt.repo="RenderFarm-Studio".into();
        receipt.job_name="renderfarm_0923".into();
        assert_eq!(rf_preview_pin(&receipt),None);
    }
}
