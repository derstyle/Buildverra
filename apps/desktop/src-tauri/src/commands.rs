use tauri::State;

use crate::client::{
    AuthStatus, BatchCreateResponse, CreateBatchRequest, CreateRunnerRequest, DaemonLogEntry,
    DeviceFlowResponse, DiscoveredRepo, DockerStatusResponse, GroupActionResponse,
    JobHistoryEntry, LogEntry, MetricsResponse, Preferences, RepoInfo, RunnerInfo, ScanResults,
    ScaleGroupResponse, StepLogsResponse, StepsResponse,
};
use crate::AppState;

#[tauri::command]
pub async fn start_daemon(app_handle: tauri::AppHandle) -> Result<bool, String> {
    use tauri_plugin_shell::ShellExt;
    use std::time::Duration;

    static START: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = START.lock().await;
    let client = crate::client::DaemonClient::default_socket();
    if matches!(tokio::time::timeout(Duration::from_secs(2), client.health()).await, Ok(Ok(_))) {
        return Ok(true);
    }
    if client.socket_exists() {
        #[cfg(windows)]
        return Err("Daemon pipe exists but is not responding. No second daemon was started; inspect diagnostics.".into());
        #[cfg(unix)]
        { let _ = std::fs::remove_file(client.socket_path()); }
    }

    // Spawn sidecar
    let sidecar = app_handle
        .shell()
        .sidecar("homerund")
        .map_err(|e| format!("Failed to find sidecar: {e}"))?;

    let (_rx, _child) = sidecar
        .spawn()
        .map_err(|e| format!("Failed to spawn daemon: {e}"))?;

    // Poll until healthy
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let fresh = crate::client::DaemonClient::default_socket();
        if matches!(tokio::time::timeout(Duration::from_secs(2), fresh.health()).await, Ok(Ok(_))) {
            return Ok(true);
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(
                "Daemon failed to start within 5 seconds — check logs at ~/.homerun/logs/"
                    .to_string(),
            );
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Helper: stop the daemon (not a Tauri command — avoids State<> lifetime issues)
async fn do_stop_daemon(client: crate::client::DaemonClient) -> Result<bool, String> {
    let active_runners = match client.shutdown().await {
        Ok(count) => count,
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("launchd") || msg.contains("Uninstall the service") {
                // Uninstall the launchd service, then retry shutdown
                let retry_client = client.clone_connection();
                retry_client.uninstall_service().await.map_err(|e| format!("Failed to uninstall launchd service: {e}"))?;
                // Retry shutdown after uninstalling service
                match retry_client.shutdown().await {
                    Ok(count) => count,
                    Err(e2) => {
                        #[cfg(unix)]
                        {
                            let _ = std::fs::remove_file(client.socket_path());
                        }
                        let msg2 = e2.to_string();
                        if !msg2.contains("connect") {
                            return Err(format!("Failed to stop daemon after uninstalling service: {msg2}"));
                        }
                        0
                    }
                }
            } else {
                // Already down — clean up stale socket
                #[cfg(unix)]
                {
                    let _ = std::fs::remove_file(client.socket_path());
                }
                return Ok(true);
            }
        }
    };
    // Scale timeout: 5s base + 15s if there are active runners (stopped concurrently)
    let timeout_secs: u64 = 5 + if active_runners > 0 { 15 } else { 0 };
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);
    loop {
        if !client.socket_exists() {
            return Ok(true);
        }
        if tokio::time::Instant::now() >= deadline {
            return Err("Daemon did not shut down in time".to_string());
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

#[tauri::command]
pub async fn stop_daemon(state: State<'_, AppState>) -> Result<bool, String> {
    let client = state.client.lock().await.clone_connection();
    do_stop_daemon(client).await
}

#[tauri::command]
pub async fn restart_daemon(
    app_handle: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let client = state.client.lock().await.clone_connection();
    let _ = do_stop_daemon(client).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    start_daemon(app_handle).await
}

#[tauri::command]
pub async fn health_check() -> Result<bool, String> {
    // Use a fresh client to avoid mutex contention with other commands
    // that may be hanging when the daemon is down.
    let check_client = crate::client::DaemonClient::default_socket();
    match tokio::time::timeout(
        std::time::Duration::from_secs(8),
        check_client.health(),
    )
    .await
    {
        Ok(Ok(_)) => Ok(true),
        Ok(Err(e)) => Err(format!("Daemon health request failed: {e}")),
        Err(_) => Err("Daemon health response timed out after 8 seconds".into()),
    }
}

#[tauri::command]
pub async fn list_runners(state: State<'_, AppState>) -> Result<Vec<RunnerInfo>, String> {
    let client = state.client.lock().await.clone_connection();
    tokio::time::timeout(std::time::Duration::from_secs(10), client.list_runners())
        .await.map_err(|_| "Runner status response timed out after 10 seconds".to_string())?
}

#[tauri::command]
pub async fn create_runner(
    state: State<'_, AppState>,
    req: CreateRunnerRequest,
) -> Result<RunnerInfo, String> {
    let client = state.client.lock().await;
    client.create_runner(&req).await
}

#[tauri::command]
pub async fn delete_runner(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let client = state.client.lock().await;
    client.delete_runner(&id).await
}

#[tauri::command]
pub async fn start_runner(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let client = state.client.lock().await;
    client.start_runner(&id).await
}

#[tauri::command]
pub async fn stop_runner(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let client = state.client.lock().await;
    client.stop_runner(&id).await
}

#[tauri::command]
pub async fn restart_runner(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let client = state.client.lock().await;
    client.restart_runner(&id).await
}

#[tauri::command]
pub async fn auth_status(state: State<'_, AppState>) -> Result<AuthStatus, String> {
    let client = state.client.lock().await;
    client.auth_status().await
}

#[tauri::command]
pub async fn login_with_token(
    state: State<'_, AppState>,
    token: String,
) -> Result<AuthStatus, String> {
    let client = state.client.lock().await;
    client.login_with_token(&token).await
}

#[tauri::command]
pub async fn logout(state: State<'_, AppState>) -> Result<(), String> {
    let client = state.client.lock().await;
    client.logout().await
}

#[tauri::command]
pub async fn list_repos(state: State<'_, AppState>) -> Result<Vec<RepoInfo>, String> {
    let client = state.client.lock().await;
    client.list_repos().await
}

#[tauri::command]
pub async fn get_metrics(state: State<'_, AppState>) -> Result<MetricsResponse, String> {
    let client = state.client.lock().await;
    client.get_metrics().await
}

#[tauri::command]
pub async fn docker_status(state: State<'_, AppState>) -> Result<DockerStatusResponse, String> {
    let client = state.client.lock().await;
    client.docker_status().await
}

#[tauri::command]
pub async fn start_device_flow(state: State<'_, AppState>) -> Result<DeviceFlowResponse, String> {
    let client = state.client.lock().await;
    client.start_device_flow().await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn poll_device_flow(
    state: State<'_, AppState>,
    device_code: String,
    interval: u64,
) -> Result<AuthStatus, String> {
    // Clone connection info, then drop the lock immediately so other commands
    // are not blocked during the long-running poll.
    let poll_client = state.client.lock().await.clone_connection();
    poll_client.poll_device_flow(&device_code, interval).await
}

/// Check whether the daemon socket file exists (fast, no network call).
#[tauri::command]
pub async fn daemon_available(state: State<'_, AppState>) -> Result<bool, String> {
    let client = state.client.lock().await;
    Ok(client.socket_exists())
}

#[tauri::command]
pub async fn service_status(state: State<'_, AppState>) -> Result<bool, String> {
    let client = state.client.lock().await;
    client.service_status().await
}

#[tauri::command]
pub async fn install_service(state: State<'_, AppState>) -> Result<(), String> {
    let client = state.client.lock().await;
    client.install_service().await
}

#[tauri::command]
pub async fn uninstall_service(state: State<'_, AppState>) -> Result<(), String> {
    let client = state.client.lock().await;
    client.uninstall_service().await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_runner_logs(
    state: State<'_, AppState>,
    runner_id: String,
) -> Result<Vec<LogEntry>, String> {
    let client = state.client.lock().await;
    client.get_runner_logs(&runner_id).await
}

#[tauri::command]
pub async fn create_batch(
    state: State<'_, AppState>,
    req: CreateBatchRequest,
) -> Result<BatchCreateResponse, String> {
    let client = state.client.lock().await;
    client.create_batch(&req).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn start_group(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<GroupActionResponse, String> {
    let client = state.client.lock().await;
    client.start_group(&group_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn stop_group(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<GroupActionResponse, String> {
    let client = state.client.lock().await;
    client.stop_group(&group_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn restart_group(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<GroupActionResponse, String> {
    let client = state.client.lock().await;
    client.restart_group(&group_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_group(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<GroupActionResponse, String> {
    let client = state.client.lock().await;
    client.delete_group(&group_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn scale_group(
    state: State<'_, AppState>,
    group_id: String,
    count: u8,
) -> Result<ScaleGroupResponse, String> {
    let client = state.client.lock().await;
    client.scale_group(&group_id, count).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_preferences(state: State<'_, AppState>) -> Result<Preferences, String> {
    let client = state.client.lock().await;
    client.get_preferences().await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn update_preferences(
    state: State<'_, AppState>,
    prefs: Preferences,
) -> Result<Preferences, String> {
    let client = state.client.lock().await;
    client.update_preferences(&prefs).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn scan_local(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<DiscoveredRepo>, String> {
    let client = state.client.lock().await;
    client.scan_local(&path).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn scan_remote(state: State<'_, AppState>) -> Result<Vec<DiscoveredRepo>, String> {
    let client = state.client.lock().await;
    client.scan_remote().await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_runner_steps(
    state: State<'_, AppState>,
    runner_id: String,
) -> Result<StepsResponse, String> {
    let client = state.client.lock().await;
    client.get_runner_steps(&runner_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_step_logs(
    state: State<'_, AppState>,
    runner_id: String,
    step_number: u16,
) -> Result<StepLogsResponse, String> {
    let client = state.client.lock().await;
    client.get_step_logs(&runner_id, step_number).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_runner_history(
    state: State<'_, AppState>,
    runner_id: String,
) -> Result<Vec<JobHistoryEntry>, String> {
    let client = state.client.lock().await;
    client.get_runner_history(&runner_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rerun_workflow(
    state: State<'_, AppState>,
    runner_id: String,
    run_url: String,
) -> Result<(), String> {
    let client = state.client.lock().await;
    client.rerun_workflow(&runner_id, &run_url).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn clear_runner_history(
    state: State<'_, AppState>,
    runner_id: String,
) -> Result<(), String> {
    let client = state.client.lock().await;
    client.clear_runner_history(&runner_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_history_entry(
    state: State<'_, AppState>,
    runner_id: String,
    started_at: String,
) -> Result<(), String> {
    let client = state.client.lock().await;
    client.delete_history_entry(&runner_id, &started_at).await
}

#[tauri::command]
pub async fn get_daemon_logs_recent(
    state: State<'_, AppState>,
    level: Option<String>,
    limit: Option<usize>,
    search: Option<String>,
) -> Result<Vec<DaemonLogEntry>, String> {
    let client = state.client.lock().await;
    client
        .get_daemon_logs_recent(level.as_deref(), limit, search.as_deref())
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn update_tray_icon(
    app_handle: tauri::AppHandle,
    state: String,
) -> Result<(), String> {
    crate::tray::update_icon(&app_handle, &state)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn toggle_mini_window(app_handle: tauri::AppHandle) -> Result<(), String> {
    crate::window::toggle_mini_window(&app_handle)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn show_main_window(app_handle: tauri::AppHandle) -> Result<(), String> {
    crate::window::show_main_window(&app_handle)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn hide_all_windows(app_handle: tauri::AppHandle) -> Result<(), String> {
    crate::window::hide_all_windows(&app_handle)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_mini_position(
    app_handle: tauri::AppHandle,
    x: f64,
    y: f64,
) -> Result<(), String> {
    crate::window::save_mini_pos(&app_handle, x, y)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_mini_position(
    app_handle: tauri::AppHandle,
) -> Result<Option<(f64, f64)>, String> {
    Ok(crate::window::load_mini_position(&app_handle).map(|p| (p.x, p.y)))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn quit_app(app_handle: tauri::AppHandle) -> Result<(), String> {
    app_handle.exit(0);
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn start_scan(
    state: State<'_, AppState>,
    app_handle: tauri::AppHandle,
    workspace_path: Option<String>,
    authenticated: bool,
) -> Result<(), String> {
    use tauri::Emitter;

    let base_client = state.client.lock().await.clone_connection();

    if let Some(path) = workspace_path {
        let app = app_handle.clone();
        let scan_client = base_client.clone_connection();
        tokio::spawn(async move {
            let body = serde_json::json!({ "path": path }).to_string();
            if let Ok(text) = scan_client.request("POST", "/scan/local/stream", Some(body)).await {
                for line in text.lines() {
                    if let Some(data) = line.strip_prefix("data: ") {
                        let _ = app.emit("scan-progress", data);
                    }
                }
            }
        });
    }

    if authenticated {
        let app = app_handle.clone();
        let scan_client = base_client.clone_connection();
        tokio::spawn(async move {
            if let Ok(text) = scan_client.request("POST", "/scan/remote/stream", None).await {
                for line in text.lines() {
                    if let Some(data) = line.strip_prefix("data: ") {
                        let _ = app.emit("scan-progress", data);
                    }
                }
            }
        });
    }

    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn cancel_scan(
    state: State<'_, AppState>,
    scan_id: String,
) -> Result<serde_json::Value, String> {
    let client = state.client.lock().await;
    client.cancel_scan(&scan_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_scan_results(
    state: State<'_, AppState>,
) -> Result<Option<ScanResults>, String> {
    let client = state.client.lock().await;
    client.get_scan_results().await
}

#[tauri::command(rename_all = "snake_case")]
pub fn send_notification(title: String, body: String, icon_path: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        mac_notification_sys::Notification::new()
            .title(&title)
            .message(&body)
            .app_icon(&icon_path)
            .send()
            .map(|_| ())
            .map_err(|e| format!("Failed to send notification: {e}"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (&title, &body, &icon_path);
        Ok(())
    }
}


#[tauri::command]
pub async fn lab_build_status(state: State<'_, AppState>, runner_id:String) -> Result<serde_json::Value,String> {
    let client = state.client.lock().await.clone_connection();
    if runner_id.is_empty() || !runner_id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'){return Err("Invalid runner ID".into());}
    let body = client.request("GET",&format!("/lab/build/{runner_id}"),None).await?;
    serde_json::from_str(&body).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn lab_build_dispatch(state: State<'_, AppState>, runner_id:String, target: String, performance: String, parallel_runners: Option<u32>) -> Result<serde_json::Value,String> {
    let client = state.client.lock().await.clone_connection();
    if runner_id.is_empty() || !runner_id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'){return Err("Invalid runner ID".into());}
    let body = client.request("POST",&format!("/lab/build/{runner_id}"),Some(serde_json::json!({"target":target,"performance":performance,"parallel_runners":parallel_runners.unwrap_or(1)}).to_string())).await?;
    serde_json::from_str(&body).map_err(|e| e.to_string())
}

pub(crate) fn artifact_root() -> Result<std::path::PathBuf,String> {
    let home = dirs::home_dir().ok_or("Home directory unavailable")?;
    Ok(home.join(".buildverra").join("artifacts"))
}

#[tauri::command]
pub async fn local_artifacts() -> Result<Vec<serde_json::Value>,String> {
    tauri::async_runtime::spawn_blocking(|| {
        let archive = artifact_root()?;
        let mut results = Vec::new();
        for (root, self_build) in [
            (archive.join("Buildverra-Lab").join("artifact-inspector"), false),
            (archive.join("Buildverra").join("self-build"), true),
        ] {
            if !root.exists() { continue; }
            let display_root = root.clone();
            let root = root.canonicalize().map_err(|e| e.to_string())?;
            let base = archive.canonicalize().map_err(|e| e.to_string())?;
            if !root.starts_with(&base) { continue; }
            for entry in std::fs::read_dir(&root).map_err(|e| e.to_string())?.flatten() {
                if !entry.file_type().map(|t|t.is_dir()&&!t.is_symlink()).unwrap_or(false) {continue;}
                let name = entry.file_name().to_string_lossy().into_owned();
                let Some((run,attempt)) = name.strip_prefix("run-").and_then(|s|s.split_once("-attempt-")) else {continue;};
                if !matches!(run.parse::<u64>(), Ok(n) if n > 0 && n.to_string() == run) || !matches!(attempt.parse::<u64>(), Ok(n) if n > 0 && n.to_string() == attempt) {continue;}
                let folder = match entry.path().canonicalize() { Ok(p) if p.parent() == Some(root.as_path()) => p, _ => continue };
                let manifest = folder.join("SHA256SUMS.txt");
                if !std::fs::symlink_metadata(&manifest).map(|m| m.file_type().is_file()).unwrap_or(false) { continue; }
                for file in std::fs::read_dir(&folder).map_err(|e|e.to_string())?.flatten() {
                    let filename = file.file_name().to_string_lossy().into_owned();
                    let display_name = if self_build {
                        let Some(version) = crate::job_artifacts::self_build_version(&filename) else { continue; };
                        format!("Buildverra {version} Windows MSI")
                    } else if filename == "Buildverra-Artifact-Inspector-0.1.0.pyz" {
                        "Buildverra Artifact Inspector 0.1.0".into()
                    } else { continue; };
                    let Ok(meta) = std::fs::symlink_metadata(file.path()) else {continue;};
                    if !meta.file_type().is_file() {continue;}
                    // Display the normal Windows path rather than a canonical \\?\ path.
                    let package = display_root.join(&name).join(&filename);
                    results.push(serde_json::json!({"run_id":run,"attempt":attempt,"name":display_name,"bytes":meta.len(),"path":package.to_string_lossy()}));
                }
            }
        }
        results.sort_by_key(|r| (r["run_id"].as_str().and_then(|s|s.parse::<u64>().ok()).unwrap_or(0),r["attempt"].as_str().and_then(|s|s.parse::<u64>().ok()).unwrap_or(0)));
        results.reverse();
        Ok::<_,String>(results)
    }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub fn open_local_archive(app: tauri::AppHandle) -> Result<(),String> {
    use tauri_plugin_opener::OpenerExt;
    let root = artifact_root()?;
    std::fs::create_dir_all(&root).map_err(|e|e.to_string())?;
    app.opener().open_path(root.to_string_lossy().into_owned(),None::<&str>).map_err(|e|e.to_string())
}

#[tauri::command]
pub async fn detect_project_profile(state: State<'_, AppState>, owner: String, repo: String) -> Result<serde_json::Value,String> {
    let safe = |s: &str| !s.is_empty() && s.len() <= 100 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b,b'-'|b'_'|b'.')) && s != "." && s != "..";
    if !safe(&owner) || !safe(&repo) { return Err("Invalid repository".into()); }
    let client = state.client.lock().await.clone_connection();
    let body = client.request("GET",&format!("/repos/{owner}/{repo}/profile"),None).await?;
    serde_json::from_str(&body).map_err(|e|e.to_string())
}

#[tauri::command]
pub async fn repository_build_plan(state: State<'_, AppState>, owner: String, repo: String, request: Option<serde_json::Value>) -> Result<serde_json::Value,String> {
    let safe = |s: &str| !s.is_empty() && s.len() <= 100 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b,b'-'|b'_'|b'.')) && s != "." && s != "..";
    if !safe(&owner)||!safe(&repo) { return Err("Invalid repository".into()); }
    let client=state.client.lock().await.clone_connection();
    let method=if request.is_some() {"POST"} else {"GET"};
    let body=client.request(method,&format!("/repos/{owner}/{repo}/build-plan"),request.map(|r|r.to_string())).await?;
    serde_json::from_str(&body).map_err(|e|e.to_string())
}

#[tauri::command]
pub async fn project_routes(state: State<'_, AppState>, request:serde_json::Value) -> Result<serde_json::Value,String> {
    let client=state.client.lock().await.clone_connection();
    let body=client.request("POST","/project/routes",Some(request.to_string())).await?;
    serde_json::from_str(&body).map_err(|e|e.to_string())
}
#[tauri::command]
pub async fn create_project_runner(state: State<'_, AppState>, request:serde_json::Value) -> Result<serde_json::Value,String> {
    let client=state.client.lock().await.clone_connection();
    let body=client.request("POST","/project/runners",Some(request.to_string())).await?;
    serde_json::from_str(&body).map_err(|e|e.to_string())
}
