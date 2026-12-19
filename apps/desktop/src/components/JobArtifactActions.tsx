import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { LogEntry, RunnerInfo, JobHistoryEntry } from "../api/types";

export function canInstallUpdate(runners: RunnerInfo[], connectionError: string | null): boolean {
  return !connectionError && runners.every(r=>!r.current_job && !r.container_id && (r.state==="offline" && r.pid==null || r.state==="online" && r.config.mode==="app" && r.pid!=null));
}

export type LocalArtifact = { run_id: string; attempt: string; name: string; bytes: number; path: string; owner?: string; repo?: string; job_name?: string; version?: string; review_only?: boolean; local_preview_install?: boolean; package_kind?: 'msi'|'zip'|'source' };

export function useLocalJobArtifacts(owner?:string, repo?:string, legacyBuildverra=false,refreshVersion=0) {
  const [files, setFiles] = useState<LocalArtifact[]>([]);
  useEffect(()=>{setFiles([]);},[owner,repo,legacyBuildverra]);
  useEffect(() => {
    let alive = true;
    const refresh = () => (legacyBuildverra ? invoke<LocalArtifact[]>("local_artifacts") : owner&&repo ? invoke<LocalArtifact[]>("repository_artifacts",{owner,repo}) : Promise.resolve([]))
      .then(data => { if (alive) setFiles(data); })
      .catch(() => { /* Preserve known artifacts during temporary archive errors. */ });
    void refresh();
    const timer = window.setInterval(refresh, 4000);
    return () => { alive = false; window.clearInterval(timer); };
  }, [owner,repo,legacyBuildverra,refreshVersion]);
  return files;
}

// Only collapse duplicate runner lifecycle messages, not compiler output.
// The raw log and GitHub job history remain unchanged.
export function distinctRunnerLogs(entries: LogEntry[]): LogEntry[] {
  const seen = new Map<string, number>();
  return entries.filter(entry => {
    if (!/^(?:Current runner version:|\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}Z: (?:Listening for Jobs|Running job:|Job .* completed with result:))/.test(entry.line)) return true;
    const at = Date.parse(entry.timestamp);
    if (!Number.isFinite(at)) return true;
    const key = entry.runner_id + "|" + entry.line;
    const previous = seen.get(key);
    if (previous !== undefined && Math.abs(at - previous) <= 5000) return false;
    seen.set(key, at);
    return true;
  });
}

export function jobArtifactMatches(file: LocalArtifact, runUrl: string | null | undefined, jobName: string, executionRepo?:string): boolean {
  if(executionRepo&&file.owner&&file.repo){
    const match=runUrl?.match(/^https:\/\/github\.com\/([^/]+)\/([^/]+)\/actions\/runs\/(\d+)(?:\/|$)/i);
    return !!match && file.job_name===jobName && (match[1]+"/"+match[2]).toLowerCase()===executionRepo.toLowerCase() && match[3]===file.run_id;
  }
  if(file.owner && file.repo){
    const match=runUrl?.match(/^https:\/\/github\.com\/([^/]+)\/([^/]+)\/actions\/runs\/(\d+)(?:\/|$)/i);
    return !!match && match[1].toLowerCase()===file.owner.toLowerCase() && match[2].toLowerCase()===file.repo.toLowerCase() && match[3]===file.run_id && file.job_name===jobName;
  }
  const match = runUrl?.match(/^https:\/\/github\.com\/derstyle\/Buildverra-Lab\/actions\/runs\/(\d+)(?:\/|$)/i);
  if (!match || file.run_id !== match[1]) return false;
  const filename = file.path.split(/[\\/]/).pop();
  const version = /^self_build_(\d{3,8})$/.exec(jobName);
  return version ? filename === "Buildverra_0.0." + Number(version[1]) + "_x64_en-US.msi"
    : jobName === "package" && filename === "Buildverra-Artifact-Inspector-0.1.0.pyz";
}
export function hasSuccessfulArtifactJob(file:LocalArtifact,history:JobHistoryEntry[],executionRepo:string|undefined,runnerName:string):boolean{
  return history.some(entry=>jobArtifactMatches(file,entry.run_url,entry.job_name,executionRepo) &&
    (entry.latest_attempt ? entry.latest_attempt.succeeded && String(entry.latest_attempt.attempt)===file.attempt && entry.latest_attempt.runner_name===runnerName : entry.succeeded && file.attempt==="1"));
}
export function isInstalledMsi(file: LocalArtifact, installedVersion: string | null): boolean {
  const match = /^Buildverra_(\d+\.\d+\.\d+)_x64_en-US\.msi$/.exec(file.path.split(/[\\/]/).pop() || "");
  return !!match && match[1] === installedVersion;
}

export function JobArtifactActions({ files, runUrl, succeeded, jobName, allowInstall, hideInstalled = false, executionRepo, runnerId, canInstallFile }: {
  files: LocalArtifact[]; runUrl?: string | null; succeeded: boolean; jobName: string; allowInstall: boolean; hideInstalled?: boolean; executionRepo?:string; runnerId?:string; canInstallFile?:(file:LocalArtifact)=>boolean;
}) {
  const [installedVersion, setInstalledVersion] = useState<string | null>(null);
  useEffect(() => {
    if (!hideInstalled) return;
    let alive = true;
    void import("@tauri-apps/api/app").then(({getVersion}) => getVersion()).then(version => {
      if (alive) setInstalledVersion(version);
    }).catch(() => { /* Unknown installed version: keep the installer visible. */ });
    return () => { alive = false; };
  }, [hideInstalled]);
  const items = succeeded ? files.filter(f => jobArtifactMatches(f, runUrl, jobName,executionRepo) && !(hideInstalled && isInstalledMsi(f, installedVersion))) : [];
  if (!items.length) return null;
  return <LocalArtifactActions files={items} allowInstall={allowInstall} runnerId={runnerId} canInstallFile={canInstallFile} />;
}

export function artifactInstallKind(file:LocalArtifact):"self"|"msi"|"preview"|"held"|"none" {
  if(file.package_kind==="source")return "none";
  if(file.local_preview_install && file.package_kind==="zip" && file.owner && file.repo)return "preview";
  if(file.path.toLowerCase().endsWith(".msi"))return file.review_only?"held":file.repo?"msi":"self";
  return "none";
}
export function canInstallProject(runners:RunnerInfo[], runnerId:string, connectionError:string|null):boolean {
  const selected=runners.find(r=>r.config.id===runnerId);
  return !connectionError && !!selected && ["online","offline"].includes(selected.state) &&
    runners.every(r=>!r.current_job && (["online","offline"].includes(r.state) || r.pid==null));
}
export function LocalArtifactActions({ files: items, allowInstall, runnerId, canInstallFile }: { files: LocalArtifact[]; allowInstall: boolean; runnerId?:string;canInstallFile?:(file:LocalArtifact)=>boolean }) {
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  async function act(file: LocalArtifact, install: boolean) {
    if (busy) return;
    const kind=artifactInstallKind(file);
    if(install && (!allowInstall || (canInstallFile&&!canInstallFile(file)) || kind==="held" || kind==="none" || (file.repo&&!runnerId))) return;
    if(install && kind==="preview" && !window.confirm("Install "+file.repo+" "+file.version+" on this computer? This is a verified local developer preview, not a signed production release. The product installer updates its existing installation and checks for active render jobs. Continue?"))return;
    if(install && kind==="msi" && !window.confirm("Install "+file.repo+" "+(file.version||"")+" using Windows Installer? The package and signature will be verified."))return;
    setBusy(true); setError(""); setNotice(install?"Checking package and runner…":"");
    try {
      const args={run:Number(file.run_id),attempt:Number(file.attempt),filename:file.path.split(/[\\/]/).pop()};
      if(file.owner && file.repo) {
        const scope={...args,owner:file.owner,repo:file.repo,jobName:file.job_name};
        if(!install)await invoke("open_repository_artifact_folder",scope);
        else if(kind==="preview")await invoke("install_renderfarm_preview",{...scope,runnerId,confirmed:true});
        else await invoke("install_repository_msi",{...scope,runnerId});
      }else await invoke(install?"install_job_msi":"open_job_artifact_folder",args);
      if (install) setNotice(kind==="preview"?"RenderFarm installer completed.":file.repo?"Windows Installer completed.":"Update handoff started. Buildverra will close and reopen after successful installation.");
    } catch (e) { setNotice(""); setError(String(e)); }
    finally { setBusy(false); }
  }
  return <div onClick={e=>e.stopPropagation()} style={{padding:"8px 12px 10px 38px",background:"var(--bg-secondary)",borderTop:"1px solid var(--border)"}}>
    {items.map(f => {const kind=artifactInstallKind(f);const belongs=!canInstallFile||canInstallFile(f);return <div key={f.path} style={{display:"flex",alignItems:"center",gap:10,flexWrap:"wrap",padding:"4px 0"}}>
      <div style={{flex:"1 1 270px",minWidth:0}}>
        <div style={{fontWeight:600,fontSize:13}}>{f.version ? (f.repo || "Package") + " " + f.version : f.path.split(/[\\/]/).pop()} <span className="text-muted">· {(f.bytes/1048576).toFixed(2)} MB</span></div>
        <div className="text-muted" style={{fontSize:11}}>{f.version && f.path.split(/[\\/]/).pop() + " · "}Run {f.run_id} · attempt {f.attempt}{kind==="preview"?" · local test only":f.package_kind==="source"?" · source archive":f.review_only ? " · private review only" : !f.repo && f.path.endsWith(".msi") ? " · unsigned preview" : ""}</div>
        {kind==="preview"?<div style={{fontSize:12,color:"var(--accent-yellow)",marginTop:5}}>Local developer preview · installation uses the product's own updater. Not approved for production distribution.</div>:f.package_kind==="source"?<div className="text-muted" style={{fontSize:12}}>Source archive · not an installer.</div>:f.review_only&&<div style={{fontSize:12,color:"var(--accent-yellow)",marginTop:5}}>Release hold — not approved for installation or distribution. Check package review and signature status.</div>}
        <div className="text-muted" title={f.path} style={{fontSize:11,overflowWrap:"anywhere",userSelect:"text"}}>{f.path}</div>
      </div>
      <button className="btn btn-secondary" disabled={busy} onClick={()=>void navigator.clipboard.writeText(f.path).then(()=>setNotice("Installer path copied.")).catch(e=>setError(String(e)))}>Copy path</button>
      <button className="btn btn-secondary" disabled={busy} onClick={()=>void act(f,false)}>Open folder</button>
      {kind!=="none" && <button className="btn btn-primary" title={kind==="held"?"Private review package: release approval and trusted signature are required.":!belongs?"No matching successful job attempt on this runner.":!allowInstall?"Finish active jobs or resolve runner/connection state before installing.":kind==="preview"?"Install verified local preview through the product updater.":kind==="msi"?"Install approved MSI with checksum and Windows signature validation.":"Install verified local MSI. Idle app runners stop automatically; active jobs block the update."} disabled={busy||!allowInstall||!belongs||kind==="held"||!!f.repo&&!runnerId} onClick={()=>void act(f,true)}>{kind==="held"?"Release hold":busy?"Preparing…":allowInstall&&belongs?"Install now":"Install unavailable"}</button>}
    </div>})}
    {notice && <div role="status" className="text-muted" style={{fontSize:12}}>{notice}</div>}
    {error && <div role="alert" style={{color:"var(--accent-red)",fontSize:12}}>{error}</div>}
  </div>;
}
