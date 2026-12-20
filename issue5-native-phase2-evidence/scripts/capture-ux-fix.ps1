<#
  Capture UX-reject retest evidence:
  - dual-1224 anim frames (distinct hashes)
  - dual-1224 settled + reduce_motion
  - weather-on popup
#>
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$env:APPDATA = Join-Path $root 'builds\ux-test-config'
$env:LI_CALENDAR_TEST_MODE = '1'
$exe = Join-Path $root 'builds\li-calendar-native.exe'
$outDir = Join-Path $root 'final'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Drawing;
using System.Drawing.Imaging;
using System.Collections.Generic;
public static class CapUx {
  public const uint WM_APP = 0x8000;
  public const uint WM_APP_COMMAND = WM_APP + 40;
  public const int GWL_EXSTYLE = -20;
  public const int WS_EX_LAYERED = 0x80000;
  public const uint LWA_ALPHA = 0x2;
  static CapUx() { SetProcessDPIAware(); }
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string title);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc lp, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder sb, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint msg, UIntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int nCmdShow);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern int SetWindowLong(IntPtr h, int n, int v);
  [DllImport("user32.dll")] public static extern bool SetLayeredWindowAttributes(IntPtr h, uint c, byte a, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left, top, right, bottom; }
  public static IntPtr FindByClass(uint pid, string className) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p != pid) return true;
      var sb = new StringBuilder(256);
      GetClassNameW(h, sb, 256);
      if (sb.ToString() == className) { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  public static IntPtr FindHost() {
    return FindWindowW("LiCalendarNativeHost", "li-calendar-native-host");
  }
  public static IntPtr FindPopup(uint pid) {
    return FindByClass(pid, "LiCalendarNativePopup");
  }
  public static void Cmd(IntPtr host, ulong wp, long lp) {
    PostMessageW(host, WM_APP_COMMAND, new UIntPtr(wp), new IntPtr(lp));
  }
  public static void Capture(IntPtr hwnd, string path) {
    RECT r; GetWindowRect(hwnd, out r);
    int w = Math.Max(1, r.right - r.left);
    int h = Math.Max(1, r.bottom - r.top);
    using (var bmp = new Bitmap(w, h, PixelFormat.Format32bppArgb))
    using (var g = Graphics.FromImage(bmp)) {
      IntPtr hdc = g.GetHdc();
      bool ok = PrintWindow(hwnd, hdc, 2);
      g.ReleaseHdc(hdc);
      if (!ok) {
        // fallback: BitBlt via CopyFromScreen after forcing opaque
        int ex = GetWindowLong(hwnd, GWL_EXSTYLE);
        SetWindowLong(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED);
        SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        g.CopyFromScreen(r.left, r.top, 0, 0, new Size(w, h));
      }
      bmp.Save(path, ImageFormat.Png);
    }
  }
}
"@ -ReferencedAssemblies System.Drawing

function Write-Config([hashtable]$extra) {
  $dir = Join-Path $env:APPDATA 'li-calendar-native'
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  $path = Join-Path $dir 'config.json'
  $obj = [ordered]@{
    desktop_enabled = $false
    taskbar_enabled = $false
    desktop_x = 80
    desktop_y = 80
    theme = 'light'
    calendar_pinned = $true
    footer_visible = $true
    footer_festival = $true
    footer_yiji = $true
    footer_countdown = $true
    custom_tray_clock = $false
    time_format = 'HH:mm'
    date_format = 'ddd yyyy-M-d'
    weather_enabled = $false
    weather_city = ''
    weather_lat = 0.0
    weather_lon = 0.0
    reduce_motion = $false
    autostart = $false
    window_effect = 'acrylic'
    window_effect_enabled = $false
  }
  foreach ($k in $extra.Keys) { $obj[$k] = $extra[$k] }
  $json = ($obj | ConvertTo-Json -Compress)
  [System.IO.File]::WriteAllText($path, $json, (New-Object System.Text.UTF8Encoding $false))
}

function Stop-TestCalendar {
  if (!$st.Proc.HasExited) {
    [CapUx]::Cmd($st.Host, 8, 0)
    if (!$st.Proc.WaitForExit(6000)) { throw 'Test instance did not exit' }
  }
}

function Start-Native {
  $p = Start-Process -FilePath $exe -PassThru
  $hostHwnd = [IntPtr]::Zero
  for ($i = 0; $i -lt 40; $i++) {
    Start-Sleep -Milliseconds 150
    $hostHwnd = [CapUx]::FindByClass([uint32]$p.Id, 'LiCalendarNativeHost')
    if ($hostHwnd -ne [IntPtr]::Zero) { break }
    if ($p.HasExited) { throw "native exited early code=$($p.ExitCode)" }
  }
  if ($hostHwnd -eq [IntPtr]::Zero) { throw 'host window not found' }
  return @{ Proc = $p; Host = $hostHwnd }
}

function Ensure-Popup($hostHwnd, $procId) {
  [CapUx]::Cmd($hostHwnd, 17, 0) # ActivatePopup
  Start-Sleep -Milliseconds 350
  $popup = [CapUx]::FindPopup([uint32]$procId)
  if ($popup -eq [IntPtr]::Zero) {
    [CapUx]::Cmd($hostHwnd, 1, 0) # TogglePopup
    Start-Sleep -Milliseconds 400
    $popup = [CapUx]::FindPopup([uint32]$procId)
  }
  if ($popup -eq [IntPtr]::Zero) { throw 'popup not found' }
  [CapUx]::ShowWindow($popup, 5) | Out-Null
  [CapUx]::SetForegroundWindow($popup) | Out-Null
  return $popup
}

function Select-Day($hostHwnd, [datetime]$d) {
  $ymd = $d.Year * 10000 + $d.Month * 100 + $d.Day
  [CapUx]::Cmd($hostHwnd, 10, [int64]$ymd)
}

$hashes = @{}

# --- dual anim frames ---
if (Get-Process li-calendar-native -ErrorAction SilentlyContinue) {throw 'Existing calendar instance'}
Write-Config @{ reduce_motion = $false; weather_enabled = $false }
$st = Start-Native
$popup = Ensure-Popup $st.Host $st.Proc.Id
Select-Day $st.Host ([datetime]'2026-12-24')
# Capture mid-animation frames quickly after re-select
Select-Day $st.Host ([datetime]'2026-12-19')
Start-Sleep -Milliseconds 50
Select-Day $st.Host ([datetime]'2026-12-24')
$framePaths = @(
  (Join-Path $outDir 'dual-1224-anim-f0.png'),
  (Join-Path $outDir 'dual-1224-anim-f1.png'),
  (Join-Path $outDir 'dual-1224-anim-f2.png'),
  (Join-Path $outDir 'dual-1224-anim-on.png')
)
[CapUx]::Capture($popup, $framePaths[0])
Start-Sleep -Milliseconds 90
[CapUx]::Capture($popup, $framePaths[1])
Start-Sleep -Milliseconds 110
[CapUx]::Capture($popup, $framePaths[2])
Start-Sleep -Milliseconds 250
[CapUx]::Capture($popup, $framePaths[3])
Start-Sleep -Milliseconds 200
$settled = Join-Path $outDir 'dual-1224-settled.png'
[CapUx]::Capture($popup, $settled)
Stop-TestCalendar

# --- reduce motion ---
Write-Config @{ reduce_motion = $true; weather_enabled = $false }
$st = Start-Native
$popup = Ensure-Popup $st.Host $st.Proc.Id
Select-Day $st.Host ([datetime]'2026-12-24')
Start-Sleep -Milliseconds 200
$rm = Join-Path $outDir 'dual-1224-reduce-motion.png'
[CapUx]::Capture($popup, $rm)
Stop-TestCalendar

# --- weather ---
Write-Config @{
  reduce_motion = $false
  weather_enabled = $true
  weather_city = 'Beijing'
  weather_lat = 39.9042
  weather_lon = 116.4074
}
$st = Start-Native
$popup = Ensure-Popup $st.Host $st.Proc.Id
Select-Day $st.Host ([datetime]'2026-12-24')
# Allow Open-Meteo fetch
Start-Sleep -Seconds 3.5
$wx = Join-Path $outDir 'weather-on-1224.png'
[CapUx]::Capture($popup, $wx)
Stop-TestCalendar

foreach ($p in (@($framePaths) + @($settled, $rm, $wx))) {
  if (Test-Path $p) {
    $h = (Get-FileHash $p -Algorithm SHA256).Hash
    $hashes[(Split-Path $p -Leaf)] = $h
    Write-Output ("{0} {1}" -f (Split-Path $p -Leaf), $h)
  }
}

# Prove anim frames are not identical blobs
$unique = ($framePaths | ForEach-Object { (Get-FileHash $_ -Algorithm SHA256).Hash } | Select-Object -Unique).Count
Write-Output ("anim_unique_hashes={0}/{1}" -f $unique, $framePaths.Count)
$summary = [ordered]@{
  anim_unique = $unique
  anim_total = $framePaths.Count
  hashes = $hashes
  captured_at = (Get-Date).ToString('o')
}
$summaryPath = Join-Path $outDir 'UX-RETEST-HASHES.json'
($summary | ConvertTo-Json -Depth 5) | Set-Content -Path $summaryPath -Encoding UTF8
Write-Output "wrote $summaryPath"
