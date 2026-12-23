# Read-only snapshot at a login boundary. Keep the historical default for existing callers.
param(
    [Parameter(Mandatory)][ValidateSet('before','old','upgraded','login-on','shell-rebuilt','login-off','start-menu','uninstalled')][string]$Phase,
    [ValidateSet('round-3','round-7')][string]$CandidateRound = 'round-3'
)
$ErrorActionPreference='Stop'
$session=(Get-Process -Id $PID).SessionId
$exe=Join-Path $env:LOCALAPPDATA 'Programs\LiCalendarNative\li-calendar-native.exe'
$candidate=Get-Content -LiteralPath ([IO.Path]::GetFullPath("$PSScriptRoot\..\v0.1.1\$CandidateRound\candidate.json")) -Raw | ConvertFrom-Json
$expected=$candidate.application_sha256
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$link=Join-Path ([Environment]::GetFolderPath('Startup','DoNotVerify')) 'LiCalendarNative.lnk'
$log=Join-Path $env:APPDATA 'li-calendar-native\startup.log'
$reg='HKCU:\Software\Microsoft\Windows\CurrentVersion'
$run=Get-ItemProperty -LiteralPath "$reg\Run" -ErrorAction SilentlyContinue
$installed=Get-ItemProperty -LiteralPath "$reg\Uninstall\LiCalendarNative" -ErrorAction SilentlyContinue
if ($installed.InstallLocation) {
    $exe=Join-Path $installed.InstallLocation 'li-calendar-native.exe'
}
$intl=Get-Item -LiteralPath 'HKCU:\Control Panel\International'
$formats=[ordered]@{}
foreach ($name in 'sShortTime','sTimeFormat','sLongTime','sShortDate','sLongDate') {
    $formats[$name]=$intl.GetValue($name)
}
$installedHash=if (Test-Path -LiteralPath $exe) {(Get-FileHash -LiteralPath $exe).Hash}
$registered=($installed.InstallLocation -and $installed.DisplayIcon -eq $exe -and
    $installed.DisplayVersion -eq $candidate.version -and $installedHash -eq $expected)
$processes=@(Get-Process -Name li-calendar-native -ErrorAction SilentlyContinue |
    Where-Object SessionId -eq $session | ForEach-Object {
        $process=$_
        $instance=Get-CimInstance Win32_Process -Filter "ProcessId=$($process.Id)"
        $owned=(Invoke-CimMethod -InputObject $instance -MethodName GetOwnerSid).Sid -eq $sid
        $path=$process.MainModule.FileName
        $hash=(Get-FileHash -LiteralPath $path).Hash
        $start=$process.StartTime
        $events=if (Test-Path -LiteralPath $log) {
            Get-Content -LiteralPath $log -Encoding UTF8 | Where-Object {
                $_ -match " pid=$($process.Id) (login|manual|.*tray_ready|.*tray_pending.*|.*taskbar_clock_enabled)$" -and
                $_.Substring(0,19) -ge $start.AddSeconds(-1).ToString('yyyy-MM-dd HH:mm:ss')
            }
        }
        [ordered]@{pid=$process.Id; start=$start.ToString('o'); path=$path; hash=$hash
            owner_verified=$owned; session=$process.SessionId
            expected=($registered -and $owned -and $path -eq $exe -and $hash -eq $expected); events=@($events)}
    })
$shortcut=if (Test-Path -LiteralPath $link) {
    $folder=(New-Object -ComObject Shell.Application).NameSpace((Split-Path -LiteralPath $link))
    $item=$folder.ParseName('LiCalendarNative.lnk').GetLink
    [ordered]@{target=$item.Path; arguments=$item.Arguments
        expected=($item.Path -eq $exe -and $item.Arguments -eq '--autostart')}
}
[ordered]@{
    phase=$Phase; observed=(Get-Date).ToString('o'); session=$session
    explorer=@(Get-Process -Name explorer -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session |
        ForEach-Object { @{pid=$_.Id; start=$_.StartTime.ToString('o')} })
    version=$installed.DisplayVersion; installedHash=$installedHash; registered=$registered
    install_location=$installed.InstallLocation; display_icon=$installed.DisplayIcon
    legacyRun=$run.LiCalendarNative; startup=$shortcut; processes=$processes
    formats=$formats; pendingRecovery=(Test-Path -LiteralPath "$env:LOCALAPPDATA\li-calendar-native\clock-original.json")
} | ConvertTo-Json -Depth 6
