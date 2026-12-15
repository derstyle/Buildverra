import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { RepositoryPlan } from "./RepositoryBuildCommander";

type ToolCheck = { id: string; name: string; paths: string[]; note: string; on_path: boolean };
const profiles = [
  { id: "tauri", name: "Rust / Tauri", tools: ["git","rust","cargo","node","npm","python","pwsh","msvc"] },
  { id: "go", name: "Go / Windows MSI", tools: ["git","go","node","python","pwsh","wix"] },
  { id: "windows", name: "Windows Native — MSI / EXE", tools: ["git","msvc","pwsh"] },
  { id: "python", name: "Python Desktop", tools: ["git","python"] },
  { id: "node", name: "Node.js Desktop", tools: ["git","node","npm"] },
  { id: "unity", name: "Unity", tools: ["git","unity"] },
  { id: "custom", name: "Custom — inventory", tools: [] },
];
export function EnvironmentManager({ scope = "station", owner, repo }: { scope?: string; owner?: string; repo?: string }) {
  const profileKey = "buildverra.environment.profile." + scope;
  const [profile, setProfile] = useState(() => localStorage.getItem(profileKey) || (scope === "station" ? "tauri" : "custom"));
  const [extra, setExtra] = useState(() => localStorage.getItem("buildverra.environment.dirs") || "");
  const [tools, setTools] = useState<ToolCheck[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [checked, setChecked] = useState(false);
  const [settingUp, setSettingUp] = useState(false);
  const [notice, setNotice] = useState("");
  const [detected, setDetected] = useState("");
  const [wixVersion, setWixVersion] = useState("");
  const [repoPlan,setRepoPlan]=useState<RepositoryPlan|null>(null);
  async function inspect() {
    setBusy(true); setError(""); setChecked(false);
    try {
      const dirs = extra.split(/\r?\n/).map(s => s.trim()).filter(Boolean).slice(0,16);
      const data = await invoke<ToolCheck[]>("inspect_build_environment", { extraDirs: dirs });
      setTools(data); setChecked(true);
      localStorage.setItem("buildverra.environment.dirs", extra);
    } catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }
  useEffect(() => { void inspect(); }, []);
  useEffect(() => {
    if (!owner || !repo) return;
    let active = true;
    invoke<{plan:RepositoryPlan|null}>("repository_build_plan",{owner,repo,request:null}).then(data=>{
      if(!active||!data.plan)return;
      setRepoPlan(data.plan);setWixVersion(v=>v||data.plan?.wix_version||"");
      if(!localStorage.getItem(profileKey))setProfile("repository");
    }).catch(()=>{});
    invoke<{profile:string}>("detect_project_profile",{owner,repo}).then(data=>{
      if (!active) return;
      if (profiles.some(p=>p.id===data.profile)) {
        setDetected(data.profile);
        if (!localStorage.getItem(profileKey)) setProfile(current=>current==="repository"?current:data.profile);
      }
    }).catch(()=>{if(active)setDetected("unavailable");});
    return ()=>{active=false;};
  }, [owner,repo,profileKey]);
  const repositoryProfile=repoPlan?{id:"repository",name:"Repository requirements",tools:repoPlan.tools}:null;
  const availableProfiles=repositoryProfile?[repositoryProfile,...profiles]:profiles;
  const selected = availableProfiles.find(p => p.id === profile) || (repositoryProfile??profiles.find(p=>p.id==="custom")!);
  const visible = selected.tools.length ? selected.tools.map(id => tools.find(t => t.id === id)).filter((t): t is ToolCheck => !!t) : tools;
  const found = visible.filter(t => t.paths.length > 0).length;
  const requiredCount = selected.tools.length || visible.length;
  const absent = visible.filter(t => !t.paths.length);
  const outsidePath = visible.filter(t=>t.paths.length && !t.on_path && t.id!=="msvc");
  const supported = new Set(["go","git","pwsh","wix"]);
  const missing = visible.filter(t => !t.paths.length && supported.has(t.id));
  async function setup(items = missing) {
    if (busy || settingUp || !items.length) return;
    if (items.some(t=>t.id==="wix") && !/^\d+\.\d+\.\d+$/.test(wixVersion.trim())) { setError("Enter the exact WiX version required by the project, e.g. 5.0.2."); return; }
    if (!window.confirm("Install missing tools from official WinGet / NuGet sources: " + items.map(t=>t.name).join(", ") + (items.some(t=>t.id==="wix")?" (WiX "+wixVersion.trim()+")":"") + "? Existing detected tools will not be upgraded. This accepts the corresponding package/source agreements. Windows may request confirmation. Stop all runners first.")) return;
    setSettingUp(true); setError(""); setNotice("");
    try {
      const dirs = extra.split(/\r?\n/).map(s=>s.trim()).filter(Boolean).slice(0,16);
      setNotice(await invoke<string>("setup_missing_build_tools", { tools: items.map(t=>t.id), extraDirs: dirs, wixVersion: wixVersion.trim() || null }));
    } catch(e) {
      setNotice("Setup interrupted: "+String(e));
    } finally {
      await inspect();
      setSettingUp(false);
    }
  }
  async function installer(t: ToolCheck) {
    
    try { await invoke("open_build_tool_installer", { tool: t.id }); }
    catch (e) { setError(String(e)); }
  }
  return <section style={{ marginBottom: 32 }}>
    <h2 style={{fontSize: 17, marginBottom: 12}}>Build Environment Manager</h2>
    <div className="card">
      <p className="text-muted">Reuse installed tools first. Install missing supported tools only after approval. No automatic upgrades or global PATH edits by Buildverra.</p>
      <label style={{display:"block",marginTop:16,marginBottom:6}}>Build profile</label>
      <select disabled={busy||settingUp} value={selected.id} onChange={e=>{setProfile(e.target.value);setNotice("");setError("");localStorage.setItem(profileKey,e.target.value);}} style={{width:"100%",maxWidth:500}}>
        {availableProfiles.map(p=><option key={p.id} value={p.id}>{p.name}</option>)}
      </select>
      {owner && repo && <p className="text-muted" style={{fontSize:12}}>{detected==="unavailable"?"Project type unavailable; select manually.":detected?"Suggested from repository root: "+(profiles.find(p=>p.id===detected)?.name||detected):"Checking repository manifests…"}</p>}
      {checked && missing.some(t=>t.id==="wix") && <label style={{display:"block",marginTop:10}}>Required WiX version <input value={wixVersion} onChange={e=>setWixVersion(e.target.value)} placeholder="e.g. 5.0.2" /></label>}
      <details style={{marginTop:10}}><summary style={{cursor:"pointer"}}>Advanced · existing tool locations</summary><label style={{display:"block",marginTop:16,marginBottom:6}}>Existing environment folders (optional, one per line)</label>
      <textarea value={extra} onChange={e=>setExtra(e.target.value)} rows={3} style={{width:"100%",boxSizing:"border-box"}} placeholder={"C:\\Projects\\myapp\\.venv\nC:\\Tools\\Python"} />
      <p className="text-muted" style={{fontSize:12}}>Searches the current PATH, common installation folders, Python environments and additional folders (including Scripts / bin). Paths stay on this machine. Discovery does not alter runner PATH. If a tool was found outside PATH, configure the workflow or restart after the official installer updates PATH.</p></details>
      <button className="btn btn-primary" onClick={()=>void inspect()} disabled={busy||settingUp}>{busy?"Checking…":"Check environment"}</button>
      {checked && missing.length>0 && <button className="btn btn-primary" style={{marginLeft:8}} disabled={busy||settingUp} onClick={()=>void setup()}>{settingUp?"Installing…":"Set up missing tools ("+missing.length+")"}</button>}
      {checked && missing.length>0&&<p className="text-muted" style={{fontSize:12}}>Installing changes the local toolchain. Stop runners after their active jobs finish; restart Buildverra and its daemon after installation. No automatic upgrades.</p>}
      {notice && <p role="status">{notice}</p>}
      {error && <p role="alert" style={{color:"var(--accent-red)"}}>{error}</p>}
      {checked && <div role="status" style={{marginTop:12}}><strong>{found} / {requiredCount} tools detected</strong> · {absent.length?absent.length+" missing":outsidePath.length?outsidePath.length+" outside desktop PATH":selected.tools.length?"Inventory complete":"Custom inventory"}<p className="text-muted" style={{fontSize:12,margin:4}}>Inventory is not a successful build preflight. Runner PATH and required versions must still be checked in the workflow.</p></div>}
      {checked && [...visible].sort((a,b)=>Number(!!a.paths.length)-Number(!!b.paths.length)).map(t=><div key={t.id} style={{borderTop:"1px solid var(--border)",padding:"12px 0"}}>
        <div style={{display:"flex",alignItems:"center",justifyContent:"space-between",gap:12,flexWrap:"wrap"}}>
          <strong>{t.name}</strong>
          <span style={{color:t.paths.length?"var(--accent-green)":"var(--accent-yellow)"}}>{t.paths.length?(t.on_path?"On desktop PATH":t.id==="msvc"?"Detected · reuse":"Found outside desktop PATH"):"Not detected"}</span>
          {!t.paths.length && t.id!=="winget" && <button className="btn btn-secondary" disabled={busy||settingUp} onClick={()=>void installer(t)}>Official setup ↗</button>}{!t.paths.length&&supported.has(t.id)&&<button className="btn btn-primary" disabled={busy||settingUp} onClick={()=>void setup([t])}>Install {t.name}</button>}
        </div>
        <details style={{fontSize:12,margin:"4px 0"}}><summary>Tool details</summary><p className="text-muted">{t.note}</p>{t.paths.map(path=><div key={path} style={{fontSize:12,overflowWrap:"anywhere"}}>{path}</div>)}</details>
      </div>)}
      <p className="text-muted" style={{fontSize:12,marginTop:12}}>Profiles are starting checklists, not guarantees of build compatibility. Linux container presets remain available through the existing runner wizard; Windows MSI needs a Windows toolchain.</p>
    </div>
  </section>;
}
