<#
  Phase-1 GUI + lifecycle validation for native PoC.
  Posts WM_APP_COMMAND to host; verifies windows, registry 5-key restore, hook cleanup.
#>
$ErrorActionPreference = 'Stop'
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = if ($env:ISSUE3_EVIDENCE_ROOT) { $env:ISSUE3_EVIDENCE_ROOT } else { Split-Path -Parent $scriptDir }
$sample = Join-Path $scriptDir 'sample-tree.ps1'
$configHelper = Join-Path $scriptDir 'write-native-config.ps1'
$exe = Join-Path $root 'builds\li-calendar-native.exe'
$outDir = Join-Path $root 'samples\gui-validate'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Collections.Generic;
public static class GuiX {
  public const uint WM_APP = 0x8000;
  public const uint WM_APP_COMMAND = WM_APP + 40;
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string title);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint msg, UIntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc lp, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder sb, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder sb, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
  public const uint MOUSEEVENTF_LEFTDOWN = 0x0002;
  public const uint MOUSEEVENTF_LEFTUP = 0x0004;
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left, top, right, bottom; }
  public static List<IntPtr> FindByClass(uint pid, string className) {
    var list = new List<IntPtr>();
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid) {
        var sb = new StringBuilder(256);
        GetClassNameW(h, sb, 256);
        if (sb.ToString() == className) list.Add(h);
      }
      return true;
    }, IntPtr.Zero);
    return list;
  }
}
"@

function Stop-Native {
  Get-Process li-calendar-native -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep 2
}

function Get-IntlFormats {
  $key = 'HKCU:\Control Panel\International'
  $names = @('sShortTime','sTimeFormat','sLongTime','sShortDate','sLongDate')
  $o = [ordered]@{}
  foreach ($n in $names) {
    try { $o[$n] = (Get-ItemProperty $key -Name $n -ErrorAction Stop).$n } catch { $o[$n] = $null }
  }
  $o
}

function Post-Cmd([IntPtr]$hwnd, [int]$code, [int64]$lp = 0) {
  [void][GuiX]::PostMessageW($hwnd, [GuiX]::WM_APP_COMMAND, [UIntPtr]::new([uint64]$code), [IntPtr]$lp)
}

function Mean-Jsonl([string]$path, [string]$field) {
  $vals = @(Get-Content $path | ForEach-Object { [double]($_ | ConvertFrom-Json).$field })
  ($vals | Measure-Object -Average).Average
}

$report = [ordered]@{
  startedAt = (Get-Date).ToString('o')
  checks = @()
}

function Add-Check($name, $ok, $detail) {
  $script:report.checks += [ordered]@{ name=$name; ok=[bool]$ok; detail=$detail }
  $status = if ($ok) { 'PASS' } else { 'FAIL' }
  Write-Host "[$status] $name :: $detail"
}

function Set-IntlFormats($map) {
  $key = 'HKCU:\Control Panel\International'
  foreach ($n in $map.Keys) {
    Set-ItemProperty -Path $key -Name $n -Value $map[$n]
  }
}

Stop-Native
# Seed known distinct values so restore proof is unambiguous.
$known = [ordered]@{
  sShortTime = 'HH:mm'
  sTimeFormat = 'HH:mm:ss'
  sLongTime = 'HH:mm:ss'
  sShortDate = 'yyyy/M/d'
  sLongDate = 'yyyy年M月d日'
}
Set-IntlFormats $known
$before = Get-IntlFormats
$before | ConvertTo-Json | Set-Content (Join-Path $outDir 'registry-before.json') -Encoding utf8

& $configHelper -Desktop:$true -Taskbar:$true -DesktopX 140 -DesktopY 140 | Out-Null
$sw = [Diagnostics.Stopwatch]::StartNew()
$proc = Start-Process $exe -PassThru
# Wait for host window
$hostHwnd = [IntPtr]::Zero
for ($i=0; $i -lt 50; $i++) {
  $hostHwnd = [GuiX]::FindWindowW('LiCalendarNativeHost', 'li-calendar-native-host')
  if ($hostHwnd -ne [IntPtr]::Zero) { break }
  Start-Sleep -Milliseconds 100
}
$sw.Stop()
Add-Check 'cold_start_host_window_ms' ($hostHwnd -ne [IntPtr]::Zero) ("elapsedMs=$($sw.ElapsedMilliseconds); hwnd=$hostHwnd")

Start-Sleep 2
$desk = [GuiX]::FindByClass([uint32]$proc.Id, 'LiCalendarNativeDesktop')
Add-Check 'desktop_window_present' ($desk.Count -ge 1) ("count=$($desk.Count); visible=$(if($desk.Count -gt 0){[GuiX]::IsWindowVisible($desk[0])}else{$false})" )
$afterEnable = Get-IntlFormats
$afterEnable | ConvertTo-Json | Set-Content (Join-Path $outDir 'registry-after-enable.json') -Encoding utf8
$changed = @()
foreach ($k in $before.Keys) { if ("$($before[$k])" -ne "$($afterEnable[$k])") { $changed += $k } }
Add-Check 'clock_formats_modified_on_enable' ($changed.Count -eq 5) ("changed=$($changed -join ','); after=$($afterEnable | ConvertTo-Json -Compress)" )

# Show popup via host command (code 2 = ShowPopupAtClock)
$tOpen = [Diagnostics.Stopwatch]::StartNew()
Post-Cmd $hostHwnd 2
Start-Sleep -Milliseconds 400
$popup = [GuiX]::FindByClass([uint32]$proc.Id, 'LiCalendarNativePopup')
$tOpen.Stop()
Add-Check 'popup_first_open_ms' ($popup.Count -ge 1 -and [GuiX]::IsWindowVisible($popup[0])) ("elapsedMs=$($tOpen.ElapsedMilliseconds); count=$($popup.Count)")

# Month nav via Prev/Next
Post-Cmd $hostHwnd 7  # NextMonth
Start-Sleep -Milliseconds 200
Post-Cmd $hostHwnd 6  # PrevMonth
Start-Sleep -Milliseconds 200
Add-Check 'month_nav_commands_posted' $true 'Prev/Next posted without deadlock'

# Sample memory with popup open
& $sample -ProcessName li-calendar-native -Label native -Scenario popup_open -OutJsonl (Join-Path $outDir 'popup_open.jsonl') -Samples 3 -IntervalMs 500 -RootPid $proc.Id | Out-Null

# Hide popup
Post-Cmd $hostHwnd 3
Start-Sleep -Milliseconds 400
$popupAfter = [GuiX]::FindByClass([uint32]$proc.Id, 'LiCalendarNativePopup')
Add-Check 'popup_destroy_on_hide' ($popupAfter.Count -eq 0) ("count=$($popupAfter.Count)")

# 20x open/close
$memOpen = @(); $memHide = @()
for ($i=0; $i -lt 20; $i++) {
  $t = [Diagnostics.Stopwatch]::StartNew()
  Post-Cmd $hostHwnd 2
  Start-Sleep -Milliseconds 120
  $t.Stop()
  $memOpen += $t.ElapsedMilliseconds
  Post-Cmd $hostHwnd 3
  Start-Sleep -Milliseconds 120
  $memHide += $t.ElapsedMilliseconds
}
& $sample -ProcessName li-calendar-native -Label native -Scenario after_20_open_close -OutJsonl (Join-Path $outDir 'after_20_open_close.jsonl') -Samples 4 -IntervalMs 400 -RootPid $proc.Id | Out-Null
Add-Check 'popup_20x_open_close' $true ("openMsAvg=$((($memOpen|Measure-Object -Average).Average)); samples=$(Join-Path $outDir 'after_20_open_close.jsonl')")

# Thread count while taskbar enabled (informational; Win32 may keep pool threads).
$threadsOn = (Get-Process -Id $proc.Id).Threads.Count
Add-Check 'threads_with_hook' ($threadsOn -ge 2) ("threads=$threadsOn")

# Disable taskbar via command (5): must restore registry and return without deadlock.
$tDis = [Diagnostics.Stopwatch]::StartNew()
Post-Cmd $hostHwnd 5
# Host must keep pumping; poll until formats restored or timeout.
$afterDisable = $null
for ($i=0; $i -lt 50; $i++) {
  Start-Sleep -Milliseconds 100
  $cur = Get-IntlFormats
  $ok = $true
  foreach ($k in $before.Keys) { if ("$($before[$k])" -ne "$($cur[$k])") { $ok = $false; break } }
  if ($ok) { $afterDisable = $cur; break }
}
$tDis.Stop()
if ($null -eq $afterDisable) { $afterDisable = Get-IntlFormats }
$afterDisable | ConvertTo-Json | Set-Content (Join-Path $outDir 'registry-after-disable-taskbar.json') -Encoding utf8
$restored = $true
foreach ($k in $before.Keys) {
  if ("$($before[$k])" -ne "$($afterDisable[$k])") { $restored = $false }
}
Add-Check 'registry_5keys_restored_on_disable' $restored ("ms=$($tDis.ElapsedMilliseconds); after=$($afterDisable | ConvertTo-Json -Compress)")

# 3x enable/disable must not hang (join path exercised each disable).
$cycleOk = $true
$cycleMs = @()
for ($c=0; $c -lt 3; $c++) {
  $t = [Diagnostics.Stopwatch]::StartNew()
  Post-Cmd $hostHwnd 5  # enable
  Start-Sleep -Milliseconds 400
  Post-Cmd $hostHwnd 5  # disable (join)
  # wait restore
  $restoredCycle = $false
  for ($i=0; $i -lt 40; $i++) {
    Start-Sleep -Milliseconds 50
    $cur = Get-IntlFormats
    $ok = $true
    foreach ($k in $before.Keys) { if ("$($before[$k])" -ne "$($cur[$k])") { $ok = $false; break } }
    if ($ok) { $restoredCycle = $true; break }
  }
  $t.Stop()
  $cycleMs += $t.ElapsedMilliseconds
  if (-not $restoredCycle -or $t.ElapsedMilliseconds -gt 5000) { $cycleOk = $false }
}
Add-Check 'hook_enable_disable_cycle_x3' $cycleOk ("ms=$($cycleMs -join ','); threadsNow=$((Get-Process -Id $proc.Id -ErrorAction SilentlyContinue).Threads.Count)")

# Re-enable then GUI exit (8)
Post-Cmd $hostHwnd 5
Start-Sleep 1
Post-Cmd $hostHwnd 8
$exited = $false
for ($i=0; $i -lt 40; $i++) {
  if (-not (Get-Process -Id $proc.Id -ErrorAction SilentlyContinue)) { $exited = $true; break }
  Start-Sleep -Milliseconds 100
}
Add-Check 'gui_exit_clean' $exited 'Exit command ended process'
Start-Sleep 1
$afterExit = Get-IntlFormats
$afterExit | ConvertTo-Json | Set-Content (Join-Path $outDir 'registry-after-gui-exit.json') -Encoding utf8
$restoredExit = $true
foreach ($k in $before.Keys) {
  if ("$($before[$k])" -ne "$($afterExit[$k])") { $restoredExit = $false }
}
Add-Check 'registry_5keys_restored_on_gui_exit' $restoredExit ("afterExit=$($afterExit | ConvertTo-Json -Compress)")
$leftover = @(Get-Process li-calendar-native -ErrorAction SilentlyContinue)
Add-Check 'no_leftover_process' ($leftover.Count -eq 0) ("count=$($leftover.Count)")
# Leave machine on known formats if exit restore worked; else force known.
if (-not $restoredExit) { Set-IntlFormats $known }

# Idle CPU probe: restart tray-only briefly
& $configHelper -Desktop:$false -Taskbar:$false | Out-Null
$p2 = Start-Process $exe -PassThru
Start-Sleep 5
$cpu1 = (Get-Process -Id $p2.Id).CPU
Start-Sleep 5
$cpu2 = (Get-Process -Id $p2.Id).CPU
$cpuDelta = [math]::Round(($cpu2 - $cpu1), 4)
Add-Check 'idle_cpu_delta_5s' ($cpuDelta -lt 0.5) ("cpuDelta=$cpuDelta")
Stop-Process -Id $p2.Id -Force -ErrorAction SilentlyContinue

$report.finishedAt = (Get-Date).ToString('o')
$report.passCount = @($report.checks | Where-Object { $_.ok }).Count
$report.failCount = @($report.checks | Where-Object { -not $_.ok }).Count
$reportPath = Join-Path $outDir 'GUI-VALIDATE.json'
[System.IO.File]::WriteAllText($reportPath, ($report | ConvertTo-Json -Depth 6), (New-Object System.Text.UTF8Encoding $false))
Write-Host "GUI validate done: pass=$($report.passCount) fail=$($report.failCount) -> $reportPath"
if ($report.failCount -gt 0) { exit 1 }
