# The extension, then the app and its small companion, as they are given to people.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
Push-Location extension
try { npm run build; if ($LASTEXITCODE) { throw 'the extension' } } finally { Pop-Location }
# where it was built is nobody's business: the paths of this computer do not go into the programs
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$((Get-Location).Path)=batriq") -join [char]0x1f
cargo build --release --locked -p batriq-desktop -p batriq-bridge
if ($LASTEXITCODE) { throw 'cargo build' }
