# Installs one dev build in the test VM from its own folder, C:\youmo\dev\<build>\ (vm.sh push copies it there).
# A DLL that a running program has loaded cannot be overwritten or deleted, so every build gets a new folder:
# the new DLL is registered, the old one unregistered, the test agent restarted from the new folder, and old folders
# that are still in use are deleted at the next boot (MoveFileEx DELAY_UNTIL_REBOOT).
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$new = $PSScriptRoot
$root = Split-Path $new
$clsid = 'HKLM:\SOFTWARE\Classes\CLSID\{79E73465-BBDA-4D2B-A6D1-CE7433C3FEA2}\InprocServer32'

function Regsvr32([string[]] $argv) {
    # regsvr32 is a GUI program: PowerShell would not wait for it or see its exit code.
    (Start-Process regsvr32.exe -ArgumentList $argv -Wait -PassThru -WindowStyle Hidden).ExitCode
}

$old = (Get-ItemProperty $clsid -ErrorAction SilentlyContinue).'(default)'
$dll = Join-Path $new 'youmo_devtip.dll'
$rc = Regsvr32 @('/s', "`"$dll`"")
if ($rc -ne 0) { throw "regsvr32 $dll exited $rc" }
# The old DLL leaves the key alone now that it points at the new one, so the CLSID is never missing in between.
if ($old -and $old -ne $dll -and (Test-Path $old)) {
    $rc = Regsvr32 @('/u', '/s', "`"$old`"")
    "unregistered old: $old (rc $rc)"
}
"registered: $((Get-ItemProperty $clsid).'(default)')"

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
Get-ChildItem $root -Directory | Where-Object { $_.FullName -ne $new } | ForEach-Object {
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
