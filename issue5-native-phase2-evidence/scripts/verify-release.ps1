param([Parameter(Mandatory)][ValidateSet("ui","life","matrix","ops","burst","day","dialogs","interaction","dpi","widget","clock","smoke","effects","hit")][string]$Mode,
      [Parameter(Mandatory)][string]$InstalledExe,
      [Parameter(Mandatory)][Alias('CandidateHash')][ValidatePattern('^[0-9A-Fa-f]{64}$')][string]$ExpectedHash,
      [string]$OutputDirectory = "$PSScriptRoot/../release-check/v0.1.1",
      [switch]$IsolatedWindowsAccount, [switch]$CurrentAccount, [string]$BackupDirectory, [switch]$OriginalMachine,
      [string]$TestUserSid, [string]$ProtectedSidFile, [string]$RecoveryReference,
      [ValidateSet(96,144)][int]$ExpectedDpi=144, [switch]$WideWidget, [switch]$SearchOnly)
$ErrorActionPreference="Stop"
. "$PSScriptRoot/installed-guard.ps1"
$hosted=$env:GITHUB_ACTIONS -eq 'true' -and $env:LI_CALENDAR_RUNNER -eq 'github-hosted'
$testSession=(Get-Process -Id $PID).SessionId
$testSid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$exe=(Get-Item -LiteralPath $InstalledExe).FullName
$sha=(Get-FileHash -LiteralPath $exe).Hash
if ($sha -ne $ExpectedHash) {throw "Unexpected installed EXE hash: $sha"}
if ($CurrentAccount -and $hosted) {throw 'Conflicting account modes'}
if ($Mode -in 'ops','dpi' -and !$CurrentAccount -and !$IsolatedWindowsAccount) {throw 'Explicit account mode required'}
$registration=Initialize-InstalledTest
$originalEnv=@($env:APPDATA,$env:LOCALAPPDATA,$env:LI_CALENDAR_TEST_MODE,$env:LI_CALENDAR_LIFECYCLE_LOG)
$cursorBefore=$null
$accountBefore=$null
try {
$outDir=Join-Path ([IO.Path]::GetFullPath($OutputDirectory)) "$Mode-$([guid]::NewGuid())"
$env:LOCALAPPDATA=Join-Path $outDir 'local'
$env:LI_CALENDAR_TEST_MODE="1"
New-Item -ItemType Directory -Force $outDir | Out-Null
Write-Host "Evidence: $outDir"
if ($Mode -in 'clock','ops' -or ($hosted -and $Mode -eq 'interaction')) {
  $accountBefore=Save-AccountBaseline $outDir
}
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
  [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h); static CapUx() { SetProcessDPIAware(); }
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string title);
  [StructLayout(LayoutKind.Sequential)] struct Point {public int x,y;}
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, int x, int y, int delta, UIntPtr extra);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int height,uint flags);
  [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr h,int index);
  public static void FocusPopup(IntPtr h) {
    RECT r;
    if (!GetWindowRect(h, out r)) throw new Exception("No monthly calendar");
    Point pt = new Point {x=r.left+85,y=r.top+25};
    bool raise=(GetWindowLongW(h,-20)&8)==0;
    try {
      if(raise) SetWindowPos(h,(IntPtr)(-1),0,0,0,0,0x13);
      System.Threading.Thread.Sleep(100);
      if(WindowFromPoint(pt)!=h || !SetCursorPos(pt.x,pt.y) || WindowFromPoint(pt)!=h) throw new Exception("Calendar header not accessible");
      mouse_event(2,0,0,0,UIntPtr.Zero);
      mouse_event(4,0,0,0,UIntPtr.Zero);
      System.Threading.Thread.Sleep(180);
    } finally { if(raise) SetWindowPos(h,(IntPtr)(-2),0,0,0,0,0x13); }
  }
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr window,int flag);
  public static bool OnTaskbar(int x,int y) {
    IntPtr root=GetAncestor(WindowFromPoint(new Point{x=x,y=y}),2);
    return root!=IntPtr.Zero && root==FindWindowW("Shell_TrayWnd",null);
  }
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc lp, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder sb, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint msg, UIntPtr w, IntPtr l);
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
      if (!ok) throw new Exception("PrintWindow failed");
      bmp.Save(path, ImageFormat.Png);
    }
  }
}
"@ -ReferencedAssemblies System.Drawing

if ($Mode -in 'interaction','clock','ops','dpi','widget','dialogs','effects','hit') {
  [void][CapUx]::SetProcessDPIAware()
  Add-Type -AssemblyName System.Windows.Forms
  $cursorBefore=[Windows.Forms.Cursor]::Position
}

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
    custom_tray_clock = ($Mode -eq 'ops')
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

function Wait-Popup($visible) {
  $timer=[Diagnostics.Stopwatch]::StartNew()
  do {
    $h=[CapUx]::FindPopup($p.Id)
    if (($visible -and [CapUx]::IsWindowVisible($h)) -or (!$visible -and !$h.ToInt64())) {return $h}
    Start-Sleep -Milliseconds 10
  } while ($timer.Elapsed.TotalSeconds -lt 5)
  throw "popup timeout $visible"
}
function Invoke-Case($label,$wx,$desk,[scriptblock]$action,[scriptblock]$prepare) {
  if ([CapUx]::FindHost().ToInt64() -or (Get-CalendarConflict)) {throw 'existing instance'}
  $rec=$null
  $env:APPDATA=Join-Path $outDir "$label-config"
  $env:LI_CALENDAR_LIFECYCLE_LOG=Join-Path $outDir "$label-lifecycle.log"
  Write-Config @{weather_enabled=$wx;weather_city='Beijing';weather_lat=39.9042;weather_lon=116.4074;desktop_enabled=$desk}
  if ($prepare) { & $prepare }
  $registration=Get-VerifiedInstall
  $t=[Diagnostics.Stopwatch]::StartNew()
  $p=Start-Process -FilePath $exe -PassThru
  $hw=[IntPtr]::Zero
  try {
    do {
      $hw=[CapUx]::FindByClass($p.Id,'LiCalendarNativeHost')
      if ($t.Elapsed.TotalSeconds -gt 5 -or $p.HasExited) {throw 'host unavailable'}
      if (!$hw.ToInt64()) {Start-Sleep -Milliseconds 10}
    } until ($hw.ToInt64())
    $hostMs=$t.ElapsedMilliseconds
    if ($Mode -eq 'burst') {
      # Time the PID-bound host before CIM queries. Publish only after full verification.
      if ($p.HasExited -or $p.SessionId -ne $testSession -or $p.MainModule.FileName -ne $exe) {throw 'Unexpected image'}
      [Probe]::Ping($hw)
      $hostRespondMs=$t.ElapsedMilliseconds
      $networkStart=[datetime]::Now.ToString('o')
      $networkSamples=@(Measure-Burst $p 4000)
    }
    Confirm-TestImage $p
    $running=$p.MainModule.FileName
    $runningHash=(Get-FileHash -LiteralPath $running).Hash
    if ($running -ne $exe -or $runningHash -ne $ExpectedHash) {throw 'Running EXE mismatch'}
    $rec=[ordered]@{cores=[Environment]::ProcessorCount;sha256=$runningHash;path=$running;pid=$p.Id;host_ms=$hostMs;start=$p.StartTime.ToString('o');weather=$wx;desktop=$desk}
    $rec.install_location=$registration.InstallLocation
    $rec.display_icon=$registration.DisplayIcon
    $rec.version=$registration.DisplayVersion
    $rec.installed_sha256=$sha
    $rec.owner_verified=$true
    $rec.local_isolated=(!$hosted -and [bool]$IsolatedWindowsAccount)
    $rec.account_mode=if ($hosted) {'hosted'} elseif ($CurrentAccount) {'current'} else {'isolated'}
    $rec.original_machine=(!$hosted -and [bool]$OriginalMachine)
    $rec.session=$p.SessionId
    & $action
  } finally {
    if (!$p.HasExited -and $hw.ToInt64() -and [CapUx]::FindByClass($p.Id,'LiCalendarNativeHost') -eq $hw) {
      [CapUx]::Cmd($hw,8,0)
      if (!$p.WaitForExit(6000)) {throw 'exit timeout'}
    }
    if ($rec) {
      if (!$p.HasExited) {throw 'Test PID is still running; inspect before continuing'}
      $rec.exit=$p.ExitCode
      $rec.remaining=@(Get-CalendarConflict).Count
      if ($Mode -eq 'ops') {$rec.after_exit=Read-Formats}
      $logFile = $env:LI_CALENDAR_LIFECYCLE_LOG
      $rec.log=[IO.File]::ReadAllLines($logFile)
      $rec | ConvertTo-Json -Depth 8 | Set-Content "$outDir/$label.json" -Encoding UTF8
      "$label $($rec.log -match 'weather')"
    }
  }
}
if ($Mode -eq 'smoke') {
  Invoke-Case 'smoke' $false $false {
    [CapUx]::Cmd($hw,17,0)
    $popup=Wait-Popup $true
    Start-Sleep -Milliseconds 400
    $rec.dpi=[CapUx]::GetDpiForWindow($popup)
    [CapUx]::Capture($popup,"$outDir/smoke.png")
  }
  return
}
if ($Mode -in 'effects','hit') {
  . "$PSScriptRoot/observe-surface.ps1"
  return
}
if ($Mode -eq 'widget') {
  . "$PSScriptRoot/observe-widget.ps1"
  return
}
if ($Mode -eq 'day') {
  Invoke-Case 'day' $false $false {
    [CapUx]::Cmd($hw,17,0)
    $popup=Wait-Popup $true
    Start-Sleep -Milliseconds 400
    [CapUx]::Capture($popup,"$outDir/today.png")
    1..3 | ForEach-Object { [CapUx]::Cmd($hw,7,0) }
    # Keep the next real timer out of the simulated sequence, even across midnight.
    Start-Sleep -Seconds 65
    [CapUx]::Capture($popup,"$outDir/browsing.png")
    $now=Get-Date
    $tomorrow=[long]$now.AddDays(1).ToString('yyyyMMdd')
    [CapUx]::Cmd($hw,9,$tomorrow)
    [CapUx]::Cmd($hw,9,$tomorrow)
    Start-Sleep -Milliseconds 300
    [CapUx]::Capture($popup,"$outDir/browsing-next-day.png")
    [CapUx]::Cmd($hw,9,([long]$now.ToString('yyyyMMdd')))
    [CapUx]::Cmd($hw,9,([long]$now.ToString('yyyyMMdd')))
    Start-Sleep -Milliseconds 300
    [CapUx]::Capture($popup,"$outDir/browsing-restored.png")
  }
  Invoke-Case 'markers' $true $true {
    $desktop=[CapUx]::FindByClass($p.Id,'LiCalendarNativeDesktop')
    if (![CapUx]::IsWindowVisible($desktop)) {throw 'missing desktop'}
    $startup="$env:APPDATA/li-calendar-native/startup.log"
    $deadline=(Get-Date).AddSeconds(45)
    while (!(Select-String -LiteralPath $startup -Pattern "pid=$($p.Id) .*weather_forecast_applied days=[1-9]" -Quiet)) {
      if ((Get-Date) -ge $deadline) {throw 'BLOCKED: missing forecast'}
      Start-Sleep -Milliseconds 250
    }
    [CapUx]::Cmd($hw,17,0)
    $popup=Wait-Popup $true
    $rec.index=0
    foreach ($offset in 0,1,0) {
      $now=Get-Date
      [CapUx]::Cmd($hw,9,([long]$now.AddDays($offset).ToString('yyyyMMdd')))
      Start-Sleep -Milliseconds 350
      [CapUx]::Capture($popup,"$outDir/marker-$($rec.index)-$offset.png")
      [CapUx]::Capture($desktop,"$outDir/desktop-$($rec.index)-$offset.png")
      $rec.index=1+[int]$rec.index
    }
  }
  $rolls=@(Get-Content -LiteralPath "$outDir/day-lifecycle.log" | Select-String 'calendar_day_rolled')
  if ($rolls.Count -ne 2 -or $rolls[0].Line.Split(' ')[-1] -ne $rolls[1].Line.Split(' ')[-1]) {
    throw 'Expected one update per simulated date and a stable browsed month.'
  }
}
if ($Mode -eq 'ui') {
  foreach ($wx in $true,$false) {
    Invoke-Case "ui-$wx" $wx $false {
      [CapUx]::Cmd($hw,17,0)
      $popup=Wait-Popup $true
      $rec.dpi=[CapUx]::GetDpiForWindow($popup)
      if ($wx) {
        Start-Sleep -Seconds 12
        [CapUx]::Capture($popup,"$outDir/forecast-first-request.png")
        $startup="$env:APPDATA/li-calendar-native/startup.log"
        if (!(Select-String -LiteralPath $startup -Pattern "pid=$($p.Id) .*weather_forecast_applied days=[1-9]" -Quiet)) {
          Start-Sleep -Seconds 30
          [CapUx]::Capture($popup,"$outDir/forecast-retry.png")
        }
      }
      foreach ($day in 20261219,20261224,20270101) {
        [CapUx]::Cmd($hw,10,$day)
        Start-Sleep -Milliseconds 600
        [CapUx]::Capture($popup,"$outDir/$wx-$day.png")
      }
    }
  }
  # A second independent profile lets us observe a real transport failure
  # and the visible calendar's retry, without changing network settings.
  Invoke-Case 'forecast-repeat' $true $false {
    [CapUx]::Cmd($hw,17,0)
    $popup=Wait-Popup $true
    $startup="$env:APPDATA/li-calendar-native/startup.log"
    Start-Sleep -Seconds 12
    [CapUx]::Capture($popup,"$outDir/repeat-first.png")
    if (!(Select-String -LiteralPath $startup -Pattern "pid=$($p.Id) .*weather_forecast_applied days=[1-9]" -Quiet)) {
      Start-Sleep -Seconds 30
      [CapUx]::Capture($popup,"$outDir/repeat-after-retry.png")
    }
  }
}
if ($Mode -in 'dialogs','dpi') {
  Add-Type -AssemblyName System.Windows.Forms
  function Wait-Window([string]$class,[bool]$visible) {
    $deadline=(Get-Date).AddSeconds(5)
    do {
      $handle=[CapUx]::FindByClass($p.Id,$class)
      if ([CapUx]::IsWindowVisible($handle) -eq $visible) {return $handle}
      Start-Sleep -Milliseconds 50
    } until ((Get-Date) -ge $deadline)
    throw "Window '$class' did not reach visibility $visible"
  }
  function Send-To([IntPtr]$window,[string]$keys) {
    [void][CapUx]::SetForegroundWindow($window)
    Start-Sleep -Milliseconds 100
    if ([CapUx]::GetForegroundWindow() -ne $window -and [CapUx]::FindPopup($p.Id) -eq $window) {
      [CapUx]::FocusPopup($window)
      Start-Sleep -Milliseconds 300
    }
    if ([CapUx]::GetForegroundWindow() -ne $window) {throw 'Cannot send keys to an unfocused test window.'}
    [Windows.Forms.SendKeys]::SendWait($keys)
  }
  function Test-SettingsPlacement($popup,$settings) {
    $panel=New-Object CapUx+RECT
    $window=New-Object CapUx+RECT
    if (![CapUx]::IsWindowVisible($settings) -or ![CapUx]::IsWindowVisible($popup) -or
        ![CapUx]::GetWindowRect($popup,[ref]$panel) -or ![CapUx]::GetWindowRect($settings,[ref]$window)) {
      throw 'Expected both the pinned calendar and settings on this display.'
    }
    $rec["placement_$theme"]=@{
      popup=@($panel.left,$panel.top,$panel.right,$panel.bottom)
      settings=@($window.left,$window.top,$window.right,$window.bottom)
      clear=($panel.right -le $window.left -or $panel.left -ge $window.right -or
             $panel.bottom -le $window.top -or $panel.top -ge $window.bottom)
    }
  }
  if ($Mode -eq 'dpi') {
    function Save-DpiView($window,$name) {
      $dpi=[CapUx]::GetDpiForWindow($window)
      if ($dpi -ne $ExpectedDpi) {throw "BLOCKED: $name has DPI $dpi, expected $ExpectedDpi"}
      $rect=New-Object CapUx+RECT
      if (![CapUx]::GetWindowRect($window,[ref]$rect)) {throw "No bounds for $name"}
      $area=[Windows.Forms.Screen]::FromHandle($window).WorkingArea
      $rec.views+=@{name=$name;dpi=$dpi;work=$area.ToString()
        bounds=@($rect.left,$rect.top,$rect.right,$rect.bottom)
        inside=($rect.left -ge $area.Left -and $rect.top -ge $area.Top -and $rect.right -le $area.Right -and $rect.bottom -le $area.Bottom)}
      [CapUx]::Capture($window,"$outDir/$name.png")
      if (!$CurrentAccount -and $name -in 'light-today','light-jump','dark-settings-bottom') {
        $image=New-Object Drawing.Bitmap($area.Width,$area.Height)
        $g=[Drawing.Graphics]::FromImage($image)
        try {
          $g.CopyFromScreen($area.Location,[Drawing.Point]::Empty,$area.Size)
          $image.Save("$outDir/work-$name.png",[Drawing.Imaging.ImageFormat]::Png)
        } finally { $g.Dispose(); $image.Dispose() }
      }
    }
    Invoke-Case 'dpi' $true $false {
      [CapUx]::Cmd($hw,17,0)
      $popup=Wait-Popup $true
      $rec.views=@()
      Start-Sleep -Milliseconds 400
      Save-DpiView $popup 'first'
      $startup="$env:APPDATA/li-calendar-native/startup.log"
      $end=(Get-Date).AddSeconds(45)
      $observedDelay=$false
      do {
        Start-Sleep -Milliseconds 250
        if (!$observedDelay -and (Get-Date) -ge $end.AddSeconds(-33)) {
          Save-DpiView $popup 'delayed-forecast'
          $observedDelay=$true
        }
        $rec.forecast=Select-String -LiteralPath $startup -Pattern "pid=$($p.Id) .*weather_forecast_applied days=[1-9]\d* temps=[1-9]" -Quiet
      } until ($rec.forecast -or (Get-Date) -gt $end)
      foreach ($theme in 'light','dark') {
        if ($theme -eq 'dark') { [CapUx]::Cmd($hw,15,0); Start-Sleep -Milliseconds 250 }
        Save-DpiView $popup "$theme-today"
        [CapUx]::Cmd($hw,11,0)
        $settings=Wait-Window 'LiCalendarNativeSettings' $true
        Start-Sleep -Milliseconds 350
        Test-SettingsPlacement $popup $settings
        Save-DpiView $settings "$theme-settings-top"
        [void][CapUx]::PostMessageW($settings,0x115,[UIntPtr]::new(7),[IntPtr]::Zero)
        Start-Sleep -Milliseconds 250
        Save-DpiView $settings "$theme-settings-bottom"
        if (!$rec["placement_$theme"]['clear']) {throw "Pinned popup covers settings at $ExpectedDpi DPI"}
        $button=if ($theme -eq 'light') {2201} else {2202}
        $target=[CapUx]::GetDlgItem($settings,$button)
        if (!$target.ToInt64()) {throw 'Missing settings button'}
        [void][CapUx]::PostMessageW($target,0xf5,[UIntPtr]::Zero,[IntPtr]::Zero)
        $null=Wait-Window 'LiCalendarNativeSettings' $false
        [CapUx]::Cmd($hw,17,0)
        Start-Sleep -Milliseconds 250
        foreach ($date in '2028-02-29','2025-10-11','2026-12-23') {
          Send-To $popup '^g'
          $dialog=Wait-Window '#32770' $true
          if ($date -eq '2028-02-29') { Save-DpiView $dialog "$theme-jump" }
          Send-To $dialog ("^a"+$date+"{ENTER}")
          $null=Wait-Window '#32770' $false
          Start-Sleep -Milliseconds 300
          Save-DpiView $popup "$theme-$date"
        }
        [CapUx]::Cmd($hw,10,20261224)
        $timer=[Diagnostics.Stopwatch]::StartNew()
        foreach ($ms in 50,800,1500,1600,1750,2300,2850,3050,3300) {
          while ($timer.ElapsedMilliseconds -lt $ms) {Start-Sleep -Milliseconds 5}
          Save-DpiView $popup "$theme-dec24-$($timer.ElapsedMilliseconds)"
        }
        [CapUx]::Cmd($hw,13,0)
        Start-Sleep -Milliseconds 350
      }
    }
    $record=Get-Content "$outDir/dpi.json" -Raw | ConvertFrom-Json
    if (!$record.forecast) {throw 'BLOCKED: no valid forecast for the installed process.'}
    if ($record.views | Where-Object { !$_.inside }) {throw 'Out-of-work-area window in dpi.json.'}
    Write-Host 'Inspect all images, timing and bounds before assigning a visual result.'
    return
  }
  Invoke-Case 'dialogs' $false $false {
    [CapUx]::Cmd($hw,17,0)
    $popup=Wait-Popup $true
    $rec.dpi=[CapUx]::GetDpiForWindow($popup)
    foreach ($theme in 'light','dark') {
      if ($theme -eq 'dark') { [CapUx]::Cmd($hw,15,0); Start-Sleep -Milliseconds 200 }
      [CapUx]::Cmd($hw,11,0)
      $settings=Wait-Window 'LiCalendarNativeSettings' $true
      Start-Sleep -Milliseconds 250
      Test-SettingsPlacement $popup $settings
      [CapUx]::Capture($settings,"$outDir/settings-$theme.png")
      if ($hosted -or $IsolatedWindowsAccount) {
        $area=[Windows.Forms.Screen]::FromHandle($settings).WorkingArea
        $image=New-Object Drawing.Bitmap($area.Width,$area.Height)
        $g=[Drawing.Graphics]::FromImage($image)
        try {
          $g.CopyFromScreen($area.Location,[Drawing.Point]::Empty,$area.Size)
          $image.Save("$outDir/work-settings-$theme.png",[Drawing.Imaging.ImageFormat]::Png)
        } finally { $g.Dispose(); $image.Dispose() }
      }
      if (!$rec["placement_$theme"]['clear']) {throw 'Pinned popup covers settings at 100%'}
      foreach ($pos in 3,7) {
        [void][CapUx]::PostMessageW($settings,0x115,[UIntPtr]::new($pos),[IntPtr]::Zero)
        Start-Sleep -Milliseconds 250
        [CapUx]::Capture($settings,"$outDir/settings-$theme-$pos.png")
      }
      [void][CapUx]::PostMessageW($settings,0x0010,[UIntPtr]::Zero,[IntPtr]::Zero)
      $null=Wait-Window 'LiCalendarNativeSettings' $false
      Send-To $popup '^g'
      $jump=Wait-Window '#32770' $true
      try {
        [CapUx]::Capture($jump,"$outDir/date-$theme.png")
        if ($theme -eq 'light') {
          Send-To $jump '{END}+{HOME}2028-02-29{ENTER}'
          $null=Wait-Window '#32770' $false
          [CapUx]::Capture($popup,"$outDir/leap-day.png")
        } else {
          Send-To $jump '{END}+{HOME}2027-02-29{ENTER}'
          if (!(Wait-Window '#32770' $true).ToInt64()) {throw 'Invalid date did not keep the dialog open.'}
          [CapUx]::Capture($jump,"$outDir/invalid-date.png")
          Send-To $jump '{ESC}'
          $null=Wait-Window '#32770' $false
          [CapUx]::Capture($popup,"$outDir/after-cancel.png")
        }
      } finally {
        if ([CapUx]::IsWindowVisible($jump)) {
          [void][CapUx]::PostMessageW($jump,0x0010,[UIntPtr]::Zero,[IntPtr]::Zero)
        }
      }
    }
  }
  $jumps=@(Get-Content -LiteralPath $env:LI_CALENDAR_LIFECYCLE_LOG | Select-String 'jump_date')
  if ($jumps.Count -ne 1 -or $jumps[0].Line -notmatch 'jump_date 2028-02-29$') {throw 'Unexpected date navigation history.'}
}
function Read-Memory {
  $p.Refresh()
  $perf=Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($p.Id)"
  if (!$perf.WorkingSetPrivate -or $p.HasExited) {throw 'missing PWS'}
  [ordered]@{time=[datetime]::Now.ToString('o');pb=[long]$p.PrivateMemorySize64;pws=[long]$perf.WorkingSetPrivate;cpu_ms=[double]$p.TotalProcessorTime.TotalMilliseconds;handles=[int]$p.HandleCount;peak_ws=[long]$p.PeakWorkingSet64;popup=[CapUx]::FindPopup($p.Id).ToInt64()}
}
if ($Mode -eq 'life') {
  Invoke-Case 'desktop-check' $true $true {
    Start-Sleep -Seconds 4
    $desktop=[CapUx]::FindByClass($p.Id,'LiCalendarNativeDesktop')
    if (![CapUx]::IsWindowVisible($desktop)) {throw 'missing desktop'}
    $rec.dpi=[CapUx]::GetDpiForWindow($desktop)
    [CapUx]::Capture($desktop,"$outDir/desktop-check.png")
  }
  Invoke-Case 'life' $true $false {
    Start-Sleep -Seconds 4
    $rec.cycles=@()
    for ($i=1;$i -le 20;$i++) {
      $timer=[Diagnostics.Stopwatch]::StartNew()
      [CapUx]::Cmd($hw,17,0)
      $popup=Wait-Popup $true
      $open=$timer.ElapsedMilliseconds
      Start-Sleep -Milliseconds 350
      if ($i -in 1,10,20) {$rec["open$i"]=Read-Memory}
      $timer.Restart()
      [CapUx]::Cmd($hw,3,0)
      $null=Wait-Popup $false
      $rec.cycles+=@{open_ms=$open;destroy_ms=$timer.ElapsedMilliseconds}
      Start-Sleep -Milliseconds 100
    }
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $rec.hidden=@()
    foreach ($sec in 0,30,60,90,120,150,180,210,240,270,300) {
      while ($watch.Elapsed.TotalSeconds -lt $sec) {Start-Sleep -Milliseconds 100}
      $row=Read-Memory
      $row.elapsed_ms=$watch.ElapsedMilliseconds
      if ($row.popup) {throw 'popup while hidden'}
      $rec.hidden+=$row
      $row | ConvertTo-Json -Compress
    }
    [CapUx]::Cmd($hw,17,0)
    $null=Wait-Popup $true
    $rec.reopened_ms=$watch.ElapsedMilliseconds-$row.elapsed_ms
  }
}
if ($Mode -eq 'matrix') {
  $missingForecast = @()
  foreach ($round in 1..3) {
    foreach ($wx in $false,$true) {
      foreach ($desk in $false,$true) {
        $scenario = "r$round-w$wx-d$desk"
        $sample = {
          if ($wx) {
            $startupLog="$env:APPDATA/li-calendar-native/startup.log"
            $weatherDeadline=(Get-Date).AddSeconds(45)
            do {
              $applied=(Test-Path -LiteralPath $startupLog) -and (Select-String -LiteralPath $startupLog -Pattern "pid=$($p.Id) .*weather_forecast_applied days=[1-9]" -Quiet)
              if (!$applied) { Start-Sleep -Milliseconds 250 }
            } until ($applied -or (Get-Date) -ge $weatherDeadline)
            if (!$applied) {throw [TimeoutException]::new('No forecast applied for this process; weather-on sample is invalid.')}
          } else {
            Start-Sleep -Seconds 5
          }
          $desktop=[CapUx]::FindByClass($p.Id,'LiCalendarNativeDesktop')
          $rec.desktop_visible=[CapUx]::IsWindowVisible($desktop)
          if ($rec.desktop_visible -ne $desk) {throw 'unexpected desktop state'}
          $rec.samples=@()
          $rec.sample_start=[datetime]::Now.ToString("o")
          foreach ($i in 1..6) {
            $row=Read-Memory
            $row.desktop_visible=[CapUx]::IsWindowVisible([CapUx]::FindByClass($p.Id,'LiCalendarNativeDesktop'))
            if ($row.desktop_visible -ne $desk) {throw 'desktop visibility changed while sampling'}
            if ($row.popup) {throw 'popup in idle sample'}
            $children=@(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id)")
            $row.children=$children.Count
            if ($children.Count) {throw 'child process needs tree measurement'}
            $rec.samples+=$row
            if ($i -lt 6) {Start-Sleep -Milliseconds 900}
          }
          if ($desk -and $round -eq 1) {[CapUx]::Capture($desktop,"$outDir/desktop-$wx.png")}
        }
        try {
          Invoke-Case $scenario $wx $desk $sample
        } catch [TimeoutException] {
          Write-Warning "$scenario had no forecast. Retrying with a fresh process and profile."
          try {
            Invoke-Case "$scenario-retry" $wx $desk $sample
          } catch [TimeoutException] {
            $missingForecast += $scenario
          }
        }
      }
    }
  }
  if ($missingForecast) {throw "Weather forecast unavailable for: $($missingForecast -join ', ')"}
}

function Read-Formats {
  $k=Get-Item 'HKCU:\Control Panel\International'
  $values=[ordered]@{}
  foreach ($name in 'sShortTime','sTimeFormat','sLongTime','sShortDate','sLongDate') {
    $values[$name]=$k.GetValue($name)
  }
  return $values
}
if ($Mode -in 'interaction','clock') {
  . "$PSScriptRoot/observe-interaction.ps1"
}
if ($Mode -eq 'ops' -or $Mode -eq 'burst') {
  Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Probe {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f,int x,int y,uint d,UIntPtr e);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h,uint m,IntPtr w,IntPtr l,uint flags,uint ms,out IntPtr result);
  [DllImport("psapi.dll")] static extern bool GetProcessMemoryInfo(IntPtr h,[In,Out] long[] data,int cb);
  [DllImport("ntdll.dll")] static extern int NtQuerySystemInformation(int kind,IntPtr data,int len,out int used);
  // x64 SYSTEM_PROCESS_INFORMATION: WorkingSetPrivateSize at 8, UniqueProcessId at 80.
  static readonly int capacity=16*1024*1024;
  static readonly IntPtr buffer=Marshal.AllocHGlobal(capacity);
  public static long[] Mem(IntPtr h,int pid) {
    long[] data=new long[10];
    data[0]=80;
    if (!GetProcessMemoryInfo(h,data,80)) throw new Exception("GetProcessMemoryInfo");
    int used;
    if (IntPtr.Size!=8 || NtQuerySystemInformation(5,buffer,capacity,out used)!=0)
      throw new Exception("SystemProcessInformation unavailable");
    for (int offset=0;offset+88<=used;) {
      IntPtr item=IntPtr.Add(buffer,offset);
      if (Marshal.ReadInt64(item,80)==pid) {
        long pws=Marshal.ReadInt64(item,8);
        if (pws<=0) throw new Exception("empty private working set");
        return new long[]{data[9],pws};
      }
      int next=Marshal.ReadInt32(item);
      if (next<=0) break;
      offset+=next;
    }
    throw new Exception("target pid missing");
  }
  public static void Release() {Marshal.FreeHGlobal(buffer);}
  public static void Ping(IntPtr hwnd) {
    IntPtr result;
    if (SendMessageTimeoutW(hwnd,0,IntPtr.Zero,IntPtr.Zero,2,2000,out result)==IntPtr.Zero) throw new Exception("No WM_NULL response");
  }
}
"@
}
if ($Mode -eq 'ops') {
  Add-Type -AssemblyName System.Windows.Forms
  function Invoke-ClockClick {
    $r=Get-Content "$env:APPDATA/li-calendar-native/clock_rect.json" -Raw | ConvertFrom-Json
    $pos=[Windows.Forms.Cursor]::Position
    try {
      if ($r.right -le $r.left -or $r.bottom -le $r.top) {throw 'clock bounds'}
      if (![CapUx]::OnTaskbar(($r.left+$r.right)/2,($r.top+$r.bottom)/2)) {throw 'BLOCKED: clock covered'}
      if (![Probe]::SetCursorPos(($r.left+$r.right)/2,($r.top+$r.bottom)/2)) {throw 'cursor'}
      [Probe]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
      [Probe]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
    } finally {[Windows.Forms.Cursor]::Position=$pos}
    return $r
  }
  Invoke-Case 'ops' $false $false {
    $rec.before=Read-Formats
    if (Get-CalendarConflict | Where-Object ProcessId -ne $p.Id) {throw "unexpected calendar running"}
    [CapUx]::Cmd($hw,5,0)
    Start-Sleep -Milliseconds 1200
    $rec.during=Read-Formats
    if ($rec.during.sShortDate -ne 'ddd yyyy-M-d') {throw 'clock not ready'}
    $rec.clock=Invoke-ClockClick
    $popup=Wait-Popup $true
    [Probe]::Ping($popup)
    $rec.open_hwnd=$popup.ToInt64()
    [CapUx]::Capture($popup,"$outDir/clock-open.png")
    $second=Start-Process $exe -PassThru
    if (!$second.WaitForExit(5000)) {throw 'second instance'}
    Start-Sleep -Milliseconds 300
    $rec.second_exit=$second.ExitCode
    $rec.instances=@(Get-CalendarConflict).Count
    $rec.after_second=(Wait-Popup $true).ToInt64()
    $rec.host_visible=[CapUx]::IsWindowVisible($hw)
    $null=Invoke-ClockClick
    $rec.after_click_close=(Wait-Popup $false).ToInt64()
    [CapUx]::Cmd($hw,5,0)
    Start-Sleep -Milliseconds 700
    $rec.disabled=Read-Formats
    if (($rec.disabled | ConvertTo-Json -Compress) -ne ($rec.before | ConvertTo-Json -Compress)) {throw 'Clock formats were not restored on disable.'}
    [CapUx]::Cmd($hw,5,0)
    Start-Sleep -Milliseconds 1000
    $rec.reenabled=Read-Formats
  }
  $ops=Get-Content -LiteralPath "$outDir/ops.json" -Raw | ConvertFrom-Json
  if (($ops.after_exit | ConvertTo-Json -Compress) -ne ($ops.before | ConvertTo-Json -Compress)) {throw 'Clock formats were not restored on exit.'}
}
if ($Mode -eq 'burst') {
    function Measure-Burst($process,$ms) {
      $sw=[Diagnostics.Stopwatch]::StartNew()
      do {
        $mem=[Probe]::Mem($process.Handle,$process.Id)
        [ordered]@{ms=$sw.ElapsedMilliseconds;pb=$mem[0];pws=$mem[1]}
        Start-Sleep -Milliseconds 18
      } while ($sw.ElapsedMilliseconds -lt $ms)
    }
  try { Invoke-Case 'burst' $true $false {
    $rec.host_respond_ms=$hostRespondMs
    $rec.network_start=$networkStart
    $rec.network=$networkSamples
    $rec.opens=@()
    $handle=$p.Handle
    foreach ($i in 1..4) {
      $sw=[Diagnostics.Stopwatch]::StartNew()
      [CapUx]::Cmd($hw,17,0)
      $popup=Wait-Popup $true
      [Probe]::Ping($popup)
      $rec.opens+=$sw.ElapsedMilliseconds
      if ($i -eq 1) {
        Start-Sleep -Milliseconds 300
        $rec.animation_start=[datetime]::Now.ToString('o')
        [CapUx]::Cmd($hw,10,20261224)
        $rec.animation=@(Measure-Burst $p 700)
        $rec.open=Read-Memory
        $rec.crosscheck=[Probe]::Mem($handle,$p.Id)
        $gpu=Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction SilentlyContinue | Where-Object {$_.Name -like "pid_$($p.Id)_*"}
        $rec.gpu=@($gpu | ForEach-Object {if ($_) {@{instance=[string]$_.Name;dedicated=[long]$_.DedicatedUsage;shared=[long]$_.SharedUsage}}})
      }
      [CapUx]::Cmd($hw,3,0)
      $null=Wait-Popup $false
      Start-Sleep -Milliseconds 300
    }
  }
  } finally { [Probe]::Release() }
}
} finally {
  $env:APPDATA,$env:LOCALAPPDATA,$env:LI_CALENDAR_TEST_MODE,$env:LI_CALENDAR_LIFECYCLE_LOG=$originalEnv
  if ($accountBefore) {Confirm-AccountCleanup $outDir $accountBefore}
  if ($null -ne $cursorBefore) {[Windows.Forms.Cursor]::Position=$cursorBefore}
}
