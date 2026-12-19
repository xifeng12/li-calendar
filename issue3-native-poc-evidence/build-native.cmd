@echo off
REM Build native PoC release. Works from repo evidence/ or sibling work evidence/.
setlocal
set "HERE=%~dp0"
set "HERE=%HERE:~0,-1%"

if exist "%HERE%\..\native-poc\Cargo.toml" (
  set "POC=%HERE%\..\native-poc"
) else if exist "%HERE%\..\li-calendar\native-poc\Cargo.toml" (
  set "POC=%HERE%\..\li-calendar\native-poc"
) else (
  echo Cannot locate native-poc\Cargo.toml from %HERE%
  exit /b 1
)

set "OUT=%HERE%\builds"
if not exist "%OUT%" mkdir "%OUT%"

if exist "F:\visualstudio2022bulidtools\Common7\Tools\VsDevCmd.bat" (
  call "F:\visualstudio2022bulidtools\Common7\Tools\VsDevCmd.bat" -arch=x64
)

set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
set "CARGO_TARGET_DIR=%OUT%\native-target"
cd /d "%POC%"
cargo build --release
if errorlevel 1 exit /b 1
copy /Y "%CARGO_TARGET_DIR%\release\li-calendar-native.exe" "%OUT%\li-calendar-native.exe" >nul
echo Built: %OUT%\li-calendar-native.exe
endlocal
