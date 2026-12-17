use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
pub struct ToolCheck {
    id: String,
    name: String,
    paths: Vec<String>,
    note: String,
    on_path: bool,
}

fn add_dir(dirs: &mut Vec<PathBuf>, p: PathBuf) {
    if p.is_absolute() && p.is_dir() && !dirs.contains(&p) {
        dirs.push(p);
    }
}

fn add_children(dirs: &mut Vec<PathBuf>, root: &Path) {
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten().take(80) {
            add_dir(dirs, entry.path());
        }
    }
}

fn find_files(dirs: &[PathBuf], names: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for dir in dirs {
        // Windows Store aliases are not proof that Python is installed.
        if dir.to_string_lossy().to_ascii_lowercase().ends_with("\\windowsapps") {
            continue;
        }
        for name in names {
            let path = dir.join(name);
            if path.is_file() {
                let value = path.to_string_lossy().into_owned();
                if !found.iter().any(|p: &String| p.eq_ignore_ascii_case(&value)) {
                    found.push(value);
                }
            }
        }
    }
    found
}

fn check(id: &str, name: &str, dirs: &[PathBuf], names: &[&str], note: &str) -> ToolCheck {
    ToolCheck { id: id.into(), name: name.into(), paths: find_files(dirs, names), note: note.into(), on_path: false }
}


fn push_tool_path(found: &mut Vec<String>, path: &Path) {
    if path.is_file() {
        let path = path.to_string_lossy().into_owned();
        if !found.iter().any(|existing| existing.eq_ignore_ascii_case(&path)) {
            found.push(path);
        }
    }
}

// Probe only conventional Editor locations and one level of version folders.
// Unity Hub itself is not a Unity Editor.
fn probe_unity_root(found: &mut Vec<String>, root: &Path) {
    if !root.is_absolute() || !root.is_dir() { return; }
    push_tool_path(found, &root.join("Unity.exe"));
    push_tool_path(found, &root.join("Editor").join("Unity.exe"));
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten().take(128) {
            let path = entry.path();
            push_tool_path(found, &path.join("Editor").join("Unity.exe"));
        }
    }
}

fn probe_unity_program_files(found: &mut Vec<String>, root: &Path) {
    probe_unity_root(found, &root.join("Unity"));
    probe_unity_root(found, &root.join("Unity").join("Hub").join("Editor"));
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten().filter(|e| {
            e.file_name().to_string_lossy().to_ascii_lowercase().starts_with("unity ")
        }).take(80) {
            probe_unity_root(found, &entry.path());
        }
    }
}

// Hub's local metadata varies by version. Accept existing editor paths only;
// stale paths, Hub binaries, malformed JSON and other strings are ignored.
fn probe_unity_hub_metadata(found: &mut Vec<String>, file: &Path, install_root: bool) {
    use std::io::Read;
    let Ok(file) = std::fs::File::open(file) else { return; };
    let mut bytes = Vec::new();
    if file.take(1_048_577).read_to_end(&mut bytes).is_err() || bytes.len() > 1_048_576 { return; }
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return; };
    let mut pending = vec![&value];
    for _ in 0..2048 {
        let Some(value) = pending.pop() else { break; };
        match value {
            serde_json::Value::String(raw) => {
                let path = Path::new(raw);
                if !path.is_absolute() { continue; }
                if path.file_name().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("Unity.exe")) {
                    push_tool_path(found, path);
                } else if install_root {
                    probe_unity_root(found, path);
                }
            }
            serde_json::Value::Array(items) => pending.extend(items.iter().take(128)),
            serde_json::Value::Object(items) => pending.extend(items.values().take(128)),
            _ => {}
        }
    }
}

fn find_unity_editors(dirs: &[PathBuf], extra_dirs: &[String]) -> Vec<String> {
    let mut found = find_files(dirs, &["Unity.exe"]);
    for name in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Some(root) = std::env::var_os(name).map(PathBuf::from) {
            probe_unity_program_files(&mut found, &root);
        }
    }
    for raw in extra_dirs.iter().take(16) {
        let root = Path::new(raw.trim());
        probe_unity_root(&mut found, root);
        probe_unity_root(&mut found, &root.join("Hub").join("Editor"));
    }
    if let Some(root) = std::env::var_os("APPDATA").map(PathBuf::from) {
        let hub = root.join("UnityHub");
        probe_unity_hub_metadata(&mut found, &hub.join("editors.json"), false);
        probe_unity_hub_metadata(&mut found, &hub.join("secondaryInstallPath.json"), true);
    }
    found
}

fn winget_version(text: &str) -> Option<String> {
    text.lines().map(str::trim).find_map(|line| {
        let clean = line.strip_prefix('v').unwrap_or(line);
        let numeric = clean.split(['-', '+']).next()?;
        let parts: Vec<_> = numeric.split('.').collect();
        if parts.len() != 3 || !parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        Some(line.to_owned())
    })
}

#[cfg(windows)]
fn probe_winget(path: &Path) -> Option<String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    // App execution aliases can have unusual metadata; invoking --version is
    // the availability check, not the file type or size of the alias.
    let mut child = Command::new(path)
        .arg("--version")
        .creation_flags(0x08000000)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().ok()?;
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() { return None; }
                let mut output = String::new();
                child.stdout.take()?.take(4096).read_to_string(&mut output).ok()?;
                return winget_version(&output);
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(40)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(windows)]
fn find_winget(path_dirs: &[PathBuf]) -> Option<(String, String)> {
    let mut candidates = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        candidates.push(local.join("Microsoft").join("WindowsApps").join("winget.exe"));
    }
    for dir in path_dirs {
        let path = dir.join("winget.exe");
        // Do not execute arbitrary executables from user-added project folders.
        if path.is_file() && !candidates.iter().any(|p| p.to_string_lossy().eq_ignore_ascii_case(&path.to_string_lossy())) {
            candidates.push(path);
        }
    }
    for path in candidates.into_iter().take(8) {
        if path.is_absolute() {
            if let Some(version) = probe_winget(&path) {
                return Some((path.to_string_lossy().into_owned(), version));
            }
        }
    }
    None
}

#[cfg(not(windows))]
fn find_winget(_: &[PathBuf]) -> Option<(String, String)> { None }

#[tauri::command]
pub async fn inspect_build_environment(extra_dirs: Vec<String>) -> Result<Vec<ToolCheck>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut dirs = Vec::new();
        if let Some(path) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path) { add_dir(&mut dirs, dir); }
        }
        let path_dirs = dirs.clone();
        for entry in extra_dirs.iter().take(16) {
            let dir = PathBuf::from(entry.trim());
            if !dir.is_absolute() { continue; }
            add_dir(&mut dirs, dir.clone());
            add_dir(&mut dirs, dir.join("Scripts"));
            add_dir(&mut dirs, dir.join("bin"));
        }
        for variable in ["USERPROFILE", "CARGO_HOME", "VIRTUAL_ENV", "CONDA_PREFIX", "NVM_HOME", "NVM_SYMLINK", "GOROOT", "DOTNET_ROOT"] {
            if let Some(base) = std::env::var_os(variable).map(PathBuf::from) {
                add_dir(&mut dirs, base.clone());
                add_dir(&mut dirs, base.join("bin"));
                add_dir(&mut dirs, base.join("Scripts"));
                if variable == "USERPROFILE" {
                    add_dir(&mut dirs, base.join(".cargo").join("bin"));
                    add_dir(&mut dirs, base.join(".dotnet").join("tools"));
                    add_dir(&mut dirs, base.join("go").join("bin"));
                    add_dir(&mut dirs, base.join("miniconda3"));
                    add_dir(&mut dirs, base.join("anaconda3"));
                }
            }
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            add_children(&mut dirs, &local.join("Programs").join("Python"));
            add_dir(&mut dirs, local.join("Programs").join("nodejs"));
            add_dir(&mut dirs, local.join("Programs").join("Git").join("cmd"));
        }
        let mut vswhere = None;
        for variable in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(base) = std::env::var_os(variable).map(PathBuf::from) {
                add_dir(&mut dirs, base.join("nodejs"));
                add_dir(&mut dirs, base.join("Go").join("bin"));
                add_dir(&mut dirs, base.join("dotnet"));
                add_dir(&mut dirs, base.join("Git").join("cmd"));
                add_dir(&mut dirs, base.join("PowerShell").join("7"));
                let candidate = base.join("Microsoft Visual Studio").join("Installer").join("vswhere.exe");
                if candidate.is_file() { vswhere = Some(candidate); }
            }
        }
        let unity_paths = find_unity_editors(&dirs, &extra_dirs);
        let winget = find_winget(&path_dirs);
        let mut result = vec![
            check("go","Go",&dirs,&["go.exe"],"Go compiler; check the project-required version before building"),
            check("wix","WiX",&dirs,&["wix.exe"],"MSI toolset; check the exact version required by the workflow"),
            check("dotnet",".NET",&dirs,&["dotnet.exe"],"Optional runtime / SDK for .NET tools"),
            check("git","Git",&dirs,&["git.exe"],"Source checkout"),
            check("python","Python",&dirs,&["python.exe","python3.exe"],"Existing Python, virtualenv or Conda; no environment changes"),
            check("rust","Rust",&dirs,&["rustc.exe"],"Stable MSVC toolchain must be verified before a build"),
            check("cargo","Cargo",&dirs,&["cargo.exe"],"Rust build and test tool"),
            check("node","Node.js",&dirs,&["node.exe"],"Buildverra currently uses Node 22; check version before building"),
            check("npm","npm",&dirs,&["npm.cmd"],"Node package manager"),
            check("pwsh","PowerShell 7",&dirs,&["pwsh.exe"],"Native Windows build script"),
            ToolCheck { id: "unity".into(), name: "Unity Editor".into(), paths: unity_paths, on_path: false, note: "Installed Editors from standard locations, Unity Hub metadata and additional directories; select the project-required version".into() },
            ToolCheck { id: "winget".into(), name: "Windows Package Manager".into(), paths: winget.as_ref().map(|(path, _)| vec![path.clone()]).unwrap_or_default(), on_path: false, note: winget.map(|(_, version)| format!("WinGet {version} verified for the current Windows user; runner access may differ")).unwrap_or_else(|| "WinGet is not callable; check App Installer and the Windows app execution alias before reinstalling".into()) },
        ];
        // MSIX PowerShell may expose an execution alias rather than a Program Files installation.
        // Unlike Python's Store placeholder, this is shown as a candidate, not a verified tool.
        if let Some(alias) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            .map(|p| p.join("Microsoft").join("WindowsApps").join("pwsh.exe"))
            .filter(|p| p.is_file()) {
            if let Some(tool) = result.iter_mut().find(|t| t.id == "pwsh" && t.paths.is_empty()) {
                tool.paths.push(alias.to_string_lossy().into_owned());
                tool.note = "Windows app execution alias found; actual PowerShell version and runner access still require validation".into();
            }
        }
        let mut msvc_paths = Vec::new();
        if let Some(exe) = vswhere {
            let mut cmd = std::process::Command::new(exe);
            cmd.args(["-products","*","-requires","Microsoft.VisualStudio.Component.VC.Tools.x86.x64","-property","installationPath"]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000);
            }
            if let Ok(output) = cmd.output() {
                if output.status.success() {
                    msvc_paths = String::from_utf8_lossy(&output.stdout).lines()
                        .map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
                }
            }
        }
        result.push(ToolCheck { id: "msvc".into(), name: "Visual Studio C++ Build Tools".into(), paths: msvc_paths, on_path: false, note: "MSVC x86/x64 component via vswhere; Windows SDK still requires verification".into() });
        for tool in &mut result {
            tool.on_path = tool.paths.iter().any(|file| Path::new(file).parent().is_some_and(|parent| path_dirs.iter().any(|p| p.to_string_lossy().eq_ignore_ascii_case(&parent.to_string_lossy()))));
        }
        Ok::<_, String>(result)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn open_build_tool_installer(app: tauri::AppHandle, tool: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = match tool.as_str() {
        "go" => "https://go.dev/dl/",
        "wix" => "https://docs.firegiant.com/wix/using-wix/",
        "dotnet" => "https://dotnet.microsoft.com/download",
        "git" => "https://git-scm.com/download/win",
        "python" => "https://www.python.org/downloads/windows/",
        "rust" | "cargo" => "https://rustup.rs/",
        "node" | "npm" => "https://nodejs.org/en/download",
        "pwsh" => "https://learn.microsoft.com/powershell/scripting/install/installing-powershell-on-windows",
        "msvc" => "https://visualstudio.microsoft.com/visual-cpp-build-tools/",
        "unity" => "https://unity.com/download",
        _ => return Err("No approved installer for this tool".into()),
    };
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}


fn valid_tool_version(version: &str) -> bool {
    let parts: Vec<_> = version.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.len() <= 5 && p.bytes().all(|b|b.is_ascii_digit()))
}
fn winget_already_installed(code: Option<i32>) -> bool {
    code == Some(0x8A150061u32 as i32)
}
fn winget_package(id: &str) -> Option<&'static str> {
    match id {
        "go" => Some("GoLang.Go"),
        "git" => Some("Git.Git"),
        "pwsh" => Some("Microsoft.PowerShell"),
        _ => None,
    }
}

/// Explicit, bounded setup of allowlisted packages only. Never upgrade or replace detected tools.
#[tauri::command]
pub async fn setup_missing_build_tools(state: tauri::State<'_, crate::AppState>, tools: Vec<String>, extra_dirs: Vec<String>, wix_version: Option<String>) -> Result<String, String> {
    #[cfg(not(windows))]
    { let _ = (state, tools, extra_dirs, wix_version); return Err("Windows setup only".into()); }
    #[cfg(windows)]
    {
        static SETUP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _guard = SETUP.try_lock().map_err(|_| "Setup already running".to_string())?;
        if tools.is_empty() || tools.len() > 4 || tools.iter().any(|t| t != "wix" && winget_package(t).is_none()) {
            return Err("Unsupported setup request".into());
        }
        let client = state.client.lock().await.clone_connection();
        if client.list_runners().await?.iter().any(|r| r.state != "offline") {
            return Err("Stop all runners before changing the build environment. No jobs were stopped.".into());
        }
        let inventory = inspect_build_environment(extra_dirs).await?;
        let mut missing: Vec<_> = tools.into_iter().filter(|id| inventory.iter().any(|t| t.id.as_str() == id.as_str() && t.paths.is_empty())).collect();
        missing.sort();
        missing.dedup();
        if missing.is_empty() { return Ok("Existing tools found. Nothing installed.".into()); }
        let dotnet = inventory.iter().find(|t| t.id == "dotnet").and_then(|t|t.paths.first()).cloned();
        if missing.iter().any(|id|id=="wix") {
            let version = wix_version.as_deref().unwrap_or("");
            if !valid_tool_version(version) { return Err("Specify the exact WiX version required by the project".into()); }
            if dotnet.is_none() { return Err("WiX requires an existing .NET SDK; install the required SDK first".into()); }
        }
        let winget = inventory.iter().find(|t| t.id == "winget").and_then(|t| t.paths.first()).cloned();
        if missing.iter().any(|id|id!="wix") && winget.is_none() { return Err("Windows Package Manager not found. Use Official setup instead.".into()); }
        tauri::async_runtime::spawn_blocking(move || {
            let mut installed = Vec::new();
            let mut already_present = Vec::new();
            for id in missing {
                if id == "wix" {
                    let exe = dotnet.as_ref().ok_or("Missing .NET SDK")?;
                    let version = wix_version.as_deref().ok_or("Missing WiX version")?;
                    let root = std::env::var_os("USERPROFILE").map(PathBuf::from).ok_or("Missing user profile")?;
                    let target = root.join(".dotnet").join("tools").join("wix.exe");
                    if target.is_file() { return Err("WiX appeared during setup. Recheck the existing version; nothing replaced.".into()); }
                    let sdk = std::process::Command::new(exe).arg("--list-sdks").output().map_err(|e|e.to_string())?;
                    if !sdk.status.success() || String::from_utf8_lossy(&sdk.stdout).trim().is_empty() {
                        return Err("WiX needs an installed .NET SDK, not only the runtime.".into());
                    }
                    let status = std::process::Command::new(exe).args(["tool","install","--global","wix","--version",version,"--add-source","https://api.nuget.org/v3/index.json"]).current_dir(&root).status().map_err(|e|e.to_string())?;
                    if status.success() {
                        let check = std::process::Command::new(&target).arg("--version").output().map_err(|e|e.to_string())?;
                        if !check.status.success() || !String::from_utf8_lossy(&check.stdout).split_whitespace().any(|v|v==version || v.strip_prefix(version).is_some_and(|suffix|suffix.starts_with('+'))) {
                            return Err("WiX installed but exact version/runtime check failed. Review setup; no automatic retry.".into());
                        }
                    }
                    if !status.success() { return Err(format!("WiX setup failed: {status}. Existing tools were not upgraded. Completed: {}",installed.join(", "))); }
                    installed.push(id);
                    continue;
                }
                let package = winget_package(&id).ok_or("Unsupported tool")?;
                let status = std::process::Command::new(winget.as_ref().ok_or("Missing WinGet")?)
                    .args(["install", "--id", package, "--exact", "--source", "winget", "--no-upgrade", "--accept-source-agreements", "--accept-package-agreements"])
                    .status().map_err(|e| e.to_string())?;
                if winget_already_installed(status.code()) {
                    already_present.push(id);
                    continue;
                }
                if !status.success() {
                    return Err(format!("Setup stopped at {id}: {status}. Installed: {}. Already registered: {}. No automatic retry.", installed.join(", "), already_present.join(", ")));
                }
                installed.push(id);
            }
            Ok(format!("Setup finished. Installed: {}. Already registered by WinGet (runner access not yet verified): {}. Restart Buildverra and its daemon, then recheck.", installed.join(", "), already_present.join(", ")))
        }).await.map_err(|e| e.to_string())?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognizes_winget_version_without_accepting_error_messages() {
        assert_eq!(winget_version("v1.30.320\r\n"), Some("v1.30.320".into()));
        assert_eq!(winget_version("v1.10.100-preview"), Some("v1.10.100-preview".into()));
        assert_eq!(winget_version("App Installer unavailable"), None);
    }
    #[test]
    fn finds_hub_editors_and_standalone_without_path_or_hub_false_positive() {
        let root = std::env::temp_dir().join(format!("buildverra-unity-test-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let hub = root.join("Unity").join("Hub").join("Editor").join("6000.0.1f1").join("Editor").join("Unity.exe");
        let standalone = root.join("Unity 2021.3.9f1").join("Editor").join("Unity.exe");
        let custom = root.join("custom").join("Editor").join("Unity.exe");
        let hub_only = root.join("Unity Hub").join("Unity Hub.exe");
        for exe in [&hub, &standalone, &custom, &hub_only] {
            std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
            std::fs::write(exe, []).unwrap();
        }
        let mut paths = Vec::new();
        probe_unity_program_files(&mut paths, &root);
        assert_eq!(paths.len(), 2);
        let metadata = root.join("editors.json");
        std::fs::write(&metadata, serde_json::json!([{"location": custom}, {"location": hub}, {"location": root.join("missing").join("Unity.exe")}, {"location": hub_only}]).to_string()).unwrap();
        probe_unity_hub_metadata(&mut paths, &metadata, false);
        assert_eq!(paths.len(), 3);
        assert!(paths.iter().any(|p| Path::new(p) == custom.as_path()));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn recognizes_only_already_installed_hresult() {
        assert!(winget_already_installed(Some(0x8A150061u32 as i32)));
        assert!(!winget_already_installed(Some(1)));
        assert!(!winget_already_installed(None));
    }
    #[test]
    fn setup_allowlist_rejects_untrusted_package_ids() {
        assert_eq!(winget_package("go"), Some("GoLang.Go"));
        assert_eq!(winget_package("wix"), None);
        assert_eq!(winget_package("arbitrary.package"), None);
    }
    #[test]
    fn rejects_relative_search_directories() {
        let mut dirs = Vec::new();
        add_dir(&mut dirs, PathBuf::from("."));
        assert!(dirs.is_empty());
    }
    #[test]
    fn missing_tool_is_not_reported_as_found() {
        assert!(find_files(&[], &["python.exe"]).is_empty());
    }
}
