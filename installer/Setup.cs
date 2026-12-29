// Batriq-Setup.exe: copies the app for this Windows user only. No administrator, nothing downloaded, and nothing outside its folder but its shortcuts and its entries for this user.
// /S: without a window. /D=folder, /L=folder of the shortcuts, /T=name: a trial, whose registry entries are kept apart.
using System; using System.Diagnostics; using System.Drawing; using System.IO; using System.IO.Compression; using System.Reflection; using System.Threading; using System.Windows.Forms; using Microsoft.Win32;
static class Program {
  static string dir = Its.Dir, links = null; static bool quiet;
  [STAThread] static int Main(string[] args) {
    // an option it does not understand stops it: it must never land in the usual place by mistake
    foreach (var a in args) if (a != "/S" && !a.StartsWith("/D=") && !a.StartsWith("/L=") && !a.StartsWith("/T=")) return 2;
    foreach (var a in args) { if (a == "/S") quiet = true; if (a.StartsWith("/D=")) dir = Path.GetFullPath(a.Substring(3)); if (a.StartsWith("/L=")) links = Path.GetFullPath(a.Substring(3)); if (a.StartsWith("/T=")) Its.Trial = "-" + a.Substring(3); }
    if (quiet) { try { Install(p => { }); return 0; } catch (Exception e) { File.WriteAllText(Path.Combine(Path.GetTempPath(), "batriq-rust-setup-error.txt"), e.ToString()); return 1; } }
    Application.EnableVisualStyles();
    if (!Environment.Is64BitOperatingSystem || Environment.OSVersion.Version.Major < 10) { Its.Say(Its.T("بطريق يحتاج ويندوز 10 أو 11، نسخة 64 بت.", "Batriq needs 64-bit Windows 10 or 11."), MessageBoxIcon.Warning); return 1; }
    Application.Run(Window()); return 0;
  }
  static Form Window() {
    var f = Its.Page(Its.T("تثبيت بطريق", "Install Batriq"), 480, 340); bool done = false, again = File.Exists(Path.Combine(dir, Its.Exe));
    var pic = new PictureBox { Bounds = new Rectangle(28, 26, 76, 76), SizeMode = PictureBoxSizeMode.Zoom }; using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("logo.png")) pic.Image = Image.FromStream(s);
    var head = new Label { Text = "Batriq " + Its.Version, Font = new Font("Segoe UI", 17, FontStyle.Bold), Bounds = new Rectangle(28, 112, 424, 40) };
    var text = new Label { Bounds = new Rectangle(28, 156, 424, 84), Text = again
      ? Its.T("عندك هذي النسخة مثبّتة. نحدّثها، ومشاريعك ومحادثاتك تبقى كما هي.", "This version is installed already. It is updated, and your projects and chats stay as they are.")
      : Its.T("Claude وChatGPT وGemini فريق واحد يشتغل لك، بحساباتك أنت.\nكل شيء يبقى على جهازك.", "Claude, ChatGPT and Gemini as one team, with your own accounts.\nEverything stays on this computer.") };
    var bar = new ProgressBar { Bounds = new Rectangle(28, 246, 424, 10), Visible = false, RightToLeftLayout = Its.Arabic, RightToLeft = Its.Arabic ? RightToLeft.Yes : RightToLeft.No };
    var go = Its.Dark(again ? Its.T("حدّث", "Update") : Its.T("ثبّت", "Install"), new Rectangle(28, 272, 180, 44));
    foreach (Control c in new Control[] { pic, head, text, bar, go }) f.Controls.Add(c);
    f.AcceptButton = go;
    go.Click += (o, e) => {
      if (done) { Process.Start(new ProcessStartInfo(Path.Combine(dir, Its.Exe)) { WorkingDirectory = dir, UseShellExecute = false }); f.Close(); return; }
      go.Enabled = false; bar.Visible = true; f.ControlBox = false; text.Text = Its.T("نثبّت الآن…", "Installing…");
      new Thread(() => { Exception bad = null; try { Install(p => f.BeginInvoke((Action)(() => bar.Value = p))); } catch (Exception x) { bad = x; }
        f.BeginInvoke((Action)(() => { f.ControlBox = true; go.Enabled = true; bar.Visible = false;
          if (bad == null) { done = true; head.Text = Its.T("تم التثبيت", "Installed"); text.Text = Its.T("افتحه الآن، وأول شاشة تساعدك تجهّز حساباتك أو تنقل شغلك السابق.", "Open it now. Its first page helps you get your accounts ready, or bring your earlier work."); go.Text = Its.T("افتح بطريق", "Open Batriq"); }
          else { head.Text = Its.T("ما اكتمل التثبيت", "Not installed"); text.Text = bad.Message; go.Text = Its.T("جرّب مرة ثانية", "Try again"); } })); }) { IsBackground = true }.Start();
    };
    return f;
  }
  static void Install(Action<int> at) {
    Its.Close(dir); Directory.CreateDirectory(dir);
    string root = dir.TrimEnd('\\') + "\\", exe = Path.Combine(dir, Its.Exe); long size = 0;
    using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("app.zip")) using (var z = new ZipArchive(s)) {
      // all of it is written beside the old one first: an update that fails leaves the app as it was
      string fresh = Path.Combine(dir, "new-" + Guid.NewGuid().ToString("N").Substring(0, 8)) + "\\"; long n = 0;
      try {
        foreach (var e in z.Entries) size += e.Length;
        foreach (var e in z.Entries) {
          if (e.Name == "") continue; var f = Path.GetFullPath(fresh + e.FullName); if (!f.StartsWith(fresh, StringComparison.OrdinalIgnoreCase)) throw new Exception("unexpected file: " + e.FullName);
          Directory.CreateDirectory(Path.GetDirectoryName(f));
          using (var from = e.Open()) using (var to = File.Create(f)) { var b = new byte[1 << 20]; int k; while ((k = from.Read(b, 0, b.Length)) > 0) { to.Write(b, 0, k); n += k; at((int)(n * 95 / size)); } }
        }
        foreach (var d in Its.Folders) { if (Directory.Exists(root + d)) Directory.Delete(root + d, true); if (Directory.Exists(fresh + d)) Directory.Move(fresh + d, root + d); }
        foreach (var x in Its.Files) if (File.Exists(fresh + x)) { File.Delete(root + x); File.Move(fresh + x, root + x); }
      } finally { try { Directory.Delete(fresh, true); } catch { } }
    }
    string desk = links ?? Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), menu = links != null ? Path.Combine(links, "start") : Environment.GetFolderPath(Environment.SpecialFolder.Programs); Directory.CreateDirectory(desk); Directory.CreateDirectory(menu);
    string l1 = Path.Combine(desk, "Batriq.lnk"), l2 = Path.Combine(menu, "Batriq.lnk"); foreach (var l in new[] { l1, l2 }) Link(l, exe);
    // the shortcuts an earlier setup wrote down under another name would be left behind
    try { using (var k = Registry.CurrentUser.OpenSubKey(Its.Installed + Its.Trial)) if (k != null) foreach (var n in new[] { "Link1", "Link2" }) { var l = k.GetValue(n) as string; if (l != null && l.EndsWith(".lnk") && l != l1 && l != l2) File.Delete(l); } } catch { }
    using (var k = Registry.CurrentUser.CreateSubKey(Its.Installed + Its.Trial)) {
      k.SetValue("DisplayName", "Batriq"); k.SetValue("DisplayVersion", Its.Version); k.SetValue("DisplayIcon", exe); k.SetValue("InstallLocation", dir); k.SetValue("Publisher", "Batriq");
      k.SetValue("UninstallString", "\"" + root + "Uninstall.exe\""); k.SetValue("QuietUninstallString", "\"" + root + "Uninstall.exe\" /S"); k.SetValue("EstimatedSize", (int)(size / 1024), RegistryValueKind.DWord);
      k.SetValue("NoModify", 1, RegistryValueKind.DWord); k.SetValue("NoRepair", 1, RegistryValueKind.DWord); k.SetValue("Link1", l1); k.SetValue("Link2", l2);
    }
    using (var k = Registry.CurrentUser.CreateSubKey(Its.Toasts + Its.Trial)) { k.SetValue("DisplayName", "Batriq"); k.SetValue("IconUri", root + "icon.png"); }
    at(100);
  }
  static void Link(string file, string exe) {
    dynamic sh = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")); var s = sh.CreateShortcut(file); s.TargetPath = exe; s.WorkingDirectory = Path.GetDirectoryName(exe); s.IconLocation = exe + ",0"; s.Description = "Batriq"; s.Save();
  }
}
