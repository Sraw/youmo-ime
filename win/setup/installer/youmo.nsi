; The installer: win/tools/package.sh gives FILES, VERSION, NUMBERS, ARCH, OTHER, MINBUILD and OUT, and DIAG for a test build.
; No plug-in anywhere in it: one is a DLL unpacked into the user's temporary folder and loaded with an administrator's
; rights. What NSIS alone cannot do is youmo-setup's (win/setup), run from the folder under Program Files.
Unicode true
ManifestDPIAware true
ManifestSupportedOS Win10
RequestExecutionLevel admin
SetCompressor lzma
XPStyle on
AutoCloseWindow true
ShowInstDetails nevershow
AllowSkipFiles off
Name "幽默输入法"
OutFile "${OUT}"
Icon "../../tsf-win/icon.ico"
BrandingText "幽默输入法 ${VERSION}"

!include WordFunc.nsh

LoadLanguageFile "${NSISDIR}/Contrib/Language files/SimpChinese.nlf"
LoadLanguageFile "${NSISDIR}/Contrib/Language files/English.nlf"
!define ZH 2052
!define EN 1033

VIProductVersion "${NUMBERS}"
VIAddVersionKey /LANG=${ZH} "ProductName" "幽默输入法"
VIAddVersionKey /LANG=${ZH} "FileDescription" "幽默输入法 安装程序"
VIAddVersionKey /LANG=${ZH} "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=${ZH} "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=${ZH} "LegalCopyright" "youmo-ime"

LicenseLangString About ${ZH} "about-zh.txt"
LicenseLangString About ${EN} "about-en.txt"
LangString Title ${ZH} "安装幽默输入法"
LangString Title ${EN} "Install Youmo IME"
LangString Install ${ZH} "安装(&I)"
LangString Install ${EN} "&Install"
LangString Nothing ${ZH} " "
LangString Nothing ${EN} " "
LangString Shortcut ${ZH} "幽默输入法设置"
LangString Shortcut ${EN} "幽默输入法设置"
!if ${MINBUILD} >= 22000
LangString TooOld ${ZH} "需要 Windows 11。没有改动任何东西。"
LangString TooOld ${EN} "It needs Windows 11. Nothing was changed."
!else
LangString TooOld ${ZH} "需要 64 位的 Windows 10（21H2 或更新）或 Windows 11。没有改动任何东西。"
LangString TooOld ${EN} "It needs 64-bit Windows 10 (21H2 or later) or Windows 11. Nothing was changed."
!endif
LangString Other ${ZH} "这是给另一种处理器的安装包，这台电脑请用文件名带 ${OTHER} 的那个。没有改动任何东西。"
LangString Other ${EN} "This installer is for another kind of processor: use the one with ${OTHER} in its name. Nothing was changed."
LangString Twice ${ZH} "另一个安装程序还开着，或者装不进 Program Files。没有改动任何东西。"
LangString Twice ${EN} "Another installer is still open, or Program Files cannot be written. Nothing was changed."
LangString Failed ${ZH} "没有装好，原来的样子没有变。请再运行一次安装程序；还不行就重启电脑后再试。$\n$\n（错误代码 0x$1）"
LangString Failed ${EN} "It was not installed, and what was there before is as it was. Run the installer again; if that does not help, restart the computer first.$\n$\n(Error 0x$1)"
LangString NoScheduler ${ZH} "没有装：Windows 的「任务计划程序」没有在运行，输入法要靠它启动。打开「服务」，把 Task Scheduler 设成自动并启动（或者重启电脑），再运行一次安装程序。没有改动任何东西。"
LangString NoScheduler ${EN} "Not installed: Windows' Task Scheduler is not running, and the input method is started by it. Start the Task Scheduler service (or restart the computer), then run the installer again. Nothing was changed."
LangString Below ${ZH} "这台电脑上装过更新的版本，它留下的东西这个旧版本读不了（或者那个版本修好了这里的问题）。请装 $2 或更新的版本。没有改动任何东西。"
LangString Below ${EN} "A newer version was installed on this computer, and this older one cannot read what it left (or it fixed a fault this one has). Install $2 or later. Nothing was changed."
LangString Taken ${ZH} "没有装：Windows「任务计划程序」里的 Youmo 文件夹被这台电脑上另一个用户占着，删不掉。用管理员身份删掉 C:\Windows\System32\Tasks\Youmo 这个文件夹，再运行一次安装程序。没有改动任何东西。"
LangString Taken ${EN} "Not installed: the Youmo folder in Windows' Task Scheduler is held by another user of this computer and cannot be removed. As an administrator, delete the folder C:\Windows\System32\Tasks\Youmo, then run the installer again. Nothing was changed."
LangString Diagnosis ${ZH} "幽默输入法 导出诊断信息"
LangString Diagnosis ${EN} "幽默输入法 导出诊断信息"

Caption "$(Title)"
; or Windows' own words for the page, which is no licence
SubCaption 0 " "
LicenseText "$(Nothing)" "$(Install)"
LicenseData $(About)
Page license
Page instfiles

Var Root

Function .onInit
  SetRegView 64
  SetShellVarContext all
  ReadRegStr $0 HKLM "SYSTEM\CurrentControlSet\Control\Session Manager\Environment" "PROCESSOR_ARCHITECTURE"
  StrCmp $0 "x86" old
  ReadRegStr $1 HKLM "SOFTWARE\Microsoft\Windows NT\CurrentVersion" "CurrentBuildNumber"
  IntCmp $1 ${MINBUILD} 0 old
  StrCmp $0 "${ARCH}" 0 other
  ; a newer build may have said how old a one may come after it
  ReadRegStr $1 HKLM "SOFTWARE\Youmo" "Floor"
  StrCmp $1 "" ready
  ReadRegStr $2 HKLM "SOFTWARE\Youmo" "FloorName"
  ${VersionCompare} "${NUMBERS}" $1 $3
  StrCmp $3 "2" 0 ready
    MessageBox MB_OK|MB_ICONSTOP "$(Below)" /SD IDOK
    Abort
  other:
    MessageBox MB_OK|MB_ICONSTOP "$(Other)" /SD IDOK
    Abort
  old:
    MessageBox MB_OK|MB_ICONSTOP "$(TooOld)" /SD IDOK
    Abort
  ready:
FunctionEnd

Section
  StrCpy $Root "$PROGRAMFILES64\Youmo"
  ClearErrors
  CreateDirectory $Root
  ; open till this ends, and only one can have it so: a second installer would sweep away what this one is writing
  FileOpen $9 "$Root\installing" w
  IfErrors 0 alone
    MessageBox MB_OK|MB_ICONSTOP "$(Twice)" /SD IDOK
    SetErrorLevel 2
    Quit
  alone:
  ; a name never used before: Windows may still be to delete one of an older build at its next start
  GetTempFileName $0 $Root
  GetFileTime $0 $1 $2
  Delete $0
  IntFmt $1 "%08x" $1
  IntFmt $2 "%08x" $2
  StrCpy $INSTDIR "$Root\${VERSION}-$1$2"
  SetOutPath $INSTDIR
  File "${FILES}/*"
  SetOutPath $Root
  ClearErrors
  ExecWait '"$INSTDIR\youmo-setup.exe" install' $0
  IfErrors 0 +2
    StrCpy $0 "1"
  StrCmp $0 "0" installed
    ; youmo-setup has put back what there was: nothing points into the new folder, unless it ended after putting it in use
    ReadRegStr $3 HKLM "SOFTWARE\Youmo" "Folder"
    StrCmp $3 $INSTDIR +2
      RMDir /r $INSTDIR
    FileClose $9
    Delete "$Root\installing"
    StrCmp $0 "3" 0 +3
      MessageBox MB_OK|MB_ICONSTOP "$(NoScheduler)" /SD IDOK
      Goto failed
    StrCmp $0 "5" 0 +3
      MessageBox MB_OK|MB_ICONSTOP "$(Taken)" /SD IDOK
      Goto failed
    StrCmp $0 "4" 0 +4
      ReadRegStr $2 HKLM "SOFTWARE\Youmo" "FloorName"
      MessageBox MB_OK|MB_ICONSTOP "$(Below)" /SD IDOK
      Goto failed
    IntFmt $1 "%08X" $0
    MessageBox MB_OK|MB_ICONSTOP "$(Failed)" /SD IDOK
  failed:
    SetErrorLevel 1
    Quit
  installed:
  CreateShortCut "$SMPROGRAMS\$(Shortcut).lnk" "$INSTDIR\youmo-settings.exe"
!ifdef DIAG
  CreateShortCut "$SMPROGRAMS\$(Diagnosis).lnk" "$INSTDIR\youmo-settings.exe" "diagnosis"
!else
  ; a test version's, whose program is gone
  Delete "$SMPROGRAMS\$(Diagnosis).lnk"
!endif
  IfSilent quiet
    Exec '"$INSTDIR\youmo-setup.exe" settings'
  quiet:
  FileClose $9
  Delete "$Root\installing"
SectionEnd

; the files could not be written: nothing points to them yet
Function .onInstFailed
  SetOutPath $PROGRAMFILES64
  RMDir /r $INSTDIR
FunctionEnd
