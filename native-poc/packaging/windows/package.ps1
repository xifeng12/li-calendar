# Run with PowerShell from a Windows x64 checkout. No changes to user configuration.
[CmdletBinding()]
param([switch]$TestInstall, [switch]$DraftRelease)
$ErrorActionPreference = 'Stop'
$native = (Resolve-Path "$PSScriptRoot\..\..").Path
$version = (Select-String -Path "$native\Cargo.toml" -Pattern '^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"').Matches[0].Groups[1].Value
$tag = "native-v$version"
$target = "$native\target"
$payload = "$target\x86_64-pc-windows-msvc\release"
$out = "$target\installer"
$name = "LiCalendar-Native-$version-windows-x64-setup.exe"
$setup = Join-Path $out $name
$checksum = "$setup.sha256"
$exe = 'li-calendar-native.exe'
$repo = 'xifeng12/li-calendar'
if (!$version -or ![Environment]::Is64BitProcess) { throw 'Use 64-bit PowerShell on Windows.' }

$nsis = "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
if (!(Test-Path -LiteralPath $nsis)) { $nsis = (Get-Command makensis.exe).Source }
if (!(Get-Command rc.exe -ErrorAction SilentlyContinue)) {
    $rc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\rc.exe" |
        Sort-Object FullName -Descending | Select-Object -First 1
    if (!$rc) { throw 'Windows SDK resource compiler not found.' }
    $env:PATH = "$($rc.DirectoryName);$env:PATH"
}

Push-Location $native
try {
    $common = @('--locked', '--release', '--target', 'x86_64-pc-windows-msvc', '--target-dir', $target)
    cargo build @common --bin li-calendar-native
    if ($LASTEXITCODE) { throw 'Native build failed.' }
    cargo test @common --lib --bin li-calendar-native
    if ($LASTEXITCODE) { throw 'Native tests failed.' }
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    & $nsis /V3 /INPUTCHARSET UTF8 "/DVERSION=$version" "/DPAYLOAD=$payload" "/DOUTDIR=$out" "$PSScriptRoot\setup.nsi"
    if ($LASTEXITCODE -or !(Test-Path -LiteralPath $setup)) { throw 'NSIS build failed.' }
    $digest = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
    "$digest  $name" | Set-Content -Encoding ascii -LiteralPath $checksum
    Write-Host "Installer: $setup  SHA256: $digest"
    Write-Host "Application SHA256: $((Get-FileHash "$payload\$exe").Hash)"
    if ($TestInstall) {
        # Only test on a disposable Windows runner, never uninstall an existing user's version.
        if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LI_CALENDAR_RUNNER -ne 'github-hosted') {
            throw 'Installation test requires a GitHub-hosted Windows runner.'
        }
        $dir = "$env:LOCALAPPDATA\Programs\LiCalendarNative"
        $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\LiCalendarNative'
        if ((Test-Path $dir) -or (Test-Path $key)) { throw 'Unexpected existing installation.' }
        $p = Start-Process -FilePath $setup -ArgumentList '/S' -PassThru -Wait
        if ($p.ExitCode -ne 0 -or (Get-ItemProperty $key).DisplayVersion -ne $version) { throw 'Install failed.' }
        if ((Get-FileHash "$dir\$exe").Hash -ne (Get-FileHash "$payload\$exe").Hash) { throw 'Wrong installed binary.' }
        $programs = [Environment]::GetFolderPath('Programs')
        $linkName = (Get-ItemProperty $key).DisplayName + '.lnk'
        $link = Join-Path $programs $linkName
        if (!(Test-Path -LiteralPath $link -PathType Leaf)) {
            Get-ChildItem -LiteralPath $programs -Filter '*.lnk' | Select-Object -ExpandProperty Name
            throw "Missing Start menu entry: $link"
        }
        # Use the Unicode shell namespace to resolve a Chinese filename on an English runner.
        $shell = New-Object -ComObject Shell.Application
        $entry = $shell.NameSpace($programs).ParseName($linkName)
        $destination = $entry.GetLink.Path
        Write-Host "Installed shortcut: $link -> $destination"
        if (!$destination -or (Get-Item -LiteralPath $destination).FullName -ne (Get-Item -LiteralPath "$dir\$exe").FullName) {
            throw "Shortcut target mismatch: expected $dir\$exe, found $destination"
        }
        $p = Start-Process -FilePath "$dir\Uninstall.exe" -ArgumentList '/S' -PassThru -Wait
        if ($p.ExitCode -ne 0 -or (Test-Path $key) -or (Test-Path "$dir\$exe") -or (Test-Path $link)) {
            throw 'Uninstall failed.'
        }
        Write-Host 'Verified installation, binary SHA256, Start menu shortcut and uninstallation.'
    }
    if ($DraftRelease) {
        $sha = git rev-parse HEAD
        if ($LASTEXITCODE -or (git status --porcelain --untracked-files=normal -- .)) { throw 'Use a clean native-poc checkout.' }
        gh release create $tag $setup $checksum --repo $repo --draft --target $sha --title "Li Calendar Native $version (Windows x64)" --notes-file "$PSScriptRoot\release.md"
        if ($LASTEXITCODE) { throw 'Could not create the draft release.' }
    }
} finally {
    Pop-Location
}
