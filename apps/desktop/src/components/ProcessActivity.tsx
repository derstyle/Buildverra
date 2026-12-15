import { useEffect, useState } from "react";

export function elapsedLabel(startedAt: string | null | undefined, now: number): string {
  const started = startedAt ? Date.parse(startedAt) : NaN;
  if (!Number.isFinite(started) || !Number.isFinite(now)) return "—";
  const seconds = Math.max(0, Math.floor((now-started)/1000));
  return Math.floor(seconds/60)+"m "+String(seconds%60).padStart(2,"0")+"s";
}

export function elapsedClock(startedAt: string | null | undefined, now: number): string {
  const started = startedAt ? Date.parse(startedAt) : NaN;
  if (!Number.isFinite(started) || !Number.isFinite(now)) return "—";
  const seconds = Math.max(0, Math.floor((now-started)/1000));
  const hours = Math.floor(seconds/3600);
  const minutes = Math.floor(seconds/60)%60;
  const ss = String(seconds%60).padStart(2,"0");
  return (hours ? String(hours).padStart(2,"0")+":" : "")+String(minutes).padStart(2,"0")+":"+ss;
}

type TimerMode = "digital" | "analog" | "hybrid";
const timerModeKey="bv-timer-mode";
function readMode():TimerMode {
  try { const v=localStorage.getItem(timerModeKey); return v==="analog"||v==="hybrid"?v:"digital"; } catch { return "digital"; }
}
function useTimerMode(){
  const [mode,setMode]=useState<TimerMode>(readMode);
  useEffect(()=>{const refresh=()=>setMode(readMode());window.addEventListener("bv-timer-mode",refresh);return()=>window.removeEventListener("bv-timer-mode",refresh);},[]);
  return mode;
}
export function TimerModeControl(){
  const mode=useTimerMode();
  return <label title="Choose build timer display" style={{display:"inline-flex",alignItems:"center",gap:4,fontSize:11,whiteSpace:"nowrap"}}><span className="text-muted">Timer</span><select style={{fontSize:11,padding:"2px 4px",maxWidth:100}} aria-label="Build timer display" value={mode} onChange={e=>{try{localStorage.setItem(timerModeKey,e.target.value);window.dispatchEvent(new Event("bv-timer-mode"));}catch{/* Keep current mode if storage is unavailable. */}}}><option value="digital">Digital</option><option value="analog">Analog</option><option value="hybrid">Hybrid</option></select></label>;
}
export function elapsedDial(startedAt:string|null|undefined,now:number):{minute:number;second:number}|null{
  const start=startedAt?Date.parse(startedAt):NaN;
  if(!Number.isFinite(start)||!Number.isFinite(now))return null;
  const seconds=Math.max(0,Math.floor((now-start)/1000));
  return {minute:(seconds%3600)/10,second:(seconds%60)*6};
}
function Stopwatch({dial,size,hours=0}:{dial:{minute:number;second:number};size:number;hours?:number}){
  return <svg viewBox="0 0 64 68" width={size} height={size+3} aria-hidden="true" style={{flexShrink:0}}>
    <rect x="28" y="1" width="8" height="5" rx="1" fill="currentColor"/><circle cx="32" cy="36" r="28" fill="none" stroke="currentColor" opacity=".65" strokeWidth="1.5"/>
    {Array.from({length:60},(_,i)=><line key={i} x1="32" y1="10" x2="32" y2={i%5===0?15:11.5} transform={"rotate("+i*6+" 32 36)"} stroke="currentColor" strokeWidth={i%5===0?1.5:.6}/>)}
    {hours>0&&<><circle cx="32" cy="50" r="7" fill="none" stroke="currentColor" opacity=".6" strokeWidth=".7"/>{Array.from({length:12},(_,i)=><line key={i} x1="32" y1="43.5" x2="32" y2="45" transform={"rotate("+i*30+" 32 50)"} stroke="currentColor" strokeWidth=".7"/>)}<path d="M32 50 V44.8" transform={"rotate("+(hours%12)*30+" 32 50)"} stroke="currentColor" strokeWidth="1.4" strokeLinecap="round"/></>}
    <path d="M32 36 V20" transform={"rotate("+dial.minute+" 32 36)"} stroke="currentColor" strokeWidth="3" strokeLinecap="round"/>
    <path d="M32 41 V12" transform={"rotate("+dial.second+" 32 36)"} stroke="var(--accent-blue)" strokeWidth="1.5" strokeLinecap="round"/><circle cx="32" cy="36" r="2.5" fill="currentColor"/>
  </svg>;
}

export function ProcessActivity({jobStartedAt, currentStep, compact=false, stale=false, showTimerControl=false}:{
  jobStartedAt?: string | null; currentStep?: string | null; compact?: boolean; stale?: boolean; showTimerControl?: boolean;
}) {
  const mode=useTimerMode();
  const [now,setNow]=useState(Date.now);
  useEffect(()=>{
    if(stale)return;
    const timer=window.setInterval(()=>setNow(Date.now()),1000);
    return ()=>window.clearInterval(timer);
  },[stale]);
  const clock=stale?"—":elapsedClock(jobStartedAt,now);
  const dial=stale?null:elapsedDial(jobStartedAt,now);
  const hours=dial?Math.floor(Math.max(0,now-Date.parse(jobStartedAt!))/3600000):0;
  return <div style={{minWidth:0,minHeight:compact?0:44}}>
    <div style={{display:"flex",alignItems:"center",justifyContent:"space-between",gap:12,flexWrap:"wrap"}}>
    <div role="status" aria-label={stale?"Last known build state, connection unavailable":"Build active, completion unknown"} style={{display:"flex",alignItems:"center",gap:compact?4:6,color:stale?"var(--text-secondary)":"var(--accent-blue)",minHeight:18,flexWrap:"wrap"}}>
      <style>{`@keyframes bv-signal { 0%,100% { opacity:.22 } 50% {opacity:1} } @media (prefers-reduced-motion: reduce) { .bv-signal {animation:none!important;opacity:1} }`}</style>
      <span aria-hidden="true" style={{display:"inline-flex",gap:compact?4:6,alignItems:"center"}}>{[0,1,2,3,4,5,6,7].map(i=><span key={i} className="bv-signal" style={{width:compact?5:7,height:compact?5:7,borderRadius:2,background:"currentColor",animation:stale?"none":"bv-signal 1.6s ease-in-out infinite",animationDelay:`${i*.14}s`,opacity:stale ? .3 : undefined}}/>)}</span>
      <span style={{fontSize:compact?10:11,letterSpacing:compact ? .3 : 1}}>{stale?"LAST KNOWN":"PROCESS ACTIVE"}</span>
    </div>
    <div style={{display:"flex",alignItems:compact?"center":"flex-end",flexDirection:compact?"row":"column",gap:4,flexShrink:0,marginLeft:compact?0:"auto"}}>
      <span className="text-muted" style={{fontSize:compact?10:11,letterSpacing:.5}}>BUILD TIME</span>
      <span role="timer" aria-live="off" aria-label={"Elapsed build time: "+clock} title={"Elapsed build time: "+clock} style={{display:"inline-flex",alignItems:"center",justifyContent:"center",gap:7,minHeight:compact?36:78,color:stale?"var(--text-secondary)":"var(--text-primary)"}}>
        {mode!=="digital"&&dial&&<Stopwatch dial={dial} hours={hours} size={compact?33:mode==="analog"?74:48}/>}
        {(mode!=="analog"||!dial)&&<span data-testid="digital-timer" style={{fontSize:compact?17:28,fontWeight:700,lineHeight:1.15,fontVariantNumeric:"tabular-nums",whiteSpace:"nowrap"}}>{clock}</span>}
      </span>
      {showTimerControl&&<TimerModeControl/>}
    </div>
    </div>
    {!compact&&<div className="text-muted" style={{fontSize:11,marginTop:6,display:"flex",gap:8,justifyContent:"space-between"}}><span title={currentStep||undefined} style={{overflow:"hidden",textOverflow:"ellipsis",whiteSpace:"nowrap"}}>{stale?"Build status unavailable":currentStep||"Build active · waiting for step details"}</span></div>}
  </div>;
}
