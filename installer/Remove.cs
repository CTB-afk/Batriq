// Uninstall.exe: takes away only what the setup put there, by name. Projects and chats stay, unless their box is ticked, and then they go to the Recycle Bin.
using System; using System.Diagnostics; using System.Drawing; using System.IO; using System.Windows.Forms; using Microsoft.VisualBasic.FileIO; using Microsoft.Win32;
static class Program {
  [STAThread] static int Main(string[] args) {
    bool quiet = false; string dir = null;
    foreach (var a in args) { if (a == "/S") quiet = true; if (a.StartsWith("/D=")) dir = Path.GetFullPath(a.Substring(3)); if (a.StartsWith("/T=")) Its.Trial = "-" + a.Substring(3); }
    if (dir == null) { // a program cannot remove itself while it runs, so a copy of it does the work
      var copy = Path.Combine(Path.GetTempPath(), "Batriq-remove-" + Guid.NewGuid().ToString("N") + ".exe"); File.Copy(Application.ExecutablePath, copy);
      using (var p = Process.Start(new ProcessStartInfo(copy, "\"/D=" + Path.GetDirectoryName(Application.ExecutablePath) + "\"" + (quiet ? " /S" : "") + (Its.Trial == "" ? "" : " /T=" + Its.Trial.Substring(1))) { UseShellExecute = false, WorkingDirectory = Path.GetTempPath() })) { } return 0;
    }
    if (!File.Exists(Path.Combine(dir, Its.Exe)) || !File.Exists(Path.Combine(dir, "Uninstall.exe"))) return 2;
    bool data = false; Application.EnableVisualStyles();
    if (!quiet) using (var f = Its.Page(Its.T("إزالة بطريق", "Remove Batriq"), 440, 176)) {
      f.Controls.Add(new Label { Text = Its.T("ينحذف التطبيق من جهازك. مجلدات مشاريعك ما نلمسها.", "The app is removed. Your project folders are not touched."), Bounds = new Rectangle(22, 18, 396, 28) });
      var box = new CheckBox { Text = Its.T("انقل المحادثات والذاكرة والمهارات لسلة المحذوفات", "Move chats, memory and skills to the Recycle Bin"), Bounds = new Rectangle(22, 54, 396, 30) }; f.Controls.Add(box);
      var yes = Its.Dark(Its.T("احذف التطبيق", "Remove"), new Rectangle(22, 116, 150, 40)); yes.DialogResult = DialogResult.OK; var no = new Button { Text = Its.T("إلغاء", "Cancel"), DialogResult = DialogResult.Cancel, Bounds = new Rectangle(182, 116, 100, 40) };
      f.Controls.Add(yes); f.Controls.Add(no); f.CancelButton = no; if (f.ShowDialog() != DialogResult.OK) return 1; data = box.Checked;
    }
    try { Its.Close(dir); } catch (Exception e) { if (!quiet) Its.Say(e.Message, MessageBoxIcon.Warning); return 3; }
    foreach (var n in Its.Files) try { File.Delete(Path.Combine(dir, n)); } catch { }
    foreach (var n in Its.Folders) try { Directory.Delete(Path.Combine(dir, n), true); } catch { }
    try { Directory.Delete(dir, false); } catch { } // only if nothing else is in it
    try { using (var k = Registry.CurrentUser.OpenSubKey(Its.Installed + Its.Trial)) if (k != null) foreach (var n in new[] { "Link1", "Link2" }) { var l = k.GetValue(n) as string; if (l != null && l.EndsWith(".lnk")) File.Delete(l); } } catch { }
    foreach (var k in new[] { Its.Installed + Its.Trial, Its.Toasts + Its.Trial }) try { Registry.CurrentUser.DeleteSubKeyTree(k, false); } catch { }
    if (Its.Trial == "") foreach (var b in new[] { @"Google\Chrome", @"Microsoft\Edge" }) try { // what the app wrote when he connected the extension
      var at = @"Software\" + b + @"\NativeMessagingHosts\" + Its.Host; string file = null; using (var k = Registry.CurrentUser.OpenSubKey(at)) if (k != null) file = k.GetValue("") as string;
      if (file != null && file.StartsWith(Its.Data, StringComparison.OrdinalIgnoreCase)) Registry.CurrentUser.DeleteSubKeyTree(at, false); } catch { }
    if (data && Directory.Exists(Its.Data)) try { FileSystem.DeleteDirectory(Its.Data, UIOption.OnlyErrorDialogs, RecycleOption.SendToRecycleBin); } catch (Exception e) { Its.Say(e.Message, MessageBoxIcon.Warning); data = false; }
    if (!quiet) Its.Say(data ? Its.T("انحذف بطريق، ومحادثاتك في سلة المحذوفات.", "Batriq is removed. Your chats are in the Recycle Bin.") : Its.T("انحذف بطريق. محادثاتك باقية، وترجع لو ثبّته مرة ثانية.", "Batriq is removed. Your chats are kept, and come back if you install it again."), MessageBoxIcon.Information);
    return 0;
  }
}
