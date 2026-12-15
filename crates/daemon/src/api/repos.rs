use axum::{extract::State, http::StatusCode, Json};

use crate::github::{types::RepoInfo, GitHubClient};
use crate::server::AppState;

pub async fn list_repos(
    State(state): State<AppState>,
) -> Result<Json<Vec<RepoInfo>>, (StatusCode, String)> {
    let token = state.auth.token().await;
    let client = GitHubClient::new(token).map_err(|e| (StatusCode::UNAUTHORIZED, e.to_string()))?;
    let repos = client
        .list_repos()
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(repos))
}

#[cfg(test)]
mod tests {
    use crate::server::{create_router, AppState};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    #[tokio::test]
    async fn test_list_repos_unauthenticated_returns_401() {
        // No token set → GitHubClient::new(None) → UNAUTHORIZED
        let app = create_router(AppState::new_test());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/repos")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}


const LAB_API: &str = "https://api.github.com/repos/derstyle/Buildverra-Lab";
const LAB_WORKFLOW: &str = "artifact-inspector.yml";
static DISPATCH_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn lab_client(state: &AppState) -> Result<(reqwest::Client, String), (StatusCode, String)> {
    let token = state.auth.token().await.ok_or((StatusCode::UNAUTHORIZED, "Sign in with GitHub first".into()))?;
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(12)).build()
        .map_err(|e| (StatusCode::BAD_GATEWAY, e.to_string()))?;
    let resp = client.get(LAB_API).bearer_auth(&token).header("User-Agent","Buildverra")
        .send().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !resp.status().is_success() {
        return Err((StatusCode::BAD_GATEWAY, format!("GitHub Lab lookup failed: HTTP {}",resp.status())));
    }
    let repo: serde_json::Value = resp.json().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    if repo["private"].as_bool() != Some(true) || repo["full_name"].as_str() != Some("derstyle/Buildverra-Lab") {
        return Err((StatusCode::FORBIDDEN,"Build Commander is restricted to the private Lab".into()));
    }
    Ok((client,token))
}

async fn lab_runs(client: &reqwest::Client, token: &str) -> Result<Vec<serde_json::Value>, (StatusCode,String)> {
    let resp = client.get(format!("{LAB_API}/actions/workflows/{LAB_WORKFLOW}/runs"))
        .query(&[("branch","main"),("event","workflow_dispatch"),("per_page","10")])
        .bearer_auth(token).header("User-Agent","Buildverra").send().await
        .map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !resp.status().is_success() { return Err((StatusCode::BAD_GATEWAY,format!("GitHub run lookup: HTTP {}",resp.status()))); }
    let data: serde_json::Value = resp.json().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    let runs = data["workflow_runs"].as_array().ok_or((StatusCode::BAD_GATEWAY,"Missing workflow runs".into()))?;
    Ok(runs.iter().map(|r| serde_json::json!({
        "id":r["id"], "status":r["status"], "conclusion":r["conclusion"],
        "created_at":r["created_at"], "run_started_at":r["run_started_at"],
        "updated_at":r["updated_at"], "run_attempt":r["run_attempt"]
    })).collect())
}

// The private Lab controls the available targets; never dispatch arbitrary workflows.
fn valid_lab_target(s: &str) -> bool {
    if s == "artifact-inspector" { return true; }
    let Some(n) = s.strip_prefix("buildverra-") else { return false; };
    (3..=5).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())
        && n.parse::<u16>().is_ok_and(|v| v > 0)
}
async fn lab_targets(client: &reqwest::Client, token: &str) -> Result<Vec<String>, (StatusCode,String)> {
    let resp = client.get(format!("{LAB_API}/contents/build-targets.json"))
        .query(&[("ref","main")]).bearer_auth(token)
        .header("User-Agent","Buildverra").header("Accept","application/vnd.github.raw+json")
        .send().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !resp.status().is_success() { return Err((StatusCode::BAD_GATEWAY,format!("Lab target catalog: HTTP {}",resp.status()))); }
    let targets: Vec<String> = resp.json().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    if targets.is_empty() || targets.len() > 200 || targets.iter().any(|t| !valid_lab_target(t)) {
        return Err((StatusCode::BAD_GATEWAY,"Invalid Lab target catalog".into()));
    }
    Ok(targets)
}

#[cfg(test)]
#[test]
fn dynamic_targets_are_restricted_to_the_lab_naming_scheme() {
    for s in ["artifact-inspector","buildverra-009","buildverra-010","buildverra-100"] { assert!(valid_lab_target(s)); }
    for s in ["buildverra-000","other-repo","buildverra-../foo","buildverra-10;cmd","buildverra-99999"] { assert!(!valid_lab_target(s)); }
}

pub async fn lab_build_status(State(state): State<AppState>) -> Result<Json<serde_json::Value>,(StatusCode,String)> {
    let (client, token) = lab_client(&state).await?;
    let runs = lab_runs(&client,&token).await?;
    let targets = lab_targets(&client,&token).await?;
    Ok(Json(serde_json::json!({"runs":runs,"targets":targets})))
}

pub async fn lab_build_dispatch(State(state): State<AppState>, Json(request): Json<serde_json::Value>) -> Result<Json<serde_json::Value>,(StatusCode,String)> {
    let target = request["target"].as_str().unwrap_or("artifact-inspector");
    let performance = request["performance"].as_str().unwrap_or("balanced");
    let parallel_runners = request["parallel_runners"].as_u64().unwrap_or(1);
    if !(1..=10).contains(&parallel_runners) { return Err((StatusCode::BAD_REQUEST,"Invalid parallel runner budget".into())); }
    if !valid_lab_target(target) || !matches!(performance, "background" | "balanced" | "maximum") {
        return Err((StatusCode::BAD_REQUEST,"Unsupported Lab build target or performance profile".into()));
    }
    let _guard = DISPATCH_LOCK.lock().await;
    let (client, token) = lab_client(&state).await?;
    let targets = lab_targets(&client,&token).await?;
    if !targets.iter().any(|t| t == target) { return Err((StatusCode::BAD_REQUEST,"Target is not in the current private Lab catalog".into())); }
    let runs = lab_runs(&client,&token).await?;
    if runs.iter().any(|r| r["status"].as_str() != Some("completed")) {
        return Err((StatusCode::CONFLICT,"A Lab package build is already active. Do not start it twice.".into()));
    }
    let resp = client.post(format!("{LAB_API}/actions/workflows/{LAB_WORKFLOW}/dispatches"))
        .bearer_auth(&token).header("User-Agent","Buildverra")
        .json(&serde_json::json!({"ref":"main","inputs":{"upload_to_github":false,"target":target,"performance":performance,"parallel_runners":parallel_runners.to_string()}}))
        .send().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !resp.status().is_success() { return Err((StatusCode::BAD_GATEWAY,format!("GitHub dispatch failed: HTTP {}",resp.status()))); }
    Ok(Json(serde_json::json!({"accepted":true,"previous_run_id":runs.first().and_then(|r|r["id"].as_u64())})))
}

fn profile_from_root(names: &[String]) -> &'static str {
    let has = |name: &str| names.iter().any(|n| n.eq_ignore_ascii_case(name));
    if has("Cargo.toml") && (has("package.json") || has("apps") || has("src-tauri")) { "tauri" }
    else if has("go.mod") { "go" }
    else if has("ProjectSettings") && has("Assets") { "unity" }
    else if has("pyproject.toml") || has("requirements.txt") || has("setup.py") { "python" }
    else if has("package.json") { "node" }
    else if names.iter().any(|n| n.ends_with(".sln") || n.ends_with(".wixproj")) { "windows" }
    else { "custom" }
}

pub async fn project_profile(
    State(state): State<AppState>,
    axum::extract::Path((owner, repo)): axum::extract::Path<(String,String)>,
) -> Result<Json<serde_json::Value>, (StatusCode,String)> {
    let safe = |s: &str| !s.is_empty() && s.len() <= 100 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b,b'-'|b'_'|b'.')) && s != "." && s != "..";
    if !safe(&owner) || !safe(&repo) { return Err((StatusCode::BAD_REQUEST,"Invalid repository".into())); }
    let token = state.auth.token().await.ok_or((StatusCode::UNAUTHORIZED,"Sign in to detect project type".into()))?;
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(8)).build().map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    let res = client.get(format!("https://api.github.com/repos/{owner}/{repo}/contents"))
        .bearer_auth(token).header("User-Agent","Buildverra").send().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !res.status().is_success() { return Err((StatusCode::BAD_GATEWAY,format!("Project detection: HTTP {}",res.status()))); }
    let entries: Vec<serde_json::Value> = res.json().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    let names: Vec<String> = entries.iter().filter_map(|e|e["name"].as_str().map(str::to_owned)).collect();
    Ok(Json(serde_json::json!({"profile":profile_from_root(&names)})))
}
#[cfg(test)]
#[test]
fn detects_project_manifests_not_repository_names() {
    assert_eq!(profile_from_root(&["go.mod".into(),"package.json".into()]),"go");
    assert_eq!(profile_from_root(&["Cargo.toml".into(),"apps".into()]),"tauri");
    assert_eq!(profile_from_root(&["README.md".into()]),"custom");
}
