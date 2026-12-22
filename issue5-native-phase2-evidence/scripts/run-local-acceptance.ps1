# Fresh 64-bit Windows PowerShell 5.1 process per invocation (WinForms/System.Drawing).
param(
    [Parameter(Mandatory)][ValidateSet('check','install','smoke','interaction','clock','widget','dpi','day','dialogs','ui','ops','life','burst','matrix','recovery','crash','effects','hit')][string]$Mode,
    [switch]$IsolatedWindowsAccount, [switch]$CurrentAccount,
    [string]$Artifacts,
    [string]$OutputDirectory="$env:LOCALAPPDATA\LiCalendarAcceptance",
    [string]$RecoveryReference,
    [ValidateSet(96,144)][int]$ExpectedDpi=144,
    [switch]$WideWidget, [switch]$OriginalMachine
)
$ErrorActionPreference='Stop'
if (!$Artifacts) {$Artifacts=[IO.Path]::GetFullPath("$PSScriptRoot\..\..\..\issue7-artifacts")}
if ($env:GITHUB_ACTIONS -or $env:LI_CALENDAR_RUNNER) {throw 'Local sessions only'}
. "$PSScriptRoot/installed-guard.ps1"
$testSession=(Get-Process -Id $PID).SessionId
$testSid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$TestUserSid=$testSid
$ProtectedSidFile=Join-Path $Artifacts 'round4/protected.sid'
$BackupDirectory=Join-Path $Artifacts 'round5'
if ($CurrentAccount) {$RecoveryReference=$BackupDirectory}
Assert-TestDesktop
if ($PSVersionTable.PSEdition -ne 'Desktop') {throw 'Use powershell.exe -NoProfile -File for the Windows UI harness'}
$stage=Join-Path $Artifacts $(if ($CurrentAccount) {'round5/candidate-19abd13'} else {'round4/candidate-19abd13'})
$manifest=Join-Path $stage 'candidate.json'
foreach ($path in (Join-Path $Artifacts 'candidate-19abd13/candidate.json'),$manifest) {
    python -B "$PSScriptRoot/frozen_candidate.py" --candidate $path
    if ($LASTEXITCODE) {throw 'Frozen candidate verification failed'}
}
$identity=Get-Content -LiteralPath $manifest -Raw -Encoding UTF8 | ConvertFrom-Json
$ExpectedHash=$identity.application_sha256
$exe=''
if (Get-CalendarConflict) {throw 'Conflicting calendar instance'}
if (Test-Path -LiteralPath "$env:LOCALAPPDATA/li-calendar-native/clock-original.json") {throw 'Existing recovery pending'}
if ($Mode -eq 'check') {return}
if ($Mode -eq 'install') {
    $setup=Join-Path $stage $identity.setup
    if ((Get-FileHash -LiteralPath $setup).Hash -ne $identity.setup_sha256) {throw 'Installer changed'}
    # Leave the directory and final launch checkbox visible to the tester.
    $installer=Start-Process -FilePath $setup -PassThru -Wait
    if ($installer.ExitCode -ne 0) {throw "Setup exited with $($installer.ExitCode)"}
}
$key='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\LiCalendarNative'
$exe=(Get-ItemProperty -LiteralPath $key).DisplayIcon
$null=Get-VerifiedInstall
if ($Mode -eq 'install') {return}
$root=Join-Path $OutputDirectory ([guid]::NewGuid().ToString())
$params=@{InstalledExe=$exe;ExpectedHash=$ExpectedHash;OutputDirectory=$root
          TestUserSid=$testSid;ProtectedSidFile=$ProtectedSidFile;IsolatedWindowsAccount=$IsolatedWindowsAccount
          CurrentAccount=$CurrentAccount;BackupDirectory=$BackupDirectory;OriginalMachine=$OriginalMachine
          RecoveryReference=$RecoveryReference}
if ($Mode -in 'crash','recovery') {
    $params.Remove('OriginalMachine')
    & "$PSScriptRoot/check-recovery.ps1" @params -CrashTest:($Mode -eq 'crash')
    return
}
& "$PSScriptRoot/verify-release.ps1" @params -Mode $Mode -ExpectedDpi $ExpectedDpi -WideWidget:$WideWidget
$run=@(Get-ChildItem -LiteralPath $root -Directory)
if ($run.Count -ne 1) {throw 'Ambiguous evidence directory'}
$folder=$run[0].FullName
$flags=@()
switch ($Mode) {
    'smoke' {$audit='audit-installed-interaction';$flags+='--smoke'}
    'interaction' {$audit='audit-installed-interaction';$flags+='--ordinary-only'}
    'matrix' {
        $audit='audit-frozen-matrix'
        if ($OriginalMachine) {$flags+='--original-machine'}
    }
    default {return}
}
python -B "$PSScriptRoot/$audit.py" $folder --candidate $manifest @flags |
    Tee-Object -Variable result
$code=$LASTEXITCODE
$result | Set-Content -LiteralPath "$folder/audit.json" -Encoding UTF8
if ($code) {throw "Audit exit $code. Review $folder"}
