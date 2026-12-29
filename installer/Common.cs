// What the setup and the removal both know. Compiled with the C# compiler that is part of Windows, so nothing has to be downloaded.
using System; using System.Diagnostics; using System.Drawing; using System.Globalization; using System.IO; using System.Reflection; using System.Threading; using System.Windows.Forms; using Microsoft.Win32;
static class Its {
  public const string Name = "Batriq", Exe = "Batriq.exe", Id = "Batriq", AppId = "Batriq.App", Host = "com.batriq.app";
  public const string Installed = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\" + Id, Toasts = @"Software\Classes\AppUserModelId\" + AppId;
  /// Everything it brings. Only these are ever replaced or removed.
  public static readonly string[] Files = { Exe, "BatriqLink.exe", "Uninstall.exe", "icon.png", "README.md", "CHANGELOG.md", "THIRD_PARTY_LICENSES.md" }, Folders = { "seed", "extension", "docs" };
  /// Registry entries of a trial go under another name, so it never touches a real installation.
  public static string Trial = "";
  public static string Local { get { return Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData); } }
  public static string Dir { get { return Path.Combine(Local, "Programs", Id); } }
  public static string Data { get { return Environment.GetEnvironmentVariable("BATRIQ_DATA") ?? Path.Combine(Local, Id); } }
  public static string Version { get { return Assembly.GetExecutingAssembly().GetName().Version.ToString(3); } }
  static readonly bool arabic = CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "ar" || CultureInfo.CurrentCulture.TwoLetterISOLanguageName == "ar" || !CultureInfo.CurrentUICulture.Name.StartsWith("en");
  public static bool Arabic = arabic;
  public static string T(string ar, string en) { return Arabic ? ar : en; }
  static MessageBoxOptions Side { get { return Arabic ? MessageBoxOptions.RtlReading | MessageBoxOptions.RightAlign : 0; } }
  public static void Say(string t, MessageBoxIcon i) { MessageBox.Show(t, Name, MessageBoxButtons.OK, i, MessageBoxDefaultButton.Button1, Side); }
  /// A copy that is open is asked to save and close, and is never ended by force.
  public static void Close(string dir) {
    string exe = Path.Combine(dir, Exe); if (!File.Exists(exe)) return;
    using (var p = Process.Start(new ProcessStartInfo(exe, "--close") { UseShellExecute = false })) p.WaitForExit(10000);
    for (int i = 0; ; i++) {
      try { foreach (var n in new[] { Exe, "BatriqLink.exe" }) { var f = Path.Combine(dir, n); if (File.Exists(f)) using (File.Open(f, FileMode.Open, FileAccess.ReadWrite, FileShare.None)) { } } return; }
      catch (IOException) { if (i > 60) throw new Exception(T("بطريق مفتوح. اقفله من أيقونته بجانب الساعة، ثم جرّب مرة ثانية.", "Batriq is open. Quit it from its icon beside the clock, then try again.")); Thread.Sleep(250); }
    }
  }
  public static Form Page(string title, int w, int h) {
    return new Form { Text = title, AutoScaleDimensions = new SizeF(96, 96), AutoScaleMode = AutoScaleMode.Dpi, ClientSize = new Size(w, h), Font = new Font("Segoe UI", 11), BackColor = Color.White, RightToLeft = Arabic ? RightToLeft.Yes : RightToLeft.No, RightToLeftLayout = Arabic, StartPosition = FormStartPosition.CenterScreen, FormBorderStyle = FormBorderStyle.FixedDialog, MaximizeBox = false, MinimizeBox = false, Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath) };
  }
  public static Button Dark(string t, Rectangle r) { var b = new Button { Text = t, Bounds = r, FlatStyle = FlatStyle.Flat, BackColor = Color.FromArgb(29, 29, 31), ForeColor = Color.White, Font = new Font("Segoe UI", 11, FontStyle.Bold) }; b.FlatAppearance.BorderSize = 0; return b; }
}
