# Puts what build.ps1 made into dist/: the setup, the portable copy, the extension, and their checksums. Nothing is signed, uploaded or installed.
# -To puts it in another folder, so what is in dist stays while a new look is reviewed
param([string]$To = 'dist')
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $root
Add-Type -AssemblyName System.IO.Compression.FileSystem
$built = Join-Path $root 'target\release'
$version = ([regex]'(?m)^version\s*=\s*"([^"]+)"').Match((Get-Content Cargo.toml -Raw)).Groups[1].Value
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$work = Join-Path $root 'target\package'
$dist = Join-Path $root $To
if (Test-Path $work) { Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue }
if (Test-Path (Join-Path $work 'app')) { throw 'the last package is still in use' }
$app = New-Item -ItemType Directory -Force (Join-Path $work 'app')
New-Item -ItemType Directory -Force $dist | Out-Null

node scripts/licences.mjs
if ($LASTEXITCODE) { throw 'licences' }
Copy-Item "$built\Batriq.exe", "$built\BatriqLink.exe", 'README.md', 'CHANGELOG.md', 'THIRD_PARTY_LICENSES.md' $app
Copy-Item 'assets\icon-256.png' (Join-Path $app 'icon.png')
Copy-Item 'extension\dist' (Join-Path $app 'extension') -Recurse
# the skills themselves are inside the program
$owners = New-Item -ItemType Directory (Join-Path $app 'seed')
Copy-Item 'seed\CREDITS.md', 'seed\LICENSES.txt' $owners
$docs = New-Item -ItemType Directory (Join-Path $app 'docs')
foreach ($d in 'INSTALLATION', 'MIGRATION', 'PERMISSIONS', 'PROVIDERS', 'SECURITY', 'TROUBLESHOOTING') { Copy-Item "docs\$d.md" $docs }

# nothing of whoever builds it may leave with it
$mine = @($env:USERPROFILE, $root, $env:LOCALAPPDATA) | ForEach-Object { $_; $_.Replace('\', '/'); $_.Replace('\', '\\') }
foreach ($f in Get-ChildItem $app -Recurse -File) {
    $s = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($f.FullName))
    foreach ($w in $mine) { if ($s.IndexOf($w, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "a private path is in $($f.Name)" } }
}

function Compile([string]$out, [string]$title, [string[]]$more) {
    $info = Join-Path $work "$title.info.cs"
    "using System.Reflection; [assembly: AssemblyVersion(`"$version.0`")] [assembly: AssemblyFileVersion(`"$version.0`")] [assembly: AssemblyTitle(`"$title`")] [assembly: AssemblyProduct(`"Batriq`")]" | Out-File $info -Encoding utf8
    & $csc /nologo /target:winexe /platform:anycpu /codepage:65001 /optimize "/win32icon:$root\assets\app.ico" "/win32manifest:$root\installer\app.manifest" /r:Microsoft.CSharp.dll /r:System.Core.dll "/out:$out" $info "$root\installer\Common.cs" @more
    if ($LASTEXITCODE) { throw $title }
}
Compile (Join-Path $app 'Uninstall.exe') 'Remove Batriq' @('/r:Microsoft.VisualBasic.dll', "$root\installer\Remove.cs")
$zip = Join-Path $work 'app.zip'
[IO.Compression.ZipFile]::CreateFromDirectory($app, $zip, 'Optimal', $false)
Compile (Join-Path $dist 'Batriq-Setup.exe') 'Batriq setup' @('/r:System.IO.Compression.dll', "/resource:$zip,app.zip", "/resource:$root\assets\icon-256.png,logo.png", "$root\installer\Setup.cs")

# the portable copy keeps its data beside itself, and has nothing to uninstall
Remove-Item (Join-Path $app 'Uninstall.exe')
'The app keeps its data in the folder "data" beside this file. Delete this file to use the usual place of your Windows user instead.' | Out-File (Join-Path $app 'portable.txt') -Encoding ascii
foreach ($p in @(@($app, 'Batriq-Portable.zip'), @((Join-Path $root 'extension\dist'), 'Batriq-Extension.zip'))) {
    $to = Join-Path $dist $p[1]
    if (Test-Path $to) { Remove-Item $to -Force }
    [IO.Compression.ZipFile]::CreateFromDirectory($p[0], $to, 'Optimal', $false)
}
# a copy he has open is not closed and not written over: its file steps aside
foreach ($f in 'Batriq.exe', 'BatriqLink.exe') {
    $old = Join-Path $dist $f
    if (Test-Path $old) { Move-Item $old (Join-Path $work "$(Get-Date -Format HHmmss)-$f") }
}
Copy-Item "$built\Batriq.exe", "$built\BatriqLink.exe", 'THIRD_PARTY_LICENSES.md', 'CHANGELOG.md' $dist -Force
$files = 'Batriq-Setup.exe', 'Batriq-Portable.zip', 'Batriq.exe', 'BatriqLink.exe', 'Batriq-Extension.zip', 'THIRD_PARTY_LICENSES.md', 'CHANGELOG.md'
$sums = $files | ForEach-Object { "$((Get-FileHash (Join-Path $dist $_) -Algorithm SHA256).Hash.ToLower())  $_`n" }
[IO.File]::WriteAllText((Join-Path $dist 'SHA256SUMS.txt'), -join $sums)
$files | ForEach-Object { '{0,-28} {1,7:N1} MB' -f $_, ((Get-Item (Join-Path $dist $_)).Length / 1MB) }
