import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { api } from "../api/commands";
import type { RunnerInfo } from "../api/types";
import { LocalArtifactActions } from "./JobArtifactActions";

type Run = { id: number; status: string; conclusion: string | null; created_at: string; run_started_at: string | null; updated_at: string; run_attempt: number };
type Artifact = { run_id: string; attempt: string; name: string; bytes: number; path: string };

export function BuildCommander({ runners, authenticated }: { runners: RunnerInfo[]; authenticated: boolean }) {
  const [runs, setRuns] = useState<Run[]>([]);
  const [target, setTarget] = useState("");
  const [targets, setTargets] = useState<string[]>([]);
  const [performance, setPerformance] = useState("balanced");
  const [files, setFiles] = useState<Artifact[]>([]);
  const [showArchive, setShowArchive] = useState(false);
  const [query, setQuery] = useState("");
  const [page, setPage] = useState(0);
  const [ready, setReady] = useState(false);
  const [busy, setBusy] = useState(false);
  const [pending, setPending] = useState<{ previous: number | null; since: number } | null>(null);
  const [error, setError] = useState("");
  const [statusError, setStatusError] = useState("");
  const [archiveError, setArchiveError] = useState("");
  const polling = useRef(false);
  const action = useRef(false);
  const lab = runners.filter(r => r.config.repo_owner === "derstyle" && r.config.repo_name === "Buildverra-Lab" && r.config.labels.includes("buildverra-lab") && r.config.mode.toLowerCase() === "app");
  const runner = lab.length === 1 ? lab[0] : undefined;
  const latest = runs[0];
  const active = runs.find(r => r.status !== "completed");
  const displayed = active || latest;
  async function refresh() {
    if (polling.current) return;
    polling.current = true;
    try {
      if (authenticated) {
        try {
          const result = await invoke<{ runs: Run[]; targets: string[] }>("lab_build_status");
          setRuns(result.runs);
          setTargets(result.targets);
          setTarget(current => result.targets.includes(current) ? current : (result.targets[0] ?? ""));
          setReady(result.targets.length > 0); setStatusError("");
        } catch(e) { setReady(false); setStatusError(String(e)); }
      } else { setReady(false); }
      try {
        setFiles(await invoke<Artifact[]>("local_artifacts")); setArchiveError("");
      } catch(e) { setArchiveError(String(e)); }
    } finally { polling.current = false; }
  }
  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => { void refresh(); }, 15000);
    return () => window.clearInterval(timer);
  }, [authenticated]);
  useEffect(() => {
    if (pending && latest && latest.id !== pending.previous) setPending(null);
  }, [pending, latest]);
  async function start() {
    if (action.current || busy || active || pending || !runner || !ready || !authenticated || !targets.includes(target)) return;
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
  const filtered = files.filter(f => (f.name + " " + f.run_id + " " + f.attempt).toLowerCase().includes(query.toLowerCase()));
  const pageSize = 5;
  const pages = Math.max(1, Math.ceil(filtered.length / pageSize));
  const currentPage = Math.min(page, pages - 1);
  const allowInstall = runners.every(r => r.state === "online" || r.state === "offline");
  const label = pending ? "Requested — waiting for GitHub" : !displayed ? "Ready for first package" : displayed.status === "completed" ? (displayed.conclusion === "success" ? "Build completed" : "Build: " + displayed.conclusion) : displayed.status === "queued" ? "Queued — waiting for runner" : displayed.status === "in_progress" ? "Building…" : displayed.status;
  const queueSeconds = displayed?.run_started_at ? Math.max(0, Math.round((Date.parse(displayed.run_started_at) - Date.parse(displayed.created_at))/1000)) : null;
  const runSeconds = displayed?.status === "completed" && displayed.run_started_at ? Math.max(0, Math.round((Date.parse(displayed.updated_at) - Date.parse(displayed.run_started_at))/1000)) : null;
  return <section className="card" style={{padding:18,marginBottom:20}}>
    <div style={{display:"flex",justifyContent:"space-between",alignItems:"center",gap:12,flexWrap:"wrap"}}>
      <div>
        <h2 style={{fontSize:18,margin:"0 0 6px"}}>Build Commander</h2>
        <strong>{targetName(target)} · Private Lab</strong>
        <p className="text-muted" style={{margin:"6px 0"}}>Automatic tests · local archive · no GitHub upload</p>
      </div>
      <button className="btn btn-primary" disabled={!authenticated || !ready || !targets.includes(target) || !runner || !!active || !!pending || busy || !["offline","online"].includes(runner.state)} onClick={()=>void start()}>
        {busy?"Starting…":active||pending?"Build active":"Start build"}
      </button>
    </div>
    <div style={{display:"flex",gap:12,alignItems:"center",flexWrap:"wrap",margin:"8px 0"}}>
      <label>Build <select value={target} disabled={busy||!!active||!!pending} onChange={e=>setTarget(e.target.value)}>{!targets.length && <option value="">Checking build catalog…</option>}{targets.map(t=><option key={t} value={t}>{targetName(t)}</option>)}</select></label>
      {target !== "artifact-inspector" && <label>Performance <select value={performance} disabled={busy||!!active||!!pending} onChange={e=>setPerformance(e.target.value)}><option value="background">Background</option><option value="balanced">Balanced</option><option value="maximum">Maximum</option></select></label>}
    </div>
    <p style={{margin:"8px 0",fontWeight:600,color:pending||active?"var(--accent-yellow)":displayed?.conclusion==="success"?"var(--accent-green)":"var(--text-primary)"}}>{label}</p>
    {!authenticated?<p className="text-muted">Sign in to GitHub first.</p>:!runner?<p className="text-muted">Requires one configured App runner in the private Lab with label buildverra-lab.</p>:<p className="text-muted" style={{fontSize:12}}>Starts the existing Lab runner if stopped. Jobs run with that Windows user's permissions. Runner remains available until stopped.</p>}
    {error && <p role="alert" style={{color:"var(--accent-red)"}}>{error}</p>}
    {statusError && <p role="alert" style={{color:"var(--accent-yellow)"}}>GitHub status unavailable: {statusError}</p>}
    {pending && Date.now()-pending.since>90000 && <p className="text-muted">Request accepted but not yet visible. Check GitHub before retrying.</p>}
    <div style={{borderTop:"1px solid var(--border)",paddingTop:12,marginTop:12}}>
      <div style={{display:"flex",justifyContent:"space-between",alignItems:"center",gap:10}}>
        <strong>Local packages ({files.length})</strong>
        <button className="btn btn-secondary" onClick={()=>invoke("open_local_archive").catch(e=>setError(String(e)))}>Open folder</button>
      </div>
      {archiveError && <p role="alert">{archiveError}</p>}
      {!files.length && <p className="text-muted">No archived package on this station yet.</p>}
      {files.length > 0 && <LocalArtifactActions files={files.slice(0,1)} allowInstall={allowInstall} />}
      {files.length > 1 && <button className="btn btn-secondary" style={{marginTop:8}} onClick={()=>setShowArchive(v=>!v)}>{showArchive?"Hide archive":"Browse all "+files.length+" packages"}</button>}
      {showArchive && <div style={{marginTop:10,display:"grid",gap:8}}>
        <input aria-label="Search local packages" placeholder="Search version or run ID" value={query} onChange={e=>{setQuery(e.target.value);setPage(0);}} />
        <div style={{maxHeight:340,overflowY:"auto",border:"1px solid var(--border)"}}>
          <LocalArtifactActions files={filtered.slice(currentPage*pageSize,(currentPage+1)*pageSize)} allowInstall={allowInstall} />
          {!filtered.length && <p className="text-muted">No matching packages.</p>}
        </div>
        <div style={{display:"flex",justifyContent:"space-between",alignItems:"center"}}>
          <button className="btn btn-secondary" disabled={currentPage===0} onClick={()=>setPage(currentPage-1)}>Previous</button>
          <span className="text-muted">Page {currentPage+1} / {pages} · {filtered.length} packages</span>
          <button className="btn btn-secondary" disabled={currentPage+1>=pages} onClick={()=>setPage(currentPage+1)}>Next</button>
        </div>
      </div>}
      <details style={{marginTop:12}}><summary style={{cursor:"pointer"}}>Details</summary>
        <p className="text-muted">GitHub queue: {queueSeconds===null?"—":queueSeconds+" s (approx.)"} · Run: {runSeconds===null?"—":runSeconds+" s (approx.)"}</p>
        {displayed && <p>Run {displayed.id} · attempt {displayed.run_attempt} · {displayed.status}</p>}
        <p className="text-muted">Local archive only. Cloud upload is not requested.</p>
      </details>
    </div>
  </section>;
}
