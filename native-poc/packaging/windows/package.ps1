# Run with PowerShell from a Windows x64 checkout. No changes to user configuration.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$native = (Resolve-Path "$PSScriptRoot\..\..").Path
$version = (Select-String -Path "$native\Cargo.toml" -Pattern '^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"').Matches[0].Groups[1].Value
$target = "$native\target"
$payload = "$target\x86_64-pc-windows-msvc\release"
$out = "$target\installer"
$name = "LiCalendar-Native-$version-windows-x64-setup.exe"
$setup = Join-Path $out $name
$checksum = "$setup.sha256"
$exe = 'li-calendar-native.exe'
if (!$version -or ![Environment]::Is64BitProcess) { throw 'Use 64-bit PowerShell on Windows.' }
if ((Test-Path -LiteralPath $setup) -or (Test-Path -LiteralPath $checksum)) { throw 'The candidate already exists. Reuse the recorded package.' }
$source = git -C $native rev-parse HEAD
if ($LASTEXITCODE -or (git -C $native status --porcelain --untracked-files=normal)) { throw 'Build the installer from a clean source commit.' }

$nsis = "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
if (!(Test-Path -LiteralPath $nsis)) {
    $nsis = (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source
    if (!$nsis) { $nsis = "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe" }
    if (!(Test-Path -LiteralPath $nsis)) { throw 'NSIS makensis.exe not found.' }
}
$rcCommand = Get-Command rc.exe -ErrorAction SilentlyContinue
$rc = if ($rcCommand) {
    Get-Item -LiteralPath $rcCommand.Source
} else {
    Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\rc.exe" |
        Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
}
if (!$rc) { throw 'Windows SDK resource compiler not found.' }
$env:PATH = "$($rc.DirectoryName);$env:PATH"
$sdkVersion = $rc.Directory.Parent
$sdkHeaders = Join-Path $sdkVersion.Parent.Parent.FullName "Include\$($sdkVersion.Name)"
if (Test-Path -LiteralPath "$sdkHeaders\um\windows.h") {
    $env:INCLUDE = "$sdkHeaders\um;$sdkHeaders\shared;$sdkHeaders\ucrt;$env:INCLUDE"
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
    $applicationHash = (Get-FileHash -LiteralPath "$payload\$exe").Hash.ToLowerInvariant()
    Write-Host "Application SHA256: $applicationHash"
    [ordered]@{
        source = $source
        version = $version
        setup = $name
        setup_sha256 = $digest
        application_sha256 = $applicationHash
        actions_run_id = $env:GITHUB_RUN_ID
    } | ConvertTo-Json | Set-Content -Encoding ascii -LiteralPath "$out\candidate.json"
} finally {
    Pop-Location
}
