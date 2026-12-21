# Run only after the other checks in a disposable Windows Actions VM.
param([Parameter(Mandatory)][string]$InstalledExe,
      [Parameter(Mandatory)][string]$ExpectedHash,
      [Parameter(Mandatory)][string]$OutputDirectory)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LI_CALENDAR_RUNNER -ne 'github-hosted' -or
    $env:RUNNER_OS -ne 'Windows' -or $env:GITHUB_REPOSITORY -ne 'xifeng12/li-calendar' -or
    $InstalledExe -ne "$env:LOCALAPPDATA\Programs\LiCalendarNative\li-calendar-native.exe" -or
    (Get-FileHash -LiteralPath $InstalledExe).Hash -ne $ExpectedHash -or
    (Get-Process li-calendar-native,liCalendar -ErrorAction SilentlyContinue)) {
    throw 'Requires a clean GitHub-hosted Windows desktop and the installed candidate.'
}
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class DisplayProbe {
    [StructLayout(LayoutKind.Explicit, Size=220)]
    private struct Mode {
        [FieldOffset(68)] public ushort size;
        [FieldOffset(168)] public uint bits;
        [FieldOffset(172)] public uint width;
        [FieldOffset(176)] public uint height;
    }
    [DllImport("user32.dll")] static extern bool EnumDisplaySettingsW(IntPtr name, int index, ref Mode mode);
    [DllImport("user32.dll")] static extern int ChangeDisplaySettingsW(ref Mode mode, uint flags);
    [DllImport("user32.dll")] static extern int ChangeDisplaySettingsW(IntPtr mode, uint flags);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    public static string GetMode(int index, bool apply) {
        var mode=new Mode {size=220};
        if(!EnumDisplaySettingsW(IntPtr.Zero,index,ref mode)) return null;
        if (apply && ChangeDisplaySettingsW(ref mode,0)!=0) throw new Exception("Mode rejected");
        return mode.width+"x"+mode.height+"x"+mode.bits;
    }
    public static void Reset() {ChangeDisplaySettingsW(IntPtr.Zero,0);}
}
'@
[void][DisplayProbe]::SetProcessDPIAware()
$summary=[ordered]@{initial=[DisplayProbe]::GetMode(-1,$false); modes=@(); checks=@()}
function Select-DisplayScale {
    Start-Process 'ms-settings:display'
    $root=[System.Windows.Automation.AutomationElement]::RootElement
    $scope=[System.Windows.Automation.TreeScope]::Descendants
    $boxes=[System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
        [System.Windows.Automation.ControlType]::ComboBox)
    for ($retry=0;$retry -lt 10;$retry++) {
        Start-Sleep -Seconds 1
        $settings=Get-Process SystemSettings -ErrorAction SilentlyContinue | Select-Object -First 1
        if (!$settings) {continue}
        foreach ($box in $root.FindAll($scope,$boxes)) {
            if ($box.Current.ProcessId -ne $settings.Id) {continue}
            $summary.combos+=@($box.Current.AutomationId)
            if (!$box.Current.IsEnabled -or ($box.Current.AutomationId -notmatch 'scal|dpi' -and
                $box.Current.Name -notmatch 'scale|size of text|100%')) {continue}
            $expand=$box.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern)
            $expand.Expand()
            Start-Sleep -Milliseconds 500
            $choices=$root.FindAll($scope,[System.Windows.Automation.PropertyCondition]::new(
                [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
                [System.Windows.Automation.ControlType]::ListItem))
            foreach ($item in $choices) {
                if ($item.Current.ProcessId -eq $settings.Id -and $item.Current.Name -match '^150\s*%') {
                    $item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
                    Start-Sleep -Seconds 2
                    (New-Object -ComObject Shell.Application).MinimizeAll()
                    Start-Sleep -Milliseconds 700
                    return
                }
            }
            $expand.Collapse()
        }
    }
    throw 'Windows Settings did not expose an enabled 150% scale choice'
}
try {
    $modes=@{}
    for ($i=0;$i -lt 512;$i++) {
        $mode=[DisplayProbe]::GetMode($i,$false)
        if (!$mode) {break}
        $modes[$mode]=$i
    }
    $summary.modes=@($modes.Keys | Sort-Object)
    $summary.combos=@()
    $sizes=@('1600x1200x32','1600x900x32','1920x1080x32','1680x1050x32','2560x1440x32' |
        Where-Object {$modes.ContainsKey($_)})
    if (!$sizes) {throw 'No suitable real resolution in the display adapter mode list'}
    $heights=@()
    foreach ($mode in $sizes) {
        if ($heights.Count -ge 2) {break}
        $height=$mode.Split('x')[1]
        if ($height -in $heights) {continue}
        [void][DisplayProbe]::GetMode($modes[$mode],$true)
        Start-Sleep -Seconds 2
        if ([DisplayProbe]::GetMode(-1,$false) -ne $mode) {continue}
        if (!$heights.Count) { Select-DisplayScale }
        powershell.exe -NoProfile -File "$PSScriptRoot/verify-release.ps1" -Mode dpi -InstalledExe $InstalledExe -ExpectedHash $ExpectedHash -OutputDirectory $OutputDirectory -IsolatedWindowsAccount
        $summary.checks+=@{mode=$mode;exit=$LASTEXITCODE}
        if ($LASTEXITCODE -eq 0) {$heights+=$height}
        if ($heights.Count -eq 2) {
            # Keep Sunday's column clear of unrelated dialogs in the center of the VM.
            $wide='1920x1080x32'
            if (!$modes.ContainsKey($wide)) {throw 'Wide desktop unavailable for last column drag'}
            [void][DisplayProbe]::GetMode($modes[$wide],$true)
            Start-Sleep -Seconds 2
            $summary.widgetMode=[DisplayProbe]::GetMode(-1,$false)
            if ($summary.widgetMode -ne $wide) {throw 'Wide mode not applied'}
            powershell.exe -NoProfile -File "$PSScriptRoot/verify-release.ps1" -Mode widget -InstalledExe $InstalledExe -ExpectedHash $ExpectedHash -OutputDirectory $OutputDirectory
            $summary.widgetExit=$LASTEXITCODE
            if ($LASTEXITCODE) {throw '150% widget drag failed'}
            if (!(Test-Path "$OutputDirectory/widget-*/widget-right.json")) {throw 'Missing last column evidence'}
        }
    }
} catch {
    $summary.blocked=$_.Exception.Message
    Write-Warning "Hosted DPI check incomplete: $_"
} finally {
    [DisplayProbe]::Reset()
    $summary | ConvertTo-Json -Depth 5 | Set-Content -Encoding UTF8 "$OutputDirectory/display.json"
}
# Do not let a later passing resolution conceal an earlier out-of-bounds dialog.
if ($summary.blocked -or $heights.Count -lt 2 -or @($summary.checks | Where-Object exit -ne 0).Count) {
    throw 'Check display.json and every dpi.json before accepting the installed GUI.'
}
