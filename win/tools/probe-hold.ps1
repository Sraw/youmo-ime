# What the installer's starter rests on, asked of Windows: run as an administrator in the test VM, with youmo-hold.exe
# beside it and an NTFS drive that is not the system's. If not even an administrator can rename what is held, no user can.
#   powershell -ExecutionPolicy Bypass -File probe-hold.ps1 [-Drive D:]
param([string]$Drive = 'D:')
$ErrorActionPreference = 'Stop'
$hold = Join-Path $PSScriptRoot 'youmo-hold.exe'
$top = "$Drive\youmo-probe"
$place = "$top\a\b\Youmo\1"
$log = "$top\log.txt"
$task = 'youmo-probe-hold'

if (Test-Path $top) { Remove-Item $top -Recurse -Force }
New-Item $place -ItemType Directory | Out-Null
Copy-Item $hold "$place\child.exe"
Set-Content "$place\beside.txt" 'read' -NoNewline

function Renames($what) {
    foreach ($path in "$top\a", "$top\a\b", "$top\a\b\Youmo", $place) {
        & $hold rename $path "$path-moved" | ForEach-Object { "$what $_" }
    }
}

'--- P1: nothing is held (each has to be RENAMED), then the innermost folder is (each has to be REFUSED)'
Renames 'free'
$holder = Start-Process $hold -ArgumentList 'hold', $place, '30' -PassThru -NoNewWindow
Start-Sleep 2
Renames 'held'
Set-Content "$place\written.txt" 'x'
"written into while held: $(Test-Path "$place\written.txt")"
$holder.Kill(); $holder.WaitForExit()

'--- P2: a held program starts and reads beside itself; it has to say ENDED Some(77), and the log "read"'
& $hold start $place child.exe child $log 1 77
"exit code $LASTEXITCODE"
Get-Content $log
Remove-Item $log
$starter = Start-Process $hold -ArgumentList 'start', $place, 'child.exe', 'child', $log, '20', '0' -PassThru -NoNewWindow
Start-Sleep 2
Renames 'running'
$starter.WaitForExit()

'--- P3: a task that has the program started: one line in the log after 130 s, though its trigger came twice more'
Remove-Item $log
$action = New-ScheduledTaskAction -Execute $hold -Argument "start $place child.exe child $log 600 0"
$trigger = New-ScheduledTaskTrigger -Once -At (Get-Date) -RepetitionInterval (New-TimeSpan -Minutes 1)
$settings = New-ScheduledTaskSettingsSet -MultipleInstances IgnoreNew -AllowStartIfOnBatteries
Register-ScheduledTask $task -Action $action -Trigger $trigger -Settings $settings -Force | Out-Null
Start-ScheduledTask $task
Start-Sleep 130
Get-Content $log
Stop-ScheduledTask $task
Start-Sleep 2
"after the task was ended, programs left: $(@(Get-Process child -ErrorAction SilentlyContinue).Count)"
Get-Process child -ErrorAction SilentlyContinue | Stop-Process
$action = New-ScheduledTaskAction -Execute $hold -Argument "start $place child.exe child $log 1 77"
Register-ScheduledTask $task -Action $action -Force | Out-Null
Start-ScheduledTask $task
Start-Sleep 5
"the task's result: $((Get-ScheduledTaskInfo $task).LastTaskResult) (has to be 77)"
Unregister-ScheduledTask $task -Confirm:$false

'--- P4: 7 is USB'
Get-Volume | Where-Object DriveLetter | ForEach-Object { & $hold bus "$($_.DriveLetter):" }
Remove-Item $top -Recurse -Force
