import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { api } from "../api/commands";
import type { RunnerInfo } from "../api/types";
import { LocalArtifactActions, type LocalArtifact } from "./JobArtifactActions";
import { RepositoryBuildCommander } from "./RepositoryBuildCommander";
import { isLabQueueRunner, labProject, projectTitle, projectSource } from "./PendingLabJobs";

type Run = { id: number; status: string; conclusion: string | null; created_at: string; run_started_at: string | null; updated_at: string; run_attempt: number };

export function BuildCommander({ runner, runners, authenticated, onTools, onSetup, refreshVersion=0 }: { runner: RunnerInfo; runners: RunnerInfo[]; authenticated: boolean; onTools?: () => void; onSetup?:()=>void; refreshVersion?:number }) {
  const [runs, setRuns] = useState<Run[]>([]);
  const [target, setTarget] = useState("");
  const [targets, setTargets] = useState<string[]>([]);
  const [performance, setPerformance] = useState("balanced");
  const [ready, setReady] = useState(false);
  const [busy, setBusy] = useState(false);
  const [pending, setPending] = useState<{ previous: number | null; since: number } | null>(null);
  const [error, setError] = useState("");
  const [statusError, setStatusError] = useState("");
  const polling = useRef(false);
  const action = useRef(false);
  const project = labProject(runner);
  const managed=!!runner.config.project;
  const source=projectSource(runner);
  const sameSource=(r:RunnerInfo)=>{const p=projectSource(r);return p?.owner.toLowerCase()===source?.owner.toLowerCase()&&p?.repo.toLowerCase()===source?.repo.toLowerCase();};
  const lab = runners.filter(r=>isLabQueueRunner(r)&&sameSource(r));
  const eligible = isLabQueueRunner(runner) && lab.length === 1 && lab[0].config.id === runner.config.id;
  const coordinatorId=!isLabQueueRunner(runner)&&lab.length===1 ? lab[0].config.id : undefined;
  const [refreshing,setRefreshing]=useState(false);
  const [lastRefresh,setLastRefresh]=useState<number|null>(null);
  const latest = runs[0];
  const active = runs.find(r => r.status !== "completed");
  const displayed = active || latest;
  async function refresh() {
    if (polling.current) return;
    polling.current = true; setRefreshing(true);
    try {
      if (authenticated && eligible) {
        try {
          const result = await invoke<{ runs: Run[]; targets: string[] }>("lab_build_status",{runnerId:runner.config.id});
          setRuns(result.runs);
          setTargets(result.targets);
          setTarget(current => result.targets.includes(current) ? current : (result.targets[0] ?? ""));
          setReady(result.targets.length > 0); setStatusError("");setLastRefresh(Date.now());
        } catch(e) { setReady(false); setStatusError(String(e)); }
      } else { setReady(false); }
    } finally { polling.current = false;setRefreshing(false); }
  }
  useEffect(() => {
    void refresh();
  }, [authenticated, eligible, runner.state, refreshVersion]);
  useEffect(()=>{
    if(!authenticated||!eligible)return;
    const visibleRefresh=()=>{if(document.visibilityState==="visible")void refresh();};
    const timer=window.setInterval(visibleRefresh,60000);
    window.addEventListener("focus",visibleRefresh);document.addEventListener("visibilitychange",visibleRefresh);
    return()=>{window.clearInterval(timer);window.removeEventListener("focus",visibleRefresh);document.removeEventListener("visibilitychange",visibleRefresh);};
  },[authenticated,eligible,runner.config.id]);
  useEffect(() => {
    if (!pending || runner.state === "busy") return;
    // Bounded status checks only after an explicit dispatch, never during builds.
    let tries = 0;
    const timer = window.setInterval(() => {
      if (++tries >= 6) window.clearInterval(timer);
      void refresh();
    }, 15000);
    return () => window.clearInterval(timer);
  }, [pending, runner.state]);
  useEffect(() => { if (runner.state === "busy") setPending(null); }, [runner.state]);
  useEffect(() => {
    if (pending && latest && latest.id !== pending.previous) setPending(null);
  }, [pending, latest]);
  async function start() {
    if (action.current || busy || active || pending || !eligible || !ready || !authenticated || !targets.includes(target)) return;
    action.current = true; setBusy(true); setError("");
    try {
      const current = (await api.listRunners()).find(r => r.config.id === runner.config.id);
      if (!current) throw new Error("Lab runner no longer available.");
      if (performance === "maximum" && runners.some(r=>r.config.id!==current.config.id && r.state==="busy")) {
        if (!window.confirm("Another runner is building. Maximum may reduce overall throughput. Continue?")) return;
      }
      if (current.state !== "online") throw new Error("Start this project runner and wait until it is idle.");
      const result = await invoke<{ accepted: boolean; previous_run_id: number | null }>("lab_build_dispatch", { runnerId:runner.config.id, target, performance, parallelRunners: Math.min(10, Math.max(1, 1 + runners.filter(r=>r.config.id!==current.config.id && (r.state==="online" || r.state==="busy")).length)) });
      if (!result.accepted) throw new Error("GitHub did not accept the request.");
      setPending({ previous: result.previous_run_id, since: Date.now() });
      void refresh();
    } catch (e) { setError(String(e)); void refresh(); }
    finally { action.current = false; setBusy(false); }
  }
  const targetName = (t: string) => {
    if (t === "artifact-inspector") return "Artifact Inspector";
    if (/^buildverra-\d+$/.test(t)) return "Buildverra 0.0." + Number(t.slice("buildverra-".length));
    if (/^renderfarm-\d{4,5}$/.test(t)) {
      const version = t.slice("renderfarm-".length);
      return "RenderFarm Studio " + version[0] + "." + version[1] + "." + Number(version.slice(2));
    }
    return t;
  };
  const label = statusError ? "Build status unavailable" : runner.state === "busy" ? "Building: " + (runner.current_job || "current job") : pending ? "Requested — waiting for GitHub" : !displayed ? "Ready for first package" : displayed.status === "completed" ? (displayed.conclusion === "success" ? "Last project build completed" : "Last project build: " + displayed.conclusion) : displayed.status === "queued" ? "Queued — waiting for runner" : displayed.status === "in_progress" ? "Building…" : displayed.status;
  const queueSeconds = displayed?.run_started_at ? Math.max(0, Math.round((Date.parse(displayed.run_started_at) - Date.parse(displayed.created_at))/1000)) : null;
  const runSeconds = displayed?.status === "completed" && displayed.run_started_at ? Math.max(0, Math.round((Date.parse(displayed.updated_at) - Date.parse(displayed.run_started_at))/1000)) : null;
  if (!eligible && !isLabQueueRunner(runner)) return <RepositoryBuildCommander runner={runner} authenticated={authenticated} onTools={onTools} coordinatorId={coordinatorId} onSetup={onSetup} refreshVersion={refreshVersion}/>;
  if (!eligible) return <section className="card" style={{padding:10}}><strong>Build Commander</strong><p>Multiple matching project runners: exact routing not configured.</p>{onTools&&<button className="btn btn-secondary" onClick={onTools}>Build tools</button>}</section>;
  return <section className="card" style={{padding:10,marginTop:8}}>
    <div style={{display:"flex",justifyContent:"space-between",alignItems:"center",gap:12,flexWrap:"wrap"}}>
      <div>
        <strong style={{fontSize:13}}>Build Commander</strong>
        <div className="text-muted" style={{fontSize:11}}>{projectTitle(runner)} · private execution · local archive</div>
      </div>
      {runner.state==="offline"?<button className="btn btn-primary" disabled={!authenticated||busy||!!pending} onClick={()=>{setBusy(true);setError("");void api.startRunner(runner.config.id).catch(e=>setError(String(e))).finally(()=>setBusy(false));}}>{busy?"Starting…":"Start runner"}</button>:<button className="btn btn-primary" disabled={!authenticated || !ready || refreshing || !targets.includes(target) || !eligible || !!active || !!pending || busy || runner.state!=="online"} onClick={()=>void start()}>
        {busy?"Starting…":runner.state==="busy"||active||pending?"Build active":"Start build"}
      </button>}
    </div>
    <div style={{display:"flex",gap:12,alignItems:"center",flexWrap:"wrap",margin:"8px 0"}}>
      <label>Build <select value={target} disabled={runner.state==="busy"||busy||!!active||!!pending} onChange={e=>setTarget(e.target.value)}>{!targets.length && <option value="">Checking build catalog…</option>}{targets.map(t=><option key={t} value={t}>{targetName(t)}</option>)}</select></label>
      {(project==="buildverra" || (managed&&runner.config.project?.recipe.performance)) && target !== "artifact-inspector" && <label>Performance <select value={performance} disabled={runner.state==="busy"||busy||!!active||!!pending} onChange={e=>setPerformance(e.target.value)}><option value="background">Background</option><option value="balanced">Balanced</option><option value="maximum">Maximum</option></select></label>}
    </div>
    <div style={{display:"flex",alignItems:"center",gap:8,flexWrap:"wrap"}}><button className="btn btn-secondary" disabled={!authenticated||refreshing} onClick={()=>void refresh()}>{refreshing?"Refreshing…":"Refresh builds"}</button><span className="text-muted" style={{fontSize:11}}>{statusError?"Last known catalog · build disabled":lastRefresh?"Updated "+new Date(lastRefresh).toLocaleTimeString():"Not checked yet"}</span></div>
    <p style={{margin:"5px 0",fontWeight:600,color:statusError?"var(--accent-yellow)":runner.state==="busy"||pending||active?"var(--accent-yellow)":displayed?.conclusion==="success"?"var(--accent-green)":"var(--text-primary)"}}>{label}</p>
    {!authenticated && <p className="text-muted" style={{fontSize:12}}>Sign in to GitHub first.</p>}
    {error && <p role="alert" style={{color:"var(--accent-red)"}}>{error}</p>}
    {statusError && <p role="alert" style={{color:"var(--accent-yellow)"}}>GitHub status unavailable: {statusError}</p>}
    {pending && Date.now()-pending.since>90000 && <p className="text-muted">Request accepted but not yet visible. Check GitHub before retrying.</p>}
      <details style={{marginTop:4,fontSize:12}}><summary style={{cursor:"pointer"}}>Details</summary>
        <button className="btn btn-secondary" onClick={()=>void refresh()}>Refresh build catalog</button> {onTools&&<button className="btn btn-secondary" onClick={onTools}>Build tools</button>}
        {project==="renderfarm"&&<p className="text-muted">Python package build · fixed validated build procedure.</p>}
        <p className="text-muted">Only the unique runner bound to this project can execute its build. No fallback to another runner. Jobs run with this Windows user’s permissions.</p>
        <p className="text-muted">GitHub queue: {queueSeconds===null?"—":queueSeconds+" s (approx.)"} · Run: {runSeconds===null?"—":runSeconds+" s (approx.)"}</p>
        {displayed && <p>Run {displayed.id} · attempt {displayed.run_attempt} · {displayed.status}</p>}
        <p className="text-muted">Local archive only. Cloud upload is not requested.</p>
      </details>
  </section>;
}

export function PackageArchive({ files, allowInstall,runnerId,canInstallFile }: { files: LocalArtifact[]; allowInstall: boolean;runnerId?:string;canInstallFile?:(file:LocalArtifact)=>boolean }) {
  const [query,setQuery] = useState("");
  const [page,setPage] = useState(0);
  const [error,setError] = useState("");
  const filtered = files.filter(f => (f.name+" "+f.run_id+" "+f.attempt).toLowerCase().includes(query.toLowerCase()));
  const pageSize = 5;
  const pages = Math.max(1,Math.ceil(filtered.length/pageSize));
  const currentPage = Math.min(page,pages-1);
  return <section className="bv-package-archive" style={{padding:"6px 2px",minWidth:0}}>
    <div style={{display:"grid",gap:8}}>
      <div style={{display:"flex",gap:8,flexWrap:"wrap",alignItems:"center"}}>
        <input aria-label="Search local packages" placeholder="Search version or run ID" value={query} onChange={e=>{setQuery(e.target.value);setPage(0);}} />
        <button className="btn btn-secondary" onClick={()=>invoke("open_local_archive").catch(e=>setError(String(e)))}>Open archive root</button>
      </div>
      {error && <p role="alert">{error}</p>}
      <div style={{border:"1px solid var(--border)",borderRadius:8,overflow:"hidden"}}>
        <LocalArtifactActions files={filtered.slice(currentPage*pageSize,(currentPage+1)*pageSize)} allowInstall={allowInstall} runnerId={runnerId} canInstallFile={canInstallFile} />
        {!filtered.length && <p className="text-muted">No matching packages.</p>}
      </div>
      <div style={{display:"flex",justifyContent:"space-between",alignItems:"center"}}>
        <button className="btn btn-secondary" disabled={currentPage===0} onClick={()=>setPage(currentPage-1)}>Previous</button>
        <span className="text-muted">Page {currentPage+1} / {pages} · {filtered.length} packages</span>
        <button className="btn btn-secondary" disabled={currentPage+1>=pages} onClick={()=>setPage(currentPage+1)}>Next</button>
      </div>
    </div>
  </section>;
}
