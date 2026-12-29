# How the real window keeps up while he scrolls, changes its size and switches pages, on made-up data: the longest it left Windows without an answer, and the processor time it took.
# Usage: smooth.ps1 <exe> <folder under .test-data> [x and y of a project in the side list] [seconds of rest after it opens]
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Data, [int]$X = 1100, [int]$Y = 478, [int]$Rest = 2)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path; $Exe = (Resolve-Path $Exe).Path
$copy = "$root\.test-data\smooth"; if (Test-Path $copy) { Remove-Item $copy -Recurse -Force }; Copy-Item "$root\.test-data\$Data" $copy -Recurse
$env:BATRIQ_DATA = $copy; $env:BATRIQ_PIPE = "\\.\pipe\BatriqSmooth-$PID"; $env:BATRIQ_FAKE = "$root\.test-data\look-members\fake_member.exe"; $env:SLINT_BACKEND = $null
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
  public static void Wheel(IntPtr w, int x, int y, int d) { var p = new P { x = x, y = y }; ClientToScreen(w, ref p); PostMessage(w, 0x200, IntPtr.Zero, (IntPtr)((y << 16) | (x & 0xffff))); PostMessage(w, 0x20A, (IntPtr)(d << 16), (IntPtr)((p.y << 16) | (p.x & 0xffff))); }
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr w, int x, int y, int a, int b, bool r);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeout(IntPtr w, uint m, IntPtr a, IntPtr b, uint f, uint t, out IntPtr r);
  public static double Ask(IntPtr w) { var c = System.Diagnostics.Stopwatch.StartNew(); IntPtr r; SendMessageTimeout(w, 0, IntPtr.Zero, IntPtr.Zero, 0, 5000, out r); return c.Elapsed.TotalMilliseconds; }
  public static void Letter(IntPtr w, char c) { PostMessage(w, 0x100, (IntPtr)0x41, IntPtr.Zero); PostMessage(w, 0x102, (IntPtr)c, IntPtr.Zero); PostMessage(w, 0x101, (IntPtr)0x41, IntPtr.Zero); }
  public static void Take(IntPtr w, string to) { R r; GetWindowRect(w, out r); using (var b = new Bitmap(r.r - r.l, r.b - r.t)) { using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(w, dc, 2); g.ReleaseHdc(dc); } b.Save(to); } }
}
'@
$f = "$copy\window.json"; $j = [IO.File]::ReadAllText($f) | ConvertFrom-Json
foreach ($k in @{ language = 'ar'; look = 'light'; 'told-tray' = $true; place = [pscustomobject]@{ x = 60; y = 40; w = 1240; h = 800; full = $false; side = $true; panel = $true } }.GetEnumerator()) { $j | Add-Member -Force $k.Key $k.Value }
[IO.File]::WriteAllText($f, ($j | ConvertTo-Json -Depth 9))
$clock = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process $Exe -PassThru
while ($p.MainWindowHandle -eq 0 -and $clock.ElapsedMilliseconds -lt 20000) { Start-Sleep -Milliseconds 5; $p.Refresh() }
"window after {0} ms" -f $clock.ElapsedMilliseconds; Start-Sleep 5; $p.Refresh(); $w = $p.MainWindowHandle
function Watch-It([string]$what, [int]$times, [scriptblock]$do) {
    $p.Refresh(); $was = $p.TotalProcessorTime.TotalMilliseconds; $waits = @()
    for ($i = 0; $i -lt $times; $i++) { & $do $i; $waits += [Win]::Ask($w); Start-Sleep -Milliseconds 16 }
    Start-Sleep -Milliseconds 400; $p.Refresh(); $s = $waits | Sort-Object
    '{0,-16} middle {1,5:N1} ms, nineteen of twenty under {2,5:N1} ms, longest {3,6:N1} ms, processor {4,5:N0} ms' -f $what, $s[[int]($s.Count / 2)], $s[[int]($s.Count * 0.95) - 1], $s[-1], ($p.TotalProcessorTime.TotalMilliseconds - $was)
}
Watch-It 'writing' 80 { param($i) [Win]::Letter($w, [char](0x0628 + $i % 9)) }
[Win]::Press($w, $X, $Y); Start-Sleep $Rest; [Win]::Take($w, "$copy\open.png")
Watch-It 'scrolling up' 90 { param($i) [Win]::Wheel($w, 700, 400, 240) }
[Win]::Take($w, "$copy\up.png")
Watch-It 'scrolling down' 90 { param($i) [Win]::Wheel($w, 700, 400, -240) }
[Win]::Take($w, "$copy\down.png")
Watch-It 'changing size' 60 { param($i) [Win]::MoveWindow($w, 60, 40, 1240 - 6 * $i, 800, $true) | Out-Null }
[Win]::Take($w, "$copy\end.png"); $p.Refresh(); 'private {0:N0} MB' -f ($p.PrivateMemorySize64 / 1MB)
& $Exe --close | Out-Null; if (-not $p.WaitForExit(8000)) { Stop-Process -Id $p.Id }
