import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { api } from "../api/commands";
import { Link } from "react-router-dom";
import type { RunnerInfo } from "../api/types";

export type RepositoryPlan = {workflow:string;runner_label:string;tools:string[];wix_version:string|null;performance_input:boolean;targets?:string[]};
type PlanResponse = {branch:string;plan:RepositoryPlan|null};
export function RepositoryBuildCommander({runner,authenticated,onTools,coordinatorId,onSetup,refreshVersion=0}:{runner:RunnerInfo;authenticated:boolean;onTools?:()=>void;coordinatorId?:string;onSetup?:()=>void;refreshVersion?:number}){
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
  const [lastRefresh,setLastRefresh]=useState<number|null>(null);
  async function refresh(){
    const seq=++refreshId.current;setLoading(true);setError("");
    try{const response=await invoke<PlanResponse>("repository_build_plan",{owner,repo,request:null});if(seq===refreshId.current){setData(response);setLastRefresh(Date.now());setTarget(old=>response.plan?.targets?.includes(old)?old:response.plan?.targets?.[0]??"");}}
    catch(e){if(seq===refreshId.current)setError(String(e));}
    finally{if(seq===refreshId.current)setLoading(false);}
  }
  useEffect(()=>{if(authenticated)void refresh();return()=>{refreshId.current++;};},[owner,repo,authenticated,refreshVersion]);
  useEffect(()=>{
    if(!authenticated)return;
    const visibleRefresh=()=>{if(document.visibilityState==="visible")void refresh();};
    const timer=window.setInterval(visibleRefresh,60000);
    window.addEventListener("focus",visibleRefresh);document.addEventListener("visibilitychange",visibleRefresh);
    return()=>{window.clearInterval(timer);window.removeEventListener("focus",visibleRefresh);document.removeEventListener("visibilitychange",visibleRefresh);};
  },[owner,repo,authenticated]);
  useEffect(()=>{if(runner.state==="busy")setRequested(false);},[runner.state]);
  const plan=data?.plan;
  const publicSource=error.includes("Public repository:");
  const matches=!!plan&&labels.some(l=>l.toLowerCase()===plan.runner_label.toLowerCase())&&runner.config.mode==="app";
  async function dispatch(){
    if(!data||!plan||!matches||error||loading||requestLock.current||requested||runner.state!=="online"||!authenticated)return;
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
      {plan&&matches&&runner.state==="offline"&&<button className="btn btn-primary" disabled={busy||requested||loading||!!error||!authenticated} onClick={()=>void startRunner()}>Start runner</button>}
      {plan&&matches&&runner.state!=="offline"&&<button className="btn btn-primary" disabled={busy||loading||!!error||requested||runner.state!=="online"||!authenticated} onClick={()=>void dispatch()}>{busy?"Requesting…":requested?"Requested":runner.state==="busy"?"Build active":"Start build"}</button>}
    </div>
    <div style={{display:"flex",gap:8,alignItems:"center",flexWrap:"wrap",marginTop:8}}><button className="btn btn-secondary" disabled={!authenticated||loading} onClick={()=>void refresh()}>{loading?"Refreshing…":"Refresh builds"}</button><span className="text-muted" style={{fontSize:11}}>{error&&!publicSource?"Last known data · build disabled":lastRefresh?"Updated "+new Date(lastRefresh).toLocaleTimeString():publicSource?"Setup required":"Not checked yet"}</span></div>
    {!authenticated?<p className="text-muted">Sign in to GitHub first.</p>:loading?<p role="status">Reading repository build configuration…</p>:plan?<div style={{display:"grid",gap:6,marginTop:8}}>
      <label>Build <select aria-label="Build version" value={target} disabled={busy||requested||runner.state==="busy"||!plan.targets?.length} onChange={e=>setTarget(e.target.value)}>{plan.targets?.length?plan.targets.map(v=><option key={v} value={v}>{v}</option>):<option value="">Repository default</option>}</select></label>
      {plan.performance_input&&<label>Performance <select aria-label="Performance" value={performance} disabled={busy||requested||runner.state==="busy"} onChange={e=>setPerformance(e.target.value)}><option value="background">Background</option><option value="balanced">Balanced</option><option value="maximum">Maximum</option></select></label>}
      <p className="text-muted" style={{fontSize:12}}>Required tools: {plan.tools.join(", ")}{plan.wix_version?" · WiX "+plan.wix_version:""}. Workflow verifies the actual runner environment.</p>
      {!matches&&<p role="alert">This runner does not have the declared unique label or is not a native app runner.</p>}
      {requested&&<p role="status">GitHub accepted the request. Waiting for the job. Do not start it again.</p>}
    </div>:data?<p className="text-muted">No repository build recipe yet. Add .buildverra.json for direct dispatch, or use existing GitHub workflows.</p>:null}
    {publicSource?<div style={{display:"grid",gap:8,marginTop:8}}>
      <p><strong>Set up local builds for this project</strong></p><p className="text-muted">The public project stays selected. Buildverra connects its own reviewed private execution route, without running public workflow jobs on your computer.</p>
      {coordinatorId?<Link className="btn btn-primary" to={"/runners/"+encodeURIComponent(coordinatorId)}>Open project runner →</Link>:onSetup?<button className="btn btn-primary" onClick={onSetup}>Set up project runner →</button>:<p className="text-muted">Select this project in Add Runner to configure its execution route.</p>}
      <p className="text-muted">Stop the old public listener first; its history is retained.</p>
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
