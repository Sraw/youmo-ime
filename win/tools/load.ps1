# Fails unless <program> (youmo-field.exe) gets the text service from <dll>, or from the one that is registered where <dll>
# is empty, as a program of the kind <kind> and out of the file <from>.
param([string] $program, [string] $dll, [string] $kind, [string] $from)
$ErrorActionPreference = 'Stop'
$out = New-TemporaryFile
$words = if ($dll) { 'load', "`"$dll`"" } else { , 'made' }
# a program with a window, whose output PowerShell does not wait for by itself
$p = Start-Process $program -ArgumentList $words -Wait -PassThru -NoNewWindow -RedirectStandardOutput $out
$said = "$(Get-Content $out -Raw)"
"$program $words -> $($p.ExitCode) $said"
# Windows on ARM may write the extension in capitals
$there = $said.IndexOf("`"$from", [StringComparison]::OrdinalIgnoreCase) -ge 0
if ($p.ExitCode -ne 0 -or -not $said.StartsWith($kind) -or -not $there) { throw "not $kind from $from" }
