import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { LogEntry, RunnerInfo } from "../api/types";

export function canInstallUpdate(runners: RunnerInfo[], connectionError: string | null): boolean {
  return !connectionError && runners.every(r=>!r.current_job && !r.container_id && (r.state==="offline" && r.pid==null || r.state==="online" && r.config.mode==="app" && r.pid!=null));
}

export type LocalArtifact = { run_id: string; attempt: string; name: string; bytes: number; path: string };

export function useLocalJobArtifacts() {
  const [files, setFiles] = useState<LocalArtifact[]>([]);
  useEffect(() => {
    let alive = true;
    const refresh = () => invoke<LocalArtifact[]>("local_artifacts")
      .then(data => { if (alive) setFiles(data); })
      .catch(() => { /* Preserve known artifacts during temporary archive errors. */ });
    void refresh();
    const timer = window.setInterval(refresh, 4000);
    return () => { alive = false; window.clearInterval(timer); };
  }, []);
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

export function jobArtifactMatches(file: LocalArtifact, runUrl: string | null | undefined, jobName: string): boolean {
  const match = runUrl?.match(/^https:\/\/github\.com\/derstyle\/Buildverra-Lab\/actions\/runs\/(\d+)(?:\/|$)/i);
  if (!match || file.run_id !== match[1]) return false;
  const filename = file.path.split(/[\\/]/).pop();
  const version = /^self_build_(\d{3,8})$/.exec(jobName);
  return version ? filename === "Buildverra_0.0." + Number(version[1]) + "_x64_en-US.msi"
    : jobName === "package" && filename === "Buildverra-Artifact-Inspector-0.1.0.pyz";
}
export function isInstalledMsi(file: LocalArtifact, installedVersion: string | null): boolean {
  const match = /^Buildverra_(\d+\.\d+\.\d+)_x64_en-US\.msi$/.exec(file.path.split(/[\\/]/).pop() || "");
  return !!match && match[1] === installedVersion;
}

export function JobArtifactActions({ files, runUrl, succeeded, jobName, allowInstall, hideInstalled = false }: {
  files: LocalArtifact[]; runUrl?: string | null; succeeded: boolean; jobName: string; allowInstall: boolean; hideInstalled?: boolean;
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
  const items = succeeded ? files.filter(f => jobArtifactMatches(f, runUrl, jobName) && !(hideInstalled && isInstalledMsi(f, installedVersion))) : [];
  if (!items.length) return null;
  return <LocalArtifactActions files={items} allowInstall={allowInstall} />;
}

export function LocalArtifactActions({ files: items, allowInstall }: { files: LocalArtifact[]; allowInstall: boolean }) {
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  async function act(file: LocalArtifact, install: boolean) {
    if (busy) return;
    setBusy(true); setError(""); setNotice(install?"Checking installer and idle runners…":"");
    try {
      await invoke(install ? "install_job_msi" : "open_job_artifact_folder", {
        run: Number(file.run_id), attempt: Number(file.attempt), filename: file.path.split(/[\\/]/).pop()
      });
      if (install) setNotice("Update handoff started. Buildverra will close and reopen after successful installation.");
    } catch (e) { setNotice(""); setError(String(e)); }
    finally { setBusy(false); }
  }
  return <div onClick={e=>e.stopPropagation()} style={{padding:"8px 12px 10px 38px",background:"var(--bg-secondary)",borderTop:"1px solid var(--border)"}}>
    {items.map(f => <div key={f.path} style={{display:"flex",alignItems:"center",gap:10,flexWrap:"wrap",padding:"4px 0"}}>
      <div style={{flex:"1 1 270px",minWidth:0}}>
        <div style={{fontWeight:600,fontSize:12}}>{f.path.split(/[\\/]/).pop()} <span className="text-muted">· attempt {f.attempt} · {(f.bytes/1048576).toFixed(2)} MB{f.path.endsWith(".msi") ? " · unsigned preview" : ""}</span></div>
        <div className="text-muted" title={f.path} style={{fontSize:11,overflowWrap:"anywhere",userSelect:"text"}}>{f.path}</div>
      </div>
      <button className="btn btn-secondary" disabled={busy} onClick={()=>void navigator.clipboard.writeText(f.path).then(()=>setNotice("Installer path copied.")).catch(e=>setError(String(e)))}>Copy path</button>
      <button className="btn btn-secondary" disabled={busy} onClick={()=>void act(f,false)}>Open folder</button>
      {f.path.endsWith(".msi") && <button className="btn btn-primary" title={allowInstall?"Install verified local MSI. Idle app runners stop automatically; active jobs block the update. Windows security prompts remain.":"Finish active jobs or resolve runner/connection state before updating."} disabled={busy||!allowInstall} onClick={()=>void act(f,true)}>{busy?"Preparing…":allowInstall?"Install now":"Update unavailable"}</button>}
    </div>)}
    {notice && <div role="status" className="text-muted" style={{fontSize:12}}>{notice}</div>}
    {error && <div role="alert" style={{color:"var(--accent-red)",fontSize:12}}>{error}</div>}
  </div>;
}
