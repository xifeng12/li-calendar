# Invoked within verify-release after registration and backup checks.
if (!$registration -or !$outDir -or $Mode -notin 'effects','hit' -or !$CurrentAccount) {
    throw 'Use the guarded local entry'
}
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Windows.Forms;
public class InputSurface : Form {
    public int Downs, Ups;
    protected override void OnMouseDown(MouseEventArgs e) { Downs++; Capture=true; base.OnMouseDown(e); }
    protected override void OnMouseUp(MouseEventArgs e) { Ups++; Capture=false; base.OnMouseUp(e); }
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, int flags);
    [DllImport("user32.dll")] static extern IntPtr FindWindowW([MarshalAs(UnmanagedType.LPWStr)] string cls, IntPtr title);
    [DllImport("user32.dll")] static extern void mouse_event(int f,int x,int y,int d,UIntPtr extra);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h,int a,out int v,int n);
    public static int Attribute(IntPtr h,int a) {
        int v;
        if(DwmGetWindowAttribute(h,a,out v,4)!=0) throw new Exception("DWM attribute not readable");
        return v;
    }
    public void Drag(Point from,Point to,bool startsOnClock) {
        var bar=FindWindowW("Shell_TrayWnd",IntPtr.Zero);
        var first=startsOnClock?bar:Handle;
        Cursor.Position=from;
        Application.DoEvents();
        if(bar==IntPtr.Zero || GetAncestor(WindowFromPoint(from),2)!=first || Cursor.Position!=from)
            throw new Exception("Unexpected foreground surface");
        try {
            mouse_event(2,0,0,0,UIntPtr.Zero);
            Pump(150);
            Cursor.Position=to;
            Pump(100);
        } finally { mouse_event(4,0,0,0,UIntPtr.Zero); }
        Pump(350);
    }
    public static void Pump(int ms) {
        var t=System.Diagnostics.Stopwatch.StartNew();
        do { Application.DoEvents(); System.Threading.Thread.Sleep(10); } while(t.ElapsedMilliseconds<ms);
    }
}
'@
if ($Mode -eq 'effects') {
    foreach ($theme in 'light','dark') {
        foreach ($effect in 'acrylic','mica','none','blur','tabbed','mica-dark','mica-light','tabbed-dark','tabbed-light') {
            Invoke-Case "$theme-$effect" $false $false {
                [CapUx]::Cmd($hw,17,0)
                $popup=Wait-Popup $true
                [CapUx]::Cmd($hw,10,20261224)
                [void][CapUx]::SetForegroundWindow($popup)
                Start-Sleep -Milliseconds 450
                if ([CapUx]::GetForegroundWindow() -ne $popup) {[CapUx]::FocusPopup($popup)}
                $rec.dpi=[CapUx]::GetDpiForWindow($popup)
                $rec.active=([CapUx]::GetForegroundWindow() -eq $popup)
                $rec.backdrop=[InputSurface]::Attribute($popup,38)
                $rec.dark=[InputSurface]::Attribute($popup,20)
                [CapUx]::Capture($popup,"$outDir/$label-active.png")
                [CapUx]::Cmd($hw,11,0)
                Start-Sleep -Milliseconds 450
                $settings=[CapUx]::FindByClass($p.Id,'LiCalendarNativeSettings')
                if (!$settings.ToInt64()) {throw 'missing settings'}
                $rec.inactive=([CapUx]::GetForegroundWindow() -eq $settings)
                $rec.inactiveBackdrop=[InputSurface]::Attribute($popup,38)
                [CapUx]::Capture($popup,"$outDir/$label-inactive.png")
                [void][CapUx]::PostMessageW($settings,16,[UIntPtr]::Zero,[IntPtr]::Zero)
                Start-Sleep -Milliseconds 250
            } {Write-Config @{window_effect=$effect;window_effect_enabled=$true;theme=$theme}}
        }
    }
    return
}
Invoke-Case 'hit' $false $false {
    Start-Sleep -Milliseconds 1400
    $r=Get-Content "$env:APPDATA/li-calendar-native/clock_rect.json" -Raw | ConvertFrom-Json
    $point=[Drawing.Point]::new(($r.left+$r.right)/2,($r.top+$r.bottom)/2)
    $above=[Drawing.Point]::new($point.X,($point.Y-160))
    $screen=[Windows.Forms.Screen]::FromPoint($point)
    $cover=[InputSurface]::new()
    try {
        $cover.FormBorderStyle='None'
        $cover.StartPosition='Manual'
        $cover.TopMost=$true
        $cover.ShowInTaskbar=$false
        $cover.Bounds=[Drawing.Rectangle]::new(($point.X-100),($point.Y-220),180,120)
        $cover.Show()
        [InputSurface]::Pump(400)
        foreach ($test in 'into','out','covered','fullscreen') {
            $from=$above
            $to=$point
            if ($test -eq 'out') {$from=$point; $to=$above}
            if ($test -eq 'covered') {$cover.Height=265; $from=$point}
            if ($test -eq 'fullscreen') {$cover.Bounds=$screen.Bounds; $from=$point}
            $cover.TopMost=$false
            $cover.TopMost=$true
            $cover.Activate()
            [InputSurface]::Pump(200)
            $cover.Downs=0
            $cover.Ups=0
            $cover.Drag($from,$to,($test -eq 'out'))
            $rec[$test]=@{downs=$cover.Downs;ups=$cover.Ups;bounds=$cover.Bounds.ToString()
                popup=[CapUx]::FindPopup($p.Id).ToInt64();foreground=([CapUx]::GetForegroundWindow() -eq $cover.Handle)}
        }
    } finally {$cover.Dispose()}
} {Write-Config @{taskbar_enabled=$true;custom_tray_clock=$false}}
