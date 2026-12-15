import { useEffect, useState } from "react";

export function elapsedLabel(startedAt: string | null | undefined, now: number): string {
  const started = startedAt ? Date.parse(startedAt) : NaN;
  if (!Number.isFinite(started) || !Number.isFinite(now)) return "—";
  const seconds = Math.max(0, Math.floor((now-started)/1000));
  return Math.floor(seconds/60)+"m "+String(seconds%60).padStart(2,"0")+"s";
}

export function ProcessActivity({jobStartedAt, currentStep, compact=false, stale=false}:{
  jobStartedAt?: string | null; currentStep?: string | null; compact?: boolean; stale?: boolean;
}) {
  const [now,setNow]=useState(Date.now);
  useEffect(()=>{
    if(stale)return;
    const timer=window.setInterval(()=>setNow(Date.now()),1000);
    return ()=>window.clearInterval(timer);
  },[stale]);
  return <div style={{minWidth:0,minHeight:compact?0:44}}>
    <div role="status" aria-label={stale?"Last known build state, connection unavailable":"Build active, completion unknown"} style={{display:"flex",alignItems:"center",gap:compact?4:6,color:stale?"var(--text-secondary)":"var(--accent-blue)",minHeight:18,flexWrap:"wrap"}}>
      <style>{`@keyframes bv-signal { 0%,100% { opacity:.22 } 50% {opacity:1} } @media (prefers-reduced-motion: reduce) { .bv-signal {animation:none!important;opacity:1} }`}</style>
      <span aria-hidden="true" style={{display:"inline-flex",gap:compact?4:6,alignItems:"center"}}>{[0,1,2,3,4,5,6,7].map(i=><span key={i} className="bv-signal" style={{width:compact?5:7,height:compact?5:7,borderRadius:2,background:"currentColor",animation:stale?"none":"bv-signal 1.6s ease-in-out infinite",animationDelay:`${i*.14}s`,opacity:stale ? .3 : undefined}}/>)}</span>
      <span style={{fontSize:compact?10:11,letterSpacing:compact ? .3 : 1}}>{stale?"LAST KNOWN":"PROCESS ACTIVE"}</span>
      {compact&&<span className="text-muted" style={{fontSize:11,fontVariantNumeric:"tabular-nums"}}>{stale?"—":elapsedLabel(jobStartedAt,now)}</span>}
    </div>
    {!compact&&<div className="text-muted" style={{fontSize:11,marginTop:6,display:"flex",gap:8,justifyContent:"space-between"}}><span title={currentStep||undefined} style={{overflow:"hidden",textOverflow:"ellipsis",whiteSpace:"nowrap"}}>{stale?"Build status unavailable":currentStep||"Build active · waiting for step details"}</span><span style={{flexShrink:0}}>{stale?"—":elapsedLabel(jobStartedAt,now)+" elapsed"}</span></div>}
  </div>;
}
