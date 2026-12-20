param([switch]$CrashTest)
$ErrorActionPreference='Stop'
$dir=(Resolve-Path "$PSScriptRoot/..").Path
$exe=(Resolve-Path "$dir/builds/li-calendar-native.exe").Path
$src=Get-Content "$PSScriptRoot/verify-release.ps1" -Raw -Encoding UTF8
$code=$src.Split([string[]]@('Add-Type @"'),[StringSplitOptions]::None)[1].Split([string[]]@('"@ -ReferencedAssemblies'),[StringSplitOptions]::None)[0]
Add-Type -TypeDefinition $code -ReferencedAssemblies System.Drawing
function Read-Startup {
 $run=(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').LiCalendarNative
 $link=Join-Path ([Environment]::GetFolderPath('Startup')) 'LiCalendarNative.lnk'
 $hash=if(Test-Path -LiteralPath $link){(Get-FileHash -LiteralPath $link).Hash}
 if($run -or $hash){"$run|$hash"}
}
function Start-Trial {
 if(Get-Process li-calendar-native -ErrorAction SilentlyContinue){throw 'instance already running'}
 $script:proc=Start-Process $exe -PassThru
 for($i=0;$i -lt 90;$i++){
  Start-Sleep -Milliseconds 100
  $script:hw=[CapUx]::FindByClass($proc.Id,'LiCalendarNativeHost')
  if($hw.ToInt64()){break}
 }
 if(!$hw.ToInt64()){throw 'no host'}
 Start-Sleep -Milliseconds 900
}
function Stop-Trial {
 [CapUx]::Cmd($hw,8,0)
 if(!$proc.WaitForExit(6000) -or $proc.ExitCode -ne 0){throw 'exit failed'}
}

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Probe {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern uint RegisterWindowMessageW(string s);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("shell32.dll")] static extern bool Shell_NotifyIconW(uint m,IntPtr p);
 public static bool RemoveIcon(IntPtr h) {
   var buf=new byte[976];
   var pin=GCHandle.Alloc(buf,GCHandleType.Pinned);
   try {
     var p=pin.AddrOfPinnedObject();
     Marshal.WriteInt32(p,buf.Length); Marshal.WriteIntPtr(p,8,h); Marshal.WriteInt32(p,16,1);
     return Shell_NotifyIconW(2,p);
   } finally {pin.Free();}
 }
}
"@
function Read-Formats {
 $key=Get-Item 'HKCU:\Control Panel\International'
 @('sShortTime','sTimeFormat','sLongTime','sShortDate','sLongDate' | ForEach-Object {$key.GetValue($_)}) | ConvertTo-Json -Compress
}
function Open-Calendar {
 [CapUx]::Cmd($hw,17,0)
 Start-Sleep -Milliseconds 550
 $pop=[CapUx]::FindPopup($proc.Id)
 if(![CapUx]::IsWindowVisible($pop)){throw 'missing popup'}
 return $pop
}
function Write-TestConfig($custom) {
 $cfg=@{taskbar_enabled=$custom; custom_tray_clock=$custom; autostart=$false;calendar_pinned=$true;weather_enabled=$false;date_format='ddd yyyy-M-d';time_format='HH:mm'}
 [IO.File]::WriteAllText("$env:APPDATA/li-calendar-native/config.json",($cfg | ConvertTo-Json),[Text.UTF8Encoding]::new($false))
}
$startup=Read-Startup
$before=Read-Formats
$backup="$env:LOCALAPPDATA/li-calendar-native/clock-original.json"
if(Test-Path $backup){throw 'Existing clock recovery pending'}
$env:APPDATA="$dir/builds/regression"
$env:LI_CALENDAR_TEST_MODE='1'
New-Item -ItemType Directory -Force "$env:APPDATA/li-calendar-native"|Out-Null
Write-TestConfig $false
Start-Trial
try {
 if((Read-Startup) -ne $startup){throw 'Startup registration changed'}
 "autostart unchanged (present=$($null -ne $startup))"
 $pop=Open-Calendar
 [void][Probe]::SetForegroundWindow($pop)
 Start-Sleep -Milliseconds 200
 if([Probe]::GetForegroundWindow() -ne $pop){throw 'popup not foreground'}
 Add-Type -AssemblyName System.Windows.Forms
 [Windows.Forms.SendKeys]::SendWait('%{F4}')
 Start-Sleep -Milliseconds 500
 if([CapUx]::FindPopup($proc.Id).ToInt64()){throw 'Alt+F4 failed'}
 $next=Open-Calendar
 "Alt+F4 reopened $pop -> $next"
 $msg=[Probe]::RegisterWindowMessageW('TaskbarCreated')
 if(!$msg -or ![Probe]::RemoveIcon($hw)){throw 'missing original icon'}
 if(![CapUx]::PostMessageW($hw,$msg,[UIntPtr]::Zero,[IntPtr]::Zero)){throw 'post failed'}
 Start-Sleep -Milliseconds 800
 if(![Probe]::RemoveIcon($hw)){throw 'missing restored icon'}
 'TaskbarCreated restored tray icon'
}finally{Stop-Trial}
$log=Get-Content "$env:APPDATA/li-calendar-native/lifecycle-last-run.log"
if(!($log -match 'popup_destroyed_on_hide') -or !($log -match 'taskbar_restored_and_exit')){throw 'lifecycle log mismatch'}
'isolated lifecycle log verified'
if($CrashTest) {
 $crashed=$false
 Write-TestConfig $true
 Start-Trial
 try {
  if(!(Test-Path $backup) -or (Read-Formats) -eq $before){throw 'clock backup or change missing'}
  Write-TestConfig $false
  $crashed=$true
  $proc.Kill()
  if(!$proc.WaitForExit(5000)){throw 'test process still alive'}
 }finally{
  if(!$proc.HasExited){Stop-Trial}
  if($crashed -and (Test-Path $backup)){
   Start-Trial
   try{
    if((Read-Formats) -ne $before -or (Test-Path $backup)){throw 'startup recovery failed'}
    'five clock formats restored after test process termination'

   }finally{Stop-Trial}
  }elseif($crashed){throw 'missing recovery file after abnormal exit'}
 }
 Write-TestConfig $true
 Start-Trial
 try {
  if(!(Test-Path $backup)){throw 'backup missing'}
 }finally{Stop-Trial}
 if((Read-Formats) -ne $before -or (Test-Path $backup)){throw 'normal restore failed'}
 'normal restore verified'
}
if((Read-Startup) -ne $startup){throw 'autostart changed'}
(Get-FileHash $exe).Hash
