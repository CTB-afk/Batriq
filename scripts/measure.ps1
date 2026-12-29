# How long the app takes to show its window, and how much it holds, on made-up data. Usage: measure.ps1 <exe> <folder under .test-data> [times]
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Data, [int]$Times = 3)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$env:BATRIQ_DATA = Join-Path $root ".test-data\$Data"
$env:BATRIQ_PIPE = "\\.\pipe\BatriqMeasure-$PID"
$env:BATRIQ_FAKE = Join-Path $root '.test-data\look-members\fake_member.exe'
foreach ($i in 1..$Times) {
    $w = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath (Resolve-Path $Exe).Path -PassThru
    while ($p.MainWindowHandle -eq 0 -and $w.ElapsedMilliseconds -lt 20000) { Start-Sleep -Milliseconds 10; $p.Refresh() }
    $shown = $w.ElapsedMilliseconds
    Start-Sleep -Seconds 4
    $p.Refresh()
    $cpu = $p.TotalProcessorTime.TotalMilliseconds
    Start-Sleep -Seconds 3
    $p.Refresh()
    'window {0} ms, private {1:N0} MB, working set {2:N0} MB, processor while idle {3:N1}%' -f $shown, ($p.PrivateMemorySize64 / 1MB), ($p.WorkingSet64 / 1MB), (($p.TotalProcessorTime.TotalMilliseconds - $cpu) / 30)
    & (Resolve-Path $Exe).Path --close | Out-Null
    if (-not $p.WaitForExit(8000)) { Stop-Process -Id $p.Id; 'it had to be ended by force' }
}
