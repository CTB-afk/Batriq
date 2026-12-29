# Runs the app on data of its own in .test-data, with stand-in members: nobody's subscription is used.
# -Real asks the real programs of this computer.
param([string]$Data = 'dev', [switch]$Real)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$root = (Get-Location).Path
$env:BATRIQ_DATA = "$root\.test-data\$Data"
$env:BATRIQ_PIPE = "\\.\pipe\BatriqDev-$Data"
if (-not $Real) {
    cargo build -p batriq-system --example fake_member
    if ($LASTEXITCODE) { throw 'the stand-in members' }
    $env:BATRIQ_FAKE = "$root\target\debug\examples\fake_member.exe"
    $env:BATRIQ_DOWNLOADS = "$root\.test-data\$Data-downloads"
    New-Item -ItemType Directory -Force $env:BATRIQ_DOWNLOADS | Out-Null
}
cargo run -p batriq-desktop
