# Dot-sourced only by verify-release.ps1 after the installed path and hash checks.
if ($Mode -notin 'interaction','clock' -or !$registration -or !$outDir -or
    (!$hosted -and ((!$IsolatedWindowsAccount -and !$CurrentAccount) -or $testSid -ne $TestUserSid))) {
    throw 'Use the guarded verify-release.ps1 entry point.'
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
    [StructLayout(LayoutKind.Sequential)] struct ComboInfo {
        public int size;
        public Rect item,button;
        public int state;
        public IntPtr combo,edit,list;
    }
    [DllImport("user32.dll")] static extern bool GetComboBoxInfo(IntPtr h,ref ComboInfo info);
    public static IntPtr DropList(IntPtr h) {
        var info=new ComboInfo(); info.size=Marshal.SizeOf(info);
        return GetComboBoxInfo(h,ref info) ? info.list : IntPtr.Zero;
    }
    public static void OpenArrow(IntPtr h) {
        var info=new ComboInfo(); info.size=Marshal.SizeOf(info);
        if (!GetComboBoxInfo(h,ref info)) throw new Exception("No combo button");
        Move(h,(info.button.l+info.button.r)/2,(info.button.t+info.button.b)/2,true);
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
    [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageW")] public static extern IntPtr SendText(IntPtr h,int msg,IntPtr w,string text);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr h,int msg,IntPtr w,StringBuilder l);
    public static long Send(IntPtr h,int msg,int w,int l) {
        return SendMessageW(h,msg,(IntPtr)w,(IntPtr)l).ToInt64();
    }
    public static string Text(IntPtr h) {
        var b=new StringBuilder(512);
        SendMessageW(h,13,(IntPtr)b.Capacity,b);
        return b.ToString();
    }
    public static string[] Results(IntPtr list) {
        int count=(int)Send(list,0x18b,0,0);
        var rows=new string[count];
        for(int i=0;i<count;i++) {
            int n=(int)Send(list,0x18a,i,0);
            if(n<0) throw new Exception("Missing result");
            var b=new StringBuilder(n+1);
            if(SendMessageW(list,0x189,(IntPtr)i,b).ToInt64()!=n) throw new Exception("Result changed");
            rows[i]=b.ToString();
        }
        return rows;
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
    public static void Click() { mouse_event(2,0,0,0,UIntPtr.Zero); mouse_event(4,0,0,0,UIntPtr.Zero); }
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
    if ($Mode -eq 'interaction' -and [CapUx]::GetForegroundWindow() -ne $window) {
        [CapUx]::FocusPopup($window)
    }
    return $window
}
function Confirm-Foreground($window) {
    if ([CapUx]::GetForegroundWindow() -ne $window -and $window -eq [CapUx]::FindPopup($p.Id)) {
        [CapUx]::FocusPopup($window)
    }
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
        top=[UiInput]::Send($combo,0x15b,0,0)
        page=[UiInput]::GetScrollPos($window,1); count=[UiInput]::Send($combo,0x146,0,0)
    }
}
function Select-Preview($window,$combo,$original) {
    $current=Read-Combo $window $combo
    if (!$current.dropped -or $current.count -lt 2) {throw 'No alternative in open combo'}
    $key=if ($current.selection -eq $current.count-1) {'{UP}'} else {'{DOWN}'}
    Confirm-Foreground $window
    [Windows.Forms.SendKeys]::SendWait($key)
    Start-Sleep -Milliseconds 150
    $preview=Read-Combo $window $combo
    if (!$preview.dropped -or $preview.selection -lt 0 -or $preview.selection -eq $original.selection) {
        throw 'Preview did not select a different item'
    }
    return $preview
}
function Save-View($window,$name) {
    [CapUx]::Capture($window,"$outDir/$name.png")
}
function Close-View($window) {
    [void][CapUx]::PostMessageW($window,0x10,[UIntPtr]::Zero,[IntPtr]::Zero)
    Start-Sleep -Milliseconds 300
}
if ($Mode -eq 'interaction') {
function Select-FirstPlace($window) {
    $list=Get-Control $window 2104
    if ([UiInput]::Send($list,0x186,0,0) -ne 0) {throw 'Empty districts'}
    [void][UiInput]::SendMessageW($window,0x111,[IntPtr](65536+2104),$list)
    Start-Sleep -Milliseconds 150
}
if (!$SearchOnly) {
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
                    if ($id -ge 2105) {
                        Set-Region $window 2
                        1..6 | ForEach-Object {[void][UiInput]::Send($window,0x115,0,0)}
                    }
                    if ($id -eq 2106) {[void][UiInput]::Send($combo,0x14e,1,0)}
                    if ($id -lt 2105) {[void][UiInput]::Send($window,0x115,1,0)}
                    Confirm-Foreground $window
                    # Put focus outside the target on the same visible part of the page.
                    $other=if ($id -ge 2105) {2100} else {2004}
                    [UiInput]::Move((Get-Control $window $other),-1,0,$true)
                    Start-Sleep -Milliseconds 100
                    $original=Read-Combo $window $combo
                    if ($phase -eq 'expanded') {
                        [UiInput]::OpenArrow($combo)
                    } else {
                        [UiInput]::Move($combo,-1,0,($phase -eq 'focus'))
                    }
                    Start-Sleep -Milliseconds 120
                    if ($phase -eq 'focus') {[void][UiInput]::Send($combo,0x14f,0,0)}
                    Start-Sleep -Milliseconds 150
                    Confirm-Foreground $window
                    $before=Read-Combo $window $combo
                    if ($before.focused -ne ($phase -ne 'hover') -or $before.dropped -ne [int]($phase -eq 'expanded') -or $before.count -lt 2) {
                        throw "Unverified initial state: $($before | ConvertTo-Json -Compress)"
                    }
                    if ($phase -eq 'expanded' -and $id -eq 2105) {
                        $list=[UiInput]::DropList($combo)
                        [UiInput]::Move($list,-1,0,$false)
                        Start-Sleep -Milliseconds 150
                    }
                    [UiInput]::Wheel()
                    Start-Sleep -Milliseconds 250
                    $after=Read-Combo $window $combo
                    Confirm-Foreground $window
                    [UiInput]::Wheel()
                    Start-Sleep -Milliseconds 250
                    $second=Read-Combo $window $combo
                    $row=@{id=$id;phase=$phase;original=$original;before=$before;after=$after;second=$second}
                    if ($phase -eq 'expanded') {
                        $row.keyboard=Select-Preview $window $combo $original
                        Confirm-Foreground $window
                        [Windows.Forms.SendKeys]::SendWait('{ESC}')
                        Start-Sleep -Milliseconds 150
                        $row.esc=Read-Combo $window $combo
                    }
                    $rec.wheel+=$row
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
        Start-Sleep -Milliseconds 150
        $rec.focusAfterTab=[UiInput]::GetDlgCtrlID([UiInput]::Focus())
        [Windows.Forms.SendKeys]::SendWait('+{TAB}')
        Start-Sleep -Milliseconds 150
        $rec.focusReverse=[UiInput]::GetDlgCtrlID([UiInput]::Focus())
        $rec.tabs=@()
        foreach ($n in 1..25) {
            Confirm-Foreground $window
            [Windows.Forms.SendKeys]::SendWait('{TAB}')
            Start-Sleep -Milliseconds 80
            $id=[UiInput]::GetDlgCtrlID([UiInput]::Focus())
            $rec.tabs+=@{id=$id;page=[UiInput]::GetScrollPos($window,1)}
            if ($id -eq 2201) {Save-View $window 'tab-save'; break}
        }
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
        $rec.desktopBeforeSave=(Wait-TestWindow 'LiCalendarNativeDesktop').ToInt64()
        $rec.external=Read-Config
        Invoke-Button $window 2010
        Invoke-Button $window 2201
        $rec.saved=Read-Config
        $rec.desktopAfterSave=(Get-TestWindow 'LiCalendarNativeDesktop').ToInt64()
    } {Write-Config @{window_effect='mica';time_format='tt h:mm:ss';date_format='M/d/yyyy'}}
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
        $window=Open-Settings
        $rec.reopened=@(foreach ($id in 2103,2101,2102) {Read-Combo $window (Get-Control $window $id)})
        Close-View $window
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
        foreach ($offset in 40,400,950,1450,1550,1610,1680,1800,2150,2600,2920,3030,3110,3200,3400) {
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
    foreach ($theme in 'light','dark') {
        Invoke-Case "toolbar-$theme" $false $false {
            [CapUx]::Cmd($hw,17,0)
            $popup=Wait-Popup $true
            Start-Sleep -Milliseconds 450
            $scale=[CapUx]::GetDpiForWindow($popup)/96.0
            foreach ($x in 219,249,279,309,339) {
                Confirm-Foreground $popup
                [UiInput]::Move($popup,($x*$scale),(38*$scale),$false)
                Start-Sleep -Milliseconds 180
                Save-View $popup "toolbar-$theme-$x"
            }
            foreach ($x in 219,249) {
                [UiInput]::Move($popup,($x*$scale),(38*$scale),$true)
                Start-Sleep -Milliseconds 250
                $rec["clicked$x"]=Read-Config
                Save-View $popup "$theme-after-$x"
                [UiInput]::Move($popup,($x*$scale),(38*$scale),$true)
                Start-Sleep -Milliseconds 250
            }
            [UiInput]::Move($popup,(309*$scale),(38*$scale),$true)
            $window=Wait-TestWindow 'LiCalendarNativeSettings'
            Save-View $window "$theme-settings-click"
            Close-View $window
            [CapUx]::Cmd($hw,17,0)
            Start-Sleep -Milliseconds 350
            Confirm-Foreground $popup
            [UiInput]::Move($popup,(339*$scale),(38*$scale),$true)
            $null=Wait-Popup $false
            $rec.hostAfterCollapse=[CapUx]::FindByClass($p.Id,'LiCalendarNativeHost').ToInt64()
            [CapUx]::Cmd($hw,17,0)
            $popup=Wait-Popup $true
            Start-Sleep -Milliseconds 350
            Confirm-Foreground $popup
            [UiInput]::Move($popup,(279*$scale),(38*$scale),$true)
            $null=Wait-Popup $false
            Start-Sleep -Milliseconds 800
            $foreground=[CapUx]::GetForegroundWindow()
            $rec.notificationForeground=$foreground.ToInt64()
            [uint32]$ownerId=0
            [void][CapUx]::GetWindowThreadProcessId($foreground,[ref]$ownerId)
            $rec.foregroundApp=(Get-Process -Id $ownerId -ErrorAction SilentlyContinue).ProcessName
            $class=New-Object Text.StringBuilder 128
            [void][CapUx]::GetClassNameW($foreground,$class,128)
            $rec.foregroundClass=$class.ToString()
            $rec.notificationPrompt=(Get-TestWindow '#32770').ToInt64()
            if ($rec.notificationPrompt) {Close-View ([IntPtr]$rec.notificationPrompt)}
            if (!$CurrentAccount -or ($rec.foregroundApp -in 'ShellExperienceHost','ShellHost','StartMenuExperienceHost' -and
                [CapUx]::GetForegroundWindow() -eq $foreground)) {
                [Windows.Forms.SendKeys]::SendWait('{ESC}')
            }
        } {Write-Config @{theme=$theme}}
    }
    Invoke-Case 'reduced' $false $false {
        [CapUx]::Cmd($hw,17,0)
        $popup=Wait-Popup $true
        $scale=[CapUx]::GetDpiForWindow($popup)/96.0
        Start-Sleep -Milliseconds 300
        foreach ($date in '2028-02-29','2026-12-24') {
            Confirm-Foreground $popup
            [Windows.Forms.SendKeys]::SendWait('^g')
            $jump=Wait-TestWindow '#32770'
            Start-Sleep -Milliseconds 180
            Confirm-Foreground $jump
            [Windows.Forms.SendKeys]::SendWait("^a$date{ENTER}")
            Start-Sleep -Milliseconds 300
            foreach ($x in 35,112,139,184) {
                Confirm-Foreground $popup
                [UiInput]::Move($popup,($x*$scale),(94*$scale),$false)
                Start-Sleep -Milliseconds 130
                if ($x -eq 184) {Save-View $popup "jump-end-$date"}
                [UiInput]::Move($popup,($x*$scale),(94*$scale),$true)
                $jump=Wait-TestWindow '#32770'
                $rec["$date-$x"]=$jump.ToInt64()
                Close-View $jump
            }
        }
        [UiInput]::Move($popup,(76*$scale),(42*$scale),$false)
        [CapUx]::Cmd($hw,10,20261224)
        $timer=[Diagnostics.Stopwatch]::StartNew()
        $rec.frames=@()
        foreach ($offset in 80,1750,2650,3350) {
            while ($timer.ElapsedMilliseconds -lt $offset) {Start-Sleep -Milliseconds 5}
            $rec.frames+=$timer.ElapsedMilliseconds
            Save-View $popup "reduced-$offset"
        }
        [UiInput]::Move($popup,(274*$scale),(94*$scale),$true)
        Start-Sleep -Milliseconds 350
        Save-View $popup 'clicked-today'
    } {Write-Config @{reduce_motion=$true}}
} finally { [Windows.Forms.Cursor]::Position=$cursor }

function Read-Draft($window) {
    $draft=[ordered]@{}
    foreach ($id in 2103,2101,2102,2105,2106) {
        $state=Read-Combo $window (Get-Control $window $id)
        $draft["$id"]=@{text=$state.text;selection=$state.selection;count=$state.count}
    }
    $draft.query=[UiInput]::Text((Get-Control $window 2100))
    $draft.pending=[UiInput]::Text((Get-Control $window 2107))
    $draft.district=[UiInput]::Send((Get-Control $window 2104),0x188,0,0)
    $draft.results=[UiInput]::Results((Get-Control $window 2104))
    $draft.motion=[UiInput]::Send((Get-Control $window 2010),0xf0,0,0)
    return $draft
}
function Focus-Combo($window,$combo) {
    for ($i=0;$i -lt 32;$i++) {
        Confirm-Foreground $window
        if ([UiInput]::Within($combo,[UiInput]::Focus())) {return}
        [Windows.Forms.SendKeys]::SendWait('{TAB}')
        Start-Sleep -Milliseconds 60
    }
    throw 'Combo not reachable by Tab'
}
function Send-ComboKey($window,$key) {
    Confirm-Foreground $window
    [Windows.Forms.SendKeys]::SendWait($key)
    Start-Sleep -Milliseconds 150
}
Invoke-Case 'esc' $false $false {
    $rec.initial=Read-Config
    $rec.formats=Read-Formats
    $rec.rows=@()
    foreach ($method in 'mouse','keyboard') {
        $window=Open-Settings
        Invoke-Button $window 2010
        Set-Region $window 2
        Select-FirstPlace $window
        foreach ($id in 2103,2101,2102,2105,2106) {
            $combo=Get-Control $window $id
            Focus-Combo $window $combo
            $row=@{id=$id;method=$method;original=(Read-Draft $window)}
            if ($method -eq 'mouse') {
                [UiInput]::OpenArrow($combo)
                Start-Sleep -Milliseconds 180
            } else {Send-ComboKey $window '{F4}'}
            $row.open=Read-Combo $window $combo
            Save-View $window "esc-$method-$id-open"
            $row.preview=Select-Preview $window $combo $row.original["$id"]
            Save-View $window "esc-$method-$id-preview"
            Send-ComboKey $window '{ESC}'
            $row.closed=Read-Combo $window $combo
            $row.restored=Read-Draft $window
            Save-View $window "esc-$method-$id-restored"
            $rec.rows+=$row
        }
        Send-ComboKey $window '{ESC}'
        $rec[$method]=@{visible=[CapUx]::IsWindowVisible($window);disk=(Read-Config);formats=(Read-Formats)}
    }
    $window=Open-Settings
    $rec.saveRows=@()
    foreach ($id in 2103,2101,2102,2105,2106) {
        $combo=Get-Control $window $id
        Focus-Combo $window $combo
        $row=@{id=$id;original=(Read-Combo $window $combo)}
        Send-ComboKey $window '{F4}'
        $row.preview=Select-Preview $window $combo $row.original
        Send-ComboKey $window '{ESC}'
        $row.closed=Read-Combo $window $combo
        $rec.saveRows+=$row
    }
    Invoke-Button $window 2010
    Invoke-Button $window 2201
    $rec.saved=Read-Config
    $rec.afterFormats=Read-Formats
} {
    # Tangshan has sibling cities. Keep this file ASCII for Windows PowerShell 5.1.
    $city=-join [char[]](0x5510,0x5c71,0x5e02)
    Write-Config @{window_effect='mica';time_format='H:mm:ss';date_format='yyyy-MM-dd';weather_city=$city;weather_lat=39.62937;weather_lon=118.17387}
}
Invoke-Case 'esc-restart' $false $false {
    $window=Open-Settings
    $rec.reopened=Read-Draft $window
    $rec.disk=Read-Config
    $rec.formats=Read-Formats
    $combo=Get-Control $window 2101
    Focus-Combo $window $combo
    Send-ComboKey $window '{F4}'
    $rec.enterPreview=Select-Preview $window $combo $rec.reopened['2101']
    Send-ComboKey $window '{ENTER}'
    $rec.enter=Read-Combo $window $combo
    $combo=Get-Control $window 2102
    Focus-Combo $window $combo
    [UiInput]::OpenArrow($combo)
    Start-Sleep -Milliseconds 180
    $list=[UiInput]::DropList($combo)
    [UiInput]::Move($list,20,7,$true)
    Start-Sleep -Milliseconds 180
    $rec.click=Read-Combo $window $combo
    Invoke-Button $window 2201
    $rec.confirmed=Read-Config
    $window=Open-Settings
    Set-Region $window 2
    Select-FirstPlace $window
    foreach ($id in 2105,2106) {
        $combo=Get-Control $window $id
        Focus-Combo $window $combo
        $before=Read-Combo $window $combo
        Send-ComboKey $window '{F4}'
        $null=Select-Preview $window $combo $before
        Send-ComboKey $window '{ESC}'
    }
    Invoke-Button $window 2201
    $rec.pendingSaved=Read-Config
} {Copy-Item -LiteralPath "$outDir/esc-config/li-calendar-native/config.json" -Destination "$env:APPDATA/li-calendar-native/config.json" -Force}
Invoke-Case 'weather-settings' $false $false {
    $window=Open-Settings
    Set-Region $window 2
    Select-FirstPlace $window
    $rec.selected=[UiInput]::Text((Get-Control $window 2107))
    Save-View $window 'weather-selection'
    Set-Region $window 0
    $rec.filter=[UiInput]::Text((Get-Control $window 2105))
    $rec.pending=[UiInput]::Text((Get-Control $window 2107))
    $rec.prior=Read-Config
    Save-View $window 'weather-filter'
    Invoke-Button $window 2202
    $rec.cancelled=Read-Config
    $window=Open-Settings
    Set-Region $window 2
    Select-FirstPlace $window
    Set-Region $window 0
    Select-FirstPlace $window
    Save-View $window 'weather-beijing'
    Invoke-Button $window 2009
    Invoke-Button $window 2201
    $rec.enabled=Read-Config
    foreach ($name in 'disabled','reenabled') {
        $window=Open-Settings
        [void][UiInput]::Send($window,0x115,7,0)
        Save-View $window "weather-before-$name"
        Invoke-Button $window 2009
        Invoke-Button $window 2201
        $rec[$name]=Read-Config
    }
    [CapUx]::Cmd($hw,17,0)
    $popup=Wait-Popup $true
    Start-Sleep -Seconds 12
    Save-View $popup 'weather-today'
    $rec.after12=(Get-Date).ToString('o')
    $startup="$env:APPDATA/li-calendar-native/startup.log"
    if (!(Select-String -LiteralPath $startup -Pattern "pid=$($p.Id) .*weather_forecast_applied days=[1-9]" -Quiet)) {
        Start-Sleep -Seconds 30
        Save-View $popup 'weather-after-retry'
    }
    Confirm-Foreground $popup
    [Windows.Forms.SendKeys]::SendWait('^g')
    $jump=Wait-TestWindow '#32770'
    Start-Sleep -Milliseconds 200
    Confirm-Foreground $jump
    [Windows.Forms.SendKeys]::SendWait('^a2028-02-29{ENTER}')
    Start-Sleep -Milliseconds 600
    Save-View $popup 'weather-out-of-range'
    [CapUx]::Cmd($hw,3,0)
    $null=Wait-Popup $false
}
}
Invoke-Case 'search' $false $false {
    $window=Open-Settings
    [void][UiInput]::Send($window,0x115,7,0)
    Confirm-Foreground $window
    [UiInput]::Move((Get-Control $window 2100),-1,0,$true)
    Start-Sleep -Milliseconds 150
    Confirm-Foreground $window
    $edit=Get-Control $window 2100
    $rec.setText=[UiInput]::SendText($edit,12,[IntPtr]::Zero,'zzzyyyxxxnonexistentplace').ToInt64()
    Start-Sleep -Milliseconds 200
    $rec.query=[UiInput]::Text((Get-Control $window 2100))
    Save-View $window 'weather-query'
    if ($rec.query -cne 'zzzyyyxxxnonexistentplace') {throw 'Query mismatch'}
    Invoke-Button $window 2200
    for ($i=0;$i -lt 80;$i++) {
        $message=Get-TestWindow '#32770'
        if ($message.ToInt64()) {
            Save-View $message 'search-result'
            $rec.searchText=[UiInput]::Text([CapUx]::GetDlgItem($message,65535))
            Close-View $message
            break
        }
        Start-Sleep -Milliseconds 250
    }
    $rec.searchDialog=$message.ToInt64()
    $rec.searchResults=[UiInput]::Results((Get-Control $window 2104))
    Save-View $window 'weather-result'
    Set-Region $window 2
    Select-FirstPlace $window
    Save-View $window 'weather-recovery'
    $rec.recovered=[UiInput]::Text((Get-Control $window 2107))
    Close-View $window
}
if ($SearchOnly) {return}
}
if ($Mode -eq 'interaction' -or $CurrentAccount) {
Invoke-Case 'save-denied' $false $false {
    $path="$env:APPDATA/li-calendar-native/config.json"
    $rec.before=Read-Config
    $lock=[IO.File]::Open($path,'Open','Read','Read')
    try {
        [CapUx]::Cmd($hw,15,0)
        $message=Wait-TestWindow '#32770'
        Save-View $message 'shortcut-write-denied'
        Close-View $message
        $window=Open-Settings
        $rec.initialDark=[int][UiInput]::Send((Get-Control $window 2004),0xf0,0,0)
        Invoke-Button $window 2004
        Invoke-Button $window 2201
        $rec.window=[CapUx]::IsWindowVisible($window)
        $message=Wait-TestWindow '#32770'
        Save-View $message 'save-denied'
        $rec.alert=$message.ToInt64()
        $rec.disk=Read-Config
        Close-View $message
        $rec.draftDark=[int][UiInput]::Send((Get-Control $window 2004),0xf0,0,0)
        Save-View $window 'draft-retained'
    } finally { $lock.Dispose() }
    Invoke-Button $window 2201
    $rec.afterRetry=Read-Config
    $rec.closed=![CapUx]::IsWindowVisible($window)
    $window=Open-Settings
    $rec.memoryDark=[UiInput]::Send((Get-Control $window 2004),0xf0,0,0)
    Save-View $window 'after-retry'
    Close-View $window
}
Invoke-Case 'restart' $false $false {
    $window=Open-Settings
    $rec.dark=[UiInput]::Send((Get-Control $window 2004),0xf0,0,0)
    Save-View $window 'after-restart'
    Close-View $window
} {Copy-Item -LiteralPath "$outDir/save-denied-config/li-calendar-native/config.json" -Destination "$env:APPDATA/li-calendar-native/config.json" -Force}
}
if ($Mode -ne 'clock' -and !$hosted) {return}
if (!$accountBefore) {throw 'No account rollback record'}
foreach ($label in 'read-denied','bad-config') {
    $env:APPDATA=Join-Path $outDir "$label-config"
    $path="$env:APPDATA/li-calendar-native/config.json"
    Write-Config @{theme='dark';reduce_motion=$true;taskbar_enabled=$true;custom_tray_clock=$true}
    if ($label -eq 'bad-config') {[IO.File]::WriteAllText($path,'{"theme":"dark","marker":')}
    $before=(Get-FileHash $path).Hash
    $baseline=Read-Formats
    $lock=$null
    try {
        if ($label -eq 'read-denied') {$lock=[IO.File]::Open($path,'Open','Read','None')}
        if (Get-CalendarConflict) {throw 'Conflicting instance'}
        $registration=Get-VerifiedInstall
        $p=Start-Process $exe -PassThru
        Confirm-TestImage $p
        $message=Wait-TestWindow '#32770'
        $running=$p.MainModule.FileName
        if ($running -ne $exe -or (Get-FileHash $running).Hash -ne $ExpectedHash) {throw 'Wrong PID image'}
        Save-View $message $label
        if ($lock) {$lock.Dispose()}
        Close-View $message
        if (!$p.WaitForExit(5000)) {throw 'Expected safe exit'}
        $after=(Get-FileHash $path).Hash
        $formats=Read-Formats
        @{before=$before;after=$after;original=$baseline;formats=$formats;exit=$p.ExitCode;pid=$p.Id;sha256=$ExpectedHash
          path=$running;install_location=$registration.InstallLocation;display_icon=$registration.DisplayIcon
          version=$registration.DisplayVersion;session=$testSession;owner_verified=$true;installed_sha256=$sha} |
            ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 "$outDir/$label.json"
        if ($before -ne $after -or !$p.ExitCode -or ($baseline | ConvertTo-Json) -ne ($formats | ConvertTo-Json)) {throw 'Unsafe startup'}
    } finally { if ($lock) {$lock.Dispose()} }
}

$international='HKCU:\Control Panel\International'
$backup="$env:LOCALAPPDATA/li-calendar-native/clock-original.json"
$baseline=Read-Formats
function Read-ClockState {
    [ordered]@{time=(Get-Date).ToString('o'); formats=Read-Formats; backup=(Test-Path $backup)
        onDisk=(Read-Config).taskbar_enabled; alert=(Get-TestWindow '#32770').ToInt64()}
}
$custom={Write-Config @{taskbar_enabled=$true;custom_tray_clock=$true}}
function Test-ClockClick {
    if (!$script:clockRect) {throw 'Missing clock bounds'}
    $r=$script:clockRect
    $x=[int](($r.left+$r.right)/2)
    $y=[int](($r.top+$r.bottom)/2)
    $pos=[Windows.Forms.Cursor]::Position
    try {
        if (![CapUx]::OnTaskbar($x,$y)) {return $null}
        [Windows.Forms.Cursor]::Position=[Drawing.Point]::new($x,$y)
        if (![CapUx]::OnTaskbar($x,$y)) {return $null}
        [UiInput]::Click()
        Start-Sleep -Milliseconds 550
        $opened=(Get-TestWindow 'LiCalendarNativePopup').ToInt64()
        if ($opened) {
            if (![CapUx]::OnTaskbar($x,$y)) {throw 'BLOCKED: clock covered during click'}
            [Windows.Forms.Cursor]::Position=[Drawing.Point]::new($x,$y)
            [UiInput]::Click()
            $null=Wait-Popup $false
        } else {
            # Avoid sending Escape to an unrelated foreground application.
            $flyout=[CapUx]::GetForegroundWindow()
            [uint32]$flyoutPid=0
            [void][CapUx]::GetWindowThreadProcessId($flyout,[ref]$flyoutPid)
            $app=(Get-Process -Id $flyoutPid -ErrorAction SilentlyContinue).ProcessName
            if (!$CurrentAccount -or ($app -in 'ShellExperienceHost','ShellHost','StartMenuExperienceHost' -and
                [CapUx]::GetForegroundWindow() -eq $flyout)) {
                [Windows.Forms.SendKeys]::SendWait('{ESC}')
            }
            Start-Sleep -Milliseconds 350
        }
        return [bool]$opened
    } finally {[Windows.Forms.Cursor]::Position=$pos}
}
foreach ($initial in $true,$false) {
    foreach ($end in 'save','cancel','close') {
        Invoke-Case "clock-$initial-$end" $false $false {
            Start-Sleep -Milliseconds 900
            $rec.baseline=$baseline
            $rec.initial=Read-ClockState
            if ($initial) {
                $script:clockRect=Get-Content "$env:APPDATA/li-calendar-native/clock_rect.json" -Raw | ConvertFrom-Json
            }
            $window=Open-Settings
            Invoke-Button $window 2002
            $rec.toggled=Read-ClockState
            Start-Sleep -Seconds 32
            $rec.after32=Read-ClockState
            $rec.checkAfter32=[UiInput]::Send((Get-Control $window 2002),0xf0,0,0)
            Save-View $window "clock-draft-$initial-$end"
            $rec.clickBefore=Test-ClockClick
            [void][CapUx]::SetForegroundWindow($window)
            switch ($end) {
                'save' {Invoke-Button $window 2201}
                'cancel' {Invoke-Button $window 2202}
                'close' {Close-View $window}
            }
            Start-Sleep -Milliseconds 600
            $rec.closed=Read-ClockState
            $rec.clickAfter=Test-ClockClick
        } {Write-Config @{taskbar_enabled=$initial;custom_tray_clock=$true}}
        if ((Test-Path $backup) -or ((Read-Formats | ConvertTo-Json -Compress) -ne ($baseline | ConvertTo-Json -Compress))) {
            throw 'Unexpected formats after normal exit.'
        }
    }
}
if ($CurrentAccount) {return}
foreach ($end in 'tick','disable','exit') {
    try {
        Invoke-Case "external-$end" $false $false {
            Start-Sleep -Milliseconds 900
            $rec.before=Read-ClockState
            if (!$rec.before.backup) {throw 'No backup'}
            Set-ItemProperty -LiteralPath $international -Name sShortTime -Value 'H:mm:ss'
            Set-ItemProperty -LiteralPath $international -Name sShortDate -Value 'yyyy.MM.dd'
            if ($end -eq 'tick') {Start-Sleep -Seconds 32}
            if ($end -eq 'disable') {[CapUx]::Cmd($hw,5,0); Start-Sleep -Milliseconds 700}
            $rec.after=Read-ClockState
        } $custom
        $after=Read-Formats
        $after | ConvertTo-Json | Set-Content -Encoding UTF8 "$outDir/external-$end-exited.json"
        if ($after.sShortTime -ne 'H:mm:ss' -or $after.sShortDate -ne 'yyyy.MM.dd' -or (Test-Path $backup)) {
            throw 'External edits overwritten'
        }
    } finally {
        foreach ($name in 'sShortTime','sShortDate') {
            if ($null -eq $baseline[$name]) {
                Remove-ItemProperty -LiteralPath $international -Name $name -ErrorAction SilentlyContinue
            } else {Set-ItemProperty -LiteralPath $international -Name $name -Value $baseline[$name]}
        }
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
            (Read-AccountState).dacl |
                Set-Content -LiteralPath "$outDir/denied-dacl.txt" -Encoding UTF8
            [CapUx]::Cmd($hw,5,0)
            $message=Wait-TestWindow '#32770'
            Start-Sleep -Milliseconds 300
            Save-View $message 'restore-denied'
            $rec.denied=Read-ClockState
            $rec.backupDuring=(Get-FileHash $backup).Hash
        } finally {
            $acl.SetSecurityDescriptorBinaryForm($original,[Security.AccessControl.AccessControlSections]::Access)
            $key.SetAccessControl($acl)
            if ((Read-AccountState).dacl -cne $accountBefore.dacl) {throw 'Original DACL not restored'}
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
