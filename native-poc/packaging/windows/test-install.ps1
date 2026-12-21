$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LI_CALENDAR_RUNNER -ne 'github-hosted') {
    throw 'Run installer and registry checks on a disposable GitHub-hosted Windows runner.'
}
$target = (Resolve-Path "$PSScriptRoot/../../target").Path
$evidence = New-Item -ItemType Directory -Force "$target/install-evidence"
$candidate = Get-Content "$target/installer/candidate.json" -Raw | ConvertFrom-Json
$setup = "$target/installer/$($candidate.setup)"
$old = "$target/upgrade-source/LiCalendar-Native-0.1.0-windows-x64-setup.exe"
$dir = "$env:LOCALAPPDATA\Programs\LiCalendarNative"
$exe = "$dir\li-calendar-native.exe"
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\LiCalendarNative'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$config = "$env:APPDATA\li-calendar-native\config.json"
$backup = "$env:LOCALAPPDATA\li-calendar-native\clock-original.json"
$programs = [Environment]::GetFolderPath('Programs', 'DoNotVerify')
$startup = [Environment]::GetFolderPath('Startup', 'DoNotVerify')
$startupLink = Join-Path $startup 'LiCalendarNative.lnk'
$shell = New-Object -ComObject WScript.Shell
$shellNamespace = New-Object -ComObject Shell.Application
$replay = [bool]$env:LI_CALENDAR_CANDIDATE_RUN
if ($replay -and $candidate.actions_run_id -ne $env:LI_CALENDAR_CANDIDATE_RUN) { throw 'Candidate run ID mismatch.' }
$hasOldInstaller = (Test-Path -LiteralPath $old) -and (Test-Path -LiteralPath "$old.sha256")
if ($hasOldInstaller -and (Get-FileHash -LiteralPath $old).Hash -ne ((Get-Content "$old.sha256" -Raw).Trim() -split '\s+')[0]) { throw 'v0.1.0 setup hash mismatch.' }
if ((Get-FileHash -LiteralPath $setup).Hash -ne $candidate.setup_sha256) { throw 'Candidate setup hash mismatch.' }
foreach ($path in $dir,$key,$startupLink,$config,$backup) {
    if (Test-Path -LiteralPath $path) { throw "Unexpected existing test state: $path" }
}
if (Get-Process li-calendar-native,liCalendar -ErrorAction SilentlyContinue) { throw 'Expected a clean runner.' }
New-Item -ItemType Directory -Force -Path $startup,(Split-Path $config),(Split-Path $backup) | Out-Null
if (!(Test-Path -LiteralPath $run)) { New-Item -Path $run | Out-Null }
Start-Transcript -Path (Join-Path $evidence 'installer.txt')

Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class InstallProbe {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string name);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint msg, UIntPtr w, IntPtr l);
}
'@

function Install-Setup($file, $version, [switch]$Wizard, [switch]$Upgrade) {
    if ($Wizard) {
        $options = @('-NoProfile','-File',"$PSScriptRoot/test-directory.ps1",'-SetupFile',$file,
            '-SetupHash',$candidate.setup_sha256,'-Destination',$dir,'-EvidencePath',$evidence.FullName)
        if ($Upgrade) { $options += '-Upgrade' }
        powershell.exe @options
        $installExit = $LASTEXITCODE
    } else {
        $p = Start-Process -FilePath $file -ArgumentList '/S' -PassThru -Wait -WindowStyle Hidden
        $installExit = $p.ExitCode
    }
    $details = Get-ItemProperty -LiteralPath $key
    if ($installExit -ne 0 -or $details.DisplayVersion -ne $version -or $details.InstallLocation -ne $dir) {
        throw "Install failed. Exit code $installExit, display version $($details.DisplayVersion), expected $version in $dir."
    }
    $linkName = $details.DisplayName + '.lnk'
    $script:link = Join-Path $programs $linkName
    if (!(Test-Path -LiteralPath $link -PathType Leaf)) {
        Get-ChildItem -LiteralPath $programs -Filter '*.lnk' | Select-Object -ExpandProperty Name
        throw "Missing Unicode Start menu shortcut: $link"
    }
    $destination = $shellNamespace.NameSpace($programs).ParseName($linkName).GetLink.Path
    if (!$destination -or (Get-Item -LiteralPath $destination).FullName -ne (Get-Item -LiteralPath $exe).FullName) {
        throw "Start menu shortcut target mismatch. Found '$destination', expected '$exe'."
    }
    if ($version -eq $candidate.version -and ((Get-FileHash -LiteralPath $exe).Hash -ne $candidate.application_sha256 -or
        (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne $version)) {
        throw 'Installed executable hash or product version mismatch.'
    }
    Write-Host "Installation and Unicode Start menu target verified for $version."
}

function Invoke-Installed($entry, $expectedHash, $label) {
    if (Get-Process li-calendar-native -ErrorAction SilentlyContinue) { throw 'Calendar is already running.' }
    Start-Process -FilePath $entry
    $deadline = (Get-Date).AddSeconds(12)
    do {
        Start-Sleep -Milliseconds 100
        $hostWindow = [InstallProbe]::FindWindowW('LiCalendarNativeHost', 'li-calendar-native-host')
    } until ($hostWindow -ne [IntPtr]::Zero -or (Get-Date) -gt $deadline)
    if ($hostWindow -eq [IntPtr]::Zero) { throw "The installed host window did not start from $entry" }
    [uint32]$appPid = 0
    [void][InstallProbe]::GetWindowThreadProcessId($hostWindow, [ref]$appPid)
    $p = Get-Process -Id $appPid
    # Keep a process handle before posting Exit so a fast exit still has an exit code.
    $null = $p.Handle
    try {
        $running = $p.MainModule.FileName
        $hash = (Get-FileHash -LiteralPath $running).Hash
        if ($running -ne $exe -or ($expectedHash -and $hash -ne $expectedHash)) { throw 'Wrong running executable.' }
        [ordered]@{ entry = $label; pid = $appPid; path = $running; start = $p.StartTime.ToString('o'); sha256 = $hash } |
            ConvertTo-Json | Set-Content -LiteralPath (Join-Path $evidence "$label.json")
    } finally {
        if (![InstallProbe]::PostMessageW($hostWindow, 0x8028, [UIntPtr]::new(8), [IntPtr]::Zero)) {
            throw "Could not post Exit to installed PID $appPid."
        }
        if (!$p.WaitForExit(8000)) { throw "Installed PID $appPid did not exit." }
        if ($null -eq $p.ExitCode -or $p.ExitCode -ne 0) { throw "Installed PID $appPid exit code: '$($p.ExitCode)'." }
    }
}

function Write-Config([bool]$autostart) {
    @{ autostart = $autostart; taskbar_enabled = $false; desktop_enabled = $false } |
        ConvertTo-Json | Set-Content -LiteralPath $config -Encoding ascii
}

function Remove-Installation {
    $p = Start-Process -FilePath "$dir\Uninstall.exe" -ArgumentList '/S' -PassThru -Wait -WindowStyle Hidden
    if ($p.ExitCode -ne 0 -or (Test-Path $key) -or (Test-Path $exe) -or (Test-Path $link) -or
        (Get-Process li-calendar-native -ErrorAction SilentlyContinue)) { throw 'Uninstall left installation state behind.' }
}

function Test-CustomDirectory {
    $dir=Join-Path $env:RUNNER_TEMP '松鼠 日历'
    $exe=Join-Path $dir 'li-calendar-native.exe'
    if (Test-Path -LiteralPath $dir) {throw 'Expected an unused installation path'}
    Install-Setup $setup $candidate.version -Wizard
    Write-Config $true
    Invoke-Installed $link $candidate.application_sha256 'custom-start-menu'
    if (!(Test-Path -LiteralPath $startupLink)) {throw 'Custom Startup shortcut missing'}
    $shortcut=$shellNamespace.NameSpace($startup).ParseName('LiCalendarNative.lnk').GetLink
    [ordered]@{target=$shortcut.Path; arguments=$shortcut.Arguments; expected=$exe
        wscriptTarget=$shell.CreateShortcut($startupLink).TargetPath} |
        ConvertTo-Json | Set-Content -LiteralPath (Join-Path $evidence 'custom-shortcut.json')
    if (!$shortcut.Path -or (Get-Item -LiteralPath $shortcut.Path).FullName -ne $exe -or
        $shortcut.Arguments -ne '--autostart') {throw "Wrong custom startup target: $($shortcut.Path) $($shortcut.Arguments)"}
    Invoke-Installed $startupLink $candidate.application_sha256 'custom-startup-shortcut'
    Install-Setup $setup $candidate.version -Wizard -Upgrade
    Invoke-Installed $startupLink $candidate.application_sha256 'custom-upgrade-shortcut'
    Remove-Installation
    if (Test-Path -LiteralPath $startupLink) {throw 'Startup shortcut survived custom uninstall'}
    Write-Host 'Verified interactive directory selection, same-path reinstall, launch and uninstall.'
}

try {
    $regression = "$PSScriptRoot/../../../issue5-native-phase2-evidence/scripts/verify-release.ps1"
    if ($replay -and $env:LI_CALENDAR_CANDIDATE_RUN -eq '50740350262' -and
        ($candidate.source -ne '0b2215b92a5863f36a94d791a6a2aef5d927c3ef' -or
         $candidate.setup_sha256 -ne '97f24804eb2eb7cd1d2c14e8ddf0ddd9407bac87921c708b375774e7a27a17dd' -or
         $candidate.application_sha256 -ne '50ae4f83206c0606e5a11bc7dd2776ef0cdc929f49385c345aaad04b9a8d03ce')) {
        throw 'Frozen candidate identity mismatch.'
    }
    if ($replay -and $env:LI_CALENDAR_DESKTOP_DETAILS -eq 'none') {
        Test-CustomDirectory
    }
    Install-Setup $setup $candidate.version
    if ($env:LI_CALENDAR_DESKTOP_DETAILS -in 'dialogs-and-matrix','matrix') {
        $failures = @()
        $modes = if ($env:LI_CALENDAR_DESKTOP_DETAILS -eq 'matrix') { @('matrix') } else { @('dialogs','matrix') }
        if ($env:LI_CALENDAR_DESKTOP_DETAILS -eq 'dialogs-and-matrix' -and $env:LI_CALENDAR_CANDIDATE_RUN -eq '50740350262') {
            $modes = @('dialogs','interaction','matrix')
        }
        foreach ($mode in $modes) {
            powershell.exe -NoProfile -File $regression -Mode $mode -InstalledExe $exe -ExpectedHash $candidate.application_sha256 -OutputDirectory $evidence.FullName
            if ($LASTEXITCODE) { $failures += $mode }
        }
        if ($env:LI_CALENDAR_DESKTOP_DETAILS -eq 'matrix' -and $env:LI_CALENDAR_CANDIDATE_RUN -eq '50740350262') {
            $display = "$PSScriptRoot/../../../issue5-native-phase2-evidence/scripts/hosted-display.ps1"
            powershell.exe -NoProfile -File $display -InstalledExe $exe -ExpectedHash $candidate.application_sha256 -OutputDirectory $evidence.FullName
            if ($LASTEXITCODE) { $failures += 'display check' }
        }
        Remove-Installation
        if ($failures) { throw "Desktop details failed: $($failures -join ', ')" }
        return
    }
    if ($replay) {
        powershell.exe -NoProfile -File $regression -Mode widget -InstalledExe $exe -ExpectedHash $candidate.application_sha256 -OutputDirectory $evidence.FullName
        if ($LASTEXITCODE) { throw 'Installed desktop drag failed. See widget evidence.' }
    }
    Write-Config $false
    Invoke-Installed $link $candidate.application_sha256 'clean-start-menu'
    powershell.exe -NoProfile -File $regression -Mode day -InstalledExe $exe -ExpectedHash $candidate.application_sha256 -OutputDirectory $evidence.FullName
    $dayExitCode = $LASTEXITCODE
    $otherExe = "$env:SystemRoot\System32\notepad.exe"
    $foreign = $shell.CreateShortcut($startupLink)
    $foreign.TargetPath = $otherExe
    $foreign.Save()
    Set-ItemProperty -LiteralPath $run -Name LiCalendarNative -Value ('"' + $otherExe + '"')
    Remove-Installation
    if (!(Test-Path $startupLink) -or $shell.CreateShortcut($startupLink).TargetPath -ne $otherExe -or
        (Get-ItemProperty -LiteralPath $run).LiCalendarNative -ne ('"' + $otherExe + '"')) { throw 'Foreign startup entry changed.' }
    Remove-Item -LiteralPath $startupLink
    Remove-ItemProperty -LiteralPath $run -Name LiCalendarNative

    $migrationEntry = 'upgrade-start-menu'
    if ($hasOldInstaller) {
        Install-Setup $old '0.1.0'
        Write-Config $true
        Invoke-Installed $link '' 'v0.1.0-start-menu'
        if ((Get-ItemProperty -LiteralPath $run).LiCalendarNative -ne ('"' + $exe + '"')) { throw 'v0.1.0 did not create its legacy Run entry.' }
    } else {
        Write-Warning 'BLOCKED: v0.1.0 draft installer unavailable on the runner. Exercising migration with its exact legacy Run value.'
        $migrationEntry = 'legacy-run-fixture-start-menu'
        Write-Config $true
        Set-ItemProperty -LiteralPath $run -Name LiCalendarNative -Value ('"' + $exe + '"')
    }
    Install-Setup $setup $candidate.version
    Invoke-Installed $link $candidate.application_sha256 $migrationEntry
    $migrated = $shell.CreateShortcut($startupLink)
    if (!(Test-Path $startupLink) -or $migrated.TargetPath -ne $exe -or $migrated.Arguments -ne '--autostart' -or
        (Get-ItemProperty -LiteralPath $run).LiCalendarNative) { throw 'Autostart migration failed.' }
    Invoke-Installed $startupLink $candidate.application_sha256 'startup-shortcut-manual'
    Write-Config $false
    Invoke-Installed $link $candidate.application_sha256 'disabled-start-menu'
    if ((Test-Path $startupLink) -or (Get-ItemProperty -LiteralPath $run).LiCalendarNative) { throw 'Disabling autostart left an entry.' }
    Write-Config $true
    Invoke-Installed $link $candidate.application_sha256 'enabled-start-menu'
    if (!(Test-Path $startupLink)) { throw 'Autostart shortcut missing before uninstall.' }

    Set-Content -LiteralPath $backup -Encoding ascii -Value 'preservation sentinel'
    $backupHash = (Get-FileHash -LiteralPath $backup).Hash
    $configHash = (Get-FileHash -LiteralPath $config).Hash
    Remove-Installation
    if ((Test-Path $startupLink) -or (Get-ItemProperty -LiteralPath $run).LiCalendarNative -or
        (Get-FileHash -LiteralPath $backup).Hash -ne $backupHash -or
        (Get-FileHash -LiteralPath $config).Hash -ne $configHash) { throw 'Uninstall startup cleanup or data preservation failed.' }
    Write-Host 'Verified clean install, Run migration, startup ownership and uninstall. Startup shortcut launch was manual.'
    if ($hasOldInstaller) { Write-Host 'Verified v0.1.0 installer upgrade.' }
    if ($replay) {
        Remove-Item -LiteralPath $backup
        Install-Setup $setup $candidate.version
        $failures = @()
        foreach ($mode in 'ui','life','burst') {
            powershell.exe -NoProfile -File $regression -Mode $mode -InstalledExe $exe -ExpectedHash $candidate.application_sha256 -OutputDirectory $evidence.FullName
            if ($LASTEXITCODE) { $failures += $mode }
        }
        if (Get-Process explorer -ErrorAction SilentlyContinue) {
            powershell.exe -NoProfile -File $regression -Mode ops -InstalledExe $exe -ExpectedHash $candidate.application_sha256 -OutputDirectory $evidence.FullName -IsolatedWindowsAccount
            if ($LASTEXITCODE) { $failures += 'ops' }
            $recovery = "$PSScriptRoot/../../../issue5-native-phase2-evidence/scripts/check-recovery.ps1"
            powershell.exe -NoProfile -File $recovery -InstalledExe $exe -ExpectedHash $candidate.application_sha256 -OutputDirectory $evidence.FullName -CrashTest -IsolatedWindowsAccount
            if ($LASTEXITCODE) { $failures += 'recovery' }
        } else {
            Write-Host 'BLOCKED: No Explorer process for taskbar and clock checks.'
        }
        Remove-Installation
        if ($failures) { throw "Desktop checks failed: $($failures -join ', ')" }
    }
    if ($dayExitCode) { throw 'Installed day-rollover regression failed. See day evidence and action logs.' }
} finally {
    Stop-Transcript
}
