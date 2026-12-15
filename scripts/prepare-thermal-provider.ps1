# Reproducible, unmodified upstream provider for Windows MSI resources.
[CmdletBinding()]
param([string]$Destination = (Join-Path $PSScriptRoot '../apps/desktop/src-tauri/resources/thermal'))
$ErrorActionPreference = 'Stop'
$version = '0.9.6'
$hash = '086d9f1b5a99e643edc2cfaaac16051685b551e4c5ac0b32a57c58c0e529c001'
$base = 'https://github.com/LibreHardwareMonitor/LibreHardwareMonitor'
$zip = Join-Path ([IO.Path]::GetTempPath()) ("bv-lhm-"+[guid]::NewGuid()+".zip")
try {
    Invoke-WebRequest -Uri "$base/releases/download/v$version/LibreHardwareMonitor.zip" -OutFile $zip
    if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant() -ne $hash) { throw 'LibreHardwareMonitor upstream checksum mismatch.' }
    New-Item -ItemType Directory -Force -Path $Destination | Out-Null
    Expand-Archive -LiteralPath $zip -DestinationPath $Destination -Force
    if (-not (Test-Path -LiteralPath (Join-Path $Destination 'LibreHardwareMonitor.exe') -PathType Leaf)) { throw 'Unexpected provider archive layout.' }
    Copy-Item (Join-Path $PSScriptRoot '../third-party/LibreHardwareMonitor/LICENSE'),(Join-Path $PSScriptRoot '../third-party/LibreHardwareMonitor/THIRD-PARTY-NOTICES.txt'),(Join-Path $PSScriptRoot '../third-party/LibreHardwareMonitor/SOURCE.txt') -Destination $Destination -Force
    Write-Host "LibreHardwareMonitor $version staged. No provider or driver executed on build machine."
} finally { Remove-Item -LiteralPath $zip -Force -ErrorAction SilentlyContinue }
