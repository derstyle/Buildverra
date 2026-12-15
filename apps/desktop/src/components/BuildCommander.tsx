import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { api } from "../api/commands";
import type { RunnerInfo } from "../api/types";
import { LocalArtifactActions, type LocalArtifact } from "./JobArtifactActions";
import { isLabQueueRunner } from "./PendingLabJobs";

type Run = { id: number; status: string; conclusion: string | null; created_at: string; run_started_at: string | null; updated_at: string; run_attempt: number };

export function BuildCommander({ runner, runners, authenticated, onTools }: { runner: RunnerInfo; runners: RunnerInfo[]; authenticated: boolean; onTools?: () => void }) {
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
  const lab = runners.filter(isLabQueueRunner);
  const eligible = isLabQueueRunner(runner) && lab.length === 1 && lab[0].config.id === runner.config.id;
  const latest = runs[0];
  const active = runs.find(r => r.status !== "completed");
  const displayed = active || latest;
  async function refresh() {
    if (polling.current) return;
    polling.current = true;
    try {
      if (authenticated && eligible) {
        try {
          const result = await invoke<{ runs: Run[]; targets: string[] }>("lab_build_status");
          setRuns(result.runs);
          setTargets(result.targets);
          setTarget(current => result.targets.includes(current) ? current : (result.targets[0] ?? ""));
          setReady(result.targets.length > 0); setStatusError("");
        } catch(e) { setReady(false); setStatusError(String(e)); }
      } else { setReady(false); }
    } finally { polling.current = false; }
  }
  useEffect(() => {
    void refresh();
  }, [authenticated, eligible, runner.state]);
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
      if (current.state === "offline") await api.startRunner(current.config.id);
      else if (current.state !== "online") throw new Error("Lab runner is not idle.");
      const result = await invoke<{ accepted: boolean; previous_run_id: number | null }>("lab_build_dispatch", { target, performance, parallelRunners: Math.min(10, Math.max(1, 1 + runners.filter(r=>r.config.id!==current.config.id && (r.state==="online" || r.state==="busy")).length)) });
      if (!result.accepted) throw new Error("GitHub did not accept the request.");
      setPending({ previous: result.previous_run_id, since: Date.now() });
      void refresh();
    } catch (e) { setError(String(e)); void refresh(); }
    finally { action.current = false; setBusy(false); }
  }
  const targetName = (t: string) => t === "artifact-inspector" ? "Artifact Inspector" : /^buildverra-\d+$/.test(t) ? "Buildverra 0.0." + Number(t.slice("buildverra-".length)) : "No build target available";
  const label = statusError ? "Build status unavailable" : runner.state === "busy" ? "Building: " + (runner.current_job || "current job") : pending ? "Requested — waiting for GitHub" : !displayed ? "Ready for first package" : displayed.status === "completed" ? (displayed.conclusion === "success" ? "Last Lab build completed" : "Last Lab build: " + displayed.conclusion) : displayed.status === "queued" ? "Queued — waiting for runner" : displayed.status === "in_progress" ? "Building…" : displayed.status;
  const queueSeconds = displayed?.run_started_at ? Math.max(0, Math.round((Date.parse(displayed.run_started_at) - Date.parse(displayed.created_at))/1000)) : null;
  const runSeconds = displayed?.status === "completed" && displayed.run_started_at ? Math.max(0, Math.round((Date.parse(displayed.updated_at) - Date.parse(displayed.run_started_at))/1000)) : null;
  if (!eligible) return <section className="card" style={{padding:10,marginTop:8}}>
    <strong style={{fontSize:13}}>Build Commander</strong>
    <div style={{display:"flex",alignItems:"center",gap:8,flexWrap:"wrap",marginTop:6}}>
      <span className="text-muted" style={{fontSize:12,flex:1}}>{isLabQueueRunner(runner)?"Multiple matching Lab runners: exact routing not configured.":"Direct dispatch not configured for this repository."}</span>
      {onTools&&<button className="btn btn-secondary" onClick={onTools}>Build tools</button>}
      <button className="btn btn-secondary" onClick={()=>import("@tauri-apps/plugin-shell").then(({open})=>open(`https://github.com/${runner.config.repo_owner}/${runner.config.repo_name}/actions`)).catch(e=>setError(String(e)))}>Workflows</button>
    </div>{error && <p role="alert">{error}</p>}
  </section>;
  return <section className="card" style={{padding:10,marginTop:8}}>
    <div style={{display:"flex",justifyContent:"space-between",alignItems:"center",gap:12,flexWrap:"wrap"}}>
      <div>
        <strong style={{fontSize:13}}>Build Commander</strong>
        <div className="text-muted" style={{fontSize:11}}>Private Lab · local archive · no upload</div>
      </div>
      <button className="btn btn-primary" disabled={!authenticated || !ready || !targets.includes(target) || !eligible || !!active || !!pending || busy || !["offline","online"].includes(runner.state)} onClick={()=>void start()}>
        {busy?"Starting…":runner.state==="busy"||active||pending?"Build active":"Start build"}
      </button>
    </div>
    <div style={{display:"flex",gap:12,alignItems:"center",flexWrap:"wrap",margin:"8px 0"}}>
      <label>Build <select value={target} disabled={runner.state==="busy"||busy||!!active||!!pending} onChange={e=>setTarget(e.target.value)}>{!targets.length && <option value="">Checking build catalog…</option>}{targets.map(t=><option key={t} value={t}>{targetName(t)}</option>)}</select></label>
      {target !== "artifact-inspector" && <label>Performance <select value={performance} disabled={runner.state==="busy"||busy||!!active||!!pending} onChange={e=>setPerformance(e.target.value)}><option value="background">Background</option><option value="balanced">Balanced</option><option value="maximum">Maximum</option></select></label>}
    </div>
    <p style={{margin:"5px 0",fontWeight:600,color:statusError?"var(--accent-yellow)":runner.state==="busy"||pending||active?"var(--accent-yellow)":displayed?.conclusion==="success"?"var(--accent-green)":"var(--text-primary)"}}>{label}</p>
    {!authenticated && <p className="text-muted" style={{fontSize:12}}>Sign in to GitHub first.</p>}
    {error && <p role="alert" style={{color:"var(--accent-red)"}}>{error}</p>}
    {statusError && <p role="alert" style={{color:"var(--accent-yellow)"}}>GitHub status unavailable: {statusError}</p>}
    {pending && Date.now()-pending.since>90000 && <p className="text-muted">Request accepted but not yet visible. Check GitHub before retrying.</p>}
      <details style={{marginTop:4,fontSize:12}}><summary style={{cursor:"pointer"}}>Details</summary>
        <button className="btn btn-secondary" onClick={()=>void refresh()}>Refresh build catalog</button> {onTools&&<button className="btn btn-secondary" onClick={onTools}>Build tools</button>}
        <p className="text-muted">Starts this Lab runner if stopped. Jobs run with this Windows user’s permissions.</p>
        <p className="text-muted">GitHub queue: {queueSeconds===null?"—":queueSeconds+" s (approx.)"} · Run: {runSeconds===null?"—":runSeconds+" s (approx.)"}</p>
        {displayed && <p>Run {displayed.id} · attempt {displayed.run_attempt} · {displayed.status}</p>}
        <p className="text-muted">Local archive only. Cloud upload is not requested.</p>
      </details>
  </section>;
}

export function PackageArchive({ files, allowInstall }: { files: LocalArtifact[]; allowInstall: boolean }) {
  const [query,setQuery] = useState("");
  const [page,setPage] = useState(0);
  const [error,setError] = useState("");
  const filtered = files.filter(f => (f.name+" "+f.run_id+" "+f.attempt).toLowerCase().includes(query.toLowerCase()));
  const pageSize = 5;
  const pages = Math.max(1,Math.ceil(filtered.length/pageSize));
  const currentPage = Math.min(page,pages-1);
  return <details className="card" style={{padding:"10px 14px",flex:"none",marginTop:12}}>
    <summary style={{cursor:"pointer",fontWeight:600}}>Local package archive ({files.length})</summary>
    <div style={{display:"grid",gap:8,marginTop:10}}>
      <div style={{display:"flex",gap:8,flexWrap:"wrap",alignItems:"center"}}>
        <input aria-label="Search local packages" placeholder="Search version or run ID" value={query} onChange={e=>{setQuery(e.target.value);setPage(0);}} />
        <button className="btn btn-secondary" onClick={()=>invoke("open_local_archive").catch(e=>setError(String(e)))}>Open folder</button>
      </div>
      {error && <p role="alert">{error}</p>}
      <div style={{maxHeight:340,overflowY:"auto",border:"1px solid var(--border)"}}>
        <LocalArtifactActions files={filtered.slice(currentPage*pageSize,(currentPage+1)*pageSize)} allowInstall={allowInstall} />
        {!filtered.length && <p className="text-muted">No matching packages.</p>}
      </div>
      <div style={{display:"flex",justifyContent:"space-between",alignItems:"center"}}>
        <button className="btn btn-secondary" disabled={currentPage===0} onClick={()=>setPage(currentPage-1)}>Previous</button>
        <span className="text-muted">Page {currentPage+1} / {pages} · {filtered.length} packages</span>
        <button className="btn btn-secondary" disabled={currentPage+1>=pages} onClick={()=>setPage(currentPage+1)}>Next</button>
      </div>
    </div>
  </details>;
}
