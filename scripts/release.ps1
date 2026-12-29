# A release from start to end: every check, the build, then the packages in dist/.
$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'test.ps1')
& (Join-Path $PSScriptRoot 'build.ps1')
& (Join-Path $PSScriptRoot 'package.ps1')
