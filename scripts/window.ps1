# The three buttons of the REAL window: where they stand, in both languages and at several scales, and what each one does when it is pressed.
# Made-up data in a folder of its own. The owner's mouse is not moved: the presses are posted to this window only. Usage: window.ps1 <exe> [folder for pictures]
param([Parameter(Mandatory)][string]$Exe, [string]$Pictures = '.test-data\window', [double[]]$Scales = @(1, 1.25, 1.5, 2))
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path; $Exe = (Resolve-Path $Exe).Path
$to = Join-Path $root $Pictures; New-Item -ItemType Directory -Force $to | Out-Null
$env:BATRIQ_FAKE = "$root\.test-data\look-members\fake_member.exe"; $env:BATRIQ_PIPE = "\\.\pipe\BatriqWindow-$PID"
$env:SLINT_BACKEND = $null; $env:SLINT_EMIT_DEBUG_INFO = $null
Add-Type -AssemblyName System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Threading;
public static class Win {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out R r);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr w, out R r);
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr w, ref P p);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr w, IntPtr dc, uint f);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr w, int how);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr w);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
  public static int[] Client(IntPtr w) { R r; GetClientRect(w, out r); var p = new P(); ClientToScreen(w, ref p); return new[] { p.x, p.y, r.r, r.b }; }
  public static void Press(IntPtr w, int x, int y) { var at = (IntPtr)((y << 16) | (x & 0xffff)); PostMessage(w, 0x200, IntPtr.Zero, at); PostMessage(w, 0x201, (IntPtr)1, at); PostMessage(w, 0x202, IntPtr.Zero, at); }
  [StructLayout(LayoutKind.Sequential)] struct L { public uint size, at; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref L l);
  public static uint Input() { var l = new L { size = 8 }; GetLastInputInfo(ref l); return l.at; }
  public static void Take(IntPtr w, string to) { R r; GetWindowRect(w, out r); using (var b = new Bitmap(r.r - r.l, r.b - r.t)) { using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(w, dc, 2); g.ReleaseHdc(dc); } b.Save(to); } }
}
'@
[Win]::SetProcessDPIAware() | Out-Null
$script:bad = 0; $rows = @()
function Say-Ok($what, $good) { if (-not $good) { $script:bad++ }; ('FAIL ', 'OK   ')[[int][bool]$good] + $what + $(if (-not $good -and $script:busy) { '  (the owner moved the mouse during this press)' }) }
function Open-App {
    $p = Start-Process $Exe -PassThru
    for ($i = 0; $i -lt 60 -and $p.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 150; $p.Refresh() }
    Start-Sleep 3; $p.Refresh(); $p
}
# the three small buttons nearest the top right, from the names screen readers are given
function Get-Lights($w, [double]$scale) {
    $c = [Win]::Client($w); $all = [Windows.Automation.AutomationElement]::FromHandle($w).FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::Button)))
    $s = foreach ($e in $all) { $r = $e.Current.BoundingRectangle; if ($r.Width -gt 0 -and $r.Width / $scale -le 24 -and $r.Height / $scale -le 28 -and ($r.Top - $c[1]) / $scale -lt 30) {
        [pscustomobject]@{ name = $e.Current.Name; x = [int]($r.Left - $c[0] + $r.Width / 2); y = [int]($r.Top - $c[1] + $r.Height / 2); right = [math]::Round(($c[0] + $c[2] - $r.Left - $r.Width / 2) / $scale, 1); top = [math]::Round(($r.Top - $c[1] + $r.Height / 2) / $scale, 1) } } }
    @($s | Sort-Object right | Select-Object -First 3)
}
# the button whose name begins so
function Get-Named($w, [string]$name) {
    $c = [Win]::Client($w); $all = [Windows.Automation.AutomationElement]::FromHandle($w).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)
    foreach ($e in $all) { $r = $e.Current.BoundingRectangle; $k = $e.Current.ControlType.ProgrammaticName
        if ($r.Width -gt 0 -and $k -notmatch 'Text' -and $e.Current.Name.StartsWith($name)) { return [pscustomobject]@{ x = [int]($r.Left - $c[0] + $r.Width / 2); y = [int]($r.Top - $c[1] + $r.Height / 2) } } }
}
function Test-Place($l) { $l.Count -eq 3 -and [math]::Abs($l[0].right - 26) -le 1 -and [math]::Abs($l[1].right - 46) -le 1 -and [math]::Abs($l[2].right - 66) -le 1 -and -not ($l | Where-Object { [math]::Abs($_.top - 26) -gt 1 }) }
function Set-Prefs($data, $change) { $f = "$data\window.json"; $j = [IO.File]::ReadAllText($f) | ConvertFrom-Json; foreach ($k in $change.Keys) { $j | Add-Member -Force $k $change[$k] }; [IO.File]::WriteAllText($f, ($j | ConvertTo-Json -Depth 9)) }
# the owner may be using the mouse: his own movement in the middle of a press would take it elsewhere, so the press waits for a quiet second, and what came during it is told
$script:busy = $false
function Push-At($w, $l) {
    for ($i = 0; $i -lt 40 -and [uint32][Environment]::TickCount - [Win]::Input() -lt 1000; $i++) { Start-Sleep -Milliseconds 500 }
    $was = [Win]::Input(); [Win]::Press($w, $l.x, $l.y); Start-Sleep -Milliseconds 250; $script:busy = [Win]::Input() -ne $was
}
foreach ($scale in $Scales) {
    $env:SLINT_SCALE_FACTOR = "$scale".Replace(',', '.')
    foreach ($lang in 'ar', 'en') {
        $data = "$root\.test-data\window-$lang-$scale"; if (Test-Path $data) { Remove-Item $data -Recurse -Force }
        Copy-Item "$root\.test-data\demo-clean" $data -Recurse; $env:BATRIQ_DATA = $data
        $size = @{ x = 60; y = 40; w = [int][math]::Min(1240 * $scale, 1840); h = [int][math]::Min(800 * $scale, 960); full = $false; side = $true; panel = $true }
        Set-Prefs $data @{ language = $lang; look = 'light'; place = [pscustomobject]$size; 'told-tray' = $true; 'keep-open' = $true }
        $p = Open-App; $w = $p.MainWindowHandle; $l = Get-Lights $w $scale; $was = [Win]::Client($w)
        $rows += [pscustomobject]@{ scale = $scale; language = $lang; window = "$($was[2])x$($was[3])"; lights = @($l | Select-Object name, right, top) }
        Say-Ok "$lang at $scale`: red, yellow, green from the top right corner: $(($l | ForEach-Object { "$($_.right)/$($_.top)" }) -join '  ')" (Test-Place $l)
        [Win]::Take($w, "$to\$lang-$scale.png")
        if ($l.Count -ne 3) { & $Exe --close | Out-Null; continue }
        # one start, every kind of page, the sidebar away and back, and the language there and back: they stay where they are
        if ($scale -eq 1 -and $lang -eq 'ar') {
            $walk = @(@('مشروع', 'صفحة عروض'), @('بلا قائمة', 'أخفِ القائمة'), @('والقائمة', 'أظهر القائمة'), @('الإعدادات', 'الإعدادات'), @('بالإنجليزي', 'English'), @('المظهر بالإنجليزي', 'Appearance'), @('رجوع', 'Back'), @('المهارات بالإنجليزي', 'Skills'), @('إعدادات', 'Settings'), @('عام', 'General'), @('بالعربي', 'العربية'), @('الرئيسية', 'رجوع'))
            foreach ($s in $walk) { $e = Get-Named $w $s[1]; if ($e) { Push-At $w $e; Start-Sleep -Milliseconds 900 }; $at = Get-Lights $w $scale
                Say-Ok "$($s[0]): $(($at | ForEach-Object { "$($_.right)/$($_.top)" }) -join '  ')" ($e -and (Test-Place $at)) }
            Get-Named $w 'مشروع جديد' | ForEach-Object { Push-At $w $_ }; Start-Sleep -Milliseconds 700; $l = Get-Lights $w $scale
        }
        Push-At $w $l[2]; Start-Sleep -Milliseconds 1200; $big = Get-Lights $w $scale
        Say-Ok "$lang at $scale`: green fills the screen, and they stay (filled: $([Win]::IsZoomed($w)))" ([Win]::IsZoomed($w) -and (Test-Place $big))
        if ($scale -eq 1) { [Win]::Take($w, "$to\$lang-full.png") }
        Push-At $w $big[2]; Start-Sleep -Milliseconds 1200; $now = [Win]::Client($w); $l = Get-Lights $w $scale
        Say-Ok "$lang at $scale`: green again gives the size back" (-not [Win]::IsZoomed($w) -and $now[2] -eq $was[2] -and $now[3] -eq $was[3] -and (Test-Place $l))
        Push-At $w $l[1]; Start-Sleep -Milliseconds 900
        Say-Ok "$lang at $scale`: yellow puts it down" ([Win]::IsIconic($w)); [Win]::ShowWindow($w, 9) | Out-Null; Start-Sleep -Milliseconds 900
        $l = Get-Lights $w $scale; Push-At $w $l[0]; Start-Sleep -Milliseconds 1200; $p.Refresh()
        Say-Ok "$lang at $scale`: red leaves it beside the clock, as he chose" (-not $p.HasExited -and -not [Win]::IsWindowVisible($w))
        $b = Start-Process $Exe -PassThru; $b.WaitForExit(6000) | Out-Null; Start-Sleep -Milliseconds 900; $p.Refresh(); $w = $p.MainWindowHandle
        Say-Ok "$lang at $scale`: starting it again brings the same window" (-not $p.HasExited -and [Win]::IsWindowVisible($w))
        & $Exe --close | Out-Null; if (-not $p.WaitForExit(8000)) { Stop-Process -Id $p.Id }
        if ($scale -ne 1) { continue }
        # without the place beside the clock, red closes it for good; and the next start keeps the language and the place
        Set-Prefs $data @{ 'keep-open' = $false }; $p = Open-App; $w = $p.MainWindowHandle; $l = Get-Lights $w $scale
        Say-Ok "$lang`: and it opens where it was on the screen: $($was[0]),$($was[1]) then $([Win]::Client($w)[0]),$([Win]::Client($w)[1])" ([math]::Abs([Win]::Client($w)[0] - $was[0]) -le 2 -and [math]::Abs([Win]::Client($w)[1] - $was[1]) -le 2 -and [math]::Abs($was[0] - 60) -le 10)
        Say-Ok "$lang`: after a restart they are where they were, and so is the window" ((Test-Place $l) -and [Win]::Client($w)[2] -eq $was[2])
        Push-At $w $l[0]; $gone = $p.WaitForExit(8000); if (-not $gone) { Stop-Process -Id $p.Id }
        Say-Ok "$lang`: red closes it when nothing should stay beside the clock" $gone
    }
}
# the screen it was on is gone
$size = @{ x = 9000; y = 5000; w = 1240; h = 800; full = $false; side = $true; panel = $true }; $env:SLINT_SCALE_FACTOR = '1'
Set-Prefs $data @{ place = [pscustomobject]$size; 'keep-open' = $false }; $p = Open-App; $c = [Win]::Client($p.MainWindowHandle)
Say-Ok "a window whose screen is gone comes back to one: $($c[0]),$($c[1])" ($c[0] -lt 3000 -and $c[1] -lt 1500)
& $Exe --close | Out-Null; if (-not $p.WaitForExit(8000)) { Stop-Process -Id $p.Id }
[IO.File]::WriteAllText("$to\lights$(if ($Scales.Count -eq 1) { "-$($Scales[0])" }).json", (ConvertTo-Json @($rows) -Depth 5))
"$script:bad failed"; exit $script:bad
