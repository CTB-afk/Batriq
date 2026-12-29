# Runs made-up projects one after another for a while, and says how much memory the app's engine holds along the way. Usage: soak.ps1 [seconds]
param([int]$Seconds = 300)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$env:BATRIQ_SOAK = $Seconds
Push-Location $root
try { cargo test -q -p batriq-runtime --test health --target-dir target/look -- --ignored --nocapture; exit $LASTEXITCODE } finally { Pop-Location; Remove-Item Env:BATRIQ_SOAK }
