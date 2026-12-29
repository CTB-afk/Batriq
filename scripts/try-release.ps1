# What is in dist, tried in a place of its own: a wrong option, install, one window only, remove, and the portable copy. Nothing of the owner is used.
param([string]$From = 'dist')
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$t = Join-Path $root '.test-data\release'; if (Test-Path $t) { Remove-Item $t -Recurse -Force }; New-Item -ItemType Directory $t | Out-Null
$setup = Join-Path $root "$From\Batriq-Setup.exe"; $usual = "$env:LOCALAPPDATA\Programs\Batriq"
$script:bad = 0; function Say-Ok($what, $good) { if (-not $good) { $script:bad++ }; ('FAIL ', 'OK   ')[[int][bool]$good] + $what }
$env:BATRIQ_FAKE = "$root\.test-data\look-members\fake_member.exe"; $env:BATRIQ_OLD = "$root\.test-data\real"; $env:BATRIQ_PIPE = "\\.\pipe\BatriqRelease-$PID"
$was = Test-Path $usual
$p = Start-Process $setup -ArgumentList '/S', 'D:/somewhere' -Wait -PassThru
Say-Ok 'an option it does not know stops the setup' ($p.ExitCode -eq 2 -and (Test-Path $usual) -eq $was)
$p = Start-Process $setup -ArgumentList '/S', "`"/D=$t\app`"", "`"/L=$t\links`"", '/T=trial' -Wait -PassThru
Say-Ok 'it installs' ($p.ExitCode -eq 0 -and (Test-Path "$t\app\Batriq.exe") -and (Get-ChildItem $t\links -Recurse -Filter *.lnk).Count -eq 2)
$env:BATRIQ_DATA = "$t\data"
$a = Start-Process "$t\app\Batriq.exe" -PassThru; Start-Sleep 4; $a.Refresh()
Say-Ok 'its window opens' ($a.MainWindowHandle -ne 0)
$b = Start-Process "$t\app\Batriq.exe" -PassThru; $gone = $b.WaitForExit(6000); $a.Refresh()
Say-Ok 'a second start gives way to the first' ($gone -and -not $a.HasExited)
# another build is open beside the clock: the new one asks it to save and close, and takes its place
[IO.File]::WriteAllText("$t\data\open.txt", 'an older build')
$b = Start-Process "$t\app\Batriq.exe" -PassThru; $gone = $a.WaitForExit(12000); Start-Sleep 4; $b.Refresh()
Say-Ok 'a newer build takes the place of the one that is open' ($gone -and -not $b.HasExited -and $b.MainWindowHandle -ne 0)
if ($gone) { $a = $b }
Start-Process "$t\app\Batriq.exe" -ArgumentList '--close' -Wait
Say-Ok 'it closes when asked' ($a.WaitForExit(8000)); if (-not $a.HasExited) { Stop-Process -Id $a.Id }
Start-Process "$t\app\Uninstall.exe" -ArgumentList '/S', '/T=trial' -Wait
for ($i = 0; $i -lt 20 -and (Test-Path "$t\app"); $i++) { Start-Sleep -Milliseconds 400 }
Say-Ok 'removing takes the program and leaves the data' (-not (Test-Path "$t\app") -and (Test-Path "$t\data\batriq.db") -and @(Get-ChildItem $t\links -Recurse -Filter *.lnk -ErrorAction SilentlyContinue).Count -eq 0)
Remove-Item Env:BATRIQ_DATA
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::ExtractToDirectory("$root\$From\Batriq-Portable.zip", "$t\portable")
$exe = (Get-ChildItem "$t\portable" -Recurse -Filter Batriq.exe | Select-Object -First 1).FullName
$a = Start-Process $exe -PassThru; Start-Sleep 4; $a.Refresh(); $open = $a.MainWindowHandle -ne 0
Start-Process $exe -ArgumentList '--close' -Wait; if (-not $a.WaitForExit(8000)) { Stop-Process -Id $a.Id }
Say-Ok 'the portable copy opens and keeps its data beside itself' ($open -and (Test-Path (Join-Path (Split-Path $exe) 'data\batriq.db')))
# its file alone, as someone would take it out of the folder: the skills have to be in it
$whole = [IO.File]::ReadAllBytes("$root\$From\Batriq.exe"); $text = [Text.Encoding]::GetEncoding(28591).GetString($whole)
$n = @(Get-ChildItem "$root\seed" -Filter *.json.gz | Where-Object { $text.IndexOf('seed/' + $_.Name, [StringComparison]::Ordinal) -lt 0 }).Count
Say-Ok "every collection is inside the program's own file" ($n -eq 0)
"$script:bad failed"; exit $script:bad
