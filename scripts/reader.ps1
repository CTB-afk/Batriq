# What a screen reader is given by the REAL window: read through Windows' own UI Automation, as Narrator and NVDA read it. No reader is started and nothing is heard.
# Made-up data in a folder of its own; the owner's mouse and keyboard are not used. Usage: reader.ps1 <exe>
param([Parameter(Mandatory)][string]$Exe, [string[]]$Languages = @('ar', 'en'))
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path; $Exe = (Resolve-Path $Exe).Path
$env:BATRIQ_FAKE = "$root\.test-data\look-members\fake_member.exe"; $env:BATRIQ_PIPE = "\\.\pipe\BatriqReader-$PID"
$env:SLINT_BACKEND = $null; $env:SLINT_EMIT_DEBUG_INFO = $null
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type 'using System; using System.Runtime.InteropServices; public static class Key { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b); [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr w, uint m, IntPtr a, IntPtr b); public static void Tab(IntPtr w) { PostMessage(w, 0x100, (IntPtr)9, (IntPtr)0x000F0001); PostMessage(w, 0x101, (IntPtr)9, (IntPtr)unchecked((int)0xC00F0001)); } }'
$A = [Windows.Automation.AutomationElement]; $all = [Windows.Automation.Condition]::TrueCondition
$script:bad = 0
function Say-Ok($what, $good) { if (-not $good) { $script:bad++ }; ('FAIL ', 'OK   ')[[int][bool]$good] + $what }
function Read-Page {
    $ask = New-Object Windows.Automation.CacheRequest
    foreach ($q in $A::NameProperty, $A::ControlTypeProperty, $A::IsKeyboardFocusableProperty, $A::HasKeyboardFocusProperty, $A::IsEnabledProperty, $A::BoundingRectangleProperty, $A::IsInvokePatternAvailableProperty, $A::IsValuePatternAvailableProperty, $A::IsTogglePatternAvailableProperty, $A::IsSelectionItemPatternAvailableProperty, $A::IsExpandCollapsePatternAvailableProperty) { $ask.Add($q) }
    $on = $ask.Activate()
    try { $l = $A::FromHandle($script:w).FindAll('Descendants', $all) } finally { $on.Dispose() }
    foreach ($e in $l) {
        $c = $e.Cached; $can = foreach ($n in 'Invoke', 'Value', 'Toggle', 'SelectionItem', 'ExpandCollapse') { if ($e.GetCachedPropertyValue($A::"Is${n}PatternAvailableProperty")) { $n } }
        [pscustomobject]@{ e = $e; kind = $c.ControlType.ProgrammaticName -replace '^ControlType\.'; name = $c.Name; keys = $c.IsKeyboardFocusable; at = $c.HasKeyboardFocus; on = $c.IsEnabled; can = @($can); wide = $c.BoundingRectangle.Width }
    }
}
function Test-Page([string]$what) {
    $l = @(Read-Page | Where-Object { $_.wide -gt 0 }); $use = @($l | Where-Object { $_.kind -match 'Button|Edit|CheckBox|ComboBox|RadioButton|TabItem|Slider|MenuItem|ListItem|Hyperlink' })
    $bare = @($use | Where-Object { -not $_.name.Trim() }); $dumb = @($use | Where-Object { $_.kind -eq 'Button' -and $_.on -and -not $_.can }); $mute = @($use | Where-Object { $_.kind -eq 'Edit' -and $_.can -notcontains 'Value' })
    Say-Ok "${what}: $($l.Count) things are told, $($use.Count) of them to use, each with a name" ($use.Count -gt 3 -and -not $bare)
    if ($bare) { '     without a name: ' + (($bare | Group-Object kind | ForEach-Object { "$($_.Count) $($_.Name)" }) -join ', ') }
    Say-Ok "${what}: every button can be pressed by it" (-not $dumb); if ($dumb) { '     ' + (($dumb | Select-Object -First 6 -ExpandProperty name) -join ' | ') }
    if ($use.kind -contains 'Edit') { Say-Ok "${what}: what is written in a box can be read" (-not $mute) }
    $script:page = $l
}
function Push-Named([string]$name) {
    $x = Read-Page | Where-Object { $_.name -and ($_.name -eq $name -or $_.name.StartsWith($name)) -and $_.can -match 'Invoke|SelectionItem|Toggle' } | Select-Object -First 1
    if (-not $x) { return $false }
    if ($x.can -contains 'Invoke') { $x.e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() } elseif ($x.can -contains 'Toggle') { $x.e.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle() } else { $x.e.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select() }
    Start-Sleep -Milliseconds 900; $true
}
foreach ($lang in $Languages) {
    $data = "$root\.test-data\reader-$lang"; if (Test-Path $data) { Remove-Item $data -Recurse -Force }
    Copy-Item "$root\.test-data\demo-clean" $data -Recurse; $env:BATRIQ_DATA = $data
    $f = "$data\window.json"; $j = [IO.File]::ReadAllText($f) | ConvertFrom-Json; foreach ($k in @{ language = $lang; 'told-tray' = $true; 'keep-open' = $true }.GetEnumerator()) { $j | Add-Member -Force $k.Key $k.Value }; [IO.File]::WriteAllText($f, ($j | ConvertTo-Json -Depth 9))
    $p = Start-Process $Exe -PassThru
    try {
        for ($i = 0; $i -lt 60 -and $p.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 150; $p.Refresh() }
        Start-Sleep 3; $p.Refresh(); $script:w = $p.MainWindowHandle
        "== $lang"
        Test-Page $(if ($lang -eq 'ar') { 'الصفحة الأولى' } else { 'first page' })
        $words = if ($lang -eq 'ar') { 'المهارات', 'الذاكرة', 'الفريق والحصص', 'الإعدادات' } else { 'Skills', 'Memory', 'Team and usage', 'Settings' }
        foreach ($n in $words) { if (Push-Named $n) { Test-Page $n } else { Say-Ok "$n is reached by its name alone" $false } }
        # the keyboard walks the same names
        $seen = New-Object Collections.Generic.List[string]
        [Key]::SendMessage($script:w, 0x7, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
        for ($i = 0; $i -lt 8; $i++) { [Key]::Tab($script:w); Start-Sleep -Milliseconds 160; $x = Read-Page | Where-Object { $_.at -and $_.kind -ne 'Window' } | Select-Object -Last 1; if ($x) { $seen.Add($x.name) } }
        $front = [Key]::GetForegroundWindow() -eq $script:w
        $n = @($seen | Select-Object -Unique).Count
        if (-not $front -and $n -lt 6) { "IDLE the walk by Tab was not tried to its end: another window is in front, so Windows gives this one no keyboard. It met: $($seen -join ' > ')"; continue }
        Say-Ok "Tab goes from one name to the next: $n of 8" ($n -ge 6 -and -not ($seen | Where-Object { -not $_.Trim() })); '     ' + ($seen -join ' > ')
    } finally { if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force } }
}
"$($script:bad) failed"; exit [int]($script:bad -gt 0)
