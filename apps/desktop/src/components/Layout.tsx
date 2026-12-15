import { ThermalProvider } from "./ThermalMonitor";
import { useState, useEffect, useCallback } from "react";
import { Outlet, useNavigate } from "react-router-dom";
import { listen } from "@tauri-apps/api/event";
import { Sidebar } from "./Sidebar";
import { api } from "../api/commands";
import { useRunners } from "../hooks/useRunners";
import { useTrayIcon } from "../hooks/useTrayIcon";
import { useNotifications } from "../hooks/useNotifications";
import type { Preferences } from "../api/types";

const SIDEBAR_COLLAPSE_WIDTH = 900;

export function Layout() {
  const navigate = useNavigate();
  const [sidebarCollapsed, setSidebarCollapsed] = useState(
    () => window.innerWidth < SIDEBAR_COLLAPSE_WIDTH,
  );
  const [daemonConnected, setDaemonConnected] = useState(true);
  const [connectionIssue, setConnectionIssue] = useState("");
  const [startError, setStartError] = useState("");
  const [starting, setStarting] = useState(false);
  const runnersHook = useRunners();
  const [notifPrefs, setNotifPrefs] = useState<Preferences | null>(null);
  useTrayIcon(runnersHook.runners, daemonConnected);
  useNotifications(runnersHook.runners, notifPrefs);

  useEffect(() => {
    api
      .getPreferences()
      .then(setNotifPrefs)
      .catch(() => {});
    const interval = setInterval(() => {
      api
        .getPreferences()
        .then(setNotifPrefs)
        .catch(() => {});
    }, 2000);
    return () => clearInterval(interval);
  }, []);

  const handleStartDaemon = useCallback(async () => {
    setStarting(true); setStartError("");
    try {
      await api.startDaemon();
      for (let i = 0; i < 10; i++) {
        await new Promise((r) => setTimeout(r, 500));
        try {
          if (await api.healthCheck()) {
            setDaemonConnected(true);
            break;
          }
        } catch {
          /* keep polling */
        }
      }
    } catch (err) {
      setStartError(String(err));
    } finally {
      setStarting(false);
    }
  }, []);

  useEffect(() => {
    const unlisten = listen<string>("navigate", (event) => {
      navigate(event.payload);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [navigate]);

  useEffect(() => {
    const onResize = () => {
      setSidebarCollapsed(window.innerWidth < SIDEBAR_COLLAPSE_WIDTH);
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  useEffect(() => {
    let cancelled = false;
    let inFlight = false;
    let failures = 0;
    async function check() {
      if (inFlight) return;
      inFlight = true;
      try {
        const ok = await api.healthCheck();
        if (!ok) throw new Error("Health check returned false");
        if (!cancelled) { failures = 0; setDaemonConnected(true); setConnectionIssue(""); setStartError(""); }
      } catch (e) {
        if (!cancelled) {
          failures++;
          setConnectionIssue(String(e));
          if (failures >= 2) setDaemonConnected(false);
        }
      } finally { inFlight = false; }
    }
    void check();
    const timer = setInterval(check, 10000);
    return () => { cancelled = true; clearInterval(timer); };
  }, []);

  return (
    <div className="app">
      <div className="sidebar-wrapper">
        <Sidebar collapsed={sidebarCollapsed} runners={runnersHook.runners} />
        <button
          className="sidebar-fab"
          onClick={() => setSidebarCollapsed((c) => !c)}
          title={sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}
        >
          {sidebarCollapsed ? "›" : "‹"}
        </button>
      </div>
      <main className="main-content">
        {connectionIssue && (
          <div role="status" style={{margin:"8px 24px 0",padding:"6px 10px",display:"flex",alignItems:"center",gap:10,flexWrap:"wrap",fontSize:12,border:"1px solid "+(daemonConnected?"var(--accent-yellow)":"var(--accent-red)"),borderRadius:6}}>
            <span style={{color:daemonConnected?"var(--accent-yellow)":"var(--accent-red)"}}>{daemonConnected?"Daemon response delayed":"Daemon connection unavailable"} · Retrying</span>
            <details style={{flex:1,minWidth:100}}><summary style={{cursor:"pointer"}}>Diagnostics</summary><div style={{overflowWrap:"anywhere"}}>{connectionIssue}{startError&&" · "+startError}</div><div>Build state may be stale. Check the job before restarting the daemon.</div></details>
            {!daemonConnected && <><button className="btn btn-secondary" disabled={starting} onClick={()=>void handleStartDaemon()}>{starting?"Connecting…":"Reconnect / start daemon"}</button><button className="btn btn-secondary" onClick={()=>navigate("/daemon")}>Diagnostics</button></>}
          </div>
        )}
        <ThermalProvider><Outlet context={{ ...runnersHook, daemonStarting: starting, handleStartDaemon }} /></ThermalProvider>
      </main>
    </div>
  );
}
