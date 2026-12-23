# Invoked from verify-release.ps1 only after installed-path, version, hash and process checks.
if ($Mode -ne 'widget' -or !$registration -or !$outDir -or
    (!$hosted -and ((!$IsolatedWindowsAccount -and !$CurrentAccount) -or $testSid -ne $TestUserSid))) {
    throw 'Use the guarded verify-release.ps1 entry point.'
}
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class WidgetMouse {
    [StructLayout(LayoutKind.Sequential)] public struct Pt {public int X,Y;}
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Pt pt);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags,int x,int y,uint data,UIntPtr extra);
    public static void Go(int x,int y) { if (!SetCursorPos(x,y)) throw new Exception("Cursor unavailable"); }
    public static void RequireTarget(IntPtr h,int x,int y) {
        if(WindowFromPoint(new Pt{X=x,Y=y})!=h) throw new Exception("Desktop widget does not receive input at the requested point.");
    }
    public static void Drag(IntPtr h,int x,int y,int dx,int dy,int steps) {
        Go(x,y);
        System.Threading.Thread.Sleep(130);
        RequireTarget(h,x,y);
        mouse_event(2,0,0,0,UIntPtr.Zero);
        try {
            System.Threading.Thread.Sleep(120);
            for(int i=1;i<=steps;i++) {
                Go(x+i*dx/steps,y+i*dy/steps);
                System.Threading.Thread.Sleep(45);
            }
            System.Threading.Thread.Sleep(160);
        } finally {mouse_event(4,0,0,0,UIntPtr.Zero);}
    }
}
'@
function Read-WidgetRect($window) {
    $r=New-Object CapUx+RECT
    if (![CapUx]::GetWindowRect($window,[ref]$r)) {throw 'Lost desktop window'}
    return @($r.left,$r.top,$r.right,$r.bottom)
}
function Save-WidgetView($name) {
    if ($CurrentAccount) {
        [CapUx]::Capture((Read-Widget),"$outDir/$name.png")
        return
    }
    $size=[Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $bitmap=[Drawing.Bitmap]::new($size.Width,$size.Height)
    $graphics=[Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen($size.Location,[Drawing.Point]::Empty,$size.Size)
        $bitmap.Save("$outDir/$name.png",[Drawing.Imaging.ImageFormat]::Png)
    } finally {$graphics.Dispose(); $bitmap.Dispose()}
}
function Read-Widget {
    $window=[CapUx]::FindByClass($p.Id,'LiCalendarNativeDesktop')
    if (![CapUx]::IsWindowVisible($window)) {throw 'No visible desktop widget'}
    return $window
}
function Test-Drag($name,$x,$y,$dx,$dy,$steps) {
    $window=Read-Widget
    $before=Read-WidgetRect $window
    $target=@(($before[0]+$dx),($before[1]+$dy))
    $row=[ordered]@{before=$before;expected=$target;steps=$steps}
    $rec[$name]=$row
    Save-WidgetView "$label-$name-before"
    [WidgetMouse]::Drag($window,($before[0]+$x),($before[1]+$y),$dx,$dy,$steps)
    Start-Sleep -Milliseconds 400
    $row.after=Read-WidgetRect $window
    $disk=Get-Content -LiteralPath "$env:APPDATA/li-calendar-native/config.json" -Raw -Encoding UTF8 | ConvertFrom-Json
    $row.saved=@($disk.desktop_x,$disk.desktop_y)
    $row.takeover=$disk.taskbar_enabled
    Save-WidgetView "$label-$name-after"
    # An up outside the original bounds must also end the drag.
    [WidgetMouse]::Go(($row.after[0]+110),($row.after[1]+110))
    Start-Sleep -Milliseconds 220
    $row.reentered=Read-WidgetRect $window
    $row.passed=($disk.desktop_enabled -and $disk.taskbar_enabled -eq $takeover -and
        ($target -join ',') -eq ($row.saved -join ',') -and
        ($target -join ',') -eq ($row.after[0..1] -join ',') -and
        ($row.after -join ',') -eq ($row.reentered -join ','))
    if (!$row.passed) {throw "Drag $name failed: $($row | ConvertTo-Json -Compress)"}
}
# Initialize DPI awareness before Windows Forms caches the primary screen.
[void][CapUx]::SetProcessDPIAware()
$cursor=[Windows.Forms.Cursor]::Position
$shell=New-Object -ComObject Shell.Application
try {
    if ($CurrentAccount -and ![CapUx]::OnTaskbar(10,([Windows.Forms.Screen]::PrimaryScreen.Bounds.Bottom-5))) {
        throw 'BLOCKED: taskbar covered or hidden'
    }
    if ($CurrentAccount) {
        Invoke-Case 'widget-show-desktop' $false $true {
            $window=Read-Widget
            $rec.before=Read-WidgetRect $window
            $shell.ToggleDesktop()
            try {
                Start-Sleep -Milliseconds 900
                $rec.shown=Read-WidgetRect (Read-Widget)
                [WidgetMouse]::RequireTarget($window,($rec.shown[0]+60),($rec.shown[1]+24))
                $rec.hit=$true
                Save-WidgetView 'show-desktop'
            } finally { $shell.ToggleDesktop() }
            Start-Sleep -Milliseconds 900
            $rec.after=Read-WidgetRect (Read-Widget)
        }
    }
    $shell.MinimizeAll()
    $minimized=$true
    Start-Sleep -Milliseconds 650
    # A first tray open without a cached clock rectangle used to cover the widget.
    $takeover=$false
    if ($WideWidget -or ($hosted -and $env:LI_CALENDAR_DESKTOP_DETAILS -eq 'matrix')) {
        Invoke-Case 'widget-right' $false $false {
            [CapUx]::Cmd($hw,17,0)
            $popup=Wait-Popup $true
            $rec.popupBefore=Read-WidgetRect $popup
            [CapUx]::Cmd($hw,4,0)
            Start-Sleep -Milliseconds 700
            $rec.popupAfter=Read-WidgetRect $popup
            $rec.dpi=[CapUx]::GetDpiForWindow((Read-Widget))
            $rec.work=[Windows.Forms.Screen]::PrimaryScreen.WorkingArea.ToString()
            if ($rec.dpi -ne 144 -or [Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Width -lt 1920) {
                throw "Expected a 150% wide desktop, got $($rec.dpi) DPI and $($rec.work)"
            }
            Test-Drag 'sunday' 504 434 -48 40 8
            if ($rec.popupAfter[0] -lt $rec.sunday.before[2]) {throw 'Calendar covers Sunday'}
        }
        $result=Get-Content "$outDir/widget-right.json" -Raw -Encoding UTF8 | ConvertFrom-Json
        if (!$result.sunday.passed -or $result.exit -ne 0 -or $result.remaining -or ($result.log -match 'taskbar_clock_enabled')) {
            throw 'Last column drag, clock state or process cleanup mismatch'
        }
    }
    Invoke-Case 'widget-pinned' $false $false {
        [CapUx]::Cmd($hw,17,0)
        $popup=Wait-Popup $true
        $rec.popupBefore=Read-WidgetRect $popup
        [CapUx]::Cmd($hw,4,0)
        Start-Sleep -Milliseconds 700
        $rec.popupAfter=Read-WidgetRect $popup
        $rec.dpi=[CapUx]::GetDpiForWindow((Read-Widget))
        Test-Drag 'uncovered' 60 24 48 40 8
    }
    foreach ($takeover in $false,$true) {
        Invoke-Case "widget-$takeover" $false $false {
            [CapUx]::Cmd($hw,4,0)
            Start-Sleep -Milliseconds 750
            $window=Read-Widget
            $rec.dpi=[CapUx]::GetDpiForWindow($window)
            $rec.taskbar=$takeover
            Test-Drag 'header' 60 24 108 60 12
            $width=(Read-WidgetRect $window)[2]-(Read-WidgetRect $window)[0]
            Test-Drag 'edge' ($width-10) 190 104 52 1
            Test-Drag 'cell' (135*$rec.dpi/96) (198*$rec.dpi/96) -160 -80 10
            [CapUx]::Cmd($hw,4,0)
            Start-Sleep -Milliseconds 350
            if ([CapUx]::FindByClass($p.Id,'LiCalendarNativeDesktop').ToInt64()) {throw 'Widget remained visible'}
            [CapUx]::Cmd($hw,4,0)
            Start-Sleep -Milliseconds 450
            $rec.reopened=Read-WidgetRect (Read-Widget)
            if (($rec.reopened -join ',') -ne ($rec.cell.after -join ',')) {throw 'Saved position lost after reopen'}
        } { Write-Config @{taskbar_enabled=$takeover;custom_tray_clock=$false;desktop_enabled=$false} }
        $result=Get-Content "$outDir/widget-$takeover.json" -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($result.exit -ne 0 -or $result.remaining -or [bool]($result.log -match 'taskbar_clock_enabled') -ne $takeover) {
            throw 'Clock state or process cleanup mismatch'
        }
    }
} finally {
    [Windows.Forms.Cursor]::Position=$cursor
    if ($minimized) {$shell.UndoMinimizeALL()}
}
