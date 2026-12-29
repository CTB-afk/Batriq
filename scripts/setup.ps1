# Checks what is needed to build, and installs only what belongs to this project.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
foreach ($tool in 'rustup', 'cargo', 'node', 'npm') {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "$tool is needed. See docs/BUILD.md." }
}
rustup show active-toolchain
if ($LASTEXITCODE) { throw 'The Rust version in rust-toolchain.toml is not installed.' }
Push-Location extension
try { npm ci; if ($LASTEXITCODE) { throw 'npm ci' } } finally { Pop-Location }
cargo fetch --locked
if ($LASTEXITCODE) { throw 'cargo fetch' }
