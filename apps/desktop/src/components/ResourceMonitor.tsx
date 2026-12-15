import { useEffect, useState } from "react";
import type { MetricsResponse } from "../api/types";

type Split = NonNullable<MetricsResponse["resource_cpu"]>;

export function ResourceMonitor({ metrics }: { metrics: MetricsResponse | null }) {
  const [last, setLast] = useState<{ sample: Split; at: number } | null>(null);
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (metrics?.resource_cpu) setLast({ sample: metrics.resource_cpu, at: Date.now() });
  }, [metrics]);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, []);
  const live = metrics?.resource_cpu ?? null;
  const stale = !live && last && now - last.at < 12000 ? last.sample : null;
  const split = live ?? stale;
  const total = metrics?.system.cpu_percent;
  const ram = metrics?.system;
  const fmt = (v: number | undefined) => v === undefined ? "—" : v.toFixed(1) + "%";
  const parts: [number, string][] = split ? [[split.buildverra_percent, "#459bf5"], [split.other_percent, "#e6a14b"], [split.free_percent, "#475569"]] : total !== undefined ? [[Math.min(100, Math.max(0, total)), "#8793a4"]] : [];
  return <section className="card" aria-label="CPU Resource Monitor" style={{marginBottom:16,padding:16,height:186,boxSizing:"border-box",overflow:"auto"}}>
    <div style={{display:"flex",alignItems:"center",justifyContent:"space-between",gap:8}}>
      <h2 style={{fontSize:16,margin:0}}>CPU Resource Monitor</h2>
      <span className="text-muted" style={{fontSize:12,whiteSpace:"nowrap"}}>{live?"Live estimate":stale?"Last valid split":"Split pending"}</span>
    </div>
    <div style={{display:"flex",justifyContent:"space-between",alignItems:"baseline",margin:"8px 0",fontVariantNumeric:"tabular-nums",whiteSpace:"nowrap"}}>
      <strong style={{fontSize:24}}>{fmt(total)} <span className="text-muted" style={{fontSize:12}}>total CPU</span></strong>
      <span className="text-muted" style={{fontSize:12}}>RAM {ram ? (ram.memory_used_bytes/1073741824).toFixed(1)+" / "+(ram.memory_total_bytes/1073741824).toFixed(1)+" GB" : "—"}</span>
    </div>
    <div style={{display:"flex",height:14,borderRadius:5,overflow:"hidden",background:"#475569"}}>
      {parts.map(([v,c],i)=><div key={i} style={{width:v+"%",background:c,transition:"width 350ms ease"}} />)}
    </div>
    <div style={{display:"flex",gap:16,marginTop:10,whiteSpace:"nowrap",fontSize:13,fontVariantNumeric:"tabular-nums"}}>
      <span style={{color:"#70baff"}}>Buildverra: {fmt(split?.buildverra_percent)}</span>
      <span style={{color:"#f0b765"}}>Other + system: {fmt(split?.other_percent)}</span>
      <span>Free: {fmt(split?.free_percent)}</span>
    </div>
    <div className="text-muted" style={{fontSize:12,marginTop:8,height:18,whiteSpace:"nowrap",overflow:"hidden",textOverflow:"ellipsis"}}>
      {stale ? "Split is temporarily stale; total CPU is shown independently." : !live ? "Awaiting a consistent native-process sample." : live.free_percent < 15 ? "Low CPU headroom — additional builds may slow down." : live.logical_processors+" logical processors · native process attribution"}
    </div>
  </section>;
}
