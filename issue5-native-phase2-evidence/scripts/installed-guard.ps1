# Dot-source from a fresh x64 PowerShell process. Never change the caller's account.
function Assert-TestDesktop {
    if (![Environment]::Is64BitProcess -or ![Environment]::UserInteractive) {throw 'Interactive x64 desktop required'}
    $identity=[Security.Principal.WindowsIdentity]::GetCurrent()
    $sid=$identity.User.Value
    if ($CurrentAccount) {
        if ($IsolatedWindowsAccount -or $Mode -eq 'crash' -or $CrashTest -or !$BackupDirectory -or $sid -ne $TestUserSid) {throw 'Invalid current-account mode'}
        $snapshot=Get-Content -LiteralPath "$BackupDirectory/backup.json" -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($snapshot.sid -ne $sid -or $snapshot.session -ne $testSession -or !$snapshot.files.Count) {throw 'Wrong backup identity'}
        foreach ($required in 'session.json','state.json','links.txt','running.exe','menu.lnk','startup.lnk',
            'autostart.exe','roaming\config.json','install\li-calendar-native.exe','install\Uninstall.exe') {
            if ($snapshot.files.path -notcontains $required) {throw "Missing backup: $required"}
        }
        foreach ($file in $snapshot.files) {
            if ((Get-FileHash -LiteralPath "$BackupDirectory/backup/$($file.path)").Hash -ne $file.hash) {throw 'Invalid backup'}
        }
        $base=Get-Content -LiteralPath "$BackupDirectory/after-exit.json" -Raw -Encoding UTF8 | ConvertFrom-Json
        $live=Read-AccountState
        if ($base.pending -or $base.dacl -cne $live.dacl -or $base.formats.Count -ne 5) {throw 'Invalid exit baseline'}
        $intl=Get-Item -LiteralPath 'HKCU:\Control Panel\International'
        foreach ($name in $live.formats.Keys) {
            $f=@($base.formats | Where-Object name -eq $name)
            if ($f.Count -ne 1 -or $f[0].exists -ne ($intl.GetValueNames() -contains $name) -or
                ($f[0].exists -and [string]$intl.GetValueKind($name) -ne $f[0].type) -or
                $live.formats[$name] -cne $f[0].value) {throw 'Account formats changed'}
        }
    } else {
    $protected=(Get-Content -LiteralPath $ProtectedSidFile -Raw).Trim()
    $owner=(Get-Acl -LiteralPath $ProtectedSidFile).GetOwner([Security.Principal.SecurityIdentifier]).Value
    if (!$IsolatedWindowsAccount -or $protected -eq $sid -or $protected -ne $owner -or
        $protected -notmatch '^S-1-5-21-\d+-\d+-\d+-\d+$' -or $sid -ne $TestUserSid) {
        throw 'BLOCKED: protected account or unverified test identity'
    }
    if (!(Get-LocalUser -SID $identity.User).Enabled -or
        !(Get-LocalUser -SID ([Security.Principal.SecurityIdentifier]$protected)).Enabled -or
        ([Security.Principal.WindowsPrincipal]::new($identity)).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw 'Use a separate, non-elevated local test login'
    }
    }
    if ($env:LOCALAPPDATA -ne [Environment]::GetFolderPath('LocalApplicationData') -or
        $env:APPDATA -ne [Environment]::GetFolderPath('ApplicationData') -or $env:LI_CALENDAR_TEST_MODE) {
        throw 'Use a fresh login shell with the real account profile'
    }
    if (!('CalendarDesktop' -as [type])) {
        Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class CalendarDesktop {
    [DllImport("user32.dll")] static extern IntPtr GetShellWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("kernel32.dll")] static extern uint WTSGetActiveConsoleSessionId();
    public static uint Shell(uint session) {
        uint p;
        if (session!=WTSGetActiveConsoleSessionId() || GetForegroundWindow()==IntPtr.Zero) return 0;
        GetWindowThreadProcessId(GetShellWindow(),out p);
        return p;
    }
}
'@
    }
    $explorerId=[CalendarDesktop]::Shell($testSession)
    if (!$explorerId) {throw 'Active unlocked console with Explorer required'}
    $shell=Get-CimInstance Win32_Process -Filter "ProcessId=$explorerId"
    if ($shell.Name -ne 'explorer.exe' -or $shell.SessionId -ne $testSession -or
        (Invoke-CimMethod -InputObject $shell -MethodName GetOwnerSid).Sid -ne $sid) {
        throw 'Explorer identity mismatch'
    }
}

function Get-CalendarConflict {
    foreach ($process in Get-CimInstance Win32_Process -Filter "Name='li-calendar-native.exe' OR Name='liCalendar.exe'") {
        if ($process.SessionId -eq $testSession -or $process.ExecutablePath -eq $exe) {
            $process
            continue
        }
        $other=(Invoke-CimMethod -InputObject $process -MethodName GetOwnerSid).Sid
        if (!$other -or $other -eq $testSid) { $process }
    }
}

function Get-VerifiedInstall {
    $frozen=Get-Content -LiteralPath ([IO.Path]::GetFullPath("$PSScriptRoot\..\v0.1.1\round-3\candidate.json")) -Raw | ConvertFrom-Json
    $reg=Get-ItemProperty -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\LiCalendarNative'
    if (!$reg.InstallLocation -or $reg.DisplayVersion -ne $frozen.version -or
        $reg.DisplayIcon -ne $exe -or (Join-Path $reg.InstallLocation 'li-calendar-native.exe') -ne $exe -or
        $reg.UninstallString -ne ('"'+(Join-Path $reg.InstallLocation 'Uninstall.exe')+'"') -or
        !(Test-Path -LiteralPath (Join-Path $reg.InstallLocation 'Uninstall.exe') -PathType Leaf) -or
        $ExpectedHash -ne $frozen.application_sha256 -or (Get-FileHash -LiteralPath $exe).Hash -ne $ExpectedHash -or
        (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne $frozen.version) {
        throw 'Wrong frozen installation or registration'
    }
    return $reg
}

function Confirm-TestImage($process) {
    $actual=Get-CimInstance Win32_Process -Filter "ProcessId=$($process.Id)"
    if ($process.HasExited -or $process.SessionId -ne $testSession -or $actual.ExecutablePath -ne $exe -or
        (Invoke-CimMethod -InputObject $actual -MethodName GetOwnerSid).Sid -ne $testSid -or
        $process.MainModule.FileName -ne $exe -or (Get-FileHash -LiteralPath $exe).Hash -ne $ExpectedHash) {
        throw 'Test PID owner, session, path or digest mismatch'
    }
}

function Initialize-InstalledTest {
    if (!$hosted) {Assert-TestDesktop}
    if (Get-CalendarConflict) {throw 'Conflicting calendar process; no process was stopped'}
    if (Test-Path -LiteralPath "$env:LOCALAPPDATA/li-calendar-native/clock-original.json") {
        throw 'Existing clock recovery pending'
    }
    Get-VerifiedInstall
}

function Read-AccountState {
    $key=Get-Item -LiteralPath 'HKCU:\Control Panel\International'
    $values=[ordered]@{}
    foreach($name in 'sShortTime','sTimeFormat','sLongTime','sShortDate','sLongDate') {
        $values[$name]=$key.GetValue($name)
    }
    $acl=$key.GetAccessControl([Security.AccessControl.AccessControlSections]::Access)
    [ordered]@{formats=$values; dacl=$acl.GetSecurityDescriptorSddlForm([Security.AccessControl.AccessControlSections]::Access)}
}

function Save-AccountBaseline($directory) {
    if (!$hosted -and [string]::IsNullOrWhiteSpace($RecoveryReference)) {throw 'Provide the verified rollback point for this disposable account'}
    $state=Read-AccountState
    if (!$state.dacl) {throw 'Cannot read original DACL'}
    if (!$CurrentAccount -and ($Mode -eq 'clock' -or ($hosted -and $Mode -eq 'interaction'))) {
        $handle=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Control Panel\International',
            [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree,
            [Security.AccessControl.RegistryRights]'ReadPermissions,ChangePermissions,SetValue')
        if (!$handle) {throw 'Cannot recover registry permissions'}
        $handle.Dispose()
    }
    $state | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$directory/account-before.json" -Encoding UTF8
    if (!$hosted) {$RecoveryReference | Set-Content -LiteralPath "$directory/rollback.txt" -Encoding UTF8}
    return $state
}

function Confirm-AccountCleanup($directory,$before) {
    $after=Read-AccountState
    $after | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$directory/account-after.json" -Encoding UTF8
    $check=[ordered]@{
        formats=(($before.formats|ConvertTo-Json -Compress) -ceq ($after.formats|ConvertTo-Json -Compress))
        permissions=($before.dacl -ceq $after.dacl)
        pending=(Test-Path -LiteralPath "$directory/local/li-calendar-native/clock-original.json")
        remaining=@(Get-CalendarConflict).Count
    }
    $check | ConvertTo-Json | Set-Content -LiteralPath "$directory/cleanup.json" -Encoding UTF8
    if (!$check.formats -or !$check.permissions -or $check.pending -or $check.remaining) {
        throw 'Account or process cleanup incomplete. Preserve the backup and restore the isolated environment before continuing.'
    }
}
