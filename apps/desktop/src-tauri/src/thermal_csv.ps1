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
                @{kind=$kind;name=$name;celsius=$value;source='LibreHardwareMonitor CSV'}
            }
            return
        }
    } catch { return }
    finally { if ($reader) {$reader.Dispose()}; if ($stream) {$stream.Dispose()} }
}

function Get-BvLiveCsvSensors {
    $running = @(Get-Process -Name LibreHardwareMonitor -ErrorAction SilentlyContinue)
    if (!$running.Count) { return }
    $dirs = @()
    foreach ($process in $running) {
        try { if ($process.Path) { $dirs += Split-Path -Parent $process.Path } } catch {}
    }
    # Elevated monitor paths may be inaccessible from a normal-user app.
    $dirs += Join-Path $env:LOCALAPPDATA 'Buildverra\thermal\0.9.6'
    $now = Get-Date
    $files = @(foreach ($dir in ($dirs | Select-Object -Unique)) {
        if (Test-Path -LiteralPath $dir -PathType Container) {
            Get-ChildItem -LiteralPath $dir -Filter 'LibreHardwareMonitorLog-*.csv' -File -ErrorAction SilentlyContinue |
                Where-Object { ($now.ToUniversalTime()-$_.LastWriteTimeUtc).TotalSeconds -le 40 }
        }
    })
    foreach ($file in ($files | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 4)) {
        $values = @(Get-BvCsvSensors $file.FullName $now)
        if ($values.Count) { $values; return }
    }
}
