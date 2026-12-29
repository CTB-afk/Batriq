# Everything that has to pass before a version is made. Nobody is asked and no subscription is used.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
function Step([string]$name, [scriptblock]$do) {
    Write-Host "== $name"
    & $do
    if ($LASTEXITCODE) { throw $name }
}
Step 'format' { cargo fmt --all -- --check }
Step 'clippy' { cargo clippy --workspace --all-targets -- -D warnings }
Step 'tests' { python scripts/tests.py }
Push-Location extension
try {
    Step 'extension types' { npm run check }
    Step 'extension tests' { npm test }
} finally { Pop-Location }
