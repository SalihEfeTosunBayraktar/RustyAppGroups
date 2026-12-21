param([string]$Exe, [int]$Seconds = 60)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
$results = @()
foreach ($peek in @($false, $true)) {
  $Root = Join-Path $env:TEMP ("agrs-peek-" + $PID + "-" + $peek)
  $Data = Join-Path $Root 'appgroup-rs'
  New-Item -ItemType Directory -Force $Data | Out-Null
  $items = [ordered]@{}; $items[(Join-Path $env:SystemRoot 'notepad.exe')] = @{ tooltip = $null; args = $null; icon = $null }
  $group = [ordered]@{ groupName = 'Probe'; groupHeader = $true; groupCol = 3; groupIcon = ''; showLabels = $false; labelSize = 12
    labelPosition = 'Bottom'; headerPosition = 'Top'; layout = 'Default'; path = $items; showOnTray = $false; sortMode = 'Manual' }
  @{ '1' = $group } | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $Data 'appgroups.json') -Encoding UTF8
  @{ ShowSystemTrayIcon = $false; RunAtStartup = $false; AppGroupImportOffered = $true; EnableTaskbarPeek = $peek } | ConvertTo-Json | Set-Content (Join-Path $Data 'settings.json') -Encoding UTF8
  $env:LOCALAPPDATA = $Root
  $env:APPGROUP_RS_IPC_SUFFIX = "-peekmeasure$PID$peek"
  $env:APPGROUP_RS_POPUP_PROBE = "250"
  $env:APPGROUP_RS_FORMS_HIDDEN = '1'
  $proc = Start-Process $Exe -ArgumentList '--silent' -PassThru -WindowStyle Hidden
  try {
    Start-Sleep -Seconds 3
    $proc.Refresh(); $cpu0 = $proc.TotalProcessorTime.TotalMilliseconds
    $onTb = 0; $n = 0
    $end = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $end) { $p = [System.Windows.Forms.Cursor]::Position; $n++; if ($p.Y -ge 1032) { $onTb++ }; Start-Sleep -Milliseconds 500 }
    $proc.Refresh()
    $results += [pscustomobject]@{ Peek = $peek; CpuMsPerMin = [math]::Round(($proc.TotalProcessorTime.TotalMilliseconds - $cpu0) * 60 / $Seconds, 1)
      WorkingSetMB = [math]::Round($proc.WorkingSet64 / 1MB, 1); PrivateMB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1); Threads = $proc.Threads.Count
      CursorOnTaskbarPct = [math]::Round(100 * $onTb / [math]::Max($n,1)) }
  } finally {
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
    Start-Sleep -Milliseconds 300
    Remove-Item -LiteralPath $Root -Recurse -Force
  }
}
$results | Format-Table -AutoSize | Out-String
