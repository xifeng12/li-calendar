# Called from test-install.ps1 for a checksum-verified installer on a disposable desktop.
param([Parameter(Mandatory)][string]$SetupFile, [Parameter(Mandatory)][string]$SetupHash,
      [Parameter(Mandatory)][string]$Destination, [Parameter(Mandatory)][string]$EvidencePath,
      [switch]$Upgrade)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LI_CALENDAR_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'xifeng12/li-calendar' -or
    (Get-FileHash -LiteralPath $SetupFile).Hash -ne $SetupHash -or
    (Get-Process li-calendar-native,liCalendar -ErrorAction SilentlyContinue)) {
    throw 'Requires the original setup and an idle hosted desktop.'
}
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
public static class InstallWizard {
    delegate bool EnumProc(IntPtr h,IntPtr arg);
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int L,T,R,B; }
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h,EnumProc fn,IntPtr arg);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr h);
    [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr h);
    [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr h,int index);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h,IntPtr dc,int flags);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
    [DllImport("user32.dll")] public static extern IntPtr GetLastActivePopup(IntPtr h);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr h,StringBuilder s,int n);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr h,int msg,int w,StringBuilder s);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h,int msg,int w,int l);
    public static string Text(IntPtr h) {
        var b=new StringBuilder(1024);
        SendMessageW(h,13,b.Capacity,b);
        return b.ToString();
    }
    public static void SetPath(IntPtr h,string path) {
        SendMessageW(h,12,0,new StringBuilder(path));
        if(Text(h)!=path) throw new Exception("Directory edit did not retain destination");
    }
    public static IntPtr Control(IntPtr window,string cls,int id) {
        var result=IntPtr.Zero;
        EnumChildWindows(window,(h,arg)=>{
            if (!IsWindowVisible(h)) return true;
            var name=new StringBuilder(128); GetClassNameW(h,name,128);
            if(name.ToString()!=cls) return true;
            int kind=GetWindowLongW(h,-16)&15;
            if(id==-1 ? kind!=2 && kind!=3 : GetDlgCtrlID(h)!=id) return true;
            result=h;return false;
        },IntPtr.Zero);
        return result;
    }
    public static bool Checked(IntPtr h) {return SendMessageW(h,0xf0,0,null).ToInt64()==1;}
    public static void Click(IntPtr h) {
        if (!IsWindowVisible(h)||!IsWindowEnabled(h)||!PostMessageW(h,0xf5,0,0)) throw new Exception("Button unavailable");
    }
    public static void Close(IntPtr h) {PostMessageW(h,16,0,0);}
    public static void Save(IntPtr h,string path) {
        Rect r; if(!GetWindowRect(h,out r)) throw new Exception("Missing wizard");
        using(var b=new Bitmap(r.R-r.L,r.B-r.T))
        using(var g=Graphics.FromImage(b)) {
            var dc=g.GetHdc();
            bool success=PrintWindow(h,dc,2);g.ReleaseHdc(dc);
            if(!success) throw new Exception("Wizard capture failed");
            b.Save(path,ImageFormat.Png);
        }
    }
}
'@ -ReferencedAssemblies System.Drawing
function Wait-WizardControl([scriptblock]$find) {
    for ($tries=0;$tries -lt 100;$tries++) {
        Start-Sleep -Milliseconds 100
        $wizard.Refresh()
        if ($wizard.HasExited) {throw "Installer ended before expected page: $($wizard.ExitCode)"}
        $control=& $find
        if ($control -and $control -ne [IntPtr]::Zero) {return $control}
    }
    throw "Timed out waiting for $find"
}
$wizard=Start-Process -FilePath $SetupFile -PassThru
$prefix=if ($Upgrade) {'upgrade'} else {'choose'}
$window=Wait-WizardControl { $wizard.MainWindowHandle }
function Save-Page($name) {
    Start-Sleep -Milliseconds 350
    [InstallWizard]::Save($window,"$EvidencePath/$prefix-$name.png")
}
try {
    Save-Page 'welcome'
    $next=[InstallWizard]::GetDlgItem($window,1)
    [InstallWizard]::Click($next)
    $edit=Wait-WizardControl { [InstallWizard]::Control($window,'Edit',1019) }
    $browse=Wait-WizardControl { [InstallWizard]::Control($window,'Button',1001) }
    Save-Page 'directory'
    if ($Upgrade) {
        if ([InstallWizard]::IsWindowEnabled($edit) -or [InstallWizard]::IsWindowEnabled($browse) -or
            [InstallWizard]::Text($edit) -ne $Destination) {throw 'Upgrade did not protect the previous directory'}
    } else {
        if (![InstallWizard]::IsWindowEnabled($edit) -or [InstallWizard]::Text($edit) -ne "$env:LOCALAPPDATA\Programs\LiCalendarNative") {
            throw 'Unexpected initial install directory'
        }
        [InstallWizard]::Click($browse)
        $picker=Wait-WizardControl { $dialog=[InstallWizard]::GetLastActivePopup($window); if ($dialog -ne $window) {$dialog} }
        Start-Sleep -Milliseconds 450
        [InstallWizard]::Save($picker,"$EvidencePath/$prefix-browse.png")
        [InstallWizard]::Close($picker)
        Start-Sleep -Milliseconds 450
        [InstallWizard]::SetPath($edit,$Destination)
        Save-Page 'selected'
    }
    [InstallWizard]::Click($next)
    $launch=Wait-WizardControl { [InstallWizard]::Control($window,'Button',-1) }
    if ([InstallWizard]::Checked($launch)) {[InstallWizard]::Click($launch)}
    Save-Page 'finish'
    if ([InstallWizard]::Checked($launch)) {throw 'Launch was not unchecked'}
    [InstallWizard]::Click($next)
    if (!$wizard.WaitForExit(8000) -or $wizard.ExitCode -ne 0) {throw 'Installer did not exit successfully'}
} catch {
    if (!$wizard.HasExited) {Save-Page 'error'}
    throw
}
