; The installer: win/tools/package.sh gives FILES, MEGABYTES (all that stays on the disk), FILESMB, VERSION, NUMBERS, ARCH and OUT, DIAG for a test
; build, and PACK, PACKNAME and PACKMB (as it came and as
; it is mapped, both) where the text pack comes with it.
; No plug-in anywhere in it: one is a DLL unpacked into the user's temporary folder and loaded with an administrator's
; rights. What NSIS alone cannot do is youmo-setup's (win/setup), run from the folder under Program Files.
Unicode true
ManifestDPIAware true
ManifestSupportedOS Win10
RequestExecutionLevel admin
SetCompressor lzma
XPStyle on
AllowRootDirInstall true
SpaceTexts none
AutoCloseWindow true
AllowSkipFiles off
Name "幽默输入法"
OutFile "${OUT}"
Icon "../../tsf-win/icon.ico"
BrandingText "幽默输入法 ${VERSION}"

!include MUI2.nsh
!include LogicLib.nsh
!include WordFunc.nsh

; the build's folder under Program Files is $INSTDIR, never one the user chose: NSIS deletes it by its path
Var Root
; where the version installed is
Var Was
; what the user chose; NSIS writes the page's box into it at each key, and once more after placeLeft
Var Chosen
; this build's folder there, once youmo-setup has made it
Var Place
; the version installed, and what this one is to it: new, update, again, back
Var Old
Var How
; 1: the page for the place is shown
Var Asks
; what youmo-setup said of the place, once it is ready: write or whole, for the text pack
Var Said
; a file of ours open in the place, for as long as anything is written there: no folder above it is renamed
Var Open
; 1: the build there is knows only of engines under Program Files
Var Reopen
Var Lock
; the megabytes of the text pack that goes to another place with it, and what is said of them
Var Moves
Var Along

!define MUI_ICON "../../tsf-win/icon.ico"
!define MUI_PAGE_HEADER_TEXT "$(Title)"
!define MUI_PAGE_HEADER_SUBTEXT "$(Nothing)"
!define MUI_LICENSEPAGE_TEXT_TOP "$(Nothing)"
!define MUI_LICENSEPAGE_TEXT_BOTTOM "$(Nothing)"
!define MUI_LICENSEPAGE_BUTTON "$(Next)"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW about
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE aboutLeft
!insertmacro MUI_PAGE_LICENSE "about.txt"

!define MUI_PAGE_HEADER_TEXT "$(Where)"
!define MUI_PAGE_HEADER_SUBTEXT "$(Nothing)"
!define MUI_DIRECTORYPAGE_TEXT_TOP "$(WhereText)$Along"
; else NSIS greys the button out for a place it does not like, and does not say why
!define MUI_DIRECTORYPAGE_VERIFYONLEAVE
!define MUI_DIRECTORYPAGE_TEXT_DESTINATION "$(Folder)"
!define MUI_DIRECTORYPAGE_VARIABLE $Chosen
!define MUI_PAGE_CUSTOMFUNCTION_PRE place
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE placeLeft
!insertmacro MUI_PAGE_DIRECTORY

!define MUI_PAGE_HEADER_TEXT "$(Title)"
!define MUI_PAGE_HEADER_SUBTEXT "$(Nothing)"
!insertmacro MUI_PAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"
SetFont /LANG=2052 "Microsoft YaHei UI" 9
!define ZH 2052
!define EN 1033
ShowInstDetails nevershow
Caption "$(Title)"

VIProductVersion "${NUMBERS}"
VIAddVersionKey /LANG=${ZH} "ProductName" "幽默输入法"
VIAddVersionKey /LANG=${ZH} "FileDescription" "幽默输入法 安装程序"
VIAddVersionKey /LANG=${ZH} "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=${ZH} "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=${ZH} "LegalCopyright" "youmo-ime"

LangString Title ${ZH} "安装幽默输入法"
LangString Title ${EN} "Install Youmo IME"
LangString About ${ZH} "离线的中文输入法，不联网，学到的词只存在这台电脑上。$\r$\n$\r$\n装好后按 Win+空格 切换到它。"
LangString About ${EN} "An offline Chinese input method. It never goes online, and the words it learns stay on this computer.$\r$\n$\r$\nPress Win+Space to switch to it afterwards."
!ifdef PACK
LangString NoPack ${ZH} "$\r$\n"
LangString NoPack ${EN} "$\r$\n"
!else
LangString NoPack ${ZH} "$\r$\n$\r$\n装好后在设置里下载（GitHub 或 123 云盘）并导入文字包，没有它不能打中文。"
LangString NoPack ${EN} "$\r$\n$\r$\nDownload the text pack (GitHub or 123pan) and import it in the settings afterwards: without it no Chinese can be typed."
!endif
!ifdef DIAG
LangString Test ${ZH} "$\r$\n$\r$\n这是没有签名的测试版。"
LangString Test ${EN} "$\r$\n$\r$\nThis is a test version, and not signed."
!else
LangString Test ${ZH} "$\r$\n"
LangString Test ${EN} "$\r$\n"
!endif
LangString Update ${ZH} "从 $Old 更新到 ${VERSION}"
LangString Update ${EN} "Update from $Old to ${VERSION}"
LangString AboutUpdate ${ZH} "装在 $Was。词和设置不变，开着的程序不用关。"
LangString AboutUpdate ${EN} "In $Was. Your words and settings stay, and open programs need not be closed."
LangString Again ${ZH} "${VERSION} 已经装好了"
LangString Again ${EN} "${VERSION} is installed already"
LangString AboutAgain ${ZH} "可以再装一次，也可以换个位置。现在装在 $Was。"
LangString AboutAgain ${EN} "You can install it again, or put it somewhere else. It is in $Was now."
LangString Back ${ZH} "换回 ${VERSION}？"
LangString Back ${EN} "Go back to ${VERSION}?"
LangString AboutBack ${ZH} "电脑上装的是更新的 $Old，在 $Was。词和设置会留着，新版本才有的设置可能不起作用。"
LangString AboutBack ${EN} "This computer has $Old, which is newer, in $Was. Your words and settings stay; settings only the newer one has may do nothing."
LangString Next ${ZH} "下一步(&N) >"
LangString Next ${EN} "&Next >"
LangString DoInstall ${ZH} "安装(&I)"
LangString DoInstall ${EN} "&Install"
LangString DoUpdate ${ZH} "更新(&U)"
LangString DoUpdate ${EN} "&Update"
LangString DoBack ${ZH} "换回(&G)"
LangString DoBack ${EN} "&Go back"
LangString Where ${ZH} "装在哪里"
LangString Where ${EN} "Where to install"
!ifdef PACK
; as youmo-setup counts it: the text pack is there twice for a while
!define /math ROOMMB ${FILESMB} + ${PACKMB}
!define NEEDSMB ${ROOMMB}
LangString WhereText ${ZH} "输入法和文字包放在这个文件夹里的 Youmo 中，占 ${MEGABYTES} MB，装的时候要有 ${ROOMMB} MB 空位。另有几 MB 固定放在 C:\Program Files\Youmo：每个程序都要加载它，不能放别处。"
LangString WhereText ${EN} "The input method and its text pack go into Youmo in this folder: ${MEGABYTES} MB, with ${ROOMMB} MB free while installing. A few MB always go to C:\Program Files\Youmo, as every program loads them from there."
!else
!define NEEDSMB ${FILESMB}
LangString WhereText ${ZH} "输入法和文字包放在这个文件夹里的 Youmo 中，需要 ${MEGABYTES} MB。另有几 MB 固定放在 C:\Program Files\Youmo：每个程序都要加载它，不能放别处。"
LangString WhereText ${EN} "The input method and its text pack go into Youmo in this folder (${MEGABYTES} MB). A few MB always go to C:\Program Files\Youmo, as every program loads them from there."
!endif
LangString MovesAlong ${ZH} "换到别的文件夹时，现在的文字包一起搬过去，再要 $Moves MB。"
LangString MovesAlong ${EN} " In another folder the text pack there is now moves along: $Moves MB more."
LangString Folder ${ZH} "位置"
LangString Folder ${EN} "Folder"
LangString Nothing ${ZH} " "
LangString Nothing ${EN} " "
LangString Copying ${ZH} "正在放文件…"
LangString Copying ${EN} "Copying files…"
LangString CopyingPack ${ZH} "正在放文字包…"
LangString CopyingPack ${EN} "Copying the text pack…"
LangString Registering ${ZH} "正在登记输入法…"
LangString Registering ${EN} "Registering…"
LangString Cleaning ${ZH} "正在清理旧版本…"
LangString Cleaning ${EN} "Removing the old version…"
LangString RefusedPath ${ZH} "这个位置用不了：要写成 D:\软件 这样，而且盘要接着。"
LangString RefusedPath ${EN} "This place cannot be used: give a folder such as D:\Programs, on a drive that is connected."
LangString RefusedRemovable ${ZH} "不能装在 U 盘、移动硬盘、虚拟硬盘、光盘或网络位置上：拿走以后输入法就打不了字了。请选电脑里的硬盘。"
LangString RefusedRemovable ${EN} "It cannot be installed on a USB stick or disk, a virtual disk, a disc or a network place: with that gone you could not type. Choose a disk inside the computer."
LangString RefusedFormat ${ZH} "这个盘的格式（FAT32 或 exFAT）没有权限保护，别的用户能换掉输入法的文件。请选 NTFS 格式的盘。"
LangString RefusedFormat ${EN} "This drive's format (FAT32 or exFAT) has no protection, and any user could replace the input method's files. Choose an NTFS drive."
LangString RefusedSystem ${ZH} "这是 Windows 自己的文件夹，不能装在里面。请选别的位置。"
LangString RefusedSystem ${EN} "This folder is Windows' own. Choose another place."
LangString RefusedTaken ${ZH} "这里已经有一个叫 Youmo 的文件夹，里面是别的东西。请选别的位置，或者先把它移走。"
LangString RefusedTaken ${EN} "There is a folder named Youmo here already with something else in it. Choose another place, or move that folder away first."
LangString RefusedRoom ${ZH} "这个盘的空间不够，装的时候需要 $2 MB。请选别的位置，或者先腾出地方。"
LangString RefusedRoom ${EN} "There is not enough room on this drive: $2 MB are needed while installing. Choose another place, or make room first."
LangString RefusedOther ${ZH} "这个位置写不进去。请选别的位置。"
LangString RefusedOther ${EN} "This place cannot be written. Choose another."
LangString Shortcut ${ZH} "幽默输入法设置"
LangString Shortcut ${EN} "幽默输入法设置"
LangString TooOld ${ZH} "需要 64 位的 Windows 11。没有改动任何东西。"
LangString TooOld ${EN} "It needs 64-bit Windows 11. Nothing was changed."
LangString Other ${ZH} "这个安装包不支持这台电脑的处理器。没有改动任何东西。"
LangString Other ${EN} "This installer does not support this computer's processor. Nothing was changed."
LangString Twice ${ZH} "另一个安装程序还开着，或者装不进 Program Files。没有改动任何东西。"
LangString Twice ${EN} "Another installer is still open, or Program Files cannot be written. Nothing was changed."
LangString Failed ${ZH} "没有装好，原来的样子没有变。请再运行一次安装程序；还不行就重启电脑后再试。$\n$\n（错误代码 0x$1）"
LangString Failed ${EN} "It was not installed, and what was there before is as it was. Run the installer again; if that does not help, restart the computer first.$\n$\n(Error 0x$1)"
LangString Full ${ZH} "磁盘满了，没有装好，原来的样子没有变。放输入法的盘至少要有 ${NEEDSMB} MB 空位，C 盘也要留几 MB。腾出地方后，再运行一次安装程序。"
LangString Full ${EN} "The disk is full. It was not installed, and what was there before is as it was. The drive for the input method needs at least ${NEEDSMB} MB free, and drive C a few MB. Make room, then run the installer again."
LangString Astray ${ZH} "没有装：安装程序刚建好的文件夹不见了，或者被换掉了。请再运行一次安装程序。原来的样子没有变。"
LangString Astray ${EN} "Not installed: the folder the installer had just made is gone or was replaced. Run the installer again. What was there before is as it was."
LangString NoScheduler ${ZH} "没有装：Windows 的「任务计划程序」没有在运行，或者没有反应，输入法要靠它启动。打开「服务」，把 Task Scheduler 设成自动并启动（或者重启电脑），再运行一次安装程序。没有改动任何东西。"
LangString NoScheduler ${EN} "Not installed: Windows' Task Scheduler is not running or does not answer, and the input method is started by it. Start the Task Scheduler service (or restart the computer), then run the installer again. Nothing was changed."
LangString Below ${ZH} "这台电脑上装过更新的版本，它留下的东西这个旧版本读不了（或者那个版本修好了这里的问题）。请装 $2 或更新的版本。没有改动任何东西。"
LangString Below ${EN} "A newer version was installed on this computer, and this older one cannot read what it left (or it fixed a fault this one has). Install $2 or later. Nothing was changed."
LangString Taken ${ZH} "没有装：Windows「任务计划程序」里的 Youmo 文件夹被这台电脑上另一个用户占着，删不掉。用管理员身份删掉 C:\Windows\System32\Tasks\Youmo 这个文件夹，再运行一次安装程序。没有改动任何东西。"
LangString Taken ${EN} "Not installed: the Youmo folder in Windows' Task Scheduler is held by another user of this computer and cannot be removed. As an administrator, delete the folder C:\Windows\System32\Tasks\Youmo, then run the installer again. Nothing was changed."
LangString Diagnosis ${ZH} "幽默输入法 导出诊断信息"
LangString Diagnosis ${EN} "幽默输入法 导出诊断信息"


Function .onInit
  SetRegView 64
  SetShellVarContext all
  ReadRegStr $0 HKLM "SYSTEM\CurrentControlSet\Control\Session Manager\Environment" "PROCESSOR_ARCHITECTURE"
  StrCmp $0 "x86" old
  ReadRegStr $1 HKLM "SOFTWARE\Microsoft\Windows NT\CurrentVersion" "CurrentBuildNumber"
  ; Windows 11 has the name of 10 here
  IntCmp $1 22000 0 old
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
    Call before
FunctionEnd

; what there is already, and where
Function before
  StrCpy $Root "$PROGRAMFILES64\Youmo"
  StrCpy $Chosen $Root
  StrCpy $Moves ""
  StrCpy $How "new"
  StrCpy $Asks 1
  ReadRegStr $0 HKLM "SOFTWARE\Youmo" "Folder"
  ReadRegStr $Old HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Youmo" "DisplayVersion"
  ${If} $0 != ""
  ${AndIf} $Old != ""
    ; as win/tools/package.sh makes NUMBERS
    ${WordReplace} $Old "-test." "." "+" $1
    ${If} $1 == $Old
      ${WordFind} $Old "-beta." "+1" $1
      ${If} $1 == $Old
        StrCpy $1 "$Old.1000"
      ${Else}
        ${WordFind} $Old "-beta." "+2" $2
        IntOp $2 $2 + 500
        StrCpy $1 "$1.$2"
      ${EndIf}
    ${EndIf}
    ${VersionCompare} "${NUMBERS}" $1 $2
    ${If} $2 == 0
      StrCpy $How "again"
    ${ElseIf} $2 == 1
      StrCpy $How "update"
    ${Else}
      StrCpy $How "back"
    ${EndIf}
    ${WordFind} $0 "\" "-1" $1
    ReadRegStr $2 HKLM "SOFTWARE\Youmo\Builds\$1" "Place"
    StrCpy $Reopen 1
    ${If} $2 != ""
      StrCpy $Reopen 0
      ${WordFind} $2 "\" "-2{*" $Chosen
!ifndef PACK
      ClearErrors
      ReadRegStr $2 HKLM "SOFTWARE\Youmo\Builds\$1" "Pack"
      FileOpen $4 $2 r
      ${IfNot} ${Errors}
        FileSeek $4 0 END $Moves
        FileClose $4
        IntOp $Moves $Moves / 1048576
        IntOp $Moves $Moves + 1
      ${EndIf}
!endif
      ${If} $How != "again"
        StrCpy $Asks 0
      ${EndIf}
    ${EndIf}
  ${EndIf}
  StrCpy $Was $Chosen
  ; from /D=
  ${If} $INSTDIR != ""
    StrCpy $Chosen $INSTDIR
    StrCpy $Asks 1
    ; what is in $INSTDIR is deleted where the installing fails
    StrCpy $INSTDIR ""
  ${EndIf}
FunctionEnd

!macro Say TITLE TEXT BUTTON
  !insertmacro MUI_HEADER_TEXT "${TITLE}" ""
  SendMessage $1 ${WM_SETTEXT} 0 "STR:${TEXT}$(Test)"
  ${If} $Asks == 0
    SendMessage $2 ${WM_SETTEXT} 0 "STR:${BUTTON}"
  ${EndIf}
!macroend

Function about
  GetDlgItem $1 $mui.LicensePage 1000
  GetDlgItem $2 $HWNDPARENT 1
  ${Select} $How
    ${Case} "update"
      !insertmacro Say "$(Update)" "$(AboutUpdate)" "$(DoUpdate)"
    ${Case} "again"
      !insertmacro Say "$(Again)" "$(AboutAgain)" "$(DoInstall)"
    ${Case} "back"
      !insertmacro Say "$(Back)" "$(AboutBack)" "$(DoBack)"
    ${CaseElse}
      !insertmacro Say "$(Title)" "$(About)$(NoPack)" "$(DoInstall)"
  ${EndSelect}
FunctionEnd

Function aboutLeft
  ${If} $Asks == 0
    Call prepare
    ${If} $Said == ""
      ; the page for another place comes next
      StrCpy $Asks 1
    ${EndIf}
  ${EndIf}
FunctionEnd

Function place
  ${If} $Asks == 0
    Abort
  ${EndIf}
  ${If} $Moves != ""
    StrCpy $Along "$(MovesAlong)"
  ${EndIf}
FunctionEnd

Function placeLeft
  Call prepare
  ${If} $Said == ""
    Abort
  ${EndIf}
FunctionEnd

; A folder of this build's own under Program Files, youmo-setup in it, and by that the place: $Place is this build's folder
; there then. $Said is empty where it is refused, and there is nothing left.
Function prepare
  StrCpy $Said ""
  CreateDirectory $Root
  ; open till this ends, and only one can have it so: a second installer would sweep away what this one is writing
  ClearErrors
  FileOpen $Lock "$Root\installing" w
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "$(Twice)" /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  ; a name never used before: Windows may still be to delete one of an older build at its next start
  GetTempFileName $0 $Root
  GetFileTime $0 $1 $2
  Delete $0
  IntFmt $1 "%08x" $1
  IntFmt $2 "%08x" $2
  StrCpy $3 "${VERSION}-$1$2"
  StrCpy $INSTDIR "$Root\$3"
  SetOutPath $INSTDIR
  File "${FILES}/youmo-setup.exe"
  File "${FILES}/files.txt"
  ClearErrors
  ; the dot keeps a backslash at the end from the quotes
!ifdef PACK
  ExecWait '"$INSTDIR\youmo-setup.exe" place ${FILESMB} ${PACKNAME} ${PACKMB} "$Chosen."' $4
!else
  ExecWait '"$INSTDIR\youmo-setup.exe" place ${FILESMB} - 0 "$Chosen."' $4
!endif
  ${If} ${Errors}
    StrCpy $4 "1"
  ${EndIf}
  StrCpy $1 "other"
  ${If} ${FileExists} "$INSTDIR\said"
    FileOpen $2 "$INSTDIR\said" r
    FileRead $2 $1
    FileClose $2
  ${EndIf}
  ${If} $4 == "0"
    ReadRegStr $Place HKLM "SOFTWARE\Youmo\Builds\$3" "Place"
    ; first open, then looked at once more: from here on it is not another's. Only to read, which makes none where the path
    ; may lead by now.
    ClearErrors
    FileOpen $Open "$Place\installing" r
    ${IfNot} ${Errors}
      ExecWait '"$INSTDIR\youmo-setup.exe" check' $4
      ${If} ${Errors}
        StrCpy $4 "1"
      ${EndIf}
    ${Else}
      StrCpy $Open ""
      StrCpy $4 "1"
    ${EndIf}
    ${If} $4 == "0"
      StrCpy $Said $1
      Return
    ${EndIf}
    Call letGo
    StrCpy $1 "other"
  ${Else}
    Call letGo
  ${EndIf}
  ${If} ${Silent}
    SetErrorLevel 6
    Quit
  ${EndIf}
  ; with the megabytes that are needed
  StrCpy $2 $1 5
  ${If} $2 == "room "
    StrCpy $2 $1 "" 5
    StrCpy $1 "room"
  ${EndIf}
  ${Select} $1
    ${Case} "path"
      StrCpy $1 "$(RefusedPath)"
    ${Case} "removable"
      StrCpy $1 "$(RefusedRemovable)"
    ${Case} "format"
      StrCpy $1 "$(RefusedFormat)"
    ${Case} "system"
      StrCpy $1 "$(RefusedSystem)"
    ${Case} "taken"
      StrCpy $1 "$(RefusedTaken)"
    ${Case} "room"
      StrCpy $1 "$(RefusedRoom)"
    ${CaseElse}
      StrCpy $1 "$(RefusedOther)"
  ${EndSelect}
  MessageBox MB_OK|MB_ICONEXCLAMATION $1
FunctionEnd

; Not installed: youmo-setup takes away what is in $Place, if there is one, and then this build's folder goes.
Function letGo
  ${If} $INSTDIR == ""
    Return
  ${EndIf}
  SetOutPath $PROGRAMFILES64
  ${If} $Open != ""
    FileClose $Open
    StrCpy $Open ""
  ${EndIf}
  ${If} $Place != ""
    ExecWait '"$INSTDIR\youmo-setup.exe" drop'
    StrCpy $Place ""
  ${EndIf}
  RMDir /r $INSTDIR
  StrCpy $INSTDIR ""
  FileClose $Lock
  Delete "$Root\installing"
  Delete "$Root\busy"
  ; an empty one goes
  RMDir $Root
FunctionEnd

Section
  ${If} $Said == ""
    Call prepare
  ${EndIf}
  ; whatever $Place holds, files go only into the folder youmo-setup has made for this build
  ${WordFind} $INSTDIR "\" "-1" $1
  ReadRegStr $2 HKLM "SOFTWARE\Youmo\Builds\$1" "Place"
  ${If} $2 == ""
  ${OrIf} $Place != $2
  ${OrIfNot} ${FileExists} "$2\files.txt"
    StrCpy $Place $2
    Call letGo
    MessageBox MB_OK|MB_ICONSTOP "$(Astray)" /SD IDOK
    SetErrorLevel 1
    Quit
  ${EndIf}
  SetDetailsPrint textonly
  DetailPrint "$(Copying)"
  SetDetailsPrint none
  SetOutPath $INSTDIR
  File "${FILES}/youmo-start.exe"
  File "${FILES}/youmo_tip*.dll"
  ; $Place is this build's folder there now
  SetOutPath $Place
  File /x youmo-setup.exe /x youmo-start.exe /x "youmo_tip*.dll" /x files.txt "${FILES}/*"
!ifdef PACK
  ${If} $Said == "write"
    SetDetailsPrint textonly
    DetailPrint "$(CopyingPack)"
    SetDetailsPrint none
    ; packed already, and more so by nothing
    SetCompress off
    File "/oname=text.came" "${PACK}"
    SetCompress auto
  ${EndIf}
!endif
!ifdef PACK
  ; most of what youmo-setup does now is to write the text pack as it is mapped, unless it was there
  ${If} $Said != "write"
!endif
    SetDetailsPrint textonly
    DetailPrint "$(Registering)"
    SetDetailsPrint none
!ifdef PACK
  ${EndIf}
!endif
  SetOutPath $Root
  ClearErrors
!ifdef PACK
  ExecWait '"$INSTDIR\youmo-setup.exe" install ${PACKNAME}' $4
!else
  ExecWait '"$INSTDIR\youmo-setup.exe" install' $4
!endif
  ${If} ${Errors}
    StrCpy $4 "1"
  ${EndIf}
  ${If} $4 != "0"
    ReadRegStr $2 HKLM "SOFTWARE\Youmo" "FloorName"
    ; youmo-setup has put back what there was: nothing points into the new folder, unless it ended after putting it in use
    ReadRegStr $3 HKLM "SOFTWARE\Youmo" "Folder"
    ${If} $3 == $INSTDIR
      Call placeDone
      FileClose $Lock
      Delete "$Root\installing"
    ${Else}
      Call letGo
    ${EndIf}
    ${Select} $4
      ${Case} "3"
        MessageBox MB_OK|MB_ICONSTOP "$(NoScheduler)" /SD IDOK
      ${Case} "4"
        MessageBox MB_OK|MB_ICONSTOP "$(Below)" /SD IDOK
      ${Case} "5"
        MessageBox MB_OK|MB_ICONSTOP "$(Taken)" /SD IDOK
      ${Case} "7"
        MessageBox MB_OK|MB_ICONSTOP "$(Full)" /SD IDOK
      ${CaseElse}
        IntFmt $1 "%08X" $4
        MessageBox MB_OK|MB_ICONSTOP "$(Failed)" /SD IDOK
    ${EndSelect}
    SetErrorLevel 1
    Quit
  ${EndIf}
  CreateShortCut "$SMPROGRAMS\$(Shortcut).lnk" "$INSTDIR\youmo-start.exe" "settings" "$Root\icon.ico"
!ifdef DIAG
  CreateShortCut "$SMPROGRAMS\$(Diagnosis).lnk" "$INSTDIR\youmo-start.exe" "settings diagnosis" "$Root\icon.ico"
!else
  ; a test version's, whose program is gone
  Delete "$SMPROGRAMS\$(Diagnosis).lnk"
!endif
  Call placeDone
  SetDetailsPrint textonly
  DetailPrint "$(Cleaning)"
  SetDetailsPrint none
  ExecWait '"$INSTDIR\youmo-setup.exe" sweep'
  FileClose $Lock
  Delete "$Root\installing"
  ${IfNot} ${Silent}
    HideWindow
    ${If} $Reopen == 1
    ${AndIf} $Place != $INSTDIR
      ExecWait '"$INSTDIR\youmo-setup.exe" done $How reopen'
    ${Else}
      ExecWait '"$INSTDIR\youmo-setup.exe" done $How'
    ${EndIf}
  ${EndIf}
SectionEnd

; Nothing more is written in the place. The file stays for youmo-setup, which deletes it with the place held: closed, its
; path may lead elsewhere.
Function placeDone
  FileClose $Open
  StrCpy $Open ""
  Delete "$INSTDIR\said"
FunctionEnd

; the files could not be written: nothing points to them yet
Function .onInstFailed
  Call letGo
FunctionEnd
