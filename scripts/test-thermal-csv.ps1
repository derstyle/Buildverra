$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../apps/desktop/src-tauri/src/thermal_csv.ps1')
$now = [datetime]::ParseExact('12/15/2026 20:30:00','MM/dd/yyyy HH:mm:ss',[Globalization.CultureInfo]::InvariantCulture)
$path = Join-Path ([IO.Path]::GetTempPath()) ("bv-sensor-test-"+[guid]::NewGuid()+".csv")
$headers = @(
    ',/intelcpu/0/temperature/0,/gpu-nvidia/0/temperature/0,/nvme/0/temperature/0,/intelcpu/0/load/0,/amdcpu/0/temperature/1',
    'Time,"CPU Package","GPU Core","Drive","CPU Load","CPU invalid"'
)
function Assert([bool]$Condition,[string]$Message) { if (!$Condition) { throw $Message } }
try {
    [IO.File]::WriteAllText($path,(($headers+@('12/15/2026 20:29:55,66.5,49,38,95,NaN')) -join [Environment]::NewLine)+[Environment]::NewLine)
    $v = @(Get-BvCsvSensors $path $now)
    Assert ($v.Count -eq 3) 'Expected exactly three valid temperatures, not load or NaN.'
    Assert ($v[0].measuredAt -eq ([DateTimeOffset]$now.AddSeconds(-5)).ToUnixTimeMilliseconds()) 'Sensor sample timestamp must match the CSV, not query time.'
    Assert ($v[0].kind -eq 'CPU' -and $v[0].celsius -eq 66.5 -and $v[0].name -eq 'CPU Package') 'CPU parsing failed.'
    Assert ($v[1].kind -eq 'GPU' -and $v[1].celsius -eq 49) 'GPU parsing failed.'
    Assert ($v[2].kind -eq 'SSD / drive' -and $v[2].celsius -eq 38) 'Drive parsing failed.'
    [IO.File]::AppendAllText($path,'12/15/2026 20:30:00,')
    Assert (@(Get-BvCsvSensors $path $now).Count -eq 3) 'Incomplete last write must not replace last complete sample.'
    Assert (@(Get-BvCsvSensors $path $now.AddMinutes(2)).Count -eq 0) 'Stale readings must disappear.'
    [IO.File]::WriteAllText($path,(($headers+@('12/15/2026 20:31:00,60,40,30,50,80')) -join [Environment]::NewLine)+[Environment]::NewLine)
    Assert (@(Get-BvCsvSensors $path $now).Count -eq 0) 'Future timestamps must be rejected.'
    Write-Host 'Local thermal CSV fixture tests passed.'
} finally { Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue }
