Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
!include "MUI2.nsh"
!include "x64.nsh"

!define APP "松鼠日历 Native"
!define EXE "li-calendar-native.exe"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\LiCalendarNative"
Name "${APP}"
OutFile "${OUTDIR}\LiCalendar-Native-${VERSION}-windows-x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\LiCalendarNative"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} 安装程序"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Li Calendar contributors"
BrandingText "${APP} ${VERSION}"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "安装${APP}"
!define MUI_WELCOMEPAGE_TEXT "安装到当前用户的程序目录，并创建开始菜单快捷方式。$\r$\n$\r$\n请先从系统托盘退出正在运行的日历版本，以免同时接管任务栏时钟。$\r$\n$\r$\n天气功能可在设置中开启，预报数据来自 Open-Meteo。"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "启动松鼠日历 Native"
!define MUI_FINISHPAGE_TEXT "安装完成。启动后，在系统托盘点击日历图标即可打开月历。右键可开启任务栏时钟接管或进入设置。"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"

!macro RequireClosed
  System::Call 'kernel32::OpenMutexW(i 0x00100000, i 0, w "Local\li-calendar-native-single-instance") p.r0'
  ${If} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_ICONEXCLAMATION|MB_OK "请从系统托盘退出松鼠日历 Native，再重试。" /SD IDOK
    Abort
  ${EndIf}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP|MB_OK "此版本需要 64 位 Windows。" /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  !insertmacro RequireClosed
FunctionEnd
Function un.onInit
  SetRegView 64
  !insertmacro RequireClosed
FunctionEnd

; $0 is the shortcut path. Read the raw target without resolving or launching it.
Function un.RemoveOwnedShortcut
  IfFileExists "$0" 0 done
  System::Call 'ole32::CoCreateInstance(g "{00021401-0000-0000-C000-000000000046}", p 0, i 1, g "{000214F9-0000-0000-C000-000000000046}", *p .r1) i.r2'
  ${If} $2 == 0
    System::Call '$1->0(g "{0000010B-0000-0000-C000-000000000046}", *p .r3) i.r2'
    ${If} $2 == 0
      System::Call '$3->5(w r0, i 0) i.r2'
      ${If} $2 == 0
        System::Call '$1->3(w .r4, i ${NSIS_MAX_STRLEN}, p 0, i 4) i.r2'
        ${If} $2 == 0
        ${AndIf} $4 == "$INSTDIR\${EXE}"
          Delete "$0"
          ${If} ${Errors}
            Abort "无法删除指向此安装的快捷方式：$0"
          ${EndIf}
        ${EndIf}
      ${EndIf}
      System::Call '$3->2()'
    ${EndIf}
    System::Call '$1->2()'
  ${EndIf}
  done:
FunctionEnd

Section
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "${PAYLOAD}\${EXE}"
  File "..\..\assets\locations-LICENSE.txt"
  File "NOTICE.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS"
  ClearErrors
  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\${EXE}"
  ${If} ${Errors}
    Abort "无法创建开始菜单快捷方式。"
  ${EndIf}
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "xifeng12"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNKEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "LiCalendarNative"
  ${If} $0 == '"$INSTDIR\${EXE}"'
  ${OrIf} $0 == "$INSTDIR\${EXE}"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "LiCalendarNative"
  ${EndIf}
  StrCpy $0 "$SMSTARTUP\LiCalendarNative.lnk"
  ClearErrors
  Call un.RemoveOwnedShortcut
  StrCpy $0 "$SMPROGRAMS\${APP}.lnk"
  ClearErrors
  Call un.RemoveOwnedShortcut
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\locations-LICENSE.txt"
  Delete "$INSTDIR\NOTICE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  ReadRegStr $0 HKCU "${UNKEY}" "InstallLocation"
  ${If} $0 == "$INSTDIR"
    DeleteRegKey HKCU "${UNKEY}"
  ${EndIf}
SectionEnd
