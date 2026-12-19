import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { api } from "../api/commands";
import { Link } from "react-router-dom";
import type { RunnerInfo } from "../api/types";

export type RepositoryPlan = {workflow:string;runner_label:string;tools:string[];wix_version:string|null;performance_input:boolean;targets?:string[]};
type PlanResponse = {branch:string;plan:RepositoryPlan|null};
export function RepositoryBuildCommander({runner,authenticated,onTools,coordinatorId}:{runner:RunnerInfo;authenticated:boolean;onTools?:()=>void;coordinatorId?:string}){
  const {repo_owner:owner,repo_name:repo,id,labels}=runner.config;
  const [data,setData]=useState<PlanResponse|null>(null);
  const [loading,setLoading]=useState(false);
  const [busy,setBusy]=useState(false);
  const [requested,setRequested]=useState(false);
  const [performance,setPerformance]=useState("balanced");
  const [target,setTarget]=useState("");
  const [error,setError]=useState("");
  const requestLock=useRef(false);
  const refreshId=useRef(0);
  async function refresh(){
    const seq=++refreshId.current;setLoading(true);setError("");setData(null);
    try{const response=await invoke<PlanResponse>("repository_build_plan",{owner,repo,request:null});if(seq===refreshId.current){setData(response);setTarget(old=>response.plan?.targets?.includes(old)?old:response.plan?.targets?.[0]??"");}}
    catch(e){if(seq===refreshId.current)setError(String(e));}
    finally{if(seq===refreshId.current)setLoading(false);}
  }
  useEffect(()=>{if(authenticated)void refresh();return()=>{refreshId.current++;};},[owner,repo,authenticated]);
  useEffect(()=>{if(runner.state==="busy")setRequested(false);},[runner.state]);
  const plan=data?.plan;
  const publicSource=error.includes("Public repository:");
  const matches=!!plan&&labels.some(l=>l.toLowerCase()===plan.runner_label.toLowerCase())&&runner.config.mode==="app";
  async function dispatch(){
    if(!data||!plan||!matches||requestLock.current||requested||runner.state!=="online"||!authenticated)return;
    if(!window.confirm("Run the reviewed workflow "+plan.workflow+" from "+owner+"/"+repo+" ("+data.branch+") on a trusted private runner? Workflow code runs with runner permissions."))return;
    requestLock.current=true;setBusy(true);setError("");
    try{const result=await invoke<{accepted:boolean}>("repository_build_plan",{owner,repo,request:{runner_id:id,plan,branch:data.branch,performance,target}});
      if(!result.accepted)throw new Error("Dispatch not confirmed");setRequested(true);}
    catch(e){setError(String(e)+" · Check GitHub before retrying if the result is uncertain.");}
    finally{requestLock.current=false;setBusy(false);}
  }
  async function startRunner(){
    if(requestLock.current)return;requestLock.current=true;setBusy(true);setError("");
    try{await api.startRunner(id);}catch(e){setError(String(e));}finally{requestLock.current=false;setBusy(false);}
  }
  function workflows(){void import("@tauri-apps/plugin-shell").then(({open})=>open("https://github.com/"+owner+"/"+repo+"/actions")).catch(e=>setError(String(e)));}
  return <section className="card" style={{padding:12,marginTop:8}}>
    <div style={{display:"flex",alignItems:"center",justifyContent:"space-between",gap:8,flexWrap:"wrap"}}>
      <strong>Build Commander</strong>
      {onTools&&<button className="btn btn-secondary" onClick={onTools}>Build tools</button>}
      {plan&&matches&&runner.state==="offline"&&<button className="btn btn-primary" disabled={busy||requested} onClick={()=>void startRunner()}>Start runner</button>}
      {plan&&matches&&runner.state!=="offline"&&<button className="btn btn-primary" disabled={busy||loading||requested||runner.state!=="online"||!authenticated} onClick={()=>void dispatch()}>{busy?"Requesting…":requested?"Requested":runner.state==="busy"?"Build active":"Start build"}</button>}
    </div>
    {!authenticated?<p className="text-muted">Sign in to GitHub first.</p>:loading?<p role="status">Reading repository build configuration…</p>:plan?<div style={{display:"grid",gap:6,marginTop:8}}>
      <label>Build <select aria-label="Build version" value={target} disabled={busy||requested||runner.state==="busy"||!plan.targets?.length} onChange={e=>setTarget(e.target.value)}>{plan.targets?.length?plan.targets.map(v=><option key={v} value={v}>{v}</option>):<option value="">Repository default</option>}</select></label>
      {plan.performance_input&&<label>Performance <select aria-label="Performance" value={performance} disabled={busy||requested||runner.state==="busy"} onChange={e=>setPerformance(e.target.value)}><option value="background">Background</option><option value="balanced">Balanced</option><option value="maximum">Maximum</option></select></label>}
      <p className="text-muted" style={{fontSize:12}}>Required tools: {plan.tools.join(", ")}{plan.wix_version?" · WiX "+plan.wix_version:""}. Workflow verifies the actual runner environment.</p>
      {!matches&&<p role="alert">This runner does not have the declared unique label or is not a native app runner.</p>}
      {requested&&<p role="status">GitHub accepted the request. Waiting for the job. Do not start it again.</p>}
    </div>:data?<p className="text-muted">No repository build recipe yet. Add .buildverra.json for direct dispatch, or use existing GitHub workflows.</p>:null}
    {publicSource?<div style={{display:"grid",gap:8,marginTop:8}}>
      <p className="text-muted">Public source · direct native dispatch unavailable. Use a reviewed, pinned source build in a private coordinator, or a separately isolated runner. A public runner label is not a security boundary.</p>
      {coordinatorId?<Link className="btn btn-secondary" to={"/runners/"+encodeURIComponent(coordinatorId)}>Open dedicated RenderFarm runner →</Link>:<p className="text-muted">No dedicated private project runner configured. {owner.toLowerCase()==="derstyle" && repo.toLowerCase()==="renderfarm-studio" ? "Add an App runner registered to the private Buildverra-Lab repository with only the project label renderfarm-local. Stop the old public listener first; keep its history." : "Use a separate private coordinator with reviewed, pinned source or isolated execution."}</p>}
      <p className="text-muted">The dedicated executor has its own build catalog, history and packages. No fallback to another project or change of source repository visibility.</p>
    </div>:error&&<p role="alert" style={{color:"var(--accent-yellow)",overflowWrap:"anywhere"}}>{error}</p>}
    <details style={{marginTop:8}}><summary style={{cursor:"pointer"}}>Workflow details</summary>
      <div style={{display:"flex",gap:8,flexWrap:"wrap",marginTop:8}}>
        <button className="btn btn-secondary" disabled={!authenticated||loading||busy||requested} onClick={()=>void refresh()}>Refresh recipe</button>
        <button className="btn btn-secondary" onClick={workflows}>GitHub workflows ↗</button>
        {requested&&<button className="btn btn-secondary" onClick={()=>{if(window.confirm("Have you checked that no request is queued or running on GitHub?")){setRequested(false);void refresh();}}}>Reset request status</button>}
      </div>
      <p className="text-muted" style={{fontSize:12}}>Direct dispatch is for explicitly configured private repositories. GitHub controls final runner assignment. Never run untrusted workflows on this machine.</p>
      {plan&&<p className="text-muted" style={{fontSize:12,overflowWrap:"anywhere"}}>{plan.workflow} · {data?.branch} · {plan.runner_label}</p>}
      {!plan&&<p className="text-muted" style={{fontSize:12}}>Recipe format: workflow filename, dedicated runner_label, tools list, optional wix_version, performance_input. Configure the workflow with workflow_dispatch and the same dedicated runs-on label.</p>}
    </details>
  </section>;
}
