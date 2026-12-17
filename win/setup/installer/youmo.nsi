; The installer: win/tools/package.sh gives FILES, VERSION, NUMBERS, ARCH and OUT.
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
LangString TooOld ${ZH} "需要 64 位的 Windows 10（21H2 或更新）或 Windows 11。没有改动任何东西。"
LangString TooOld ${EN} "It needs 64-bit Windows 10 (21H2 or later) or Windows 11. Nothing was changed."
LangString Other ${ZH} "这是给另一种处理器的安装包，这台电脑请用文件名带 ${OTHER} 的那个。没有改动任何东西。"
LangString Other ${EN} "This installer is for another kind of processor: use the one with ${OTHER} in its name. Nothing was changed."
LangString Twice ${ZH} "另一个安装程序还开着，或者装不进 Program Files。没有改动任何东西。"
LangString Twice ${EN} "Another installer is still open, or Program Files cannot be written. Nothing was changed."
LangString Failed ${ZH} "没有装好（错误 $0）。请再运行一次安装程序；还不行就重启电脑后再试。"
LangString Failed ${EN} "It was not installed (error $0). Run the installer again; if that does not help, restart the computer first."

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
  IntCmp $1 19044 0 old
  StrCmp $0 "${ARCH}" ready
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
    MessageBox MB_OK|MB_ICONSTOP "$(Failed)" /SD IDOK
    SetErrorLevel 1
    Quit
  installed:
  CreateShortCut "$SMPROGRAMS\$(Shortcut).lnk" "$INSTDIR\youmo-settings.exe"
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
