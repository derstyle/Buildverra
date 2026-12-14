# Build Buildverra Developer Preview 0.0.1 from the HomeRun 0.9.1 foundation.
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
cfg["version"] = "0.0.1"
cfg["identifier"] = "com.dampfradlabs.buildverra"
cfg["bundle"]["copyright"] = "Copyright 2026 HomeRun contributors; Buildverra modifications by dampfrad-LABS"
cfg["bundle"]["publisher"] = "dampfrad-LABS"
cfg_path.write_text(json.dumps(cfg, indent=2) + "\n", encoding="utf-8")
# Product-facing About version is the preview version; inherited engine stays 0.9.1.
p = root / "apps/desktop/src-tauri/src/lib.rs"
s = p.read_text(encoding="utf-8").replace('version: Some(env!("CARGO_PKG_VERSION").into()),', 'version: Some("0.0.1 (Developer Preview)".into()),')
s = s.replace('"com.buildverra.app"', '"com.dampfradlabs.buildverra"')
p.write_text(s, encoding="utf-8")
# Do not request an authorization through the upstream application's OAuth identity.
p = root / "crates/daemon/src/auth/mod.rs"
s = p.read_text(encoding="utf-8")
s, n = re.subn(r'const GITHUB_CLIENT_ID: &str = "[^"]+";', 'fn github_client_id() -> Result<String> {\n    std::env::var("BUILDVERRA_GITHUB_CLIENT_ID").ok().filter(|v| !v.trim().is_empty()).ok_or_else(|| anyhow!("Buildverra GitHub OAuth client ID is not configured"))\n}', s)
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
        $logo = Join-Path $root 'docs/brand.svg'
        $svg = (Get-Content -Raw -LiteralPath $logo).Replace('viewBox="0 0 64 64"', 'width="512" height="512" viewBox="0 0 64 64"')
        $iconInput = Join-Path (Get-Location).Path 'buildverra-icon.svg'
        [IO.File]::WriteAllText($iconInput, $svg)
        Invoke-Checked npm.cmd @('run','tauri','--','icon',$iconInput)
        Copy-Item 'src-tauri/icons/128x128.png' 'public/icon.png' -Force
        Copy-Item $iconInput 'public/buildverra.svg' -Force
        $html = Get-Content -Raw 'index.html'
        [IO.File]::WriteAllText((Join-Path (Get-Location).Path 'index.html'), $html.Replace('/vite.svg','/buildverra.svg'))
        Add-Type -AssemblyName System.Drawing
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
    if ($msis.Count -ne 1 -or $msis[0].Name -notlike 'Buildverra_0.0.1*') { throw 'Expected exactly one branded Buildverra 0.0.1 MSI.' }
    $out = Join-Path $root 'buildverra-foundation-output'
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    Copy-Item $msis[0].FullName $out -Force
    Copy-Item 'target/release/buildverra.exe','target/release/buildverrad.exe','LICENSE' $out -Force
    Get-ChildItem -LiteralPath $out -File | Where-Object Name -ne 'SHA256SUMS.txt' | ForEach-Object {
        "$((Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
    } | Set-Content -Encoding ascii (Join-Path $out 'SHA256SUMS.txt')
    Write-Host "Foundation artifacts: $out"
} finally { Pop-Location }
