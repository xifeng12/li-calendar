# Run on the isolated desktop at each login boundary. No registration, process or HKCU writes.
param([Parameter(Mandatory)][ValidateSet('before','old','upgraded','login-on','shell-rebuilt','login-off')][string]$Phase)
$ErrorActionPreference='Stop'
$session=(Get-Process -Id $PID).SessionId
$exe=Join-Path $env:LOCALAPPDATA 'Programs\LiCalendarNative\li-calendar-native.exe'
$expected='1ad5f9d9326d2a79c74ade8e053fefb23e8ff331ff4e83f9a70494152657503f'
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
$processes=@(Get-Process -Name li-calendar-native -ErrorAction SilentlyContinue |
    Where-Object SessionId -eq $session | ForEach-Object {
        $process=$_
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
            expected=($path -eq $exe -and $hash -eq $expected); events=@($events)}
    })
$shortcut=if (Test-Path -LiteralPath $link) {
    $folder=(New-Object -ComObject Shell.Application).NameSpace((Split-Path -LiteralPath $link))
    $item=$folder.ParseName('LiCalendarNative.lnk').GetLink
    [ordered]@{target=$item.Path; arguments=$item.Arguments
        expected=($item.Path -eq $exe -and $item.Arguments -eq '--autostart')}
}
$installedHash=if (Test-Path -LiteralPath $exe) {(Get-FileHash -LiteralPath $exe).Hash}
[ordered]@{
    phase=$Phase; observed=(Get-Date).ToString('o'); session=$session
    explorer=@(Get-Process -Name explorer -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session |
        ForEach-Object { @{pid=$_.Id; start=$_.StartTime.ToString('o')} })
    version=$installed.DisplayVersion; installedHash=$installedHash
    legacyRun=$run.LiCalendarNative; startup=$shortcut; processes=$processes
    formats=$formats; pendingRecovery=(Test-Path -LiteralPath "$env:LOCALAPPDATA\li-calendar-native\clock-original.json")
} | ConvertTo-Json -Depth 6
