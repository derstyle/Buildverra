import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link } from "react-router-dom";
import type { RunnerInfo } from "../api/types";

type LabRun = { id: number; status: string };
export type LabProject = "buildverra" | "renderfarm";
export function labProject(runner: RunnerInfo | undefined): LabProject | null {
  if (!runner) return null;
  const c = runner.config;
  if (c.repo_owner.toLowerCase() !== "derstyle" || c.repo_name.toLowerCase() !== "buildverra-lab" || c.mode.toLowerCase() !== "app") return null;
  const labels=c.labels.map(l=>l.toLowerCase());
  const bv=labels.includes("buildverra-lab"), rf=labels.includes("renderfarm-local");
  return bv===rf ? null : bv ? "buildverra" : "renderfarm";
}
export function matchesLabProjectJob(project:LabProject, jobName:string): boolean {
  return project==="buildverra" ? /^self_build_\d+$/.test(jobName) || jobName==="package" : /^renderfarm_\d+$/.test(jobName);
}
export function belongsToProject(runner:RunnerInfo|undefined,jobName:string): boolean {
  if(!runner)return false;
  const legacy=labProject(runner);
  if(legacy)return matchesLabProjectJob(legacy,jobName);
  return runner.config.project ? jobName.startsWith(runner.config.project.recipe.job_prefix) : true;
}
export function isLabQueueRunner(runner: RunnerInfo) { return !!runner.config.project || labProject(runner)!==null; }
export function projectSource(runner:RunnerInfo|undefined): {owner:string;repo:string}|null {
  if(!runner)return null;
  if(runner.config.project){const [owner,repo]=runner.config.project.recipe.source.split("/");if(owner&&repo)return {owner,repo};}
  const project=labProject(runner);
  if(project==="buildverra")return {owner:"derstyle",repo:"Buildverra"};
  if(project==="renderfarm")return {owner:"derstyle",repo:"RenderFarm-Studio"};
  return {owner:runner.config.repo_owner,repo:runner.config.repo_name};
}
export function projectTitle(runner:RunnerInfo): string {
  const project=labProject(runner);
  return project==="buildverra"?"Buildverra":project==="renderfarm"?"RenderFarm Studio":projectSource(runner)?.repo||runner.config.repo_name;
}
export function queueSummary(runs: LabRun[]) {
  return {
    queued: runs.filter(r => ["queued", "pending", "requested"].includes(r.status)),
    active: runs.filter(r => r.status === "in_progress"),
    waiting: runs.filter(r => r.status === "waiting"),
    other: runs.filter(r => !["queued","pending","requested","in_progress","waiting","completed"].includes(r.status)),
  };
}

export function PendingLabJobs({ runner, authenticated, startRunner, refreshVersion=0 }: {
  runner: RunnerInfo; authenticated: boolean; startRunner: (id: string) => Promise<void>; refreshVersion?:number;
}) {
  const [runs, setRuns] = useState<LabRun[]>([]);
  const [checked, setChecked] = useState(false);
  const [error, setError] = useState("");
  const [actionError, setActionError] = useState("");
  const [starting, setStarting] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const refreshRef = useRef<() => Promise<void>>(async () => {});
  const lock = useRef(false);
  useEffect(() => {
    let alive = true;
    setChecked(false); setRuns([]); setError("");
    if (!authenticated) { refreshRef.current = async () => {}; return; }
    let inFlight = false;
    async function refresh() {
      if (!alive || inFlight) return;
      inFlight = true; setRefreshing(true);
      try {
        const response = await invoke<{ runs: LabRun[] }>("lab_build_status",{runnerId:runner.config.id});
        if (alive) { setRuns(response.runs); setChecked(true); setError(""); }
      } catch(e) { if (alive) { setChecked(false); setError(String(e)); } }
      finally { inFlight = false; if (alive) setRefreshing(false); }
    }
    refreshRef.current = refresh;
    void refresh();
    // Mounted only while the runner is offline. Check once on entry;
    // further checks are explicit, not recurring GitHub API requests.
    return () => { alive = false; refreshRef.current = async () => {}; };
  }, [authenticated, runner.config.id, refreshVersion]);
  const { queued, active, waiting, other } = queueSummary(runs);
  const offline = runner.state === "offline";
  const busy = runner.state === "busy";
  async function startPending() {
    if (lock.current || !authenticated || !checked || !queued.length || !offline) return;
    lock.current = true; setStarting(true); setActionError("");
    try {
      // Never dispatch or re-run a workflow here: GitHub assigns the already queued job.
      const current = await invoke<{ runs: LabRun[] }>("lab_build_status",{runnerId:runner.config.id});
      if (!queueSummary(current.runs).queued.length) throw new Error("No queued Lab workflow remains.");
      await startRunner(runner.config.id);
      // Parent unmounts this panel once the runner starts.
    } catch(e) { setActionError(String(e)); }
    finally { lock.current = false; setStarting(false); }
  }
  const message = !authenticated ? "Sign in to check the Lab queue." : !checked ? (error ? "Queue status unavailable" : "Checking Lab queue…") :
    queued.length ? queued.length + " queued workflow" + (queued.length === 1 ? "" : "s") + (offline ? " · runner stopped" : busy ? " · runner busy" : runner.state === "online" ? " · awaiting GitHub assignment" : " · runner transitioning") :
    waiting.length ? "Workflow waiting · check GitHub for approval or other gates" :
    active.length ? "Lab workflow in progress" :
    other.length ? "Lab workflow status pending" : "No pending Lab workflows";
  const run = queued[0] ?? waiting[0] ?? active[0];
  return <section className="card" aria-label="Pending Lab jobs" style={{padding:"8px 12px",minHeight:62,boxSizing:"border-box",display:"flex",alignItems:"center",gap:12,flexWrap:"wrap"}}>
    <div style={{flex:"1 1 270px",minWidth:0}}>
      <div style={{fontWeight:600,fontSize:13}}>Pending jobs <span className="text-muted">· {projectTitle(runner)}</span></div>
      <div className="text-muted" style={{fontSize:12,overflow:"hidden",whiteSpace:"nowrap",textOverflow:"ellipsis"}} title={error || message}>{message}{checked && run ? " · #" + run.id : ""}</div>
      {actionError && <div role="alert" style={{fontSize:12,color:"var(--accent-red)"}}>{actionError}</div>}
    </div>
    {authenticated && checked && queued.length > 0 && offline &&
      <button className="btn btn-primary" disabled={starting} onClick={()=>void startPending()}>{starting?"Starting runner…":"Start runner"}</button>}
    {authenticated && <button className="btn btn-secondary" disabled={refreshing} onClick={()=>void refreshRef.current()}>{refreshing?"Checking…":"Check queue"}</button>}
    <Link to="/settings" style={{fontSize:12,color:"var(--accent-blue)"}}>New build →</Link>
  </section>;
}
