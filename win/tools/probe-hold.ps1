# What the installer's starter rests on, asked of Windows. Run as an administrator from the desktop of the test VM, with
# youmo-hold.exe beside it: it makes virtual disks of its own (V:, W:, R:) and a standard user, and takes them away again.
#   powershell -ExecutionPolicy Bypass -File probe-hold.ps1 [-Only P1,P2,P3,P4,P5,ReFS]
param([string[]]$Only = @('P1', 'P2', 'P3', 'P4', 'P5', 'ReFS'))
$ErrorActionPreference = 'Stop'
$Only = $Only -split ','
$result = Join-Path $PSScriptRoot 'result.txt'
$work = "$env:SystemDrive\youmo-probe-work"
$user = 'youmoprobe'
$task = 'youmo-probe-hold'
$failed = 0
$started = @()

function Say($text) { Write-Host $text; Add-Content $result $text }
function Check($what, $is, $expected) {
    if ("$is" -eq "$expected") { Say "OK    $what" } else { $script:failed++; Say "FAIL  $what : got '$is', expected '$expected'" }
}

function Disk($name, $letter, $megabytes) {
    $file = "$work\$name.vhdx"
    "create vdisk file=`"$file`" maximum=$megabytes type=expandable`nselect vdisk file=`"$file`"`nattach vdisk`ncreate partition primary`nassign letter=$letter" |
        Set-Content "$work\disk.txt" -Encoding Ascii
    diskpart /s "$work\disk.txt" | Out-Null
    if ($LASTEXITCODE) { throw "diskpart: $LASTEXITCODE" }
}
function Detach($name) {
    "select vdisk file=`"$work\$name.vhdx`"`ndetach vdisk" | Set-Content "$work\disk.txt" -Encoding Ascii
    diskpart /s "$work\disk.txt" | Out-Null
}

# a program of ours going on by itself: what it says is in $_.Said
function Launch($exe, $words, $as) {
    $said = "$work\said-$([guid]::NewGuid().ToString('N')).txt"
    $with = @{ FilePath = $exe; ArgumentList = $words; PassThru = $true; RedirectStandardOutput = $said; RedirectStandardError = "$said.err"; WindowStyle = 'Hidden'; WorkingDirectory = $work }
    if ($as) { $with.Credential = $as }
    $process = Start-Process @with
    $null = $process.Handle
    $script:started += $process
    [pscustomobject]@{ Process = $process; Said = $said }
}
function Finish($one) {
    $one.Process.WaitForExit()
    Get-Content "$($one.Said).err" | ForEach-Object { Say "INFO  it said: $_" }
    Get-Content $one.Said
}
function Halt($one) { if (-not $one.Process.HasExited) { $one.Process.Kill() }; $one.Process.WaitForExit() }

function Tree($top) {
    if (Test-Path $top) { Remove-Item $top -Recurse -Force }
    New-Item "$top\a\b\Youmo\1" -ItemType Directory | Out-Null
    Copy-Item $hold "$top\a\b\Youmo\1\child.exe"
    Set-Content "$top\a\b\Youmo\1\beside.txt" 'read' -NoNewline
}

# each folder from the top down, both ways; $moves: whether it has to go
function Renames($what, $top, $moves, $as) {
    foreach ($path in "$top\a", "$top\a\b", "$top\a\b\Youmo", "$top\a\b\Youmo\1") {
        foreach ($line in Finish (Launch $hold "rename $path $path-moved" $as)) {
            if ($null -eq $moves) { Say "INFO  $what : $line" } else {
                Check "$what : $line" $line.Substring(0, 7) $(if ($moves) { 'RENAMED' } else { 'REFUSED' })
            }
        }
    }
}

function Holds($top, $as, $who) {
    $place = "$top\a\b\Youmo\1"
    Renames "$who nothing held" $top $true $as
    # null: what comes of it is what is asked
    foreach ($how in @(@('folder', $false), @('nowrite', $false), @('file', $false), @('mapped', $null), @('attributes', $null), @('traverse', $null))) {
        $one = Launch $hold "hold $($how[0]) $place 120"
        Start-Sleep 1
        Get-Content $one.Said | ForEach-Object { Say "INFO  $who $_" }
        if ($one.Process.HasExited) { Check "$who $($how[0]) is held" 'ended' 'held' }
        Renames "$who $($how[0]) held" $top $how[1] $as
        if ($how[0] -in 'folder', 'nowrite') {
            Finish (Launch $hold "inside $place") | ForEach-Object {
                if ($how[0] -eq 'folder') { Check "written into while held: $_" ($_ -match 'Ok\(\(\)\)$') $true } else { Say "INFO  nowrite: $_" }
            }
        }
        Halt $one
        Remove-Item "$place\within" -ErrorAction SilentlyContinue
    }
    New-Item "$place\empty" -ItemType Directory | Out-Null
    $one = Launch $hold "hold folder $place\empty 120"
    Start-Sleep 1
    Renames "$who only an empty folder in it held" $top $null $as
    Halt $one
    Remove-Item "$place\empty"
    $one = Launch "$place\child.exe" "child $top\log.txt 120 0"
    Start-Sleep 1
    Renames "$who only a program runs" $top $null $as
    Halt $one
    Remove-Item "$top\log.txt"
}

function Volume($letter) { (Get-Partition -DriveLetter $letter | Get-Volume).UniqueId }

Set-Content $result "$((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version), $(Get-Date -Format s), as $env:USERNAME"
try {
    New-Item $work -ItemType Directory -Force | Out-Null
    icacls $work /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
    $hold = "$work\youmo-hold.exe"
    Copy-Item (Join-Path $PSScriptRoot 'youmo-hold.exe') $hold
    Disk 'one' 'V' 1024
    Disk 'two' 'W' 1024
    Format-Volume -DriveLetter V -FileSystem NTFS -Confirm:$false | Out-Null
    Format-Volume -DriveLetter W -FileSystem NTFS -Confirm:$false | Out-Null
    $word = [Security.SecureString]::new()
    foreach ($c in ([guid]::NewGuid().ToString('N') + 'aA1!').ToCharArray()) { $word.AppendChar($c) }
    New-LocalUser $user -Password $word -AccountNeverExpires | Out-Null
    Add-LocalGroupMember -SID S-1-5-32-545 -Member $user
    $standard = [pscredential]::new("$env:COMPUTERNAME\$user", $word)

    if ('P1' -in $Only) {
        Say '--- P1: who may rename what is held'
        Say 'INFO  the root of a drive Windows has formatted, and a folder in it:'
        icacls V:\ | ForEach-Object { Say "INFO  $_" }
        New-Item V:\made -ItemType Directory | Out-Null
        icacls V:\made | ForEach-Object { Say "INFO  $_" }
        $made = Finish (Launch $hold 'rename V:\made V:\made-moved' $standard)
        $made | ForEach-Object { Say "INFO  a standard user, a folder an administrator made: $_" }
        Tree 'V:\t'
        Holds 'V:\t' $null 'administrator,'
        # the folders are the standard user's own; whoever holds is another
        Tree 'V:\u'
        icacls V:\u /grant "${user}:(OI)(CI)F" /T | Out-Null
        icacls V:\u /setowner $user /T | Out-Null
        Holds 'V:\u' $standard 'standard user,'

        Say '--- P1: a link above it'
        Tree 'V:\real1'; Tree 'V:\real2'
        cmd /c mklink /J V:\link V:\real1 | Out-Null
        $one = Launch $hold 'hold folder V:\link\a\b\Youmo\1 60'
        Start-Sleep 1
        Check 'the true path is told through the link' ("$(Get-Content $one.Said)" -match 'HELD.*real1.*VOLUME') $true
        cmd /c rmdir V:\link
        cmd /c mklink /J V:\link V:\real2 | Out-Null
        Say "INFO  the link was turned while held: $(Test-Path V:\link\a)"
        $two = Launch $hold 'hold folder V:\link\a\b\Youmo\1 1'
        Check 'after it was turned the other is told' ("$(Finish $two)" -match 'HELD.*real2.*VOLUME') $true
        Halt $one
        cmd /c rmdir V:\link
    }

    if ('P2' -in $Only) {
        Say '--- P2: a program started while it and its folder are held'
        Tree 'V:\t'
        $place = 'V:\t\a\b\Youmo\1'
        # as in the place the installer makes: only administrators change it
        icacls V:\t\a\b\Youmo /inheritance:r /grant '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX' | Out-Null
        # given with /T these would leave the files with no rights: (OI)(CI) is for folders
        icacls V:\t\a\b\Youmo\* /reset /T | Out-Null
        icacls $place\child.exe | ForEach-Object { Say "INFO  $_" }
        icacls V:\t /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
        $one = Launch $hold "start $place child.exe child $work\log.txt 8 77"
        Start-Sleep 1
        $two = Launch $hold "start $place child.exe child $work\log.txt 1 78" $standard
        Finish $two | Out-Null
        Check 'a second user starts it meanwhile' $two.Process.ExitCode 78
        Renames 'while two run it' 'V:\t' $false $null
        Finish $one | Out-Null
        Check 'its exit code comes back' $one.Process.ExitCode 77
        Check 'both read the file beside them' (@(Get-Content "$work\log.txt" | Where-Object { $_ -match 'Ok\("read"\)' }).Count) 2
        Get-Content "$work\log.txt" | ForEach-Object { Say "INFO  $_" }
        Remove-Item "$work\log.txt"
    }

    if ('P3' -in $Only) {
        Say '--- P3: a task that has the program started'
        Tree 'V:\t'
        $place = 'V:\t\a\b\Youmo\1'
        $who = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Limited
        $settings = New-ScheduledTaskSettingsSet -MultipleInstances IgnoreNew -AllowStartIfOnBatteries
        function Task($words, $each, $program = $hold) {
            $with = @{ Action = New-ScheduledTaskAction -Execute $program -Argument $words; Principal = $who; Settings = $settings }
            if ($each) { $with.Trigger = New-ScheduledTaskTrigger -Once -At (Get-Date) -RepetitionInterval (New-TimeSpan -Minutes 1) }
            Register-ScheduledTask $task @with -Force | Out-Null
        }
        function Lines { @(Get-Content "$work\log.txt" -ErrorAction SilentlyContinue).Count }
        function Children { @(Get-Process child -ErrorAction SilentlyContinue).Count }
        Task "start $place child.exe child $work\log.txt 600 0" $true
        Start-ScheduledTask $task
        Start-Sleep 130
        Check 'after two more of its minutes it was started' (Lines) 1
        Get-Content "$work\log.txt" | ForEach-Object { Say "INFO  $_" }
        Get-Process youmo-hold | Where-Object { $_.Id -notin $started.Id } | Stop-Process -Force
        Start-Sleep 2
        Say "INFO  the starter alone was ended; programs left: $(Children)"
        Renames 'the starter ended, the program runs' 'V:\t' $null $null
        Start-Sleep 65
        Say "INFO  a minute later: started $(Lines) times in all, programs: $(Children)"
        Get-Process child -ErrorAction SilentlyContinue | Stop-Process -Force
        Stop-ScheduledTask $task
        Start-Sleep 2
        Remove-Item "$work\log.txt"
        Start-ScheduledTask $task
        Start-Sleep 3
        Check 'started again at once after it ended' (Lines) 1
        Stop-ScheduledTask $task
        Start-Sleep 2
        Say "INFO  the task was ended; programs left: $(Children)"
        Get-Process child -ErrorAction SilentlyContinue | Stop-Process -Force
        Task "start $place child.exe child $work\log.txt 1 77" $false
        Start-ScheduledTask $task
        Start-Sleep 5
        Check "the task's result" ((Get-ScheduledTaskInfo $task).LastTaskResult) 77
        # the same without a console, whose window would come to the front itself
        $quiet = "$work\youmo-holdw.exe"
        $bytes = [IO.File]::ReadAllBytes($hold)
        $bytes[[BitConverter]::ToInt32($bytes, 0x3c) + 0x5c] = 2
        [IO.File]::WriteAllBytes($quiet, $bytes)
        foreach ($how in 'once', 'again') {
            foreach ($round in 1..5) {
                Remove-Item "$work\pid.txt*" -ErrorAction SilentlyContinue
                Task "pass $work\pid.txt $how" $false $quiet
                Start-Process $quiet -ArgumentList "front $task $work\pid.txt" -Wait -RedirectStandardOutput "$work\front.txt"
                Get-Content "$work\front.txt" | ForEach-Object { Say "INFO  $_" }
                Start-Sleep 1
                Say "INFO  front, passed on $how, $round : $((Get-Content "$work\pid.txt.said" -ErrorAction SilentlyContinue) -join '; ')"
            }
        }
        Unregister-ScheduledTask $task -Confirm:$false
    }

    if ('P4' -in $Only) {
        Say '--- P4: what drives hang on (7 USB, 11 SATA, 15 virtual, 17 NVMe)'
        Get-Volume | Where-Object DriveLetter | ForEach-Object { & $hold bus "$($_.DriveLetter):" } | ForEach-Object { Say "INFO  $_" }
    }

    if ('P5' -in $Only) {
        Say '--- P5: what an administrator makes, and what a program of the task may'
        $uac = Get-ItemProperty HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System
        Say "INFO  EnableLUA $($uac.EnableLUA), FilterAdministratorToken $($uac.FilterAdministratorToken), user $([Security.Principal.WindowsIdentity]::GetCurrent().User)"
        Set-Content "$work\owned.txt" 'x'
        Say "INFO  the owner of a file this makes: $((Get-Acl "$work\owned.txt").Owner)"
        $who = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Limited
        Remove-Item "$work\log.txt" -ErrorAction SilentlyContinue
        Register-ScheduledTask $task -Action (New-ScheduledTaskAction -Execute $hold -Argument "child $work\log.txt 1 0") -Principal $who -Force | Out-Null
        Start-ScheduledTask $task
        Start-Sleep 4
        Get-Content "$work\log.txt" | ForEach-Object { Say "INFO  from the task: $_" }
        Unregister-ScheduledTask $task -Confirm:$false
    }

    if ('P1' -in $Only) {
        Say '--- P1: the same letter, another disk; a volume without a letter'
        Tree 'V:\t'; Tree 'W:\t'
        $first = (Finish (Launch $hold 'hold folder V:\t\a\b\Youmo\1 1')) -match '^VOLUME'
        $volume = Volume W
        Remove-PartitionAccessPath -DriveLetter V -AccessPath 'V:\'
        Get-Partition -DriveLetter W | Set-Partition -NewDriveLetter V
        $second = (Finish (Launch $hold 'hold folder V:\t\a\b\Youmo\1 1')) -match '^VOLUME'
        Say "INFO  before $first"
        Say "INFO  after  $second"
        Check 'another disk under the letter has another volume path' ("$first" -ne "$second" -and "$first" -match 'Volume' -and "$second" -match 'Volume') $true
        New-Item C:\youmo-probe-jump -ItemType Directory | Out-Null
        mountvol C:\youmo-probe-jump $volume
        Remove-PartitionAccessPath -DriveLetter V -AccessPath 'V:\'
        Finish (Launch $hold 'hold folder C:\youmo-probe-jump\t\a\b\Youmo\1 1') | ForEach-Object { Say "INFO  mounted in a folder, no letter: $_" }
        mountvol C:\youmo-probe-jump /D
        Remove-Item C:\youmo-probe-jump
        cmd /c mklink /J C:\youmo-probe-jump "$volume" | Out-Null
        Finish (Launch $hold 'hold folder C:\youmo-probe-jump\t\a\b\Youmo\1 1') | ForEach-Object { Say "INFO  a junction to it, no letter: $_" }
        cmd /c rmdir C:\youmo-probe-jump
    }

    if ('ReFS' -in $Only) {
        Say '--- ReFS (a Dev Drive; Windows 11 alone makes one)'
        try {
            Disk 'refs' 'R' 52000
            Format-Volume -DriveLetter R -DevDrive -Confirm:$false | Out-Null
            Say "INFO  R: is $((Get-Volume R).FileSystemType)"
            Tree 'R:\t'
            Holds 'R:\t' $null 'ReFS,'
        } catch { Say "INFO  not tried: $_" }
    }
} catch {
    $failed++
    Say "FAIL  the script itself: $_ $($_.InvocationInfo.PositionMessage)"
} finally {
    $ErrorActionPreference = 'Continue'
    $started | Where-Object { -not $_.HasExited } | ForEach-Object { $_.Kill() }
    Unregister-ScheduledTask $task -Confirm:$false -ErrorAction SilentlyContinue
    foreach ($name in 'one', 'two', 'refs') { if (Test-Path "$work\$name.vhdx") { Detach $name } }
    Remove-LocalUser $user -ErrorAction SilentlyContinue
    Start-Sleep 1
    Remove-Item $work -Recurse -Force
    Say "--- $failed failed"
}
