# Run on Windows after successful local build and acceptance.
# Creates a DRAFT GitHub prerelease only; publishing requires explicit review.
[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$MsiPath)
$ErrorActionPreference = 'Stop'
$repo = 'derstyle/Buildverra'
$pin = 'a7684abff36de10f8ca5257ea42e3a65bec909e3'
$tag = 'v0.0.20'
$name = 'Buildverra_0.0.20_x64_en-US.msi'
$file = Get-Item -LiteralPath $MsiPath
if ($file.Name -ne $name -or $file.Length -le 0) { throw 'Choose the exact 0.0.20 MSI.' }
$manifest = Join-Path $file.DirectoryName 'SHA256SUMS.txt'
if (!(Test-Path -LiteralPath $manifest -PathType Leaf)) { throw 'Original local SHA256SUMS.txt is missing.' }
$expected = @(Get-Content -LiteralPath $manifest | Where-Object { $_ -match ('^[a-fA-F0-9]{64}\s+\*?'+[regex]::Escape($name)+'$') })
if ($expected.Count -ne 1 -or (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash -ne ($expected[0] -split '\s+')[0]) { throw 'MSI checksum mismatch.' }
if ($file.Directory.Name -notmatch '^run-(\d+)-attempt-(\d+)$') { throw 'Use the original Lab archive directory.' }
$runId = $Matches[1]; $attempt = $Matches[2]
$runJson = & gh run view $runId --repo 'derstyle/Buildverra-Lab' --attempt $attempt --json conclusion,jobs,headSha
if ($LASTEXITCODE -ne 0) { throw 'Could not verify private Lab run.' }
$run = ($runJson -join [Environment]::NewLine) | ConvertFrom-Json
if ($run.conclusion -ne 'success' -or !@($run.jobs | Where-Object { $_.name -eq 'self_build_020' -and $_.conclusion -eq 'success' }).Count) { throw 'No successful 0.0.20 job in that run.' }
$encoded = & gh api "repos/derstyle/Buildverra-Lab/contents/.github/workflows/artifact-inspector.yml?ref=$($run.headSha)" --jq '.content'
if ($LASTEXITCODE -ne 0) { throw 'Could not verify Lab source pin.' }
$yaml = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String(($encoded -join '')))
$job = [regex]::Match($yaml,'(?ms)^  self_build_020:\r?\n.*?(?=^  [A-Za-z0-9_]+:\r?$|\z)').Value
if (!$job.Contains("checkout --detach $pin")) { throw 'This run used a different 0.0.20 source pin.' }
$notes = @'
Buildverra 0.0.20 — Windows x64 developer preview.
Local builds, runner cockpit, elapsed timers and local artifact archive.
Unsigned preview: review the Windows security warning and SHA-256 manifest.
Use trusted private workflows and an isolated runner where appropriate.
Thermal readings depend on the hardware and upstream LibreHardwareMonitor provider.
Parallel runner operation and safe update handoff must be reviewed before publication.
Includes HomeRun MIT attribution and LibreHardwareMonitor upstream licenses/notices.
'@
& gh release create $tag $file.FullName $manifest --repo $repo --target $pin --title 'Buildverra 0.0.20 - Windows Developer Preview' --notes $notes --draft --prerelease
if ($LASTEXITCODE -ne 0) { throw 'Draft creation failed; existing releases are not overwritten.' }
Write-Host 'Draft staged. Review installer acceptance, redistribution notices and release notes before publishing. No public release was requested by this script.'
