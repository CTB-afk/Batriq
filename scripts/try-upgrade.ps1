# An older setup, then this one over it: the program changes, the data is read by the new one, and removing leaves it. In a place of its own. Usage: try-upgrade.ps1 <older setup> <folder with the new setup> [older data]
param([Parameter(Mandatory)][string]$Old, [Parameter(Mandatory)][string]$New, [string]$Data = '')
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$t = Join-Path $root '.test-data\upgrade'; if (Test-Path $t) { Remove-Item $t -Recurse -Force }; New-Item -ItemType Directory $t | Out-Null
$script:bad = 0; function Say-Ok($what, $good) { if (-not $good) { $script:bad++ }; ('FAIL ', 'OK   ')[[int][bool]$good] + $what }
$env:BATRIQ_FAKE = "$root\.test-data\look-members\fake_member.exe"; $env:BATRIQ_OLD = "$t\none"; $env:BATRIQ_PIPE = "\\.\pipe\BatriqUpgrade-$PID"; $env:BATRIQ_DATA = "$t\data"
if ($Data) { Copy-Item (Join-Path $root $Data) "$t\data" -Recurse }
function Install($setup) { (Start-Process (Join-Path $root $setup) -ArgumentList '/S', "`"/D=$t\app`"", "`"/L=$t\links`"", '/T=trial' -Wait -PassThru).ExitCode }
function Open-Close($what) {
    $a = Start-Process "$t\app\Batriq.exe" -PassThru; Start-Sleep 5; $a.Refresh(); Say-Ok "$what opens" ($a.MainWindowHandle -ne 0)
    Start-Process "$t\app\Batriq.exe" -ArgumentList '--close' -Wait; Say-Ok "$what closes" ($a.WaitForExit(9000)); if (-not $a.HasExited) { Stop-Process -Id $a.Id }
}
Say-Ok 'the older one installs' ((Install $Old) -eq 0); $was = (Get-FileHash "$t\app\Batriq.exe").Hash; Open-Close 'the older one'
$rooms = "import sqlite3,sys;c=sqlite3.connect(sys.argv[1]);print(c.execute('select count(*) from room').fetchone()[0],c.execute('select count(*) from message').fetchone()[0],c.execute('pragma integrity_check').fetchone()[0])"
$before = python -c $rooms "$t\data\batriq.db"
Say-Ok 'the new one installs over it' ((Install "$New\Batriq-Setup.exe") -eq 0); $l = @(Get-ChildItem "$t\links" -Recurse -Filter *.lnk); Say-Ok "two shortcuts, of the new name: $($l.Name -join ', ')" ($l.Count -eq 2 -and @($l | Where-Object Name -ne 'Batriq.lnk').Count -eq 0); Say-Ok 'the program is another' ((Get-FileHash "$t\app\Batriq.exe").Hash -ne $was); Open-Close 'the new one'
$after = python -c $rooms "$t\data\batriq.db"; "     before: $before, after: $after"
Say-Ok 'every project and message is there' ($before -eq $after)
Say-Ok 'the older one installs over the new one' ((Install $Old) -eq 0); Open-Close 'and the older one again'
Say-Ok 'and reads the same data' ((python -c $rooms "$t\data\batriq.db") -eq $before)
Start-Process "$t\app\Uninstall.exe" -ArgumentList '/S', '/T=trial' -Wait
for ($i = 0; $i -lt 20 -and (Test-Path "$t\app"); $i++) { Start-Sleep -Milliseconds 400 }
Say-Ok 'removing leaves the data' (-not (Test-Path "$t\app") -and (Test-Path "$t\data\batriq.db"))
"$script:bad failed"
