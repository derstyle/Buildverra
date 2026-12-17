import { useId, useRef, type ReactNode, type KeyboardEvent } from "react";

export type RunnerWorkspaceTab = "job" | "history" | "logs" | "packages" | "diagnostics";

export function RunnerWorkspace({active,onChange,historyCount,packageCount,running,panels}: {
  active: RunnerWorkspaceTab;
  onChange: (tab: RunnerWorkspaceTab)=>void;
  historyCount: number;
  packageCount: number;
  running: boolean;
  panels: Record<RunnerWorkspaceTab,ReactNode>;
}) {
  const prefix=useId();
  const buttons=useRef<Partial<Record<RunnerWorkspaceTab,HTMLButtonElement|null>>>({});
  const tabs: {id:RunnerWorkspaceTab;label:string;count?:number}[] = [
    {id:"job",label:running?"Live job ●":"Live job"},
    {id:"history",label:"Job history",count:historyCount},
    {id:"logs",label:"Runner logs"},
    {id:"packages",label:"Packages",count:packageCount},
    {id:"diagnostics",label:"Diagnostics"},
  ];
  function key(event:KeyboardEvent<HTMLButtonElement>,i:number) {
    const next=event.key==="ArrowRight"?(i+1)%tabs.length:event.key==="ArrowLeft"?(i+tabs.length-1)%tabs.length:event.key==="Home"?0:event.key==="End"?tabs.length-1:-1;
    if(next<0)return;
    event.preventDefault();
    onChange(tabs[next].id);
    buttons.current[tabs[next].id]?.focus();
  }
  return <section className="bv-runner-workspace" aria-label="Runner workspace">
    <div role="tablist" aria-label="Runner workspace views" className="bv-workspace-tabs">
      {tabs.map((tab,i)=><button key={tab.id} role="tab" type="button" ref={el=>{buttons.current[tab.id]=el;}}
        id={prefix+"-"+tab.id+"-tab"} aria-controls={prefix+"-"+tab.id+"-panel"} aria-selected={active===tab.id}
        tabIndex={active===tab.id?0:-1} onClick={()=>onChange(tab.id)} onKeyDown={e=>key(e,i)}>
        {tab.label}{tab.count!==undefined && <span className="bv-tab-count">{tab.count}</span>}
      </button>)}
    </div>
    {tabs.map(tab=><div key={tab.id} role="tabpanel" id={prefix+"-"+tab.id+"-panel"} aria-labelledby={prefix+"-"+tab.id+"-tab"}
      tabIndex={0} hidden={active!==tab.id} className="bv-workspace-panel">
      {active===tab.id?panels[tab.id]:null}
    </div>)}
  </section>;
}
