# Click-to-popup stage timings (helper start, forward, build, render, show, slide, icons) from APPGROUP_RS_TRACE marks.
# Hidden: temp LOCALAPPDATA, invisible probe popups (APPGROUP_RS_POPUP_PROBE), no input sent, tray/autostart off.
# "slide" runs send a fabricated click on the taskbar strip over WM_COPYDATA so the real slide animation runs on the
# invisible window; "helper" runs spawn the real helper process (cursor wherever it is, so no slide).
# Usage: pwsh scripts/measure-click.ps1 [exe]
param([string]$Exe = (Join-Path $PSScriptRoot '..\target\release\RustyAppGroups.exe'), [int]$Runs = 12)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path
$Root = Join-Path $env:TEMP ("agrs-click-" + $PID); $Data = Join-Path $Root 'appgroup-rs'
$Trace = Join-Path (Split-Path $Exe -Parent) 'click-trace.log'
New-Item -ItemType Directory -Force $Data | Out-Null
$exes = 'notepad.exe','explorer.exe','cmd.exe','regedit.exe','mspaint.exe','calc.exe' | ForEach-Object { Join-Path $env:SystemRoot $_ }
$items = [ordered]@{}; $exes | ForEach-Object { $items[$_] = @{ tooltip = $null; args = $null; icon = $null } }
$group = [ordered]@{ groupName = 'Probe'; groupHeader = $true; groupCol = 3; groupIcon = ''; showLabels = $false; labelSize = 12
  labelPosition = 'Bottom'; headerPosition = 'Top'; layout = 'Default'; path = $items; showOnTray = $false; sortMode = 'Manual' }
@{ '1' = $group } | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $Data 'appgroups.json') -Encoding UTF8
@{ ShowSystemTrayIcon = $false; RunAtStartup = $false } | ConvertTo-Json | Set-Content (Join-Path $Data 'settings.json') -Encoding UTF8
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class C {
  [StructLayout(LayoutKind.Sequential)] struct CDS { public UIntPtr id; public int cb; public IntPtr data; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, ref CDS l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  public static void Send(string cls, string text) {
    IntPtr h = FindWindowW(cls, null); IntPtr p = Marshal.StringToHGlobalUni(text);
    CDS c = new CDS { id = (UIntPtr)100, cb = (text.Length + 1) * 2, data = p }; SendMessageW(h, 0x4A, IntPtr.Zero, ref c); Marshal.FreeHGlobal(p); }
}
'@
[C]::SetProcessDPIAware() | Out-Null
$sx = [C]::GetSystemMetrics(0) / 2; $sy = [C]::GetSystemMetrics(1) - 8
$env:LOCALAPPDATA = $Root; $env:APPGROUP_RS_IPC_SUFFIX = "-click$PID"; $env:APPGROUP_RS_POPUP_PROBE = '3000'; $env:APPGROUP_RS_TRACE = $Trace
Remove-Item $Trace -ErrorAction SilentlyContinue
$proc = $null
try {
    $proc = Start-Process $Exe -ArgumentList '--silent' -PassThru -WindowStyle Hidden; Start-Sleep -Milliseconds 2500
    function Helper { $psi = [Diagnostics.ProcessStartInfo]::new($Exe, '"Probe"'); $psi.CreateNoWindow = $true; $psi.UseShellExecute = $false
        $sw = [Diagnostics.Stopwatch]::StartNew(); $p = [Diagnostics.Process]::Start($psi); $p.WaitForExit(); $sw.Elapsed.TotalMilliseconds }
    $wall = @(); 1..$Runs | ForEach-Object { $wall += Helper; Start-Sleep -Milliseconds 900 }
    Start-Sleep -Milliseconds 3500
    "SLIDE" | Add-Content $Trace
    1..$Runs | ForEach-Object { [C]::Send("AppGroupRsMessageWindow-click$PID", "Probe|$([int]$sx),$([int]$sy)"); Start-Sleep -Milliseconds 3800 }
    $lines = Get-Content $Trace
    $recs = @(); $mode = 'helper'; $cur = $null; $pre = @{}
    foreach ($l in $lines) {
        if ($l -eq 'SLIDE') { $mode = 'slide'; continue }
        $f = $l -split ' ', 3; $t = [double]$f[0] / 1000.0; $name = $f[2]
        if ($name -like 'helper.*') { $pre[$name] = $t; continue }
        if ($name -eq 'res.copydata') { $cur = [ordered]@{ mode = $mode; t0 = $t; marks = [ordered]@{}; icons = 0; frames = 0 }; $recs += $cur; if ($pre.Count) { $cur.pre = $pre; $pre = @{} }; continue }
        if (-not $cur) { continue }
        if ($name -eq 'pop.icon') { $cur.icons++; $cur.last_icon = $t - $cur.t0; continue }
        if ($name -eq 'pop.frame') { if ($cur.frames -eq 0) { $cur.marks['pop.frame1'] = $t - $cur.t0 }; $cur.frames++; continue }
        if (-not $cur.marks.Contains($name)) { $cur.marks[$name] = $t - $cur.t0 }
    }
    function Med($a) { $s = @($a | Sort-Object); if ($s.Count) { $s[[int][math]::Floor($s.Count / 2)] } }
    foreach ($mode in 'helper', 'slide') {
        $cold = $recs | Where-Object { $_.mode -eq $mode } | Select-Object -First 1
        "cold first open: " + (($cold.marks.GetEnumerator() | ForEach-Object { '{0} {1:N1}' -f $_.Key, $_.Value }) -join ', ') + (', icons {0}, last icon {1:N1}' -f $cold.icons, $cold.last_icon)
        $set = @($recs | Where-Object { $_.mode -eq $mode } | Select-Object -Skip 1)
        "== $mode (n=$($set.Count), first run dropped as cold); ms after resident received the message, median"
        $keys = $set | ForEach-Object { $_.marks.Keys } | Select-Object -Unique
        foreach ($k in $keys) { "{0,-18} {1,8:N1}" -f $k, (Med ($set | Where-Object { $_.marks.Contains($k) } | ForEach-Object { $_.marks[$k] })) }
        "{0,-18} {1,8:N1}  (icons per open: {2}, frames: {3})" -f 'last icon', (Med ($set | ForEach-Object { $_.last_icon })), (Med ($set | ForEach-Object { $_.icons })), (Med ($set | ForEach-Object { $_.frames }))
        if ($mode -eq 'helper') {
            $created = $set | Where-Object { $_.pre } | ForEach-Object { $_.t0 - $_.pre['helper.created'] }
            $main = $set | Where-Object { $_.pre } | ForEach-Object { $_.pre['helper.main'] - $_.pre['helper.created'] }
            $fwd = $set | Where-Object { $_.pre } | ForEach-Object { $_.pre['helper.forwarded'] - $_.pre['helper.main'] }
            "helper: process created to main {0:N1}, main to forwarded {1:N1}, created to resident received {2:N1}, wall {3:N1}" -f (Med $main), (Med $fwd), (Med $created), (Med ($wall | Select-Object -Skip 1))
        }
    }
} finally {
    if ($proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
    Start-Sleep -Milliseconds 300; Remove-Item -LiteralPath $Root -Recurse -Force; Remove-Item $Trace -ErrorAction SilentlyContinue
}
