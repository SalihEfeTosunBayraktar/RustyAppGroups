# Hidden resident-process measurement (RAM, threads, helper wall time, warm popup latency).
# Everything runs against a temp LOCALAPPDATA; popups are invisible probe popups and form windows are
# created hidden, so nothing is shown and no input is sent. Usage: pwsh scripts/measure.ps1 [exe]
param([string]$Exe = (Join-Path $PSScriptRoot '..\target\release\RustyAppGroups.exe'))
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path
$Popups = 20; $SettleMs = 3000; $GapMs = 700; $ProbeMs = 250
$Root = Join-Path $env:TEMP ("agrs-measure-" + $PID)
$Data = Join-Path $Root 'appgroup-rs'
New-Item -ItemType Directory -Force $Data | Out-Null
$exes = 'notepad.exe','explorer.exe','cmd.exe','regedit.exe','mspaint.exe','calc.exe' | ForEach-Object { Join-Path $env:SystemRoot $_ }
$items = [ordered]@{}; $exes | ForEach-Object { $items[$_] = @{ tooltip = $null; args = $null; icon = $null } }
$group = [ordered]@{ groupName = 'Probe'; groupHeader = $true; groupCol = 3; groupIcon = ''; showLabels = $false; labelSize = 12
  labelPosition = 'Bottom'; headerPosition = 'Top'; layout = 'Default'; path = $items; showOnTray = $false; sortMode = 'Manual' }
@{ '1' = $group } | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $Data 'appgroups.json') -Encoding UTF8
@{ ShowSystemTrayIcon = $false; RunAtStartup = $false } | ConvertTo-Json | Set-Content (Join-Path $Data 'settings.json') -Encoding UTF8

Add-Type -TypeDefinition @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class W {
  public delegate bool Cb(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Cb cb, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static int Forms(uint pid, string cls, bool close, out int visible) {
    int n = 0, v = 0;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); var s = new StringBuilder(256); GetClassNameW(h, s, 256);
      if (p == pid && s.ToString() == cls) { n++; if (IsWindowVisible(h)) v++; if (close) PostMessageW(h, 0x10, IntPtr.Zero, IntPtr.Zero); } return true; }, IntPtr.Zero);
    visible = v; return n; }
}
'@

function Sample($p, $label) {
    $p.Refresh()
    [pscustomobject]@{ Stage = $label; WorkingSetMB = [math]::Round($p.WorkingSet64 / 1MB, 1); PrivateMB = [math]::Round($p.PrivateMemorySize64 / 1MB, 1); Threads = $p.Threads.Count }
}
function Run-Helper($argList) {
    $psi = [System.Diagnostics.ProcessStartInfo]::new($Exe)
    $psi.Arguments = $argList; $psi.CreateNoWindow = $true; $psi.UseShellExecute = $false
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $h = [System.Diagnostics.Process]::Start($psi); $h.WaitForExit(); $sw.Stop()
    $sw.Elapsed.TotalMilliseconds
}

$env:LOCALAPPDATA = $Root
# Own mutex/window class (Q26): the test resident must never find or forward to the user's running app
$env:APPGROUP_RS_IPC_SUFFIX = "-measure$PID"
$env:APPGROUP_RS_POPUP_PROBE = "$ProbeMs"
$env:APPGROUP_RS_FORMS_HIDDEN = '1'
$log = Join-Path $Root 'resident.err'
$rows = @(); $proc = $null
try {
    $proc = Start-Process $Exe -ArgumentList '--silent' -PassThru -WindowStyle Hidden -RedirectStandardError $log
    Start-Sleep -Milliseconds $SettleMs
    $rows += Sample $proc 'resident idle'
    $helper = @()
    1..$Popups | ForEach-Object { $helper += Run-Helper '"Probe"'; Start-Sleep -Milliseconds $GapMs }
    Start-Sleep -Milliseconds $SettleMs
    $rows += Sample $proc "after $Popups popup opens"
    Run-Helper '' | Out-Null
    Run-Helper 'EditGroupWindow --id=1' | Out-Null
    Start-Sleep -Milliseconds $SettleMs
    $vis = 0; $n = [W]::Forms([uint32]$proc.Id, 'AppGroupRsForm', $false, [ref]$vis)
    $rows += Sample $proc "main + editor open (hidden, $n windows, $vis visible)"
    [W]::Forms([uint32]$proc.Id, 'AppGroupRsForm', $true, [ref]$vis) | Out-Null
    Start-Sleep -Milliseconds $SettleMs
    $rows += Sample $proc 'after closing them'
    $rows | Format-Table -AutoSize | Out-String | Write-Host
    $open = Get-Content $log | Where-Object { $_ -match 'popup_open_ms=([\d.]+)' } | ForEach-Object { [double]$Matches[1] }
    function Med($a) { $s = $a | Sort-Object; $s[[int][math]::Floor($s.Count / 2)] }
    "helper wall ms: median {0:N1}, min {1:N1}, max {2:N1} (n={3})" -f (Med $helper), ($helper | Measure-Object -Minimum).Minimum, ($helper | Measure-Object -Maximum).Maximum, $helper.Count
    $warm = $open | Select-Object -Skip 1
    "popup_open_ms (resident, request to first frame shown): first {0:N1}, warm median {1:N1}, warm max {2:N1} (n={3})" -f $open[0], (Med $warm), ($warm | Measure-Object -Maximum).Maximum, $open.Count
} finally {
    if ($proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
    Start-Sleep -Milliseconds 300
    Remove-Item -LiteralPath $Root -Recurse -Force
}
