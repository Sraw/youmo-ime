# Adds the dev text service to this user's input methods and makes it the one a program starts with. Run in the desktop
# session, after install-dev.ps1; install-dev.ps1 registers the DLL for the machine.
$ErrorActionPreference = 'Stop'
# as in install-dev.ps1
$vm = (Test-Path 'C:\youmo\setup-done') -and (Get-CimInstance Win32_ComputerSystem).Manufacturer -eq 'QEMU'
if (-not $vm -and $env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'not the test VM: nothing was changed' }
$tip = '0804:{DECA756F-3FFD-487C-A899-AE4C713EC80E}{359CD322-05A0-4DB9-886A-707EAD5D9D76}'
$list = Get-WinUserLanguageList
$chinese = $list | Where-Object { $_.LanguageTag -like 'zh-Hans*' } | Select-Object -First 1
if (-not $chinese) {
    $chinese = (New-WinUserLanguageList 'zh-Hans-CN')[0]
    $list.Add($chinese)
}
if ($chinese.InputMethodTips -notcontains $tip) {
    $chinese.InputMethodTips.Add($tip)
    Set-WinUserLanguageList $list -Force
}
Set-WinDefaultInputMethodOverride -InputTip $tip
