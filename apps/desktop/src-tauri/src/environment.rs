use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
pub struct ToolCheck {
    id: String,
    name: String,
    paths: Vec<String>,
    note: String,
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
    ToolCheck { id: id.into(), name: name.into(), paths: find_files(dirs, names), note: note.into() }
}

#[tauri::command]
pub async fn inspect_build_environment(extra_dirs: Vec<String>) -> Result<Vec<ToolCheck>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut dirs = Vec::new();
        if let Some(path) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path) { add_dir(&mut dirs, dir); }
        }
        for entry in extra_dirs.iter().take(16) {
            let dir = PathBuf::from(entry.trim());
            if !dir.is_absolute() { continue; }
            add_dir(&mut dirs, dir.clone());
            add_dir(&mut dirs, dir.join("Scripts"));
            add_dir(&mut dirs, dir.join("bin"));
        }
        for variable in ["USERPROFILE", "CARGO_HOME", "VIRTUAL_ENV", "CONDA_PREFIX", "NVM_HOME", "NVM_SYMLINK"] {
            if let Some(base) = std::env::var_os(variable).map(PathBuf::from) {
                add_dir(&mut dirs, base.clone());
                add_dir(&mut dirs, base.join("bin"));
                add_dir(&mut dirs, base.join("Scripts"));
                if variable == "USERPROFILE" {
                    add_dir(&mut dirs, base.join(".cargo").join("bin"));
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
                add_dir(&mut dirs, base.join("Git").join("cmd"));
                add_dir(&mut dirs, base.join("PowerShell").join("7"));
                let candidate = base.join("Microsoft Visual Studio").join("Installer").join("vswhere.exe");
                if candidate.is_file() { vswhere = Some(candidate); }
            }
        }
        let mut result = vec![
            check("git","Git",&dirs,&["git.exe"],"Source checkout"),
            check("python","Python",&dirs,&["python.exe","python3.exe"],"Existing Python, virtualenv or Conda; no environment changes"),
            check("rust","Rust",&dirs,&["rustc.exe"],"Stable MSVC toolchain must be verified before a build"),
            check("cargo","Cargo",&dirs,&["cargo.exe"],"Rust build and test tool"),
            check("node","Node.js",&dirs,&["node.exe"],"Buildverra currently uses Node 22; check version before building"),
            check("npm","npm",&dirs,&["npm.cmd"],"Node package manager"),
            check("pwsh","PowerShell 7",&dirs,&["pwsh.exe"],"Native Windows build script"),
            check("unity","Unity Editor",&dirs,&["Unity.exe"],"Add the existing Editor directory for the exact project version"),
            check("winget","Windows Package Manager",&dirs,&["winget.exe"],"Optional installer; no automatic changes"),
        ];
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
        result.push(ToolCheck { id: "msvc".into(), name: "Visual Studio C++ Build Tools".into(), paths: msvc_paths, note: "MSVC x86/x64 component via vswhere; Windows SDK still requires verification".into() });
        Ok::<_, String>(result)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn open_build_tool_installer(app: tauri::AppHandle, tool: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = match tool.as_str() {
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

#[cfg(test)]
mod tests {
    use super::*;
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
