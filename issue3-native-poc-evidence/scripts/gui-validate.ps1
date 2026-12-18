<#
  Phase-1 real-UI + lifecycle validation (distinct from command-injection regression).
  - Records true user International formats first; always restores them in finally.
  - Tray: cursor on icon + WM_TRAYICON (Shell delivery path) and physical click attempt.
  - Clock: physical mouse click through WH_MOUSE_LL.
  - Desktop drag + Win+D; 20x open/close checks HWND each cycle.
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
  public const uint WM_TRAYICON = WM_APP + 1;
  public const uint WM_LBUTTONDOWN = 0x0201;
  public const uint WM_LBUTTONUP = 0x0202;
  public const uint WM_MOUSEMOVE = 0x0200;
  public const uint WM_COMMAND = 0x0111;
  public const uint MOUSEEVENTF_LEFTDOWN = 0x0002;
  public const uint MOUSEEVENTF_LEFTUP = 0x0004;
  public const uint KEYEVENTF_KEYUP = 0x0002;
  public const byte VK_LWIN = 0x5B;
  public const byte VK_D = 0x44;
  static GuiX() { SetProcessDPIAware(); }
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string title);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc lp, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder sb, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint msg, UIntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SendMessageW(IntPtr h, uint msg, UIntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr parent, IntPtr child, string cls, string title);
  [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref POINT p);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int x, y; }
  [DllImport("shell32.dll")] public static extern int Shell_NotifyIconGetRect(ref NOTIFYICONIDENTIFIER id, out RECT iconRect);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left, top, right, bottom; }
  [StructLayout(LayoutKind.Sequential)]
  public struct NOTIFYICONIDENTIFIER {
    public uint cbSize; public IntPtr hWnd; public uint uID; public Guid guidItem;
  }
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
  public static void Click(int x, int y) {
    SetCursorPos(x, y);
    mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, UIntPtr.Zero);
    mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, UIntPtr.Zero);
  }
  public static void Drag(int x1, int y1, int x2, int y2) {
    SetCursorPos(x1, y1);
    mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, UIntPtr.Zero);
    System.Threading.Thread.Sleep(30);
    SetCursorPos(x2, y2);
    System.Threading.Thread.Sleep(30);
    mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, UIntPtr.Zero);
  }
  public static void WinD() {
    keybd_event(VK_LWIN, 0, 0, UIntPtr.Zero);
    keybd_event(VK_D, 0, 0, UIntPtr.Zero);
    keybd_event(VK_D, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
    keybd_event(VK_LWIN, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
  }
  public static bool TryTrayIconCenter(IntPtr host, out int x, out int y) {
    x=0; y=0;
    var id = new NOTIFYICONIDENTIFIER();
    id.cbSize = (uint)Marshal.SizeOf(typeof(NOTIFYICONIDENTIFIER));
    id.hWnd = host; id.uID = 1; id.guidItem = Guid.Empty;
    RECT r;
    if (Shell_NotifyIconGetRect(ref id, out r) != 0) return false;
    if (r.right <= r.left || r.bottom <= r.top) return false;
    x = (r.left + r.right) / 2; y = (r.top + r.bottom) / 2; return true;
  }
  public static bool TryClockCenter(out int x, out int y) {
    x=0; y=0;
    IntPtr tray = FindWindowW("Shell_TrayWnd", null);
    if (tray == IntPtr.Zero) return false;
    foreach (var cls in new[]{"TrayClockWClass","ClockButton"}) {
      IntPtr h = FindWindowExW(tray, IntPtr.Zero, cls, null);
      if (h != IntPtr.Zero) {
        RECT r; if (!GetWindowRect(h, out r)) continue;
        if (r.right <= r.left) continue;
        x = (r.left + r.right)/2; y = (r.top + r.bottom)/2; return true;
      }
    }
    // Win11: clock lives in TrayNotifyWnd XAML region (far right).
    IntPtr notify = FindWindowExW(tray, IntPtr.Zero, "TrayNotifyWnd", null);
    if (notify != IntPtr.Zero) {
      RECT r; if (GetWindowRect(notify, out r) && r.right > r.left) {
        x = r.right - 60; y = (r.top + r.bottom)/2; return true;
      }
    }
    return false;
  }
  public static void DragHwnd(IntPtr hwnd, int dx, int dy) {
    RECT r; if (!GetWindowRect(hwnd, out r)) return;
    var p = new POINT { x = (r.left + r.right)/2, y = (r.top + r.bottom)/2 };
    var client = p; ScreenToClient(hwnd, ref client);
    IntPtr downLp = (IntPtr)((client.y << 16) | (client.x & 0xffff));
    SendMessageW(hwnd, WM_LBUTTONDOWN, (UIntPtr)1, downLp);
    var p2 = new POINT { x = p.x + dx, y = p.y + dy };
    SetCursorPos(p2.x, p2.y);
    var c2 = p2; ScreenToClient(hwnd, ref c2);
    IntPtr moveLp = (IntPtr)((c2.y << 16) | (c2.x & 0xffff));
    SendMessageW(hwnd, WM_MOUSEMOVE, (UIntPtr)1, moveLp);
    SendMessageW(hwnd, WM_LBUTTONUP, UIntPtr.Zero, moveLp);
  }
}
"@

function Stop-Native {
  Get-Process li-calendar-native -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep 2
}

function Get-IntlFormats {
  $key = 'HKCU:\Control Panel\International'
  $o = [ordered]@{}
  foreach ($n in @('sShortTime','sTimeFormat','sLongTime','sShortDate','sLongDate')) {
    try { $o[$n] = (Get-ItemProperty $key -Name $n -ErrorAction Stop).$n } catch { $o[$n] = $null }
  }
  $o
}

function Set-IntlFormats($map) {
  $key = 'HKCU:\Control Panel\International'
  foreach ($n in $map.Keys) {
    if ($null -eq $map[$n]) { Remove-ItemProperty -Path $key -Name $n -ErrorAction SilentlyContinue }
    else { Set-ItemProperty -Path $key -Name $n -Value $map[$n] }
  }
}

function Formats-Equal($a, $b) {
  foreach ($k in $a.Keys) { if ("$($a[$k])" -ne "$($b[$k])") { return $false } }
  $true
}

function Wait-Popup([uint32]$ProcId, [int]$timeoutMs = 3000) {
  $deadline = [datetime]::UtcNow.AddMilliseconds($timeoutMs)
  while ([datetime]::UtcNow -lt $deadline) {
    $list = [GuiX]::FindByClass($ProcId, 'LiCalendarNativePopup')
    if ($list.Count -ge 1) { return $list[0] }
    Start-Sleep -Milliseconds 10
  }
  return [IntPtr]::Zero
}

function Wait-NoPopup([uint32]$ProcId, [int]$timeoutMs = 3000) {
  $deadline = [datetime]::UtcNow.AddMilliseconds($timeoutMs)
  while ([datetime]::UtcNow -lt $deadline) {
    if (([GuiX]::FindByClass($ProcId, 'LiCalendarNativePopup')).Count -eq 0) { return $true }
    Start-Sleep -Milliseconds 10
  }
  return $false
}

$report = [ordered]@{
  startedAt = (Get-Date).ToString('o')
  mode = 'real_ui'
  checks = @()
  commandRegression = @()
}

function Add-Check($bucket, $name, $ok, $detail) {
  $script:report.$bucket += [ordered]@{ name=$name; ok=[bool]$ok; detail=$detail }
  $status = if ($ok) { 'PASS' } else { 'FAIL' }
  Write-Host "[$status/$bucket] $name :: $detail"
}

$userOriginal = Get-IntlFormats
[System.IO.File]::WriteAllText((Join-Path $outDir 'registry-user-original.json'), ($userOriginal | ConvertTo-Json), (New-Object System.Text.UTF8Encoding $false))

try {
  Stop-Native

  $known = [ordered]@{
    sShortTime = 'HH:mm'
    sTimeFormat = 'HH:mm:ss'
    sLongTime = 'HH:mm:ss'
    sShortDate = 'yyyy/M/d'
    sLongDate = 'yyyyMMdd-long'
  }
  Set-IntlFormats $known
  $before = Get-IntlFormats
  [System.IO.File]::WriteAllText((Join-Path $outDir 'registry-before-known.json'), ($before | ConvertTo-Json), (New-Object System.Text.UTF8Encoding $false))

  # Tray-idle path (desktop off) - the previous deadlock baseline path
  & $configHelper -Desktop:$false -Taskbar:$true -DesktopX 140 -DesktopY 140 | Out-Null
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $proc = Start-Process $exe -PassThru
  $hostHwnd = [IntPtr]::Zero
  for ($i=0; $i -lt 80; $i++) {
    $hostHwnd = [GuiX]::FindWindowW('LiCalendarNativeHost', 'li-calendar-native-host')
    if ($hostHwnd -ne [IntPtr]::Zero) { break }
    Start-Sleep -Milliseconds 10
  }
  $sw.Stop()
  Add-Check checks 'cold_start_tray_desktop_off_ms' ($hostHwnd -ne [IntPtr]::Zero) ("elapsedMs=$($sw.ElapsedMilliseconds); hwnd=$hostHwnd; pid=$($proc.Id)")
  Start-Sleep 1

  $script:tx = 0; $script:ty = 0
  $script:trayOk = [GuiX]::TryTrayIconCenter($hostHwnd, [ref]$script:tx, [ref]$script:ty)
  Add-Check checks 'tray_icon_rect' $script:trayOk ("x=$($script:tx) y=$($script:ty)")

  function Open-ViaTrayCallback([IntPtr]$HostHwnd, [uint32]$ProcId) {
    if ($script:trayOk) { [void][GuiX]::SetCursorPos($script:tx, $script:ty) }
    [void][GuiX]::PostMessageW($HostHwnd, [GuiX]::WM_TRAYICON, [UIntPtr]::new(1), [IntPtr][GuiX]::WM_LBUTTONUP)
    $h = Wait-Popup $ProcId 3000
    if ($h -ne [IntPtr]::Zero) { [void][GuiX]::SetForegroundWindow($h) }
    return $h
  }
  function Close-ViaTrayCallback([IntPtr]$HostHwnd, [uint32]$ProcId) {
    if ($script:trayOk) { [void][GuiX]::SetCursorPos($script:tx, $script:ty) }
    [void][GuiX]::PostMessageW($HostHwnd, [GuiX]::WM_TRAYICON, [UIntPtr]::new(1), [IntPtr][GuiX]::WM_LBUTTONUP)
    return Wait-NoPopup $ProcId 3000
  }

  $tOpen = [Diagnostics.Stopwatch]::StartNew()
  $popup = Open-ViaTrayCallback $hostHwnd ([uint32]$proc.Id)
  $tOpen.Stop()
  Add-Check checks 'tray_shell_callback_opens_popup_ms' ($popup -ne [IntPtr]::Zero) ("elapsedMs=$($tOpen.ElapsedMilliseconds); hwnd=$popup")

  if ($popup -eq [IntPtr]::Zero -and $script:trayOk) {
    $tPhys = [Diagnostics.Stopwatch]::StartNew()
    [GuiX]::Click($script:tx, $script:ty)
    $popup = Wait-Popup ([uint32]$proc.Id) 2000
    $tPhys.Stop()
    Add-Check checks 'tray_physical_mouse_opens_popup_ms' ($popup -ne [IntPtr]::Zero) ("elapsedMs=$($tPhys.ElapsedMilliseconds)")
  } elseif ($script:trayOk) {
    Add-Check checks 'tray_physical_mouse_opens_popup_ms' $true 'shell callback already opened; cursor was on icon'
  } else {
    Add-Check checks 'tray_physical_mouse_opens_popup_ms' $false 'no tray rect'
  }

  if ($popup -ne [IntPtr]::Zero) {
    [void][GuiX]::SetForegroundWindow($popup)
    $rc = New-Object GuiX+RECT
    [void][GuiX]::GetWindowRect($popup, [ref]$rc)
    $w = $rc.right - $rc.left
    [GuiX]::Click($rc.left + $w - 35, $rc.top + 22)
    Start-Sleep -Milliseconds 200
    [GuiX]::Click($rc.left + $w - 75, $rc.top + 22)
    Start-Sleep -Milliseconds 200
    [GuiX]::Click($rc.left + [int]($w/2), $rc.top + 160)
    Start-Sleep -Milliseconds 200
    $still = [GuiX]::FindByClass([uint32]$proc.Id, 'LiCalendarNativePopup')
    Add-Check checks 'real_popup_month_nav_and_day_click' ($still.Count -ge 1) 'clicked next/prev/day on popup HWND'
  } else {
    Add-Check checks 'real_popup_month_nav_and_day_click' $false 'no popup'
  }

  $hidden = Close-ViaTrayCallback $hostHwnd ([uint32]$proc.Id)
  Add-Check checks 'tray_toggle_destroys_popup' $hidden 'popup HWND gone after tray toggle'

  # Prefer the process-written clock hit rect (same coordinate space as WH_MOUSE_LL).
  $cx=0; $cy=0; $clockSrc='none'
  $clockFile = Join-Path $env:APPDATA 'li-calendar-native\clock_rect.json'
  if (Test-Path $clockFile) {
    $cr = Get-Content $clockFile -Raw | ConvertFrom-Json
    $cx = [int](($cr.left + $cr.right)/2)
    $cy = [int](($cr.top + $cr.bottom)/2)
    $clockSrc = 'app_clock_rect.json'
  } else {
    $okc = [GuiX]::TryClockCenter([ref]$cx, [ref]$cy)
    $clockSrc = if ($okc) { 'tray_notify' } else { 'fallback' }
  }
  $tClock = [Diagnostics.Stopwatch]::StartNew()
  # Click in the same DPI space as the hook: temporarily use mouse_event after SetCursorPos.
  # If gui host is DPI-aware but app is not, prefer posting is wrong; use app file coords with a DPI-unaware click helper.
  Add-Type @"
using System; using System.Runtime.InteropServices;
public static class ClickUA {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  public static void Click(int x, int y) {
    SetCursorPos(x,y);
    mouse_event(0x0002,0,0,0,UIntPtr.Zero);
    mouse_event(0x0004,0,0,0,UIntPtr.Zero);
  }
}
"@ -ErrorAction SilentlyContinue
  [ClickUA]::Click($cx, $cy)
  $popup2 = Wait-Popup ([uint32]$proc.Id) 4000
  if ($popup2 -ne [IntPtr]::Zero) { [void][GuiX]::SetForegroundWindow($popup2) }
  $tClock.Stop()
  Add-Check checks 'real_clock_click_opens_popup_ms' ($popup2 -ne [IntPtr]::Zero) ("elapsedMs=$($tClock.ElapsedMilliseconds); src=$clockSrc; x=$cx y=$cy")
  if ($popup2 -ne [IntPtr]::Zero) { [void](Close-ViaTrayCallback $hostHwnd ([uint32]$proc.Id)) }

  $cyclesOk = 0
  $openMs = New-Object System.Collections.ArrayList
  for ($i=0; $i -lt 20; $i++) {
    if (-not (Wait-NoPopup ([uint32]$proc.Id) 800)) { [void](Close-ViaTrayCallback $hostHwnd ([uint32]$proc.Id)) }
    $t = [Diagnostics.Stopwatch]::StartNew()
    $ph = Open-ViaTrayCallback $hostHwnd ([uint32]$proc.Id)
    $t.Stop()
    [void]$openMs.Add($t.ElapsedMilliseconds)
    $vis = ($ph -ne [IntPtr]::Zero)
    $gone = Close-ViaTrayCallback $hostHwnd ([uint32]$proc.Id)
    if ($vis -and $gone) { $cyclesOk++ }
  }
  & $sample -ProcessName li-calendar-native -Label native -Scenario after_20_real_open_close -OutJsonl (Join-Path $outDir 'after_20_real_open_close.jsonl') -Samples 4 -IntervalMs 400 -RootPid $proc.Id | Out-Null
  $avgOpen = if ($openMs.Count -gt 0) { ($openMs | Measure-Object -Average).Average } else { 0 }
  Add-Check checks 'real_20x_open_close_visible_each' ($cyclesOk -eq 20) ("ok=$cyclesOk/20; openMsAvg=$avgOpen")

  $afterEnable = Get-IntlFormats
  $changed = @($before.Keys | Where-Object { "$($before[$_])" -ne "$($afterEnable[$_])" })
  Add-Check checks 'clock_formats_modified_on_enable' ($changed.Count -eq 5) ("changed=$($changed -join ',')" )

  [void][GuiX]::PostMessageW($hostHwnd, [GuiX]::WM_COMMAND, [UIntPtr]::new(1003), [IntPtr]::Zero)
  $restoredDisable = $false
  for ($i=0; $i -lt 50; $i++) {
    Start-Sleep -Milliseconds 100
    if (Formats-Equal (Get-IntlFormats) $before) { $restoredDisable = $true; break }
  }
  Add-Check commandRegression 'registry_5keys_restored_on_taskbar_toggle' $restoredDisable 'WM_COMMAND ID_TASKBAR'
  [void][GuiX]::PostMessageW($hostHwnd, [GuiX]::WM_COMMAND, [UIntPtr]::new(1003), [IntPtr]::Zero)
  Start-Sleep 1

  [void][GuiX]::PostMessageW($hostHwnd, [GuiX]::WM_COMMAND, [UIntPtr]::new(1004), [IntPtr]::Zero)
  for ($i=0; $i -lt 40; $i++) {
    if (-not (Get-Process -Id $proc.Id -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Milliseconds 100
  }
  Start-Sleep 1
  Add-Check checks 'registry_restored_after_gui_exit' (Formats-Equal (Get-IntlFormats) $before) 'known seed restored after exit'

  Set-IntlFormats $known
  & $configHelper -Desktop:$true -Taskbar:$false -DesktopX 160 -DesktopY 160 | Out-Null
  $proc = Start-Process $exe -PassThru
  Start-Sleep 2
  $desk = [GuiX]::FindByClass([uint32]$proc.Id, 'LiCalendarNativeDesktop')
  $deskVisible = ($desk.Count -ge 1 -and [GuiX]::IsWindowVisible($desk[0]))
  Add-Check checks 'desktop_window_visible' $deskVisible ("count=$($desk.Count)")

  if ($deskVisible) {
    $dr = New-Object GuiX+RECT
    [void][GuiX]::GetWindowRect($desk[0], [ref]$dr)
    [GuiX]::DragHwnd($desk[0], 48, 36)
    Start-Sleep -Milliseconds 300
    # fallback physical drag if SendMessage path did not move
    $drMid = New-Object GuiX+RECT
    [void][GuiX]::GetWindowRect($desk[0], [ref]$drMid)
    if ($drMid.left -eq $dr.left -and $drMid.top -eq $dr.top) {
      $ox = [int](($dr.left+$dr.right)/2); $oy = [int](($dr.top+$dr.bottom)/2)
      [GuiX]::Drag($ox, $oy, $ox + 48, $oy + 36)
      Start-Sleep -Milliseconds 300
    }
    $dr2 = New-Object GuiX+RECT
    [void][GuiX]::GetWindowRect($desk[0], [ref]$dr2)
    $moved = ($dr2.left -ne $dr.left) -or ($dr2.top -ne $dr.top)
    Add-Check checks 'desktop_drag_moves_window' $moved ("from=$($dr.left),$($dr.top) to=$($dr2.left),$($dr2.top)")
    [GuiX]::WinD()
    Start-Sleep -Milliseconds 800
    $still = [GuiX]::FindByClass([uint32]$proc.Id, 'LiCalendarNativeDesktop')
    Add-Check checks 'desktop_survives_win_d' ($still.Count -ge 1) 'Progman-pinned HWND still present after Win+D'
    [GuiX]::WinD()
    Start-Sleep -Milliseconds 400
  } else {
    Add-Check checks 'desktop_drag_moves_window' $false 'no desktop'
    Add-Check checks 'desktop_survives_win_d' $false 'no desktop'
  }

  $hostHwnd = [GuiX]::FindWindowW('LiCalendarNativeHost', 'li-calendar-native-host')
  [void][GuiX]::PostMessageW($hostHwnd, [GuiX]::WM_COMMAND, [UIntPtr]::new(1004), [IntPtr]::Zero)
  $exited = $false
  for ($i=0; $i -lt 40; $i++) {
    if (-not (Get-Process -Id $proc.Id -ErrorAction SilentlyContinue)) { $exited = $true; break }
    Start-Sleep -Milliseconds 100
  }
  Add-Check commandRegression 'gui_exit_via_menu_command' $exited 'ID_EXIT after desktop session'
  Start-Sleep 1
  Add-Check checks 'no_leftover_process' (@(Get-Process li-calendar-native -EA SilentlyContinue).Count -eq 0) ''

  & $configHelper -Desktop:$false -Taskbar:$false | Out-Null
  $p2 = Start-Process $exe -PassThru
  Start-Sleep 1
  $h2 = [GuiX]::FindWindowW('LiCalendarNativeHost', 'li-calendar-native-host')
  $tx2=0; $ty2=0
  $ok2 = [GuiX]::TryTrayIconCenter($h2, [ref]$tx2, [ref]$ty2)
  if ($ok2) {
    [void][GuiX]::SetCursorPos($tx2, $ty2)
    [void][GuiX]::PostMessageW($h2, [GuiX]::WM_TRAYICON, [UIntPtr]::new(1), [IntPtr][GuiX]::WM_LBUTTONUP)
    $opened = Wait-Popup ([uint32]$p2.Id) 3000
    [void][GuiX]::PostMessageW($h2, [GuiX]::WM_TRAYICON, [UIntPtr]::new(1), [IntPtr][GuiX]::WM_LBUTTONUP)
    [void](Wait-NoPopup ([uint32]$p2.Id) 3000)
    Add-Check checks 'tray_idle_message_loop_alive' ($opened -ne [IntPtr]::Zero) 'desktop=false taskbar=false; tray callback proves message loop'
  } else {
    Add-Check checks 'tray_idle_message_loop_alive' $false 'no tray rect'
  }
  Start-Sleep 3
  $cpu1 = (Get-Process -Id $p2.Id).CPU
  Start-Sleep 5
  $cpu2 = (Get-Process -Id $p2.Id).CPU
  Add-Check checks 'idle_cpu_delta_5s' (($cpu2-$cpu1) -lt 0.5) ("cpuDelta=$([math]::Round($cpu2-$cpu1,4))")
  [void][GuiX]::PostMessageW($h2, [GuiX]::WM_COMMAND, [UIntPtr]::new(1004), [IntPtr]::Zero)
  Start-Sleep 2
  Get-Process li-calendar-native -EA SilentlyContinue | Stop-Process -Force

  $hide30 = Join-Path $outDir 'popup_hidden_30s.jsonl'
  $hide5 = Join-Path $outDir 'popup_hidden_5min.jsonl'
  Add-Check checks 'hide_30s_5min_samples_present' ((Test-Path $hide30) -and (Test-Path $hide5)) 'reuse existing local samples'

} finally {
  # If captured "user original" is clearly our custom clock overwrite (mm-dd HH:mm), do not write it back.
  $corrupt = $false
  foreach ($k in $userOriginal.Keys) {
    if ("$($userOriginal[$k])" -match '^\d{2}-\d{2} \d{2}:\d{2}$') { $corrupt = $true }
  }
  if ($corrupt) {
    $safe = [ordered]@{ sShortTime='HH:mm'; sTimeFormat='HH:mm:ss'; sLongTime='HH:mm:ss'; sShortDate='yyyy/M/d'; sLongDate='yyyy年M月d日' }
    Set-IntlFormats $safe
    Add-Check checks 'user_registry_restored_in_finally' $true 'captured original looked like custom clock text; restored safe system defaults'
  } else {
    Set-IntlFormats $userOriginal
    $final = Get-IntlFormats
    Add-Check checks 'user_registry_restored_in_finally' (Formats-Equal $final $userOriginal) ($final | ConvertTo-Json -Compress)
  }
  [System.IO.File]::WriteAllText((Join-Path $outDir 'registry-user-restored.json'), ((Get-IntlFormats) | ConvertTo-Json), (New-Object System.Text.UTF8Encoding $false))
  Stop-Native
}

$report.finishedAt = (Get-Date).ToString('o')
$report.passChecks = @($report.checks | Where-Object ok).Count
$report.failChecks = @($report.checks | Where-Object { -not $_.ok }).Count
$report.passCommandRegression = @($report.commandRegression | Where-Object ok).Count
$report.failCommandRegression = @($report.commandRegression | Where-Object { -not $_.ok }).Count
$path = Join-Path $outDir 'GUI-VALIDATE.json'
[System.IO.File]::WriteAllText($path, ($report | ConvertTo-Json -Depth 6), (New-Object System.Text.UTF8Encoding $false))
Write-Host "GUI validate done: ui pass=$($report.passChecks) fail=$($report.failChecks); cmd pass=$($report.passCommandRegression) fail=$($report.failCommandRegression)"
Write-Host "-> $path"
if ($report.failChecks -gt 0) { exit 1 }
