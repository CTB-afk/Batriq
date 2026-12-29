# Opens the real window on made-up data, takes a picture of that window only, says how much it works while nothing happens, and closes it. Usage: shot.ps1 <exe> <folder under .test-data> <picture> [seconds]
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Data, [Parameter(Mandatory)][string]$Picture, [int]$Seconds = 12)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$env:BATRIQ_DATA = Join-Path $root ".test-data\$Data"
$env:BATRIQ_PIPE = "\\.\pipe\BatriqShot-$PID"
$env:BATRIQ_FAKE = Join-Path $root '.test-data\look-members\fake_member.exe'
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices;
public static class Shot {
  [StructLayout(LayoutKind.Sequential)] struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out R r);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr w, IntPtr dc, uint f);
  public static string Take(IntPtr w, string to) {
    SetProcessDPIAware(); R r; GetWindowRect(w, out r); using (var b = new Bitmap(r.r - r.l, r.b - r.t)) { using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(w, dc, 2); g.ReleaseHdc(dc); } b.Save(to); return b.Width + "x" + b.Height; }
  }
}
'@
$p = Start-Process -FilePath (Resolve-Path $Exe).Path -PassThru
Start-Sleep -Seconds $Seconds
$p.Refresh()
$a = $p.TotalProcessorTime.TotalMilliseconds
Start-Sleep -Seconds 5
$p.Refresh()
'idle: {0:N1}% of one processor, private {1:N0} MB' -f (($p.TotalProcessorTime.TotalMilliseconds - $a) / 50), ($p.PrivateMemorySize64 / 1MB)
[Shot]::Take($p.MainWindowHandle, (Join-Path $root $Picture))
& (Resolve-Path $Exe).Path --close | Out-Null
if (-not $p.WaitForExit(8000)) { Stop-Process -Id $p.Id; 'it had to be ended by force' }
