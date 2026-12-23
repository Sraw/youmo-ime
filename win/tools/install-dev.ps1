# Installs one dev build in the test VM from its own folder, C:\youmo\dev\<build>\ (vm.sh push copies it there).
# A DLL that a running program has loaded cannot be overwritten or deleted, so every build gets a new folder:
# the new DLL is registered, the old one unregistered, the engine and the test agent restarted from the new folder, and
# old folders that are still in use are deleted at the next boot (MoveFileEx DELAY_UNTIL_REBOOT).
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
# The test VM (a QEMU machine its own setup has marked) and GitHub's runners alone: this puts a build that is not signed
# into every program of the machine, and an agent on it that runs whatever any program asks.
$vm = (Test-Path 'C:\youmo\setup-done') -and (Get-CimInstance Win32_ComputerSystem).Manufacturer -eq 'QEMU'
if (-not $vm -and $env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'not the test VM: nothing was changed' }
$new = $PSScriptRoot
$root = Split-Path $new
# the stand-in DLL of the DLL swap's first tries, and the text service; a build has either
# 32-bit first: what both write last is then the 64-bit one's
$servers = [ordered]@{
    'youmo_devtip.dll'  = '{79E73465-BBDA-4D2B-A6D1-CE7433C3FEA2}'
    'youmo_tip_x86.dll' = '{DECA756F-3FFD-487C-A899-AE4C713EC80E}'
    'youmo_tip.dll'     = '{DECA756F-3FFD-487C-A899-AE4C713EC80E}'
}

function Regsvr32([string[]] $argv, [bool] $x86) {
    # regsvr32 is a GUI program: PowerShell would not wait for it or see its exit code. It loads the DLL, so each kind of
    # DLL has its own.
    $exe = Join-Path $env:SystemRoot $(if ($x86) { 'SysWOW64\regsvr32.exe' } else { 'System32\regsvr32.exe' })
    (Start-Process $exe -ArgumentList $argv -Wait -PassThru -WindowStyle Hidden).ExitCode
}

# As under Program Files: only administrators and the system write here, as elevated programs load from it too, and
# programs in an app container may load from it. Owned by them as well: an owner may always change the list.
$all = '*S-1-5-32-544:(OI)(CI)(F)', '*S-1-5-18:(OI)(CI)(F)'
$read = '*S-1-5-32-545:(OI)(CI)(RX)', '*S-1-15-2-1:(OI)(CI)(RX)'
foreach ($a in @(
        @($root, '/setowner', '*S-1-5-32-544', '/t', '/c', '/q'),
        (@($root, '/inheritance:r', '/grant:r') + $all + $read + '/q'),
        @("$new\*", '/reset', '/t', '/q'), @($new, '/reset', '/q'))) {
    icacls.exe @a | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "icacls $a exited $LASTEXITCODE" }
}

foreach ($name in $servers.Keys) {
    $x86 = $name -like '*_x86.dll'
    $classes = if ($x86) { 'HKLM:\SOFTWARE\WOW6432Node\Classes' } else { 'HKLM:\SOFTWARE\Classes' }
    $clsid = "$classes\CLSID\$($servers[$name])\InprocServer32"
    $old = (Get-ItemProperty $clsid -ErrorAction SilentlyContinue).'(default)'
    $dll = Join-Path $new $name
    # A build without this DLL (vm.sh push with no folder stages only the stand-in) leaves the one registered alone: taking
    # it out would leave the input method without a DLL.
    if (-not (Test-Path $dll)) { continue }
    $rc = Regsvr32 @('/s', "`"$dll`"") $x86
    if ($rc -ne 0) { throw "regsvr32 $dll exited $rc" }
    # The old DLL leaves the key alone now that it points at the new one, so the CLSID is never missing in between.
    if ($old -and $old -ne $dll -and (Test-Path $old)) {
        $rc = Regsvr32 @('/u', '/s', "`"$old`"") $x86
        "unregistered old: $old (rc $rc)"
    }
    "registered: $name -> $((Get-ItemProperty $clsid -ErrorAction SilentlyContinue).'(default)')"
}

# The engine: started at logon, and by the text service through this same task when there is none. With the user's
# ordinary rights, and not at a task's default priority, which is below the programs'.
$engine = Join-Path $new 'youmo-engine.exe'
if (Test-Path $engine) {
    $data = Join-Path $env:LOCALAPPDATA 'Youmo'
    New-Item -ItemType Directory -Force (Join-Path $data 'packs'), (Join-Path $data 'logs') | Out-Null
    $me = [System.Security.Principal.WindowsIdentity]::GetCurrent()
    $task = @{ TaskPath = '\Youmo\'; TaskName = "Engine-$($me.User.Value)" }
    Stop-ScheduledTask @task -ErrorAction SilentlyContinue
    Get-Process youmo-engine, youmo-settings -ErrorAction SilentlyContinue | Stop-Process -Force
    $log = Join-Path $data 'logs\engine.log'
    # Back within the minute where it ended and only programs that may not start it are typed in, as a sandboxed one or an
    # elevated one. The task's own restart on failure does nothing for a process that was killed.
    $again = New-ScheduledTaskTrigger -Once -At (Get-Date) -RepetitionInterval (New-TimeSpan -Minutes 1)
    Register-ScheduledTask @task -Force `
        -Action (New-ScheduledTaskAction -Execute $engine -Argument "--log `"$log`"") `
        -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $me.Name), $again `
        -Principal (New-ScheduledTaskPrincipal -UserId $me.Name -LogonType Interactive -RunLevel Limited) `
        -Settings (New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances IgnoreNew -Priority 4) | Out-Null
    Start-ScheduledTask @task
    "engine: task -> $engine"
    if (-not (Test-Path (Join-Path $data 'packs\*.youmopack'))) { "no text pack yet: import one in $(Join-Path $new 'youmo-settings.exe')" }
}

# The agent runs in the desktop session of the auto-logged-on account, not in this ssh session.
$agent = Join-Path $new 'youmo-winprobe.exe'
if (Test-Path $agent) {
    Stop-ScheduledTask -TaskName youmo-winprobe -ErrorAction SilentlyContinue
    Get-Process youmo-winprobe -ErrorAction SilentlyContinue | Stop-Process -Force
    $user = $env:USERNAME
    Register-ScheduledTask -TaskName youmo-winprobe -Force `
        -Action (New-ScheduledTaskAction -Execute $agent) `
        -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $user) `
        -Principal (New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest) `
        -Settings (New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -MultipleInstances IgnoreNew) | Out-Null
    Start-ScheduledTask -TaskName youmo-winprobe
    "agent: task youmo-winprobe -> $agent"
}

Add-Type -Namespace Youmo -Name Native -MemberDefinition @'
[DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
public static extern bool MoveFileEx(string from, string to, int flags);
'@
$delayUntilReboot = 4
# nor the folder of a DLL still registered, one this build had none of
$kept = @($new) + @(foreach ($name in $servers.Keys) {
        $classes = if ($name -like '*_x86.dll') { 'HKLM:\SOFTWARE\WOW6432Node\Classes' } else { 'HKLM:\SOFTWARE\Classes' }
        $at = (Get-ItemProperty "$classes\CLSID\$($servers[$name])\InprocServer32" -ErrorAction SilentlyContinue).'(default)'
        if ($at) { Split-Path $at }
    })
Get-ChildItem $root -Directory | Where-Object { $kept -notcontains $_.FullName } | ForEach-Object {
    $dir = $_.FullName
    Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
    if (-not (Test-Path $dir)) { "removed: $dir"; return }
    # Files before the folders that hold them: the boot-time pass runs the entries in order.
    $left = @(Get-ChildItem $dir -Recurse -Force | Sort-Object { $_.FullName.Length } -Descending) + @(Get-Item $dir)
    $failed = 0
    foreach ($e in $left) {
        # [NullString]: a plain $null reaches a string parameter as "", which MoveFileEx rejects.
        if (-not [Youmo.Native]::MoveFileEx($e.FullName, [NullString]::Value, $delayUntilReboot)) { $failed++ }
    }
    "in use, deleted at next boot: $dir ($($left.Count) entries, $failed not scheduled)"
}
