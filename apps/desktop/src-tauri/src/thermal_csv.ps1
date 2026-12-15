# LibreHardwareMonitor 0.9.6 native local CSV telemetry, no HTTP server.
function Get-BvCsvSensors([string]$Path, [datetime]$Now) {
    $stream = $null; $reader = $null
    try {
        $stream = [IO.File]::Open($Path,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::ReadWrite)
        $reader = [IO.StreamReader]::new($stream,[Text.Encoding]::UTF8,$true,4096,$true)
        $header = $reader.ReadLine()
        $names = $reader.ReadLine()
        if (!$header -or !$names -or $header.Length -gt 262144) { return }
        $ids = $header.Split(',')
        $labels = $names.Split(',')
        $reader.Dispose(); $reader = $null
        # Read only the end of large daily logs; discard a possibly partial first/last row.
        $offset = [Math]::Max(0L,$stream.Length - 262144L)
        [void]$stream.Seek($offset,[IO.SeekOrigin]::Begin)
        $reader = [IO.StreamReader]::new($stream,[Text.Encoding]::UTF8,$true,4096,$true)
        if ($offset -gt 0) { [void]$reader.ReadLine() }
        $tail = $reader.ReadToEnd()
        $lines = $tail.Split([char]10)
        if ($lines.Count -lt 2) { return }
        # The logger appends a newline after every complete row.
        for ($j=$lines.Count-2; $j -ge 0; $j--) {
            $row = $lines[$j].TrimEnd([char]13).Split(',')
            if ($row.Count -ne $ids.Count) { continue }
            $stamp = [datetime]::MinValue
            $culture = [Globalization.CultureInfo]::InvariantCulture
            if (![datetime]::TryParseExact($row[0],'MM/dd/yyyy HH:mm:ss',$culture,[Globalization.DateTimeStyles]::None,[ref]$stamp)) { continue }
            $age = ($Now-$stamp).TotalSeconds
            if ($age -lt -5 -or $age -gt 35) { return }
            for ($i=1; $i -lt $ids.Count; $i++) {
                $id = $ids[$i]
                if ($id -notmatch '/temperature/\d+$') { continue }
                $kind = if ($id -match '^/(intelcpu|amdcpu|cpu)/') {'CPU'} elseif ($id -match '^/(gpu(?:-[^/]+)?|nvidiagpu|atigpu|intelgpu|amdgpu)/') {'GPU'} elseif ($id -match '^/(hdd|ssd|nvme|storage(?:-[^/]+)?)/') {'SSD / drive'} else {''}
                $value = 0.0
                if (!$kind -or ![double]::TryParse($row[$i],[Globalization.NumberStyles]::Float,$culture,[ref]$value) -or [double]::IsNaN($value) -or [double]::IsInfinity($value) -or $value -le 0 -or $value -ge 150) { continue }
                $name = if ($labels.Count -eq $ids.Count) {$labels[$i].Trim('"')} else {$id}
                @{kind=$kind;name=$name;celsius=$value;source='LibreHardwareMonitor CSV';measuredAt=([DateTimeOffset]$stamp).ToUnixTimeMilliseconds()}
            }
            return
        }
    } catch { return }
    finally { if ($reader) {$reader.Dispose()}; if ($stream) {$stream.Dispose()} }
}

function Get-BvMonitorDirectories {
    $dirs = @()
    foreach ($process in @(Get-Process -Name LibreHardwareMonitor -ErrorAction SilentlyContinue)) {
        try { if ($process.Path) { $dirs += Split-Path -Parent $process.Path } } catch {}
        # CIM sometimes exposes the path when Get-Process cannot read it.
        try {
            $p = Get-CimInstance Win32_Process -Filter ("ProcessId="+$process.Id) -ErrorAction SilentlyContinue
            if ($p.ExecutablePath) { $dirs += Split-Path -Parent $p.ExecutablePath }
        } catch {}
    }
    $dirs += Join-Path $env:LOCALAPPDATA 'Buildverra\thermal\0.9.6'
    $packages = Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Packages'
    if (Test-Path -LiteralPath $packages) {
        foreach ($pkg in @(Get-ChildItem -LiteralPath $packages -Directory -Filter 'LibreHardwareMonitor.LibreHardwareMonitor*' -ErrorAction SilentlyContinue)) {
            $dirs += $pkg.FullName
            $dirs += @(Get-ChildItem -LiteralPath $pkg.FullName -Directory -ErrorAction SilentlyContinue | ForEach-Object {$_.FullName})
        }
    }
    if ($env:BV_THERMAL_LOG_DIR -and [IO.Path]::IsPathRooted($env:BV_THERMAL_LOG_DIR)) { $dirs += $env:BV_THERMAL_LOG_DIR }
    $dirs | Where-Object { $_ } | Select-Object -Unique
}
function Get-BvMonitorLogs {
    foreach ($dir in @(Get-BvMonitorDirectories)) {
        if (Test-Path -LiteralPath $dir -PathType Container) {
            Get-ChildItem -LiteralPath $dir -Filter 'LibreHardwareMonitorLog-*.csv' -File -ErrorAction SilentlyContinue
        }
    }
}
function Get-BvLiveCsvSensors {
    $running = @(Get-Process -Name LibreHardwareMonitor -ErrorAction SilentlyContinue)
    if (!$running.Count) { return }
    $now = Get-Date
    $files = @(Get-BvMonitorLogs | Where-Object { ($now.ToUniversalTime()-$_.LastWriteTimeUtc).TotalSeconds -le 40 })
    foreach ($file in ($files | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 4)) {
        $values = @(Get-BvCsvSensors $file.FullName $now)
        if ($values.Count) { $values; return }
    }
}
function Get-BvThermalDiagnostic {
    $running = @(Get-Process -Name LibreHardwareMonitor -ErrorAction SilentlyContinue)
    $dirs = @(Get-BvMonitorDirectories)
    $files = @(Get-BvMonitorLogs | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 4)
    $latest = $files | Select-Object -First 1
    $age = if ($latest) { [Math]::Round(([datetime]::UtcNow-$latest.LastWriteTimeUtc).TotalSeconds) } else { $null }
    $state = if (!$running.Count) {'not_running'} elseif (!$latest) {'no_log'} elseif ($age -gt 40) {'stale_log'} elseif (@(Get-BvCsvSensors $latest.FullName (Get-Date)).Count) {'readable'} else {'no_valid_sample'}
    @{state=$state; directories=$dirs; latest_log=if($latest){$latest.FullName}else{$null}; age_seconds=$age}
}
