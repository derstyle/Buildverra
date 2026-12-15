# Build Buildverra Developer Preview 0.0.5 from the HomeRun 0.9.1 foundation.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:OS -ne 'Windows_NT') { throw 'Windows x64 is required.' }
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
function Invoke-Checked {
    param([string]$Tool, [string[]]$Arguments)
    & $Tool @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Tool failed with exit code $LASTEXITCODE" }
}
foreach ($tool in @('cargo','rustc','node','npm.cmd','python','git')) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        throw "Missing $tool. Install Rust stable MSVC, Node.js 22 and Visual Studio C++ Build Tools."
    }
}
$hostLine = rustc -vV | Where-Object { $_ -like 'host:*' }
if ($LASTEXITCODE -ne 0 -or $hostLine -ne 'host: x86_64-pc-windows-msvc') {
    throw 'Install and select the x86_64-pc-windows-msvc Rust toolchain.'
}
Push-Location $root
try {
# Rebrand only the checked-out application sources, not the upstream history or LICENSE.
# Keep external registry references and copyright attribution intact.
$branding = @'
import json, pathlib, re, subprocess
root = pathlib.Path.cwd()
tracked = subprocess.check_output(["git", "ls-files", "-z"]).decode("utf-8").split("\0")
def eligible(p):
    return p in ("Cargo.toml", "Cargo.lock") or p.startswith(("crates/", "apps/desktop/"))
def rename(s):
    return s.replace("HOMERUN", "BUILDVERRA").replace("HomeRun", "Buildverra").replace("homerun", "buildverra")
for name in tracked:
    if not name or not eligible(name):
        continue
    p = root / name
    if not p.is_file() or p.name.lower().startswith(("license", "notice", "copying")):
        continue
    if p.suffix.lower() not in {".rs", ".toml", ".lock", ".json", ".ts", ".tsx", ".js", ".jsx", ".html", ".css", ".svg", ".yml", ".yaml", ".sh", ".ps1", ".txt", ".md"}:
        continue
    try:
        s = p.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        continue
    # Preserve third-party image registries and legal attribution.
    saved = []
    def preserve(m):
        saved.append(m.group(0))
        return f"__BV_PRESERVE_{len(saved)-1}__"
    s = re.sub(r'(?:ghcr\.io|docker\.io)/[A-Za-z0-9_./:\-]+|(?:©|Copyright)[^\r\n"<>]*HomeRun[^\r\n"<>]*', preserve, s)
    s = re.sub(r'https://github\.com/aGallea/homerun(?=[/"\s]|$)', 'https://github.com/derstyle/Buildverra', s)
    s = rename(s)
    for i, original in enumerate(saved):
        s = s.replace(f"__BV_PRESERVE_{i}__", original)
    p.write_text(s, encoding="utf-8")
# Rename any tracked app files with old brand in their basename, including assets.
for name in tracked:
    if name and eligible(name):
        p = root / name
        new = p.with_name(rename(p.name))
        if p.is_file() and p != new:
            if new.exists():
                raise RuntimeError(f"Branding collision: {new}")
            p.rename(new)
cfg_path = root / "apps/desktop/src-tauri/tauri.conf.json"
cfg = json.loads(cfg_path.read_text(encoding="utf-8"))
cfg["productName"] = "Buildverra"
cfg["version"] = "0.0.5"
cfg["identifier"] = "com.dampfradlabs.buildverra"
cfg["bundle"]["copyright"] = "Copyright 2026 HomeRun contributors; Buildverra modifications by dampfrad-LABS"
cfg["bundle"]["publisher"] = "dampfrad-LABS"
cfg_path.write_text(json.dumps(cfg, indent=2) + "\n", encoding="utf-8")
# Product-facing About version is the preview version; inherited engine stays 0.9.1.
p = root / "apps/desktop/src-tauri/src/lib.rs"
s = p.read_text(encoding="utf-8").replace('version: Some(env!("CARGO_PKG_VERSION").into()),', 'version: Some("0.0.5 (Developer Preview)".into()),')
s = s.replace('"com.buildverra.app"', '"com.dampfradlabs.buildverra"')
p.write_text(s, encoding="utf-8")
# Use the registered Buildverra public OAuth client ID; no client secret is embedded.
p = root / "crates/daemon/src/auth/mod.rs"
s = p.read_text(encoding="utf-8")
s, n = re.subn(r'const GITHUB_CLIENT_ID: &str = "[^"]+";', 'fn github_client_id() -> Result<String> {\n    Ok(std::env::var("BUILDVERRA_GITHUB_CLIENT_ID").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| "Ov23liqZPwoQWfjatcxq".to_string()))\n}', s)
if n != 1 or s.count('("client_id", GITHUB_CLIENT_ID)') != 2:
    raise RuntimeError("OAuth source changed; review before packaging")
s = s.replace('("client_id", GITHUB_CLIENT_ID)', '("client_id", github_client_id()?.as_str())')
p.write_text(s, encoding="utf-8")
# The Windows daemon's pipe, config and credential service must be separate.
for file, expected in {
 "crates/daemon/src/config.rs": ".buildverra",
 "crates/daemon/src/platform/ipc.rs": "buildverra-daemon",
 "crates/tui/src/client.rs": "buildverra-daemon",
 "apps/desktop/src-tauri/src/client.rs": "buildverra-daemon",
 "crates/daemon/src/auth/mod.rs": "com.buildverra.daemon",
}.items():
    assert expected in (root/file).read_text(encoding="utf-8"), file

# CPU: convert process-tree CPU (100% per logical processor) to machine share.
p = root / "crates/daemon/src/metrics.rs"
s = p.read_text(encoding="utf-8")
old = "cpu_percent: total_cpu,"
assert s.count(old) == 1
s = s.replace(old, "cpu_percent: machine_cpu_share(total_cpu, std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)),")
anchor = "#[derive(Debug, Clone, Serialize)]\npub struct SystemMetrics"
assert anchor in s
s = s.replace(anchor, """fn machine_cpu_share(raw: f64, logical_processors: usize) -> f64 {
    (raw / logical_processors.max(1) as f64).clamp(0.0, 100.0)
}

#[cfg(test)]
#[test]
fn test_machine_cpu_share() {
    assert!((machine_cpu_share(236.2, 8) - 29.525).abs() < 0.001);
    assert_eq!(machine_cpu_share(900.0, 8), 100.0);
    assert_eq!(machine_cpu_share(0.0, 0), 0.0);
}

""" + anchor)
p.write_text(s, encoding="utf-8")
# Ignore repeated start/completion messages from a runner once already processed.
p = root / "crates/daemon/src/runner/mod.rs"
s = p.read_text(encoding="utf-8")
for map_name, key in [("manager.runners", "runner_id"), ("runners", "&rid")]:
    pattern = r'(Some\(JobEvent::Started\(job_name\)\) => \{\n)(\s*)(?=(?:\{|let work_dir))'
    # target only the branch associated with the corresponding runner map
    matches = list(re.finditer(pattern, s))
    found = [m for m in matches if f"{map_name}.write().await" in s[m.end():m.end()+260]]
    if map_name == "runners":
        found = [m for m in found if "manager.runners.write().await" not in s[m.end():m.end()+260]]
    assert len(found) == 1, (map_name, len(found))
    m = found[0]
    guard = f'if {map_name}.read().await.get({key}).is_some_and(|r| r.current_job.as_deref() == Some(job_name.as_str()) && r.job_started_at.is_some()) {{ continue; }}\n{m.group(2)}'
    s = s[:m.end()] + guard + s[m.end():]
    pattern = r'(Some\(JobEvent::Completed \{ succeeded, result \}\) => \{\n)(\s*)'
    matches = list(re.finditer(pattern, s))
    found = [m for m in matches if ("get_steps(runner_id)" if key == "runner_id" else "get_steps(&rid)") in s[m.end():m.end()+400]]
    assert len(found) == 1, (map_name, len(found))
    m = found[0]
    guard = f'if !{map_name}.read().await.get({key}).is_some_and(|r| r.current_job.is_some() && r.job_started_at.is_some()) {{ continue; }}\n{m.group(2)}'
    s = s[:m.end()] + guard + s[m.end():]
p.write_text(s, encoding="utf-8")
# Make the next action visible; use the browser for the explicit workflow dispatch.
p = root / "apps/desktop/src/pages/Repositories.tsx"
s = p.read_text(encoding="utf-8")
anchor = '      {/* Search */}'
assert s.count(anchor) == 1
s = s.replace(anchor, """      {repos.some((r) => r.full_name === "derstyle/Buildverra-Lab" && r.private) && (
        <div className="card" style={{ marginBottom: 16, padding: 16 }}>
          <strong>Build Commander · Lab</strong>
          <p className="text-muted" style={{ marginTop: 6, marginBottom: 12 }}>
            Run the manual smoke test only on an isolated Windows test machine.
            This opens GitHub; it does not dispatch a job automatically.
          </p>
          <button className="btn btn-primary" onClick={async () => {
            try {
              const { open } = await import("@tauri-apps/plugin-shell");
              await open("https://github.com/derstyle/Buildverra-Lab/actions/workflows/lab-smoke.yml");
            } catch (e) { window.alert(String(e)); }
          }}>Open test workflow ↗</button>
        </div>
      )}
""" + anchor)
p.write_text(s, encoding="utf-8")
p = root / "apps/desktop/src/pages/Dashboard.tsx"
s = p.read_text(encoding="utf-8").replace('label="Avg CPU"', 'label="Avg runner CPU (host %)"')
p.write_text(s, encoding="utf-8")
# WiX installer branding paths are relative to the Tauri project.
cfg_path = root / "apps/desktop/src-tauri/tauri.conf.json"
cfg = json.loads(cfg_path.read_text(encoding="utf-8"))
cfg["bundle"]["windows"]["wix"]["bannerPath"] = "icons/buildverra-banner.bmp"
cfg["bundle"]["windows"]["wix"]["dialogImagePath"] = "icons/buildverra-dialog.bmp"
cfg_path.write_text(json.dumps(cfg, indent=2) + "\n", encoding="utf-8")


# Resource monitor: native processes only, sampled on the local runner host.
p = root / "crates/daemon/src/metrics.rs"
s = p.read_text(encoding="utf-8")
anchor = "    /// Collect metrics for the daemon process and its child runner processes."
assert s.count(anchor) == 1
s = s.replace(anchor, """    /// Approximate machine CPU share for the union of Buildverra process trees.
    /// PID deduplication prevents the daemon's child runners from being counted twice.
    pub fn resource_cpu(&self, daemon_pid: u32, runner_pids: &[u32], total: f64) -> Option<serde_json::Value> {
        let sys = self.system.lock().unwrap();
        let mut children = std::collections::HashMap::<Pid, Vec<Pid>>::new();
        let mut queue = VecDeque::new();
        queue.push_back(Pid::from_u32(daemon_pid));
        for pid in runner_pids { queue.push_back(Pid::from_u32(*pid)); }
        for (&pid, process) in sys.processes() {
            if let Some(parent) = process.parent() {
                children.entry(parent).or_default().push(pid);
            }
            // Desktop/WebView descendants and separately launched CLI instances.
            let name = process.name().to_string_lossy().to_ascii_lowercase();
            if matches!(name.as_str(), "buildverra-app.exe" | "buildverra-app" | "buildverra.exe" | "buildverra") {
                queue.push_back(pid);
            }
        }
        let mut seen = HashSet::new();
        let mut raw = 0.0;
        while let Some(pid) = queue.pop_front() {
            if !seen.insert(pid) { continue; }
            if let Some(proc) = sys.process(pid) { raw += proc.cpu_usage() as f64; }
            if let Some(kids) = children.get(&pid) { queue.extend(kids.iter().copied()); }
        }
        let count = sys.cpus().len().max(1);
        let own = machine_cpu_share(raw, count);
        let (own, other, free) = cpu_partition(total, own)?;
        Some(serde_json::json!({
            "total_percent": total,
            "buildverra_percent": own,
            "other_percent": other,
            "free_percent": free,
            "logical_processors": count
        }))
    }

""" + anchor)
anchor = "#[derive(Debug, Clone, Serialize)]\npub struct SystemMetrics"
assert s.count(anchor) == 1
s = s.replace(anchor, """// System and process counters are sampled separately; reject substantially inconsistent samples.
fn cpu_partition(total: f64, own: f64) -> Option<(f64, f64, f64)> {
    if !total.is_finite() || !own.is_finite() || !(0.0..=100.0).contains(&total) || own < 0.0 || own > total + 5.0 {
        return None;
    }
    let own = own.min(total);
    Some((own, total - own, 100.0 - total))
}

#[cfg(test)]
#[test]
fn test_cpu_partition() {
    assert_eq!(cpu_partition(70.0, 42.0), Some((42.0, 28.0, 30.0)));
    assert_eq!(cpu_partition(20.0, 22.0), Some((20.0, 0.0, 80.0)));
    assert_eq!(cpu_partition(20.0, 35.0), None);
    assert_eq!(cpu_partition(f64::NAN, 1.0), None);
}

""" + anchor)
# Normalize the daemon's individual CPU figure to the same host basis.
s = s.replace('.map(|p| (p.cpu_usage() as f64, p.memory()))', '.map(|p| (machine_cpu_share(p.cpu_usage() as f64, sys.cpus().len().max(1)), p.memory()))')
p.write_text(s, encoding="utf-8")
p = root / "crates/daemon/src/api/metrics.rs"
s = p.read_text(encoding="utf-8")
anchor = '    Json(serde_json::json!({ "system": system, "runners": runner_metrics, "daemon": daemon }))'
assert s.count(anchor) == 1
s = s.replace(anchor, """    // Docker/VM processes cannot be attributed reliably to native runner trees.
    let resource_cpu = if runners.iter().any(|r| r.container_id.is_some()) {
        None
    } else {
        let pids: Vec<u32> = runners.iter().filter_map(|r| r.pid).collect();
        state.metrics.resource_cpu(state.daemon_pid, &pids, system.cpu_percent)
    };
    Json(serde_json::json!({ "system": system, "runners": runner_metrics, "daemon": daemon, "resource_cpu": resource_cpu }))""")
p.write_text(s, encoding="utf-8")
p = root / "apps/desktop/src-tauri/src/client.rs"
s = p.read_text(encoding="utf-8")
anchor = "    pub daemon: Option<DaemonMetrics>,"
assert s.count(anchor) == 1
s = s.replace(anchor, anchor + "\n    #[serde(default)]\n    pub resource_cpu: Option<serde_json::Value>,")
p.write_text(s, encoding="utf-8")
p = root / "apps/desktop/src/api/types.ts"
s = p.read_text(encoding="utf-8")
anchor = "  daemon?: DaemonMetrics;"
assert s.count(anchor) == 1
s = s.replace(anchor, anchor + """
  resource_cpu?: {
    total_percent: number;
    buildverra_percent: number;
    other_percent: number;
    free_percent: number;
    logical_processors: number;
  } | null;""")
p.write_text(s, encoding="utf-8")
p = root / "apps/desktop/src/pages/Dashboard.tsx"
s = p.read_text(encoding="utf-8")
anchor = "      <RunnerTable\n"
assert s.count(anchor) == 1
s = s.replace(anchor, """      <section className="card" style={{ marginBottom: 20, padding: 18 }} aria-label="CPU Resource Monitor">
        <h2 style={{ margin: "0 0 6px", fontSize: 17 }}>CPU Resource Monitor</h2>
        <p className="text-muted" style={{ marginBottom: 12, fontSize: 12 }}>
          Local machine · estimated native process attribution
        </p>
        {metrics?.resource_cpu ? (
          <>
            <div style={{ fontSize: 26, fontWeight: 700, marginBottom: 12 }}>
              {metrics.resource_cpu.total_percent.toFixed(1)}% <span className="text-muted" style={{ fontSize: 13 }}>total CPU</span>
            </div>
            <div style={{ display: "flex", height: 18, overflow: "hidden", borderRadius: 6, background: "#475569" }}>
              {[
                [metrics.resource_cpu.buildverra_percent, "#459bf5"],
                [metrics.resource_cpu.other_percent, "#e6a14b"],
                [metrics.resource_cpu.free_percent, "#475569"],
              ].map(([value, color], i) => <div key={i} style={{ width: value + "%", background: String(color) }} />)}
            </div>
            <div style={{ display: "flex", gap: 20, flexWrap: "wrap", marginTop: 12 }}>
              <span style={{ color: "#70baff" }}>Buildverra + native builds: {metrics.resource_cpu.buildverra_percent.toFixed(1)}%</span>
              <span style={{ color: "#f0b765" }}>Other apps + system: {metrics.resource_cpu.other_percent.toFixed(1)}%</span>
              <span>Free: {metrics.resource_cpu.free_percent.toFixed(1)}%</span>
            </div>
            <p className="text-muted" style={{ fontSize: 12, marginTop: 8 }}>
              {metrics.resource_cpu.logical_processors} logical processors. Other includes unattributed processes.
              {metrics.resource_cpu.free_percent < 15 ? " Low CPU headroom — additional builds may slow down." : ""}
            </p>
          </>
        ) : (
          <p className="text-muted">
            CPU split unavailable (waiting for a compatible sample or container runner active).
            {metrics?.system ? " Total CPU: " + metrics.system.cpu_percent.toFixed(1) + "%" : ""}
          </p>
        )}
      </section>

""" + anchor)
p.write_text(s, encoding="utf-8")

print("Buildverra product and runtime namespace prepared.")
'@
$branding | python -
if ($LASTEXITCODE -ne 0) { throw 'Buildverra branding preparation failed.' }
    Invoke-Checked cargo @('test','--workspace','--locked')
    Invoke-Checked cargo @('build','--release','--locked','-p','buildverrad','-p','buildverra')
    $sidecar = Join-Path $root 'apps/desktop/src-tauri/binaries'
    New-Item -ItemType Directory -Force -Path $sidecar | Out-Null
    Copy-Item 'target/release/buildverrad.exe' (Join-Path $sidecar 'buildverrad-x86_64-pc-windows-msvc.exe') -Force
    Push-Location (Join-Path $root 'apps/desktop')
    try {
        Invoke-Checked npm.cmd @('ci')
        $logo = Join-Path $root 'docs/hero.svg'
        $svg = (Get-Content -Raw -LiteralPath $logo).Replace('viewBox="0 0 512 512"', 'width="512" height="512" viewBox="0 0 512 512"')
        $iconInput = Join-Path (Get-Location).Path 'buildverra-icon.svg'
        [IO.File]::WriteAllText($iconInput, $svg)
        Invoke-Checked npm.cmd @('run','tauri','--','icon',$iconInput)
        Copy-Item 'src-tauri/icons/128x128.png' 'public/icon.png' -Force
        Copy-Item $iconInput 'public/buildverra.svg' -Force
        $html = Get-Content -Raw 'index.html'
        [IO.File]::WriteAllText((Join-Path (Get-Location).Path 'index.html'), $html.Replace('/vite.svg','/buildverra.svg'))
        Add-Type -AssemblyName System.Drawing

        # WiX artwork uses the exact website emblem, in the standard bitmap dimensions.
        $image = [System.Drawing.Image]::FromFile((Resolve-Path 'src-tauri/icons/128x128.png').Path)
        try {
            foreach ($kind in @('banner','dialog')) {
                $h = if ($kind -eq 'banner') { 58 } else { 312 }
                $bmp = [System.Drawing.Bitmap]::new(493, $h, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
                $g = [System.Drawing.Graphics]::FromImage($bmp)
                $dark = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(11,16,33))
                $blue = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(107,155,255))
                $white = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::White)
                $font = [System.Drawing.Font]::new('Segoe UI', 14, [System.Drawing.FontStyle]::Bold)
                try {
                    $g.Clear([System.Drawing.Color]::White)
                    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                    if ($kind -eq 'dialog') {
                        $g.FillRectangle($dark, 0, 0, 164, 312)
                        $g.DrawImage($image, 24, 66, 116, 116)
                        $g.DrawString('Buildverra', $font, $white, 24, 195)
                        $g.FillRectangle($blue, 24, 228, 116, 2)
                    } else {
                        $g.FillRectangle($dark, 405, 0, 88, 58)
                        $g.DrawImage($image, 422, 3, 52, 52)
                    }
                    $bmp.Save((Join-Path (Get-Location).Path "src-tauri/icons/buildverra-$kind.bmp"), [System.Drawing.Imaging.ImageFormat]::Bmp)
                } finally { $font.Dispose(); $white.Dispose(); $blue.Dispose(); $dark.Dispose(); $g.Dispose(); $bmp.Dispose() }
            }
        } finally { $image.Dispose() }

        $colors = @{ idle='SlateGray'; active='LimeGreen'; error='Crimson'; offline='DarkOrange' }
        foreach ($state in $colors.Keys) {
            $bitmap = [System.Drawing.Bitmap]::new((Resolve-Path 'src-tauri/icons/32x32.png').Path)
            $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
            $brush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromName($colors[$state]))
            try {
                $graphics.FillEllipse($brush, 23, 23, 9, 9)
                $bitmap.Save((Join-Path (Get-Location).Path "src-tauri/icons/tray/$state.png"), [System.Drawing.Imaging.ImageFormat]::Png)
            } finally { $brush.Dispose(); $graphics.Dispose(); $bitmap.Dispose() }
        }
        Get-ChildItem 'src-tauri/resources/notifications' -Filter '*.png' -File | ForEach-Object {
            Copy-Item 'src-tauri/icons/128x128.png' $_.FullName -Force
        }
        Invoke-Checked npm.cmd @('run','test')
        Invoke-Checked npm.cmd @('run','tauri','--','build','--bundles','msi')
    } finally { Pop-Location }
    $msiRoot = Join-Path $root 'apps/desktop/src-tauri/target/release/bundle/msi'
    $msis = @(Get-ChildItem -LiteralPath $msiRoot -Filter '*.msi' -File)
    if ($msis.Count -ne 1 -or $msis[0].Name -notlike 'Buildverra_0.0.5*') { throw 'Expected exactly one branded Buildverra 0.0.5 MSI.' }
    $out = Join-Path $root 'buildverra-foundation-output'
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    Copy-Item $msis[0].FullName $out -Force
    Copy-Item 'target/release/buildverra.exe','target/release/buildverrad.exe','LICENSE' $out -Force
    Get-ChildItem -LiteralPath $out -File | Where-Object Name -ne 'SHA256SUMS.txt' | ForEach-Object {
        "$((Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
    } | Set-Content -Encoding ascii (Join-Path $out 'SHA256SUMS.txt')
    Write-Host "Foundation artifacts: $out"
} finally { Pop-Location }
