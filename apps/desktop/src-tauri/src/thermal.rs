// Read-only local telemetry. No driver installation, elevation, or build control.
#[tauri::command]
pub async fn thermal_snapshot(log_dir: Option<String>) -> Result<serde_json::Value, String> {
    #[cfg(target_os = "windows")]
    {
        use std::time::Duration;
        let root = std::env::var_os("SystemRoot").ok_or("Windows system directory unavailable")?;
        let exe = std::path::PathBuf::from(root).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
        let script = format!("{}\n{}", include_str!("thermal_csv.ps1"), r#"
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$out = @(Get-BvLiveCsvSensors)
# A fresh CSV is authoritative; avoid slow legacy WMI calls when it is available.
if ($out.Count -gt 0) { ConvertTo-Json -InputObject @($out) -Compress; exit 0 }
foreach ($ns in @('root\LibreHardwareMonitor','root\OpenHardwareMonitor')) {
  $sensors = @(Get-CimInstance -Namespace $ns -ClassName Sensor -Filter "SensorType='Temperature'" -ErrorAction SilentlyContinue)
  if ($sensors.Count -gt 0) {
    foreach ($s in $sensors) {
      $id = [string]$s.Identifier
      $kind = if ($id -match '^/(intelcpu|amdcpu|cpu)/') {'CPU'} elseif ($id -match '^/(gpu|nvidiagpu|atigpu|intelgpu|amdgpu)') {'GPU'} elseif ($id -match '^/(hdd|ssd|nvme|storage)') {'SSD / drive'} else {''}
      if ($kind -and $null -ne $s.Value -and [double]$s.Value -gt 0 -and [double]$s.Value -lt 150) {
        $out += @{kind=$kind; name=[string]$s.Name; celsius=[double]$s.Value; source=$ns}
      }
    }
    break
  }
}
if (@($out | Where-Object {$_.kind -eq 'SSD / drive'}).Count -eq 0) {
  foreach ($disk in @(Get-PhysicalDisk -ErrorAction SilentlyContinue)) {
    $counter = $disk | Get-StorageReliabilityCounter -ErrorAction SilentlyContinue
    if ($null -ne $counter.Temperature -and $counter.Temperature -gt 0 -and $counter.Temperature -lt 150) {
      $out += @{kind='SSD / drive'; name=[string]$disk.FriendlyName; celsius=[double]$counter.Temperature; source='Windows Storage'}
    }
  }
}
if ($out.Count -eq 0) { ConvertTo-Json -InputObject @{sensors=@(); diagnostic=(Get-BvThermalDiagnostic)} -Depth 5 -Compress } else { ConvertTo-Json -InputObject @($out) -Compress }
"#);
        let mut cmd = tokio::process::Command::new(exe);
        cmd.creation_flags(0x08000000);
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        if let Some(dir) = log_dir.filter(|p| p.len() < 1024 && p.as_bytes().get(1) == Some(&b':') && (p.as_bytes().get(2) == Some(&b'\\') || p.as_bytes().get(2) == Some(&b'/'))) { cmd.env("BV_THERMAL_LOG_DIR", dir); }
        cmd.kill_on_drop(true);
        let output = tokio::time::timeout(Duration::from_secs(12), cmd.output()).await
            .map_err(|_| "Temperature sensor query timed out".to_string())?
            .map_err(|e| e.to_string())?;
        if !output.status.success() { return Err("Temperature sensor query failed".into()); }
        let bytes = String::from_utf8_lossy(&output.stdout);
        let data: serde_json::Value = serde_json::from_str(bytes.trim()).map_err(|e| e.to_string())?;
        Ok(data)
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = log_dir; Ok(serde_json::json!([])) }
}

/// Open the bundled upstream provider. No silent elevation or driver installation.
#[tauri::command]
pub async fn start_thermal_provider(app: tauri::AppHandle) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        static START: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _guard = START.lock().await;
        let folder = app.path().resource_dir().map_err(|e| e.to_string())?.join("resources").join("thermal");
        let provider = folder.join("LibreHardwareMonitor.exe");
        if !provider.is_file() { return Err("Bundled provider not found. Repair the Buildverra installation.".into()); }
        let root = std::env::var_os("SystemRoot").ok_or("Windows system directory unavailable")?;
        let exe = std::path::PathBuf::from(root).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
        let script = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
if (Get-Process -Name LibreHardwareMonitor -ErrorAction SilentlyContinue) {
    Write-Output 'Monitor already running. If readings are missing: open LibreHardwareMonitor, enable Options > Log Sensors, choose Logging Interval > 10s. No web server needed.'
    exit 0
}
if (Get-Process -Name OpenHardwareMonitor -ErrorAction SilentlyContinue) {
    Write-Output 'OpenHardwareMonitor already running; legacy WMI will be checked. Close it before starting the bundled LibreHardwareMonitor if needed.'
    exit 0
}
# Keep the portable provider outside the MSI install tree so later updates
# can replace the app resources without locking a running monitor.
$target = Join-Path $env:LOCALAPPDATA 'Buildverra\thermal\0.9.6'
New-Item -ItemType Directory -Force -Path $target | Out-Null
Get-ChildItem -LiteralPath $env:BV_THERMAL_DIR -Force |
    Where-Object { $_.Name -notin @('LibreHardwareMonitor.config','LibreHardwareMonitor.config.backup') -and $_.Name -notlike 'LibreHardwareMonitorLog-*.csv' } |
    Copy-Item -Destination $target -Recurse -Force
$exe = Join-Path $target 'LibreHardwareMonitor.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Sensor provider copy missing.' }
# Configure the bundled, stopped portable copy only. Preserve unrelated settings.
$config = [IO.Path]::ChangeExtension($exe,'.config')
$xml = New-Object System.Xml.XmlDocument
$xml.XmlResolver = $null
if (Test-Path -LiteralPath $config) { $xml.Load($config) }
else { $xml.LoadXml('<configuration><appSettings/></configuration>') }
if (!$xml.DocumentElement -or $xml.DocumentElement.Name -ne 'configuration') { throw 'Unexpected sensor configuration format.' }
$settings = $xml.SelectSingleNode('/configuration/appSettings')
if (!$settings) { $settings = $xml.CreateElement('appSettings'); [void]$xml.DocumentElement.AppendChild($settings) }
foreach ($pair in @(@('logSensorsMenuItem','true'),@('loggingInterval','3'),@('logger.fileRotation','1'),@('runWebServerMenuItem','false'))) {
    $node = $settings.SelectSingleNode("add[@key='$($pair[0])']")
    if (!$node) { $node=$xml.CreateElement('add'); $node.SetAttribute('key',$pair[0]); [void]$settings.AppendChild($node) }
    $node.SetAttribute('value',$pair[1])
}
$xml.Save($config)
Start-Process -FilePath $exe -WorkingDirectory $target -WindowStyle Minimized
Write-Output 'Local sensor logging enabled for the bundled monitor (10s). Waiting for actual readings; follow any upstream driver prompts.'
"#;
        let mut cmd = tokio::process::Command::new(exe);
        cmd.creation_flags(0x08000000);
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
        cmd.env("BV_THERMAL_EXE", provider).env("BV_THERMAL_DIR", folder);
        let result = tokio::time::timeout(std::time::Duration::from_secs(30), cmd.output()).await.map_err(|_| "Provider launch timed out".to_string())?.map_err(|e| e.to_string())?;
        if !result.status.success() { return Err(format!("Provider could not start: {}", String::from_utf8_lossy(&result.stderr))); }
        Ok(String::from_utf8_lossy(&result.stdout).trim().to_string())
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = app; Err("Bundled provider is Windows-only".into()) }
}
