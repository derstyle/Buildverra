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
// Compatibility adapter for the existing trusted private coordinator. Each
// project has its own workflow and mutually exclusive registration label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LabProject { Buildverra, RenderFarm }
impl LabProject {
    fn label(self) -> &'static str { match self { Self::Buildverra=>"buildverra-lab", Self::RenderFarm=>"renderfarm-local" } }
    fn workflow(self) -> &'static str { match self { Self::Buildverra=>"artifact-inspector.yml", Self::RenderFarm=>"renderfarm-local.yml" } }
    fn catalog(self) -> &'static str { match self { Self::Buildverra=>"build-targets-v2.json", Self::RenderFarm=>"build-targets-renderfarm.json" } }
    fn title(self) -> &'static str { match self { Self::Buildverra=>"Buildverra", Self::RenderFarm=>"RenderFarm Studio" } }
    fn accepts(self, target:&str) -> bool {
        valid_lab_target(target) && match self {
            Self::Buildverra=>target=="artifact-inspector" || target.starts_with("buildverra-"),
            Self::RenderFarm=>target.starts_with("renderfarm-"),
        }
    }
}
fn lab_project(owner:&str, repo:&str, labels:&[String], mode:&crate::runner::types::RunnerMode) -> Option<LabProject> {
    if !owner.eq_ignore_ascii_case("derstyle") || !repo.eq_ignore_ascii_case("Buildverra-Lab") || *mode!=crate::runner::types::RunnerMode::App { return None; }
    let has=|p:LabProject| labels.iter().any(|l|l.eq_ignore_ascii_case(p.label()));
    match (has(LabProject::Buildverra),has(LabProject::RenderFarm)) {
        (true,false)=>Some(LabProject::Buildverra),
        (false,true)=>Some(LabProject::RenderFarm),
        _=>None,
    }
}
fn project_for_runner(r:&crate::runner::types::RunnerInfo)->Option<LabProject>{
    lab_project(&r.config.repo_owner,&r.config.repo_name,&r.config.labels,&r.config.mode)
}
pub(super) fn is_private_lab(owner:&str,repo:&str)->bool{
    owner.eq_ignore_ascii_case("derstyle") && repo.eq_ignore_ascii_case("Buildverra-Lab")
}
async fn scoped_lab_runner(state:&AppState,id:&str)->Result<(crate::runner::types::RunnerInfo,LabProject),RepoError>{
    let runners=state.runner_manager.list().await;
    let runner=runners.iter().find(|r|r.config.id==id).ok_or((StatusCode::NOT_FOUND,"Runner not found".into()))?;
    let project=project_for_runner(runner).ok_or((StatusCode::FORBIDDEN,"Runner has no exclusive private project binding".into()))?;
    if runners.iter().filter(|r|project_for_runner(r)==Some(project)).count()!=1{
        return Err((StatusCode::CONFLICT,"More than one local runner matches this project. Configure a unique runner.".into()));
    }
    Ok((runner.clone(),project))
}
async fn confirm_lab_executor(client:&reqwest::Client,token:&str,runner:&crate::runner::types::RunnerInfo,project:LabProject)->Result<(),RepoError>{
    let remote=repo_json(client,token,&format!("{LAB_API}/actions/runners?per_page=100")).await?;
    let list=remote["runners"].as_array().ok_or(repo_bad("Runner status unavailable"))?;
    if remote["total_count"].as_u64().unwrap_or(u64::MAX)>list.len() as u64 {return Err(repo_bad("Cannot verify all registered runners"));}
    let has=|r:&serde_json::Value,p:LabProject|r["labels"].as_array().is_some_and(|ls|ls.iter().any(|l|l["name"].as_str().is_some_and(|n|n.eq_ignore_ascii_case(p.label()))));
    let candidates:Vec<_>=list.iter().filter(|r|has(r,project)).collect();
    let other=if project==LabProject::Buildverra {LabProject::RenderFarm}else{LabProject::Buildverra};
    if candidates.len()!=1 || has(candidates[0],other) || candidates[0]["name"].as_str()!=Some(runner.config.name.as_str()) || candidates[0]["status"].as_str()!=Some("online") || candidates[0]["busy"].as_bool()!=Some(false) {
        return Err((StatusCode::CONFLICT,"GitHub must confirm the unique idle project executor with no other project label.".into()));
    }
    Ok(())
}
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

async fn lab_runs(client: &reqwest::Client, token: &str, project:LabProject) -> Result<Vec<serde_json::Value>, (StatusCode,String)> {
    let resp = client.get(format!("{LAB_API}/actions/workflows/{}/runs",project.workflow()))
        .query(&[("branch","main"),("event","workflow_dispatch"),("per_page","100")])
        .bearer_auth(token).header("User-Agent","Buildverra").send().await
        .map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !resp.status().is_success() { return Err((StatusCode::BAD_GATEWAY,format!("GitHub run lookup: HTTP {}",resp.status()))); }
    let data: serde_json::Value = resp.json().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    let runs = data["workflow_runs"].as_array().ok_or((StatusCode::BAD_GATEWAY,"Missing workflow runs".into()))?;
    // Completed runs from the old mixed catalog cannot be attributed from
    // workflow ID alone. Keep them in physical runner history, not project status.
    // Unknown active legacy runs must still block dispatch until resolved.
    let prefix=match project{LabProject::Buildverra=>"Buildverra project: ",LabProject::RenderFarm=>"RenderFarm project: "};
    Ok(runs.iter().filter(|r| r["display_title"].as_str().is_some_and(|v|v.starts_with(prefix)) || r["status"].as_str()!=Some("completed")).map(|r| serde_json::json!({
        "id":r["id"], "status":r["status"], "conclusion":r["conclusion"],
        "created_at":r["created_at"], "run_started_at":r["run_started_at"],
        "updated_at":r["updated_at"], "run_attempt":r["run_attempt"]
    })).collect())
}

// Only versioned identifiers for explicitly approved private Lab workflows.
// The catalog is still an allowlist: no arbitrary repository/workflow dispatch.
fn valid_lab_target(s: &str) -> bool {
    if s == "artifact-inspector" { return true; }
    let (n, valid_len) = if let Some(n) = s.strip_prefix("buildverra-") {
        (n, (3..=5).contains(&n.len()))
    } else if let Some(n) = s.strip_prefix("renderfarm-") {
        (n, (4..=5).contains(&n.len()))
    } else { return false; };
    valid_len && n.bytes().all(|b| b.is_ascii_digit())
        && n.parse::<u16>().is_ok_and(|v| v > 0)
}
fn supported_lab_targets(targets: Vec<String>) -> Result<Vec<String>, (StatusCode,String)> {
    if targets.len() > 200 {
        return Err((StatusCode::BAD_GATEWAY,"Lab target catalog too large".into()));
    }
    let mut supported = Vec::new();
    for target in targets {
        if valid_lab_target(&target) && !supported.contains(&target) {
            supported.push(target);
        }
    }
    if supported.is_empty() {
        return Err((StatusCode::BAD_GATEWAY,"No supported Lab targets in catalog".into()));
    }
    Ok(supported)
}
async fn lab_targets(client: &reqwest::Client, token: &str, project:LabProject) -> Result<Vec<String>, (StatusCode,String)> {
    // v1 is kept for installations up to 0.0.24. Never make them parse
    // target namespaces they don't support.
    let mut resp = client.get(format!("{LAB_API}/contents/{}",project.catalog()))
        .query(&[("ref","main")]).bearer_auth(token)
        .header("User-Agent","Buildverra").header("Accept","application/vnd.github.raw+json")
        .send().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    if project==LabProject::Buildverra && resp.status() == reqwest::StatusCode::NOT_FOUND {
        resp = client.get(format!("{LAB_API}/contents/build-targets.json"))
            .query(&[("ref","main")]).bearer_auth(token)
            .header("User-Agent","Buildverra").header("Accept","application/vnd.github.raw+json")
            .send().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    }
    if !resp.status().is_success() { return Err((StatusCode::BAD_GATEWAY,format!("Lab target catalog: HTTP {}",resp.status()))); }
    let targets: Vec<String> = resp.json().await.map_err(|e| (StatusCode::BAD_GATEWAY,e.to_string()))?;
    let scoped=supported_lab_targets(targets)?.into_iter().filter(|t|project.accepts(t)).collect::<Vec<_>>();
    if scoped.is_empty() {return Err((StatusCode::BAD_GATEWAY,"No valid targets for this project".into()));}
    Ok(scoped)
}

#[cfg(test)]
#[test]
fn dynamic_targets_are_restricted_to_the_lab_naming_scheme() {
    for s in ["artifact-inspector","buildverra-009","buildverra-010","buildverra-100","renderfarm-0923"] { assert!(valid_lab_target(s)); }
    for s in ["buildverra-000","other-repo","buildverra-../foo","buildverra-10;cmd","buildverra-99999","renderfarm-0000","renderfarm-../x","renderfarm-99;cmd","postverra-1234"] { assert!(!valid_lab_target(s)); }
}
#[cfg(test)]
#[test]
fn unsupported_catalog_entries_cannot_hide_or_duplicate_valid_builds() {
    let targets = ["unknown-1234","buildverra-025","renderfarm-0923","buildverra-025","renderfarm-../x"]
        .into_iter().map(str::to_owned).collect();
    assert_eq!(supported_lab_targets(targets).unwrap(), vec!["buildverra-025".to_owned(),"renderfarm-0923".to_owned()]);
    assert!(supported_lab_targets(vec!["unknown".into()]).is_err());
    assert!(supported_lab_targets(vec!["buildverra-025".into();201]).is_err());
}

pub async fn lab_build_status(State(state): State<AppState>, axum::extract::Path(id):axum::extract::Path<String>) -> Result<Json<serde_json::Value>,(StatusCode,String)> {
    if let Some(r)=state.runner_manager.get(&id).await {if r.config.project.is_some(){return managed_build(&state,r,None).await;}}
    let (_,project)=scoped_lab_runner(&state,&id).await?;
    let (client, token) = lab_client(&state).await?;
    let runs = lab_runs(&client,&token,project).await?;
    let targets = lab_targets(&client,&token,project).await?;
    Ok(Json(serde_json::json!({"runs":runs,"targets":targets,"project":project.title()})))
}

pub async fn lab_build_dispatch(State(state): State<AppState>, axum::extract::Path(id):axum::extract::Path<String>, Json(request): Json<serde_json::Value>) -> Result<Json<serde_json::Value>,(StatusCode,String)> {
    if let Some(r)=state.runner_manager.get(&id).await {if r.config.project.is_some(){return managed_build(&state,r,Some(request)).await;}}
    let target = request["target"].as_str().ok_or(repo_bad("Select a build target"))?;
    let performance = request["performance"].as_str().unwrap_or("balanced");
    let parallel_runners = request["parallel_runners"].as_u64().unwrap_or(1);
    if !(1..=10).contains(&parallel_runners) { return Err((StatusCode::BAD_REQUEST,"Invalid parallel runner budget".into())); }
    if !valid_lab_target(target) || !matches!(performance, "background" | "balanced" | "maximum") {
        return Err((StatusCode::BAD_REQUEST,"Unsupported Lab build target or performance profile".into()));
    }
    let _guard = DISPATCH_LOCK.lock().await;
    let (runner,project)=scoped_lab_runner(&state,&id).await?;
    if !project.accepts(target) {return Err((StatusCode::FORBIDDEN,"Target belongs to a different project".into()));}
    if runner.state!=crate::runner::state::RunnerState::Online || runner.current_job.is_some() {
        return Err((StatusCode::CONFLICT,"Start this project runner and wait until it is idle. No other runner will be used.".into()));
    }
    let (client, token) = lab_client(&state).await?;
    let targets = lab_targets(&client,&token,project).await?;
    confirm_lab_executor(&client,&token,&runner,project).await?;
    if !targets.iter().any(|t| t == target) { return Err((StatusCode::BAD_REQUEST,"Target is not in the current private Lab catalog".into())); }
    let runs = lab_runs(&client,&token,project).await?;
    if runs.iter().any(|r| r["status"].as_str() != Some("completed")) {
        return Err((StatusCode::CONFLICT,"A Lab package build is already active. Do not start it twice.".into()));
    }
    let resp = client.post(format!("{LAB_API}/actions/workflows/{}/dispatches",project.workflow()))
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

type RepoError = (StatusCode,String);
fn repo_bad(message: &str) -> RepoError { (StatusCode::BAD_REQUEST,message.into()) }
fn safe_repo_part(s: &str) -> bool {
    !s.is_empty() && s.len() <= 100 && s != "." && s != ".." &&
        s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b,b'-'|b'_'|b'.'))
}
#[derive(Clone,Debug,serde::Deserialize,serde::Serialize)]
#[serde(deny_unknown_fields)]
struct RepositoryBuildPlan {
    workflow: String,
    runner_label: String,
    tools: Vec<String>,
    #[serde(default)]
    wix_version: Option<String>,
    #[serde(default)]
    performance_input: bool,
    #[serde(default)]
    targets: Vec<String>,
}
fn valid_plan(p: &RepositoryBuildPlan) -> bool {
    let allowed = ["git","go","node","npm","python","pwsh","wix","dotnet","rust","cargo","msvc","unity"];
    safe_repo_part(&p.workflow) && (p.workflow.ends_with(".yml") || p.workflow.ends_with(".yaml"))
        && safe_repo_part(&p.runner_label) && !["self-hosted","windows","x64","linux","macos","arm64"].contains(&p.runner_label.to_ascii_lowercase().as_str())
        && !p.tools.is_empty() && p.tools.len() <= allowed.len()
        && p.tools.iter().all(|t| allowed.contains(&t.as_str()))
        && p.tools.iter().collect::<std::collections::HashSet<_>>().len() == p.tools.len()
        && p.targets.len() <= 50 && p.targets.iter().all(|t|safe_repo_part(t))
        && p.targets.iter().collect::<std::collections::HashSet<_>>().len() == p.targets.len()
        && match &p.wix_version {
            Some(v) => p.tools.iter().any(|t|t=="wix") && v.split('.').count()==3 && v.split('.').all(|x|!x.is_empty() && x.len()<=5 && x.bytes().all(|b|b.is_ascii_digit())),
            None => true,
        }
}
async fn repo_json(client:&reqwest::Client,token:&str,url:&str) -> Result<serde_json::Value,RepoError> {
    let res=client.get(url).bearer_auth(token).header("User-Agent","Buildverra").send().await.map_err(|e|(StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !res.status().is_success() { return Err((StatusCode::BAD_GATEWAY,format!("GitHub request failed: HTTP {}",res.status()))); }
    res.json().await.map_err(|e|(StatusCode::BAD_GATEWAY,e.to_string()))
}
async fn read_repository_plan(state:&AppState,owner:&str,repo:&str) -> Result<(reqwest::Client,String,String,String,Option<RepositoryBuildPlan>),RepoError> {
    if !safe_repo_part(owner)||!safe_repo_part(repo) {return Err(repo_bad("Invalid repository"));}
    if is_private_lab(owner,repo) { return Err((StatusCode::FORBIDDEN,"Use the project-bound private coordinator runner.".into())); }
    let token=state.auth.token().await.ok_or((StatusCode::UNAUTHORIZED,"Sign in to GitHub first".into()))?;
    let client=reqwest::Client::builder().timeout(std::time::Duration::from_secs(12)).redirect(reqwest::redirect::Policy::none()).build().map_err(|e|(StatusCode::BAD_GATEWAY,e.to_string()))?;
    let base=format!("https://api.github.com/repos/{owner}/{repo}");
    let info=repo_json(&client,&token,&base).await?;
    if info["private"].as_bool()==Some(false) {
        return Err((StatusCode::FORBIDDEN,"Public repository: direct native dispatch is unavailable. Use a reviewed source build in a private coordinator or an isolated runner.".into()));
    }
    if info["private"].as_bool()!=Some(true) || info["permissions"]["push"].as_bool()!=Some(true) {
        return Err((StatusCode::FORBIDDEN,"Direct native dispatch requires a trusted private repository with write access.".into()));
    }
    let branch=info["default_branch"].as_str().filter(|s|!s.is_empty()).ok_or(repo_bad("Default branch unavailable"))?.to_owned();
    let response=client.get(format!("{base}/contents/.buildverra.json")).query(&[("ref",&branch)])
        .bearer_auth(&token).header("User-Agent","Buildverra").header("Accept","application/vnd.github.raw+json")
        .send().await.map_err(|e|(StatusCode::BAD_GATEWAY,e.to_string()))?;
    if response.status()==reqwest::StatusCode::NOT_FOUND {return Ok((client,token,base,branch,None));}
    if !response.status().is_success(){return Err((StatusCode::BAD_GATEWAY,format!("Build manifest lookup: HTTP {}",response.status())));}
    let bytes=response.bytes().await.map_err(|e|(StatusCode::BAD_GATEWAY,e.to_string()))?;
    if bytes.len()>16384 {return Err(repo_bad("Build manifest too large"));}
    let mut plan:RepositoryBuildPlan=serde_json::from_slice(&bytes).map_err(|e|repo_bad(&format!("Invalid .buildverra.json: {e}")))?;
    // Optional version catalog on the same trusted default branch. Separate file
    // preserves compatibility with older Buildverra versions.
    let catalog=client.get(format!("{base}/contents/.buildverra-targets.json")).query(&[("ref",&branch)])
        .bearer_auth(&token).header("User-Agent","Buildverra").header("Accept","application/vnd.github.raw+json")
        .send().await.map_err(|e|(StatusCode::BAD_GATEWAY,e.to_string()))?;
    if catalog.status()!=reqwest::StatusCode::NOT_FOUND {
        if !catalog.status().is_success(){return Err((StatusCode::BAD_GATEWAY,format!("Version catalog lookup: HTTP {}",catalog.status())));}
        let bytes=catalog.bytes().await.map_err(|e|(StatusCode::BAD_GATEWAY,e.to_string()))?;
        if bytes.len()>16384{return Err(repo_bad("Version catalog too large"));}
        plan.targets=serde_json::from_slice(&bytes).map_err(|e|repo_bad(&format!("Invalid version catalog: {e}")))?;
    }
    if !valid_plan(&plan){return Err(repo_bad("Unsupported build manifest: check workflow, unique runner label and tools"));}
    Ok((client,token,base,branch,Some(plan)))
}
pub async fn repository_build_plan(State(state):State<AppState>,axum::extract::Path((owner,repo)):axum::extract::Path<(String,String)>) -> Result<Json<serde_json::Value>,RepoError>{
    let (_,_,_,branch,plan)=read_repository_plan(&state,&owner,&repo).await?;
    Ok(Json(serde_json::json!({"branch":branch,"plan":plan})))
}
pub async fn repository_build_dispatch(State(state):State<AppState>,axum::extract::Path((owner,repo)):axum::extract::Path<(String,String)>,Json(request):Json<serde_json::Value>) -> Result<Json<serde_json::Value>,RepoError>{
    let _guard=DISPATCH_LOCK.lock().await;
    let (client,token,base,branch,plan)=read_repository_plan(&state,&owner,&repo).await?;
    let plan=plan.ok_or(repo_bad("Repository has no .buildverra.json opt-in"))?;
    if request["plan"]!=serde_json::to_value(&plan).map_err(|e|repo_bad(&e.to_string()))? || request["branch"].as_str()!=Some(&branch) {
        return Err((StatusCode::CONFLICT,"Build configuration changed. Refresh and review it again.".into()));
    }
    let id=request["runner_id"].as_str().ok_or(repo_bad("Runner ID missing"))?;
    let local=state.runner_manager.list().await;
    let matching:Vec<_>=local.iter().filter(|r|r.config.repo_owner.eq_ignore_ascii_case(&owner) && r.config.repo_name.eq_ignore_ascii_case(&repo) && r.config.labels.iter().any(|l|l.eq_ignore_ascii_case(&plan.runner_label))).collect();
    if matching.len()!=1 || matching[0].config.project.is_some() || matching[0].config.id!=id || matching[0].config.mode!=crate::runner::types::RunnerMode::App || matching[0].state!=crate::runner::state::RunnerState::Online || matching[0].current_job.is_some() {
        return Err((StatusCode::CONFLICT,"Start the unique matching native runner and wait until it is idle.".into()));
    }
    let remote=repo_json(&client,&token,&format!("{base}/actions/runners?per_page=100")).await?;
    let list=remote["runners"].as_array().ok_or(repo_bad("Runner status unavailable"))?;
    if remote["total_count"].as_u64().unwrap_or(u64::MAX)>list.len() as u64 {return Err(repo_bad("Cannot verify unique runner label across all registered runners"));}
    let candidates:Vec<_>=list.iter().filter(|r|r["labels"].as_array().is_some_and(|labels|labels.iter().any(|l|l["name"].as_str().is_some_and(|v|v.eq_ignore_ascii_case(&plan.runner_label))))).collect();
    if candidates.len()!=1 || candidates[0]["name"].as_str()!=Some(matching[0].config.name.as_str()) || candidates[0]["busy"].as_bool()!=Some(false) || candidates[0]["status"].as_str()!=Some("online"){
        return Err((StatusCode::CONFLICT,"GitHub does not confirm one matching idle runner for the declared label.".into()));
    }
    let wf=format!("{base}/actions/workflows/{}",plan.workflow);
    let meta=repo_json(&client,&token,&wf).await?;
    if meta["state"].as_str()!=Some("active"){return Err(repo_bad("Workflow is not active"));}
    let runs=repo_json(&client,&token,&format!("{wf}/runs?event=workflow_dispatch&per_page=20")).await?;
    let runs=runs["workflow_runs"].as_array().ok_or(repo_bad("Workflow status unavailable"))?;
    if runs.iter().any(|r|r["status"].as_str()!=Some("completed")){return Err((StatusCode::CONFLICT,"A dispatch of this workflow is already active. Check GitHub.".into()));}
    let performance=request["performance"].as_str().unwrap_or("balanced");
    if !matches!(performance,"background"|"balanced"|"maximum"){return Err(repo_bad("Invalid performance setting"));}
    let mut payload=serde_json::json!({"ref":branch});
    if plan.performance_input {payload["inputs"]=serde_json::json!({"performance":performance});}
    if !plan.targets.is_empty() {
        let target=request["target"].as_str().ok_or(repo_bad("Select a build version"))?;
        if !plan.targets.iter().any(|t|t==target){return Err(repo_bad("Unknown build version; refresh catalog"));}
        if !payload["inputs"].is_object(){payload["inputs"]=serde_json::json!({});}
        payload["inputs"]["target"]=serde_json::json!(target);
    }
    let res=client.post(format!("{wf}/dispatches")).bearer_auth(&token).header("User-Agent","Buildverra").json(&payload).send().await.map_err(|e|(StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !res.status().is_success(){return Err((StatusCode::BAD_GATEWAY,format!("GitHub dispatch: HTTP {}. Check workflow_dispatch and required inputs.",res.status())));}
    Ok(Json(serde_json::json!({"accepted":true})))
}
#[cfg(test)]
#[test]
fn repository_plan_rejects_unsafe_workflow_and_unknown_tool() {
    let mut p=RepositoryBuildPlan{workflow:"local.yml".into(),runner_label:"my-review".into(),tools:vec!["git".into(),"go".into()],wix_version:None,performance_input:true,targets:vec![]};
    assert!(valid_plan(&p));
    p.workflow="../evil.yml".into(); assert!(!valid_plan(&p));
    p.workflow="local.yml".into();p.tools.push("arbitrary.package".into());assert!(!valid_plan(&p));
    p.tools.pop();p.runner_label="self-hosted".into();assert!(!valid_plan(&p));
}

#[cfg(test)]
#[test]
fn lab_project_bindings_reject_cross_project_and_public_listener() {
    use crate::runner::types::RunnerMode;
    let bv=vec!["buildverra-lab".to_owned()];
    let rf=vec!["renderfarm-local".to_owned()];
    let dual=vec!["buildverra-lab".to_owned(),"renderfarm-local".to_owned()];
    assert_eq!(lab_project("derstyle","Buildverra-Lab",&bv,&RunnerMode::App),Some(LabProject::Buildverra));
    assert_eq!(lab_project("DERSTYLE","buildverra-lab",&rf,&RunnerMode::App),Some(LabProject::RenderFarm));
    assert_eq!(lab_project("derstyle","RenderFarm-Studio",&rf,&RunnerMode::App),None);
    assert_eq!(lab_project("derstyle","Buildverra-Lab",&dual,&RunnerMode::App),None);
    assert_eq!(lab_project("derstyle","Buildverra-Lab",&rf,&RunnerMode::Container),None);
    assert!(LabProject::Buildverra.accepts("buildverra-028"));
    assert!(!LabProject::Buildverra.accepts("renderfarm-0923"));
    assert!(LabProject::RenderFarm.accepts("renderfarm-0923"));
    assert!(!LabProject::RenderFarm.accepts("buildverra-028"));
    assert!(!LabProject::RenderFarm.accepts("artifact-inspector"));
    assert_ne!(LabProject::Buildverra.workflow(),LabProject::RenderFarm.workflow());
}

use crate::runner::types::{ProjectBinding, ProjectRecipe, RunnerConfig, RunnerInfo, RunnerMode};
const ROUTES_FILE: &str = ".buildverra-projects.json";
fn repo_name(s:&str)->bool {
    s.split_once('/').is_some_and(|(o,r)|safe_repo_part(o)&&safe_repo_part(r))
}
fn valid_recipe(p:&ProjectRecipe)->bool {
    repo_name(&p.source) && safe_repo_part(&p.label) &&
    !["self-hosted","windows","x64","linux","macos","arm64"].contains(&p.label.to_ascii_lowercase().as_str()) &&
    safe_repo_part(&p.workflow) && (p.workflow.ends_with(".yml")||p.workflow.ends_with(".yaml")) &&
    safe_repo_part(&p.catalog) && p.catalog.ends_with(".json") &&
    !p.run_prefix.is_empty() && p.run_prefix.len()<=100 && !p.run_prefix.chars().any(char::is_control) &&
    !p.job_prefix.is_empty() && p.job_prefix.len()<=80 && p.job_prefix.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-')
}
fn api_client()->Result<reqwest::Client,RepoError>{
    reqwest::Client::builder().timeout(std::time::Duration::from_secs(12)).redirect(reqwest::redirect::Policy::none()).build().map_err(|e|repo_bad(&e.to_string()))
}
async fn route_manifest(client:&reqwest::Client, token:&str, coordinator:&str)->Result<Option<(u64,String,Vec<ProjectRecipe>)>,RepoError>{
    if !repo_name(coordinator){return Err(repo_bad("Invalid execution repository"));}
    let base=format!("https://api.github.com/repos/{coordinator}");
    let info=repo_json(client,token,&base).await?;
    if info["private"].as_bool()!=Some(true) || info["permissions"]["push"].as_bool()!=Some(true){
        return Err((StatusCode::FORBIDDEN,"Execution repository must be private and writable by the signed-in user.".into()));
    }
    let id=info["id"].as_u64().ok_or(repo_bad("Execution repository ID unavailable"))?;
    let branch=info["default_branch"].as_str().filter(|s|!s.is_empty()).ok_or(repo_bad("Execution branch unavailable"))?.to_owned();
    let r=client.get(format!("{base}/contents/{ROUTES_FILE}")).query(&[("ref",&branch)])
        .bearer_auth(token).header("User-Agent","Buildverra").header("Accept","application/vnd.github.raw+json").send().await.map_err(|e|repo_bad(&e.to_string()))?;
    if r.status()==reqwest::StatusCode::NOT_FOUND {return Ok(None);}
    if !r.status().is_success(){return Err(repo_bad("Project route catalog unavailable"));}
    let bytes=r.bytes().await.map_err(|e|repo_bad(&e.to_string()))?;
    if bytes.len()>32768{return Err(repo_bad("Project route catalog too large"));}
    let routes:Vec<ProjectRecipe>=serde_json::from_slice(&bytes).map_err(|e|repo_bad(&format!("Invalid project routes: {e}")))?;
    let mut sources=std::collections::HashSet::new(); let mut labels=std::collections::HashSet::new();let mut workflows=std::collections::HashSet::new();let mut catalogs=std::collections::HashSet::new();
    if routes.is_empty() || routes.len()>100 || routes.iter().any(|r|!valid_recipe(r) ||
        !sources.insert(r.source.to_ascii_lowercase())||!labels.insert(r.label.to_ascii_lowercase())||
        !workflows.insert(r.workflow.to_ascii_lowercase())||!catalogs.insert(r.catalog.to_ascii_lowercase())){
        return Err(repo_bad("Each route must have a unique source repository, runner label, workflow and target catalog."));
    }
    Ok(Some((id,branch,routes)))
}
async fn source_identity(client:&reqwest::Client,token:&str,source:&str)->Result<(u64,u64),RepoError>{
    if !repo_name(source){return Err(repo_bad("Invalid source repository"));}
    let info=repo_json(client,token,&format!("https://api.github.com/repos/{source}")).await?;
    if info["private"].as_bool()!=Some(false) || info["permissions"]["push"].as_bool()!=Some(true) ||
      !info["full_name"].as_str().is_some_and(|s|s.eq_ignore_ascii_case(source)){
        return Err((StatusCode::FORBIDDEN,"Managed public builds require your own writable public source repository.".into()));
    }
    let user=repo_json(client,token,"https://api.github.com/user").await?;
    Ok((info["id"].as_u64().ok_or(repo_bad("Source repository ID unavailable"))?,user["id"].as_u64().ok_or(repo_bad("GitHub account ID unavailable"))?))
}
async fn route_for(client:&reqwest::Client,token:&str,source:&str,coordinator:&str, ids:(u64,u64))->Result<Option<ProjectBinding>,RepoError>{
    let Some((id,_,routes))=route_manifest(client,token,coordinator).await? else{return Ok(None);};
    Ok(routes.into_iter().find(|r|r.source.eq_ignore_ascii_case(source)).map(|recipe|ProjectBinding{recipe,source_id:ids.0,coordinator_id:id,account_id:ids.1}))
}
pub async fn project_routes(State(state):State<AppState>,Json(request):Json<serde_json::Value>)->Result<Json<serde_json::Value>,RepoError>{
    let source=request["source"].as_str().ok_or(repo_bad("Select a project"))?;
    let token=state.auth.token().await.ok_or((StatusCode::UNAUTHORIZED,"Sign in to GitHub first".into()))?;
    let client=api_client()?;let ids=source_identity(&client,&token,source).await?;
    let explicit=request["coordinator"].as_str();
    let candidates:std::collections::BTreeSet<String>=if let Some(c)=explicit { [c.to_owned()].into_iter().collect() }else{
        state.runner_manager.list().await.iter().map(|r|format!("{}/{}",r.config.repo_owner,r.config.repo_name)).filter(|r|!r.eq_ignore_ascii_case(source)).collect()
    };
    let mut found=Vec::new();
    for c in candidates.into_iter().take(20){
        match route_for(&client,&token,source,&c,ids).await {
            Ok(Some(binding))=>found.push(serde_json::json!({"coordinator":c,"binding":binding})),
            Ok(None)=>{},
            Err(e) if explicit.is_some()=>return Err(e),
            Err(_)=>{},
        }
    }
    Ok(Json(serde_json::json!({"routes":found})))
}
pub async fn create_project_runner(State(state):State<AppState>,Json(request):Json<serde_json::Value>)->Result<Json<RunnerInfo>,RepoError>{
    let _guard=DISPATCH_LOCK.lock().await;
    if request["approved"].as_bool()!=Some(true){return Err(repo_bad("Review and approve the private execution route first."));}
    let source=request["source"].as_str().ok_or(repo_bad("Select a project"))?;
    let coordinator=request["coordinator"].as_str().ok_or(repo_bad("Select a private execution repository"))?;
    let name=request["name"].as_str().filter(|n|!n.trim().is_empty()&&n.len()<=100).ok_or(repo_bad("Enter a runner name"))?;
    let token=state.auth.token().await.ok_or((StatusCode::UNAUTHORIZED,"Sign in first".into()))?;
    let client=api_client()?;let ids=source_identity(&client,&token,source).await?;
    let binding=route_for(&client,&token,source,coordinator,ids).await?.ok_or(repo_bad("No configured route for this project."))?;
    if request["binding"]!=serde_json::to_value(&binding).map_err(|e|repo_bad(&e.to_string()))?{return Err((StatusCode::CONFLICT,"Project route changed; review it again.".into()));}
    let locals=state.runner_manager.list().await;
    if locals.iter().any(|r|format!("{}/{}",r.config.repo_owner,r.config.repo_name).eq_ignore_ascii_case(coordinator)&&r.config.labels.iter().any(|l|l.eq_ignore_ascii_case(&binding.recipe.label))){
        return Err((StatusCode::CONFLICT,"A runner already exists for this execution route. Open that runner instead.".into()));
    }
    if locals.iter().any(|r|format!("{}/{}",r.config.repo_owner,r.config.repo_name).eq_ignore_ascii_case(source)&&(r.state!=crate::runner::state::RunnerState::Offline||r.pid.is_some()||r.container_id.is_some())){
        return Err((StatusCode::CONFLICT,"Stop the old public project runner first. Its history will be preserved.".into()));
    }
    let remote=repo_json(&client,&token,&format!("https://api.github.com/repos/{coordinator}/actions/runners?per_page=100")).await?;
    let list=remote["runners"].as_array().ok_or(repo_bad("Runner registrations unavailable"))?;
    if remote["total_count"].as_u64().unwrap_or(u64::MAX)>list.len() as u64||list.iter().any(|r|has_label(r,&binding.recipe.label)){
        return Err((StatusCode::CONFLICT,"Execution label already registered or registrations cannot be verified. Resolve the old registration first.".into()));
    }
    let pending=managed_runs(&client,&token,&format!("https://api.github.com/repos/{coordinator}"),&binding.recipe).await?;
    if pending.iter().any(|r|r["status"].as_str()!=Some("completed")){return Err((StatusCode::CONFLICT,"Resolve unfinished jobs for this project before creating the runner; no build was started.".into()));}
    let runner=state.runner_manager.create_with_project(coordinator,Some(name.trim().to_owned()),Some(vec![binding.recipe.label.clone()]),Some(RunnerMode::App),None,None,Some(binding)).await.map_err(|e|repo_bad(&e.to_string()))?;
    let id=runner.config.id.clone();let manager=state.runner_manager.clone();
    tokio::spawn(async move{if let Err(e)=manager.register_and_start(&id,&token).await{
        let _=manager.update_state_with_error(&id,crate::runner::state::RunnerState::Error,Some(format!("{e:#}"))).await;
    }});
    Ok(Json(runner))
}
fn has_label(r:&serde_json::Value,label:&str)->bool{
    r["labels"].as_array().is_some_and(|ls|ls.iter().any(|l|l["name"].as_str().is_some_and(|n|n.eq_ignore_ascii_case(label))))
}
async fn validate_bound(client:&reqwest::Client,token:&str,config:&RunnerConfig)->Result<(String,String,Vec<ProjectRecipe>),RepoError>{
    let binding=config.project.as_ref().ok_or(repo_bad("No approved project route"))?;
    if config.mode!=RunnerMode::App||config.labels.len()!=1||!config.labels[0].eq_ignore_ascii_case(&binding.recipe.label){
        return Err((StatusCode::FORBIDDEN,"Managed project execution label or mode was changed.".into()));
    }
    let coordinator=format!("{}/{}",config.repo_owner,config.repo_name);
    let ids=source_identity(client,token,&binding.recipe.source).await?;
    let Some((id,branch,routes))=route_manifest(client,token,&coordinator).await? else{return Err(repo_bad("Approved route was removed."));};
    if ids!=(binding.source_id,binding.account_id)||id!=binding.coordinator_id||!routes.contains(&binding.recipe){
        return Err((StatusCode::FORBIDDEN,"Project route or account changed. Set up and approve the new route before running.".into()));
    }
    Ok((format!("https://api.github.com/repos/{coordinator}"),branch,routes))
}
pub(crate) async fn validate_project_start(token:&str,config:&RunnerConfig)->anyhow::Result<()>{
    if config.project.is_some(){
        let client=api_client().map_err(|(_,m)|anyhow::anyhow!(m))?;
        validate_bound(&client,token,config).await.map_err(|(_,m)|anyhow::anyhow!(m))?;
    }
    Ok(())
}
async fn managed_catalog(client:&reqwest::Client,token:&str,base:&str,branch:&str,recipe:&ProjectRecipe)->Result<Vec<String>,RepoError>{
    let res=client.get(format!("{base}/contents/{}",recipe.catalog)).query(&[("ref",branch)]).bearer_auth(token).header("User-Agent","Buildverra").header("Accept","application/vnd.github.raw+json").send().await.map_err(|e|repo_bad(&e.to_string()))?;
    if !res.status().is_success(){return Err(repo_bad("Project build catalog unavailable."));}
    let bytes=res.bytes().await.map_err(|e|repo_bad(&e.to_string()))?;
    if bytes.len()>32768{return Err(repo_bad("Project build catalog too large."));}
    let targets:Vec<String>=serde_json::from_slice(&bytes).map_err(|e|repo_bad(&e.to_string()))?;
    let unique:std::collections::HashSet<_>=targets.iter().collect();
    if targets.is_empty()||targets.len()>200||unique.len()!=targets.len()||targets.iter().any(|t|!safe_repo_part(t)){return Err(repo_bad("Invalid project build catalog."));}
    Ok(targets)
}
async fn managed_runs(client:&reqwest::Client,token:&str,base:&str,recipe:&ProjectRecipe)->Result<Vec<serde_json::Value>,RepoError>{
    let data=repo_json(client,token,&format!("{base}/actions/workflows/{}/runs?event=workflow_dispatch&per_page=100",recipe.workflow)).await?;
    let runs=data["workflow_runs"].as_array().ok_or(repo_bad("Project run status unavailable"))?;
    Ok(runs.iter().filter(|r|r["display_title"].as_str().is_some_and(|v|v.starts_with(recipe.run_prefix.as_str()))||r["status"].as_str()!=Some("completed")).cloned().collect())
}
async fn managed_build(state:&AppState,runner:RunnerInfo,request:Option<serde_json::Value>)->Result<Json<serde_json::Value>,RepoError>{
    let _guard=DISPATCH_LOCK.lock().await;
    let token=state.auth.token().await.ok_or((StatusCode::UNAUTHORIZED,"Sign in first".into()))?;
    let client=api_client()?;let (base,branch,routes)=validate_bound(&client,&token,&runner.config).await?;
    let binding=runner.config.project.as_ref().ok_or(repo_bad("Project binding missing"))?;let recipe=&binding.recipe;
    let targets=managed_catalog(&client,&token,&base,&branch,recipe).await?;
    let runs=managed_runs(&client,&token,&base,recipe).await?;
    if let Some(req)=request{
        let target=req["target"].as_str().ok_or(repo_bad("Select a build"))?;
        if !targets.iter().any(|t|t==target){return Err(repo_bad("Target not in this project's reviewed catalog."));}
        let local=state.runner_manager.list().await;
        let matching:Vec<_>=local.iter().filter(|r|r.config.repo_owner.eq_ignore_ascii_case(&runner.config.repo_owner)&&r.config.repo_name.eq_ignore_ascii_case(&runner.config.repo_name)&&r.config.labels.iter().any(|l|l.eq_ignore_ascii_case(&recipe.label))).collect();
        if matching.len()!=1||matching[0].config.id!=runner.config.id||matching[0].state!=crate::runner::state::RunnerState::Online||matching[0].current_job.is_some()||matching[0].config.project.as_ref()!=Some(binding){
            return Err((StatusCode::CONFLICT,"Start the unique project runner and wait until idle.".into()));
        }
        let remote=repo_json(&client,&token,&format!("{base}/actions/runners?per_page=100")).await?;let list=remote["runners"].as_array().ok_or(repo_bad("Runner status unavailable"))?;
        let candidates:Vec<_>=list.iter().filter(|r|has_label(r,&recipe.label)).collect();
        if remote["total_count"].as_u64().unwrap_or(u64::MAX)>list.len() as u64||candidates.len()!=1||candidates[0]["name"].as_str()!=Some(runner.config.name.as_str())||candidates[0]["status"].as_str()!=Some("online")||candidates[0]["busy"].as_bool()!=Some(false)||routes.iter().any(|r|r.label!=recipe.label&&has_label(candidates[0],&r.label)){
            return Err((StatusCode::CONFLICT,"GitHub must confirm the unique idle project executor, with no other project label.".into()));
        }
        if runs.iter().any(|r|r["status"].as_str()!=Some("completed")){return Err((StatusCode::CONFLICT,"A project build is already active.".into()));}
        let performance=req["performance"].as_str().unwrap_or("balanced");let parallel=req["parallel_runners"].as_u64().unwrap_or(1);
        if !matches!(performance,"background"|"balanced"|"maximum")||!(1..=10).contains(&parallel){return Err(repo_bad("Invalid build performance budget"));}
        let res=client.post(format!("{base}/actions/workflows/{}/dispatches",recipe.workflow)).bearer_auth(&token).header("User-Agent","Buildverra")
            .json(&serde_json::json!({"ref":branch,"inputs":{"target":target,"performance":performance,"parallel_runners":parallel.to_string(),"upload_to_github":false}})).send().await.map_err(|e|repo_bad(&e.to_string()))?;
        if !res.status().is_success(){return Err((StatusCode::BAD_GATEWAY,format!("GitHub dispatch failed: HTTP {}",res.status())));}
        return Ok(Json(serde_json::json!({"accepted":true,"previous_run_id":runs.first().and_then(|r|r["id"].as_u64())})));
    }
    Ok(Json(serde_json::json!({"runs":runs,"targets":targets,"project":recipe.source})))
}
#[cfg(test)]
#[test]
fn managed_project_recipe_rejects_unsafe_paths_and_generic_labels(){
    let mut p=ProjectRecipe{source:"owner/source".into(),label:"source-local".into(),workflow:"local.yml".into(),catalog:"targets.json".into(),run_prefix:"Source: ".into(),job_prefix:"source_".into(),performance:false};
    assert!(valid_recipe(&p)); p.label="self-hosted".into();assert!(!valid_recipe(&p));p.label="source-local".into();p.catalog="../targets.json".into();assert!(!valid_recipe(&p));
}
