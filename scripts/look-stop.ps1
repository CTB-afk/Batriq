# Closes only the window that scripts/look.sh opened: the one that listens on the test port, and only when it was built in this folder.
param([int]$Port = 9315)
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$c = Get-NetTCPConnection -State Listen -LocalPort $Port -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $c) { 'nothing is open'; exit 0 }
$p = Get-Process -Id $c.OwningProcess
if (-not $p.Path.StartsWith($root, 'OrdinalIgnoreCase')) { throw "port $Port belongs to another program: $($p.Path)" }
Stop-Process -Id $p.Id -Force
"closed $($p.Id)"
