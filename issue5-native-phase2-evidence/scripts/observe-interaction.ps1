# Dot-sourced only by verify-release.ps1 after the installed path and hash checks.
if ($Mode -ne 'interaction' -or $env:GITHUB_ACTIONS -ne 'true' -or $env:LI_CALENDAR_RUNNER -ne 'github-hosted') {
    throw 'Requires the disposable hosted interaction harness.'
}
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class UiInput {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int l,t,r,b; }
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int x,y; }
    [StructLayout(LayoutKind.Sequential)] struct Gui {
        public int size, flags;
        public IntPtr active,focus,capture,menu,move,caret;
        public Rect rect;
    }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref Gui info);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h,ref Point p);
    [DllImport("user32.dll")] static extern bool IsChild(IntPtr parent,IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint flag,int x,int y,int delta,UIntPtr extra);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
    [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr h);
    [DllImport("user32.dll")] public static extern int GetScrollPos(IntPtr h,int bar);
    [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h,int msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr h,int msg,IntPtr w,StringBuilder l);
    public static long Send(IntPtr h,int msg,int w,int l) {
        return SendMessageW(h,msg,(IntPtr)w,(IntPtr)l).ToInt64();
    }
    public static string Text(IntPtr h) {
        var b=new StringBuilder(512);
        SendMessageW(h,13,(IntPtr)b.Capacity,b);
        return b.ToString();
    }
    public static IntPtr Focus() {
        var g=new Gui(); g.size=Marshal.SizeOf(g);
        if (!GetGUIThreadInfo(0,ref g)) throw new Exception("No GUI thread");
        return g.focus;
    }
    public static bool Within(IntPtr h, IntPtr child) { return h==child || IsChild(h,child); }
    public static void Move(IntPtr h,int x,int y,bool click) {
        var p=new Point{x=x,y=y};
        if (x<0) {
            Rect r;
            if (!GetWindowRect(h,out r)) throw new Exception("No control");
            p.x=(r.l+r.r)/2; p.y=(r.t+r.b)/2;
        } else if (!ClientToScreen(h,ref p)) throw new Exception("No client");
        if (!SetCursorPos(p.x,p.y) || !Within(h,WindowFromPoint(p))) throw new Exception("Target not under pointer");
        if (click) { mouse_event(2,0,0,0,UIntPtr.Zero); mouse_event(4,0,0,0,UIntPtr.Zero); }
    }
    public static void Wheel() { mouse_event(0x800,0,0,-120,UIntPtr.Zero); }
}
"@
function Get-Control($window,$id) {
    $control=[UiInput]::GetDlgItem($window,$id)
    if (!$control.ToInt64()) {throw "Missing control $id"}
    return $control
}
function Get-TestWindow($class) {
    $window=[CapUx]::FindByClass($p.Id,$class)
    if ([CapUx]::IsWindowVisible($window)) {return $window}
    return [IntPtr]::Zero
}
function Wait-TestWindow($class) {
    for ($attempt=0;$attempt -lt 50;$attempt++) {
        $window=Get-TestWindow $class
        if ($window.ToInt64()) {return $window}
        Start-Sleep -Milliseconds 100
    }
    throw "No $class for PID $($p.Id)"
}
function Open-Settings {
    [CapUx]::Cmd($hw,11,0)
    $window=Wait-TestWindow 'LiCalendarNativeSettings'
    [void][CapUx]::SetForegroundWindow($window)
    Start-Sleep -Milliseconds 200
    return $window
}
function Confirm-Foreground($window) {
    if ([CapUx]::GetForegroundWindow() -ne $window) {throw 'Lost foreground'}
}
function Invoke-Button($window,$id) {
    if (![CapUx]::PostMessageW((Get-Control $window $id),0xf5,[UIntPtr]::Zero,[IntPtr]::Zero)) {throw "Click failed: $id"}
    Start-Sleep -Milliseconds 350
}
function Read-Config { Get-Content -LiteralPath "$env:APPDATA/li-calendar-native/config.json" -Raw -Encoding UTF8 | ConvertFrom-Json }
function Set-Region($window,$index) {
    $province=Get-Control $window 2105
    if ([UiInput]::Send($province,0x14e,$index,0) -lt 0) {throw 'No province'}
    [void][UiInput]::SendMessageW($window,0x111,[IntPtr](65536+2105),$province)
}
function Read-Combo($window,$combo) {
    [ordered]@{
        text=[UiInput]::Text($combo); selection=[UiInput]::Send($combo,0x147,0,0)
        dropped=[UiInput]::Send($combo,0x157,0,0); focused=[UiInput]::Within($combo,[UiInput]::Focus())
        page=[UiInput]::GetScrollPos($window,1); count=[UiInput]::Send($combo,0x146,0,0)
    }
}
function Save-View($window,$name) {
    [CapUx]::Capture($window,"$outDir/$name.png")
}
function Close-View($window) {
    [void][CapUx]::PostMessageW($window,0x10,[UIntPtr]::Zero,[IntPtr]::Zero)
    Start-Sleep -Milliseconds 300
}
$cursor=[Windows.Forms.Cursor]::Position
try {
    Invoke-Case 'controls' $false $false {
        $rec.manualPopup=(Get-TestWindow 'LiCalendarNativePopup').ToInt64()
        $rec.wheel=@()
        foreach ($id in 2103,2101,2102,2105,2106) {
            foreach ($phase in 'hover','focus','expanded') {
                $window=Open-Settings
                try {
                    $combo=Get-Control $window $id
                    if ($id -ge 2105) {Set-Region $window 2}
                    Confirm-Foreground $window
                    # Put focus outside the target on the same visible part of the page.
                    $other=if ($id -ge 2105) {2100} else {2004}
                    [UiInput]::Move((Get-Control $window $other),-1,0,$true)
                    Start-Sleep -Milliseconds 100
                    [UiInput]::Move($combo,-1,0,($phase -ne 'hover'))
                    Start-Sleep -Milliseconds 120
                    [void][UiInput]::Send($combo,0x14f,[int]($phase -eq 'expanded'),0)
                    Start-Sleep -Milliseconds 150
                    Confirm-Foreground $window
                    $before=Read-Combo $window $combo
                    if ($before.focused -ne ($phase -ne 'hover') -or $before.dropped -ne [int]($phase -eq 'expanded') -or $before.count -lt 2) {
                        throw "Unverified initial state: $($before | ConvertTo-Json -Compress)"
                    }
                    [UiInput]::Wheel()
                    Start-Sleep -Milliseconds 250
                    $after=Read-Combo $window $combo
                    Confirm-Foreground $window
                    [UiInput]::Wheel()
                    Start-Sleep -Milliseconds 250
                    $second=Read-Combo $window $combo
                    $rec.wheel+=@{id=$id;phase=$phase;before=$before;after=$after;second=$second}
                } catch {
                    $rec.wheel+=@{id=$id;phase=$phase;blocked=$_.Exception.Message}
                } finally {
                    Close-View $window
                }
            }
        }
        $window=Open-Settings
        Confirm-Foreground $window
        [UiInput]::Move((Get-Control $window 2004),-1,0,$true)
        Start-Sleep -Milliseconds 100
        $rec.focusBefore=[UiInput]::GetDlgCtrlID([UiInput]::Focus())
        [Windows.Forms.SendKeys]::SendWait('{TAB}')
        $rec.focusAfterTab=[UiInput]::GetDlgCtrlID([UiInput]::Focus())
        Confirm-Foreground $window
        [Windows.Forms.SendKeys]::SendWait('{ESC}')
        Start-Sleep -Milliseconds 300
        $rec.visibleAfterEsc=[CapUx]::IsWindowVisible($window)
        if ($rec.visibleAfterEsc) {Close-View $window}
        $window=Open-Settings
        $rec.before=Read-Config
        [CapUx]::Cmd($hw,15,0)
        [CapUx]::Cmd($hw,16,0)
        [CapUx]::Cmd($hw,4,0)
        Start-Sleep -Milliseconds 400
        $rec.external=Read-Config
        $rec.desktopBeforeSave=(Get-TestWindow 'LiCalendarNativeDesktop').ToInt64()
        Invoke-Button $window 2010
        Invoke-Button $window 2201
        $rec.saved=Read-Config
        $rec.desktopAfterSave=(Get-TestWindow 'LiCalendarNativeDesktop').ToInt64()
    }
    Invoke-Case 'custom-wheel' $false $false {
        $window=Open-Settings
        $rec.wheel=@()
        foreach ($id in 2103,2101,2102) {
            $combo=Get-Control $window $id
            Confirm-Foreground $window
            [UiInput]::Move($combo,-1,0,$false)
            Start-Sleep -Milliseconds 180
            $before=Read-Combo $window $combo
            [UiInput]::Wheel()
            Start-Sleep -Milliseconds 250
            $rec.wheel+=@{id=$id;before=$before;after=(Read-Combo $window $combo)}
        }
        Invoke-Button $window 2201
        $rec.saved=Read-Config
    } {Write-Config @{window_effect='mica';time_format='H:mm:ss';date_format='yyyy-MM-dd'}}
    Invoke-Case 'navigation' $false $false {
        [CapUx]::Cmd($hw,17,0)
        $popup=Wait-Popup $true
        [void][CapUx]::SetForegroundWindow($popup)
        Start-Sleep -Milliseconds 250
        $rec.dpi=[CapUx]::GetDpiForWindow($popup)
        $s=$rec.dpi/96
        $rec.workArea=[Windows.Forms.Screen]::FromHandle($popup).WorkingArea.ToString()
        foreach ($x in 219,249,279,309,339) {
            Confirm-Foreground $popup
            [UiInput]::Move($popup,($x*$s),(38*$s),$false)
            Start-Sleep -Milliseconds 130
            Save-View $popup "toolbar-$x"
        }
        [UiInput]::Move($popup,(113*$s),(94*$s),$false)
        Start-Sleep -Milliseconds 180
        Save-View $popup 'jump-hover'
        [UiInput]::Move($popup,(160*$s),(94*$s),$true)
        Start-Sleep -Milliseconds 300
        $rec.clickText=(Get-TestWindow '#32770').ToInt64()
        if ($rec.clickText) {Close-View ([IntPtr]$rec.clickText)}
        Confirm-Foreground $popup
        [UiInput]::Move($popup,(108*$s),(94*$s),$true)
        $jump=Wait-TestWindow '#32770'
        Start-Sleep -Milliseconds 150
        Confirm-Foreground $jump
        $rec.tab=@()
        foreach ($key in '{TAB}','{TAB}','{TAB}','{ESC}') {
            $rec.tab+=[UiInput]::GetDlgCtrlID([UiInput]::Focus())
            Confirm-Foreground $jump
            [Windows.Forms.SendKeys]::SendWait($key)
        }
        Start-Sleep -Milliseconds 300
        $rec.escDialog=(Get-TestWindow '#32770').ToInt64()
        Confirm-Foreground $popup
        [Windows.Forms.SendKeys]::SendWait('^g')
        $jump=Wait-TestWindow '#32770'
        Start-Sleep -Milliseconds 150
        Confirm-Foreground $jump
        [Windows.Forms.SendKeys]::SendWait('^a2026-12-23{ENTER}')
        Start-Sleep -Milliseconds 300
        Confirm-Foreground $popup
        Save-View $popup 'before-arrow'
        [Windows.Forms.SendKeys]::SendWait('{RIGHT}')
        Start-Sleep -Milliseconds 200
        Save-View $popup 'after-arrow'
        [CapUx]::Cmd($hw,10,20261224)
        $timer=[Diagnostics.Stopwatch]::StartNew()
        $rec.frames=@()
        foreach ($offset in 20,100,180,260,340,510) {
            while ($timer.ElapsedMilliseconds -lt $offset) {Start-Sleep -Milliseconds 5}
            $rec.frames+=$timer.ElapsedMilliseconds
            Save-View $popup "dec24-$offset"
        }
        Confirm-Foreground $popup
        [Windows.Forms.SendKeys]::SendWait('^g')
        $jump=Wait-TestWindow '#32770'
        Start-Sleep -Milliseconds 150
        Confirm-Foreground $jump
        [Windows.Forms.SendKeys]::SendWait('^a2025-10-11{ENTER}')
        Start-Sleep -Milliseconds 400
        foreach ($x in 219,249,309) {
            Confirm-Foreground $popup
            [UiInput]::Move($popup,($x*$s),(38*$s),$true)
            Start-Sleep -Milliseconds 350
            if ($x -ne 309) {Save-View $popup "clicked-$x"}
        }
        $window=Wait-TestWindow 'LiCalendarNativeSettings'
        Save-View $window 'settings-from-toolbar'
        Close-View $window
        [CapUx]::Cmd($hw,17,0)
        $popup=Wait-Popup $true
        Start-Sleep -Milliseconds 300
        Confirm-Foreground $popup
        [UiInput]::Move($popup,(339*$s),(38*$s),$true)
        Start-Sleep -Milliseconds 400
        $rec.afterCollapse=(Get-TestWindow 'LiCalendarNativePopup').ToInt64()
        $rec.hostAfterCollapse=[CapUx]::FindByClass($p.Id,'LiCalendarNativeHost').ToInt64()
    }
} finally { [Windows.Forms.Cursor]::Position=$cursor }

Invoke-Case 'weather-settings' $false $false {
    $window=Open-Settings
    Set-Region $window 2
    $list=Get-Control $window 2104
    [void][UiInput]::Send($list,0x186,0,0)
    [void][UiInput]::SendMessageW($window,0x111,[IntPtr](65536+2104),$list)
    $rec.selected=[UiInput]::Text((Get-Control $window 2100))
    Set-Region $window 0
    $rec.filter=[UiInput]::Text((Get-Control $window 2105))
    $rec.pending=[UiInput]::Text((Get-Control $window 2100))
    $rec.prior=Read-Config
    Save-View $window 'weather-filter'
    Invoke-Button $window 2009
    Invoke-Button $window 2201
    $rec.enabled=Read-Config
    foreach ($name in 'disabled','reenabled') {
        $window=Open-Settings
        Invoke-Button $window 2009
        Invoke-Button $window 2201
        $rec[$name]=Read-Config
    }
    $window=Open-Settings
    [void][UiInput]::Send($window,0x115,7,0)
    Confirm-Foreground $window
    [UiInput]::Move((Get-Control $window 2100),-1,0,$true)
    Start-Sleep -Milliseconds 150
    Confirm-Foreground $window
    [Windows.Forms.SendKeys]::SendWait('^azzzyyyxxxnonexistentplace')
    Invoke-Button $window 2200
    for ($i=0;$i -lt 80;$i++) {
        $message=Get-TestWindow '#32770'
        if ($message.ToInt64()) {
            Save-View $message 'search-result'
            Close-View $message
            break
        }
        Start-Sleep -Milliseconds 250
    }
    $rec.searchDialog=$message.ToInt64()
    Close-View $window
}
Invoke-Case 'save-denied' $false $false {
    $path="$env:APPDATA/li-calendar-native/config.json"
    $rec.before=Read-Config
    $lock=[IO.File]::Open($path,'Open','Read','Read')
    try {
        $window=Open-Settings
        Invoke-Button $window 2004
        Invoke-Button $window 2201
        $rec.window=[CapUx]::IsWindowVisible($window)
        $rec.alert=(Get-TestWindow '#32770').ToInt64()
        $rec.disk=Read-Config
        $window=Open-Settings
        $rec.memoryDark=[UiInput]::Send((Get-Control $window 2004),0xf0,0,0)
        Close-View $window
    } finally { $lock.Dispose() }
}
Invoke-Case 'bad-config' $false $false {
    $path="$env:APPDATA/li-calendar-native/config.json"
    $rec.original=[IO.File]::ReadAllText($path)
    $rec.alert=(Get-TestWindow '#32770').ToInt64()
} {
    [IO.File]::WriteAllText("$env:APPDATA/li-calendar-native/config.json",'{"theme":"dark","marker":')
}
[IO.File]::Copy("$outDir/bad-config-config/li-calendar-native/config.json","$outDir/after-bad-config.json")
try {
    Invoke-Case 'read-denied' $false $false {
        $rec.beforeHash=$script:beforeHash
        $rec.alert=(Get-TestWindow '#32770').ToInt64()
        $script:readLock.Dispose()
        $rec.beforeExit=Read-Config
        $window=Open-Settings
        $rec.memoryDark=[UiInput]::Send((Get-Control $window 2004),0xf0,0,0)
        Close-View $window
    } {
        Write-Config @{theme='dark';reduce_motion=$true}
        $path="$env:APPDATA/li-calendar-native/config.json"
        $script:beforeHash=(Get-FileHash $path).Hash
        $script:readLock=[IO.File]::Open($path,'Open','Read','None')
    }
} finally {
    if ($script:readLock) {$script:readLock.Dispose()}
}
[IO.File]::Copy("$outDir/read-denied-config/li-calendar-native/config.json","$outDir/after-read-denied.json")

# Only the disposable runner's HKCU. No change to the system time or network.
$international='HKCU:\Control Panel\International'
$backup="$env:LOCALAPPDATA/li-calendar-native/clock-original.json"
$baseline=Read-Formats
function Read-ClockState {
    [ordered]@{time=(Get-Date).ToString('o'); formats=Read-Formats; backup=(Test-Path $backup)
        onDisk=(Read-Config).taskbar_enabled; alert=(Get-TestWindow '#32770').ToInt64()}
}
$custom={Write-Config @{taskbar_enabled=$true;custom_tray_clock=$true}}
Invoke-Case 'enable-cancel' $false $false {
    $window=Open-Settings
    $rec.before=Read-ClockState
    Invoke-Button $window 2002
    Start-Sleep -Milliseconds 800
    $rec.preSave=Read-ClockState
    Invoke-Button $window 2202
    $rec.cancelled=Read-ClockState
} {Write-Config @{taskbar_enabled=$false;custom_tray_clock=$true}}
foreach ($end in 'save','cancel','close') {
    Invoke-Case "clock-$end" $false $false {
        Start-Sleep -Milliseconds 900
        $rec.baseline=$baseline
        $rec.enabled=Read-ClockState
        if (!$rec.enabled.backup -or $rec.enabled.formats.sShortDate -ne 'ddd yyyy-M-d') {throw 'Clock not active'}
        $window=Open-Settings
        Invoke-Button $window 2002
        $rec.unchecked=Read-ClockState
        Start-Sleep -Seconds 32
        $rec.after32=Read-ClockState
        $rec.checkAfter32=[UiInput]::Send((Get-Control $window 2002),0xf0,0,0)
        switch ($end) {
            'save' {Invoke-Button $window 2201}
            'cancel' {Invoke-Button $window 2202}
            'close' {Close-View $window}
        }
        Start-Sleep -Milliseconds 600
        $rec.closed=Read-ClockState
        if ($end -eq 'close') {
            Set-ItemProperty -LiteralPath $international -Name sShortTime -Value 'H:mm:ss'
            $rec.external=Read-ClockState
            Start-Sleep -Seconds 32
            $rec.externalAfter32=Read-ClockState
        }
    } $custom
    if ((Test-Path $backup) -or ((Read-Formats | ConvertTo-Json -Compress) -ne ($baseline | ConvertTo-Json -Compress))) {
        throw 'Unexpected formats after normal exit.'
    }
}
Invoke-Case 'restore-denied' $false $false {
    Start-Sleep -Milliseconds 900
    $rec.baseline=$baseline
    $rec.before=Read-ClockState
    $rec.backupBefore=(Get-FileHash $backup).Hash
    # Hold the original handle through rollback. Deny SetValue only on this key.
    $subkey='Control Panel\International'
    $key=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($subkey,
        [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree,
        [Security.AccessControl.RegistryRights]'ReadPermissions,ChangePermissions')
    try {
        $acl=$key.GetAccessControl()
        $original=$acl.GetSecurityDescriptorBinaryForm()
        $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User
        $acl.AddAccessRule([Security.AccessControl.RegistryAccessRule]::new($sid,'SetValue','Deny'))
        try {
            $key.SetAccessControl($acl)
            [CapUx]::Cmd($hw,5,0)
            $message=Wait-TestWindow '#32770'
            Start-Sleep -Milliseconds 300
            Save-View $message 'restore-denied'
            $rec.denied=Read-ClockState
            $rec.backupDuring=(Get-FileHash $backup).Hash
        } finally {
            $acl.SetSecurityDescriptorBinaryForm($original,[Security.AccessControl.AccessControlSections]::Access)
            $key.SetAccessControl($acl)
        }
    } finally { $key.Dispose() }
    Close-View $message
    $rec.beforeExit=Read-ClockState
} $custom
$restored=Read-Formats
@{original=$baseline;afterExit=$restored;backup=(Test-Path $backup)} | ConvertTo-Json -Depth 4 |
    Set-Content -LiteralPath "$outDir/restoration.json"
if ((Test-Path $backup) -or (($restored | ConvertTo-Json -Compress) -ne ($baseline | ConvertTo-Json -Compress))) {
    throw 'Clock did not recover on exit after permissions returned.'
}
