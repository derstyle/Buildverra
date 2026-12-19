import { projectSource } from "./PendingLabJobs";
import { Link, useNavigate } from "react-router-dom";
import type { RunnerInfo } from "../api/types";

export function RunnerQuickSwitcher({runners,activeId,stale=false}: {
  runners: RunnerInfo[]; activeId?: string; stale?: boolean;
}) {
  const navigate = useNavigate();
  const ordered = [...runners].sort((a,b)=>a.config.name.localeCompare(b.config.name) || a.config.id.localeCompare(b.config.id));
  const shown = ordered.filter(r=>r.config.id===activeId || r.state!=="offline");
  const others = ordered.filter(r=>r.config.id!==activeId && r.state==="offline");
  if (!ordered.length) return null;
  return <nav className="bv-runner-switcher" aria-label="Switch runner">
    <div className="bv-runner-switcher-links">
      {shown.map(r=>{
        const state = stale ? "Last known: "+r.state : r.state;
        return <Link key={r.config.id} className="bv-runner-switch-link" to={"/runners/"+encodeURIComponent(r.config.id)}
          aria-current={r.config.id===activeId?"page":undefined} aria-label={r.config.name+" · "+state}
          title={projectSource(r)?.owner+"/"+projectSource(r)?.repo+" · "+state}>
          <span className="bv-runner-switch-dot" data-state={stale?"unknown":r.state} aria-hidden="true"/>
          <span className="bv-runner-switch-name">{r.config.name}</span>
        </Link>;
      })}
    </div>
    {others.length>0 && <select aria-label="Other offline runners" value="" onChange={event=>{
      const id=event.target.value;
      if (others.some(r=>r.config.id===id)) navigate("/runners/"+encodeURIComponent(id));
    }}>
      <option value="">Offline runners ({others.length})</option>
      {others.map(r=><option key={r.config.id} value={r.config.id}>{r.config.name}</option>)}
    </select>}
  </nav>;
}
