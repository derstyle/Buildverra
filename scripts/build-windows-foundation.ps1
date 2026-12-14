# Build the existing HomeRun foundation, not the unrecovered Buildverra 0.01 patch.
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
foreach ($tool in @('cargo','rustc','node','npm.cmd')) {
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
    Invoke-Checked cargo @('test','--workspace','--locked')
    Invoke-Checked cargo @('build','--release','--locked','-p','homerund','-p','homerun')
    $sidecar = Join-Path $root 'apps/desktop/src-tauri/binaries'
    New-Item -ItemType Directory -Force -Path $sidecar | Out-Null
    Copy-Item 'target/release/homerund.exe' (Join-Path $sidecar 'homerund-x86_64-pc-windows-msvc.exe') -Force
    Push-Location (Join-Path $root 'apps/desktop')
    try {
        Invoke-Checked npm.cmd @('ci')
        Invoke-Checked npm.cmd @('run','test')
        Invoke-Checked npm.cmd @('run','tauri','--','build','--bundles','msi')
    } finally { Pop-Location }
    $msiRoot = Join-Path $root 'apps/desktop/src-tauri/target/release/bundle/msi'
    $msis = @(Get-ChildItem -LiteralPath $msiRoot -Filter '*.msi' -File)
    if ($msis.Count -ne 1) { throw 'Expected exactly one MSI in a clean checkout.' }
    $out = Join-Path $root 'buildverra-foundation-output'
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    Copy-Item $msis[0].FullName $out -Force
    Copy-Item 'target/release/homerun.exe','target/release/homerund.exe','LICENSE' $out -Force
    Get-ChildItem -LiteralPath $out -File | Where-Object Name -ne 'SHA256SUMS.txt' | ForEach-Object {
        "$((Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
    } | Set-Content -Encoding ascii (Join-Path $out 'SHA256SUMS.txt')
    Write-Host "Foundation artifacts: $out"
} finally { Pop-Location }
