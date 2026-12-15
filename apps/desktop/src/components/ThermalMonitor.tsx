import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";

type Kind = "CPU" | "GPU" | "SSD / drive";
type Sensor = {kind: Kind; name: string; celsius: number; source: string; measuredAt?: number};
type Diagnostic = {state:string;directories?:string[];latest_log?:string|null;age_seconds?:number|null};
type Sample = {sensors: Sensor[]; error: string; sampledAt: number | null; diagnostic?:Diagnostic};
const logKey="bv-thermal-log-dir";
function logDirectory(){try{return localStorage.getItem(logKey)||"";}catch{return "";}}
const diagnosticLabels:Record<string,string>={not_running:"Sensor monitor is not running",no_log:"Monitor running · no accessible log found",stale_log:"Monitor log is out of date",no_valid_sample:"Log found · no valid temperature sample",readable:"Log readable · refreshing"};
const kinds: Kind[] = ["CPU","GPU","SSD / drive"];
const limits: Record<Kind,number> = {CPU:90,GPU:85,"SSD / drive":60};
const Context = createContext<Sample>({sensors:[],error:"",sampledAt:null});
// Provider labels include reference thresholds and thermal headroom, not only live readings.
function isMeasuredTemperature(name: string): boolean {
  return !/\b(distance\s+to|tj\s*max|threshold|limit|warning|critical|maximum\s+(?:temperature|operating)|minimum\s+(?:temperature|operating))\b/i.test(name);
}
export function validSensors(raw: unknown): Sensor[] {
  return Array.isArray(raw) ? raw.filter((s): s is Sensor => !!s && kinds.includes(s.kind) && typeof s.name==="string" && isMeasuredTemperature(s.name) && typeof s.source==="string" && typeof s.celsius==="number" && Number.isFinite(s.celsius) && s.celsius>0 && s.celsius<150) : [];
}
export function thermalPeak(sensors: Sensor[], kind: Kind): number | null {
  const values=sensors.filter(s=>s.kind===kind && isMeasuredTemperature(s.name)).map(s=>s.celsius);
  return values.length ? Math.max(...values) : null;
}
// Short organic-style wooden crackles: irregular, filtered transients, not a tone.
function crackle(ctx: AudioContext) {
  const rate=ctx.sampleRate;
  const buffer=ctx.createBuffer(1,Math.floor(rate*1.1),rate);
  const a=buffer.getChannelData(0);
  const pops=[0.09,0.17,0.39,0.58,0.64,0.88].map((t,i)=>({t:t+(Math.random()-.5)*.045,amp:.035+Math.random()*.065,decay:.003+Math.random()*.017,i}));
  let low=0;
  for(let i=0;i<a.length;i++){
    const t=i/rate;const noise=Math.random()*2-1;
    low+=.11*(noise-low);
    let envelope=0;
    for(const p of pops){const dt=t-p.t;if(dt>=0&&dt<.1)envelope+=p.amp*Math.min(1,dt/.0007)*Math.exp(-dt/p.decay);}
    const fade=Math.min(1,t/.04,(1.1-t)/.1);
    a[i]=fade*(low*.004+envelope*(.62*noise+.38*low));
  }
  const node=ctx.createBufferSource();node.buffer=buffer;
  const filter=ctx.createBiquadFilter();filter.type="lowpass";filter.frequency.value=3100;filter.Q.value=.4;
  node.connect(filter);filter.connect(ctx.destination);
  node.onended=()=>{node.disconnect();filter.disconnect();};node.start();
}
export function ThermalProvider({children}:{children:ReactNode}) {
  const [sample,setSample]=useState<Sample>({sensors:[],error:"",sampledAt:null});
  const [clock,setClock]=useState(Date.now);
  useEffect(()=>{const timer=window.setInterval(()=>setClock(Date.now()),1000);return()=>window.clearInterval(timer);},[]);
  const freshSample = sample.sampledAt!==null && clock-sample.sampledAt>35000 ? {...sample,sensors:[],error:"Sensor query is stale"} : {...sample,sensors:sample.sensors.filter(s=>s.measuredAt===undefined || (Number.isFinite(s.measuredAt) && clock-s.measuredAt<=35000 && s.measuredAt-clock<=5000))};
  const [audioEnabled,setAudioEnabled]=useState(false);
  const audio=useRef<AudioContext|null>(null);
  const hotCount=useRef(0);const lastWarning=useRef(0);
  useEffect(()=>{
    let alive=true;let inFlight=false;
    async function refresh(){
      if(inFlight)return;inFlight=true;
      try{const raw=await invoke<unknown>("thermal_snapshot",{logDir:logDirectory()||null});const envelope=raw&&!Array.isArray(raw)&&typeof raw==="object"?raw as {sensors?:unknown;diagnostic?:Diagnostic}:null;const sensors=validSensors(envelope?envelope.sensors:raw);if(alive)setSample({sensors,error:"",sampledAt:Date.now(),diagnostic:envelope?.diagnostic});}
      catch(e){if(alive)setSample({sensors:[],error:String(e),sampledAt:null});}
      finally{inFlight=false;}
    }
    void refresh();const timer=window.setInterval(refresh,15000);window.addEventListener("bv-thermal-refresh",refresh);
    return()=>{alive=false;window.clearInterval(timer);window.removeEventListener("bv-thermal-refresh",refresh);};
  },[]);
  useEffect(()=>{
    const hot=sample.sensors.some(s=>s.celsius>=limits[s.kind] && (s.measuredAt===undefined || Date.now()-s.measuredAt<=35000));
    hotCount.current=hot?hotCount.current+1:0;
    if(hotCount.current>=2&&audio.current?.state==="running"&&Date.now()-lastWarning.current>120000){crackle(audio.current);lastWarning.current=Date.now();}
  },[sample]);
  useEffect(()=>()=>{void audio.current?.close();},[]);
  async function enableAudio(){
    try{if(!audio.current)audio.current=new AudioContext();await audio.current.resume();setAudioEnabled(audio.current.state==="running");if(audio.current.state==="running")crackle(audio.current);}
    catch{setAudioEnabled(false);}
  }
  return <Context.Provider value={freshSample}><AudioContextState.Provider value={{audioEnabled,enableAudio}}>{children}</AudioContextState.Provider></Context.Provider>;
}
const AudioContextState=createContext<{audioEnabled:boolean;enableAudio:()=>void}>({audioEnabled:false,enableAudio:()=>{}});
export function ThermalPanel({compact=false}:{compact?:boolean}) {
  const {sensors,error,sampledAt,diagnostic}=useContext(Context);
  const [directory,setDirectory]=useState(logDirectory);
  const {audioEnabled,enableAudio}=useContext(AudioContextState);
  const [setupState,setSetupState]=useState("");
  const [setupBusy,setSetupBusy]=useState(false);
  async function setup(){setSetupBusy(true);setSetupState("");try{setSetupState(await invoke<string>("start_thermal_provider"));window.dispatchEvent(new Event("bv-thermal-refresh"));}catch(e){setSetupState(String(e));}finally{setSetupBusy(false);}}
  const measuredTimes=sensors.flatMap(s=>typeof s.measuredAt==="number"&&Number.isFinite(s.measuredAt)?[s.measuredAt]:[]);
  const measuredAt=measuredTimes.length?Math.min(...measuredTimes):null;
  const hot=sensors.some(s=>s.celsius>=limits[s.kind]);
  const values=kinds.map(kind=>({kind,value:thermalPeak(sensors,kind)}));
  const color=(kind:Kind,value:number|null)=>value===null?"var(--text-secondary)":value>=limits[kind]?"var(--accent-red)":"var(--accent-green)";
  if(compact)return <span title="Host temperatures; same PC shares sensors. Missing sensor is not zero." style={{display:"flex",gap:8,fontSize:11,color:hot?"var(--accent-red)":"var(--text-secondary)",flexWrap:"wrap"}}>{values.map(({kind,value})=><span key={kind} style={{color:color(kind,value)}}>{kind==="SSD / drive"?"Drive":kind} {value===null?"—":Math.round(value)+" °C"}</span>)}{hot&&<strong>THERMAL WARNING</strong>}</span>;
  return <section className="card" aria-label="Hardware temperatures" style={{padding:12,marginBottom:0,minHeight:140,height:"100%",boxSizing:"border-box",borderColor:hot?"var(--accent-red)":undefined}}>
    <div style={{display:"flex",alignItems:"center",justifyContent:"space-between",gap:12,flexWrap:"wrap"}}><strong>Hardware temperatures · local host</strong><button className="btn btn-secondary" onClick={()=>void enableAudio()}>{audioEnabled?"Test warning sound":"Enable warning sound"}</button></div>
    <div style={{display:"flex",gap:14,flexWrap:"wrap",margin:"8px 0"}}>{values.map(({kind,value})=><div key={kind} style={{minWidth:65}}><div className="text-muted">{kind}</div><strong style={{fontSize:19,color:color(kind,value)}}>{value===null?"—":Math.round(value)+" °C"}</strong></div>)}</div>
    {hot&&<div role="alert" style={{color:"var(--accent-red)",fontWeight:600}}>THERMAL WARNING · check cooling. Builds continue.</div>}
    {!compact && sensors.length===0 && <div style={{display:"flex",alignItems:"center",gap:10,flexWrap:"wrap",fontSize:12,marginBottom:8}}><span className="text-muted">{diagnostic?diagnosticLabels[diagnostic.state]||"Waiting for live temperatures":"Waiting for live temperatures"}</span><button className="btn btn-secondary" disabled={setupBusy} onClick={()=>{if(diagnostic&&diagnostic.state!=="not_running"){window.dispatchEvent(new Event("bv-thermal-refresh"));}else void setup();}}>{setupBusy?"Starting…":diagnostic&&diagnostic.state!=="not_running"?"Check sensors":"Start sensors"}</button></div>}
    {setupState && sensors.length===0 && <div role="status" className="text-muted" style={{fontSize:12}}>{setupState}</div>}
    {diagnostic&&sensors.length===0&&<div className="text-muted" style={{fontSize:12}}>{diagnostic.state==="no_log"?"Enable Options → Log Sensors (10s) in the running monitor. If it is installed elsewhere, select its log folder in Sensor details.":diagnostic.state==="stale_log"?"Enable logging at 10s; existing readings are too old.":diagnostic.state==="no_valid_sample"?"The file is recent but has no supported complete temperature row.":""}</div>}
    <details><summary>Sensor details</summary>{diagnostic&&sensors.length===0&&<div style={{fontSize:12,margin:"8px 0"}}>{diagnostic.latest_log&&<p style={{overflowWrap:"anywhere"}}>Latest log: {diagnostic.latest_log} · {diagnostic.age_seconds??"—"}s old</p>}<label>Sensor log folder (optional)<input className="input" style={{width:"100%"}} value={directory} onChange={e=>setDirectory(e.target.value)} placeholder="C:\\Tools\\LibreHardwareMonitor"/></label><button className="btn btn-secondary" onClick={()=>{try{localStorage.setItem(logKey,directory.trim());window.dispatchEvent(new Event("bv-thermal-refresh"));}catch{setSetupState("Could not save folder.");}}}>Save & check</button><details><summary>Locations checked</summary>{diagnostic.directories?.map(d=><div key={d} style={{overflowWrap:"anywhere"}}>{d}</div>)}</details></div>}{sensors.length>0&&values.some(v=>v.value===null)&&<p className="text-muted" style={{fontSize:12}}>Some hardware readings are not available. Dashes are not zero temperatures.</p>}{sensors.length===0&&<p className="text-muted" style={{fontSize:12}}>If LibreHardwareMonitor is already open, enable Options → Log Sensors and set Logging Interval to 10s. No web server is required. The bundled copy enables local logging when started from here.</p>}{sensors.map((s,i)=><div key={i} style={{fontSize:12}}>{s.kind} · {s.name} · {s.celsius.toFixed(1)} °C · {s.source}</div>)}<p className="text-muted">Indicative warning levels: CPU 90 °C, GPU 85 °C, drive 60 °C; device limits may differ. Sound after two hot samples, at most every two minutes. No automatic stopping. LibreHardwareMonitor 0.9.6 is included in Windows MSI builds. Start sensors once if no provider is running. Reads current local sensor CSV logs from LibreHardwareMonitor 0.9.6; older WMI providers are supported as a fallback when no fresh CSV is available. The managed copy writes local daily logs every 10 seconds; use LibreHardwareMonitor Options to disable logging if desired. No network listener, automatic driver installation or elevation. Some hardware needs the upstream driver and Windows approval.</p></details>
    <div className="text-muted" style={{fontSize:12,marginTop:8}}>{error?"Sensor query unavailable: "+error:sensors.length&&sampledAt?measuredAt!==null?"Sensor sample · "+new Date(measuredAt).toLocaleTimeString()+" · queried "+new Date(sampledAt).toLocaleTimeString():"Sensor queried · "+new Date(sampledAt).toLocaleTimeString():sampledAt?"No fresh supported readings":"Waiting for sensors"}</div>
  </section>;
}
