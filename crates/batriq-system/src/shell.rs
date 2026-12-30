//! What Windows does for the app: opens a page or a folder outside it, tells the owner something, and knows whether the app is open already.
#![allow(unsafe_code)]
use crate::programs::stays_in;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::Path;
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND};
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, FLASHW_TIMERNOFG, FLASHW_TRAY, FLASHWINFO, FlashWindowEx, GetSystemMetrics,
    SM_CXICON, SM_CXSMICON, SW_SHOWNORMAL,
};
use windows::core::{HSTRING, PCWSTR, w};

/// Who the app is for Windows. The installer registers the same name.
pub const APP_ID: &str = "Batriq.App";

/// Exact small (tray / title) and large (taskbar) icon pixel sizes for the active Windows DPI,
/// snapped to our pre-filtered supersampled icon frames so Windows never point-samples a 256px bitmap.
pub fn icon_sizes() -> (u32, u32) {
    // SAFETY: GetSystemMetrics reads process-DPI system metrics with no pointers or side effects.
    let (sm, big) = unsafe { (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CXICON)) };
    let snap = |v: i32, choices: &[u32], fallback: u32| -> u32 {
        if v <= 0 {
            return fallback;
        }
        let v = v as u32;
        choices.iter().copied().find(|&c| c >= v).unwrap_or(*choices.last().unwrap_or(&fallback))
    };
    (snap(sm, &[16, 20, 24, 32], 24), snap(big, &[32, 40, 48, 64], 32))
}

/// Decodes an embedded PNG icon frame to straight RGBA8 pixels.
pub fn icon_rgba(png: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}
fn run(target: &OsStr) -> io::Result<()> {
    if stays_in(&format!("open {}", target.to_string_lossy())) {
        return Ok(());
    }
    let t = wide(target);
    // SAFETY: the text ends with a zero and outlives the call; nothing else is passed.
    let r =
        unsafe { ShellExecuteW(None, w!("open"), PCWSTR(t.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if r.0 as usize > 32 { Ok(()) } else { Err(io::Error::last_os_error()) }
}
/// A page of the web, in the owner's own browser. Any other kind of address is refused.
pub fn web(url: &str) -> io::Result<()> {
    let ok = ["https://", "http://"].iter().any(|p| url.starts_with(p))
        && !url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"');
    if ok { run(url.as_ref()) } else { Err(io::Error::other("not a web address")) }
}
/// Only a folder or a web page is opened. A file that could run is never started from here.
pub fn open(path: &Path) -> io::Result<()> {
    let page = path.extension().is_some_and(|x| ["html", "htm"].iter().any(|e| x.eq_ignore_ascii_case(e)));
    if path.is_dir() || (page && path.is_file()) {
        run(path.as_os_str())
    } else {
        Err(io::Error::other("only a folder or a page is opened"))
    }
}
/// Shows a file in its folder.
pub fn reveal(path: &Path) -> io::Result<()> {
    if !path.exists() {
        return Err(io::ErrorKind::NotFound.into());
    }
    if stays_in(&format!("show {}", path.display())) {
        return Ok(());
    }
    let mut a = OsString::from("/select,\"");
    a.push(path);
    a.push("\"");
    std::process::Command::new("explorer.exe").raw_arg(a).spawn().map(|_| ())
}

/// The browser is told where the extension's small companion is, for this user only. Done when he connects the extension, never by itself.
pub fn connect_extension(host: &str, origin: &str, companion: &Path, kept_in: &Path) -> io::Result<()> {
    let file = kept_in.join("link.json");
    let v = serde_json::json!({ "name": host, "description": "Batriq", "path": companion, "type": "stdio", "allowed_origins": [origin] });
    std::fs::write(&file, serde_json::to_vec_pretty(&v)?)?;
    if stays_in("tell the browsers where the companion is") {
        return Ok(());
    }
    for browser in [r"Google\Chrome", r"Microsoft\Edge"] {
        let k = windows_registry::CURRENT_USER
            .create(format!(r"Software\{browser}\NativeMessagingHosts\{host}"))
            .map_err(io::Error::other)?;
        k.set_string("", file.to_string_lossy().as_ref()).map_err(io::Error::other)?;
    }
    Ok(())
}

/// The sign that this app is open already for one set of data.
/// Its two events: it is called to the front, and it is asked to close.
pub struct First(OwnedHandle, OwnedHandle);
/// Is it open for this set of data?
pub fn is_open(name: &str) -> bool {
    let name = wide(OsStr::new(&format!("Local\\{name}")));
    // SAFETY: the name ends with a zero and outlives the call, and the handle is owned from here on.
    unsafe {
        let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) else { return false };
        drop(OwnedHandle::from_raw_handle(e.0));
        true
    }
}
/// The setup asks the app that is open to save and close. False: it is not open.
pub fn ask_to_close(name: &str) -> bool {
    let name = wide(OsStr::new(&format!("Local\\{name}-close")));
    // SAFETY: the name ends with a zero and outlives the call, and the handle is owned from here on.
    unsafe {
        let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) else { return false };
        let own = OwnedHandle::from_raw_handle(e.0);
        let told = SetEvent(e).is_ok();
        drop(own);
        told
    }
}
/// The first one stays; another only calls it to the front. None: it was called, and this one has nothing left to do.
pub fn first(name: &str) -> io::Result<Option<First>> {
    let end = wide(OsStr::new(&format!("Local\\{name}-close")));
    let name = wide(OsStr::new(&format!("Local\\{name}")));
    // SAFETY: the name ends with a zero and outlives the call.
    let (event, there) = unsafe {
        let e = CreateEventW(None, false, false, PCWSTR(name.as_ptr()))?;
        (e, GetLastError() == ERROR_ALREADY_EXISTS)
    };
    // SAFETY: the handle has just been given to us and is owned from here on.
    let own = unsafe { OwnedHandle::from_raw_handle(event.0) };
    if !there {
        // SAFETY: as above.
        let end = unsafe { OwnedHandle::from_raw_handle(CreateEventW(None, false, false, PCWSTR(end.as_ptr()))?.0) };
        return Ok(Some(First(own, end)));
    }
    // SAFETY: the event is open. The app that is there may come to the front for this once.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        SetEvent(event)?;
    }
    Ok(None)
}
/// The one that listens under the app's name.
pub struct Called(OwnedHandle, std::thread::JoinHandle<()>);
impl Called {
    /// Gives the name away, so that another one may be the first.
    pub fn leave(self) {
        use std::os::windows::io::AsRawHandle;
        // SAFETY: the event is ours and open.
        if unsafe { SetEvent(HANDLE(self.0.as_raw_handle())) }.is_ok() {
            let _ = self.1.join();
        }
    }
}
impl First {
    /// Tells every time the app is started again, and when it is asked to close.
    pub fn when_called(
        self,
        front: impl Fn() + Send + 'static,
        close: impl Fn() + Send + 'static,
    ) -> io::Result<Called> {
        // SAFETY: the handle has just been given to us and is owned from here on.
        let over = unsafe { OwnedHandle::from_raw_handle(CreateEventW(None, false, false, PCWSTR::null())?.0) };
        let mine = over.try_clone()?;
        let thread = std::thread::Builder::new().name("called".into()).spawn(move || {
            use std::os::windows::io::AsRawHandle;
            let all = [&self.0, &self.1, &mine].map(|h| HANDLE(h.as_raw_handle()));
            // SAFETY: the events stay open as long as this thread, which owns them.
            loop {
                match unsafe { WaitForMultipleObjects(&all, false, INFINITE) }.0 {
                    0 => front(),
                    1 => close(),
                    _ => break,
                }
            }
        })?;
        Ok(Called(over, thread))
    }
}

/// The button in the taskbar blinks until he looks.
pub fn flash(window: isize) {
    let info = FLASHWINFO {
        cbSize: size_of::<FLASHWINFO>() as u32,
        hwnd: HWND(window as *mut _),
        dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
        uCount: 3,
        dwTimeout: 0,
    };
    // SAFETY: the structure is whole and outlives the call. A window that is gone is only an error.
    let _ = unsafe { FlashWindowEx(&info) };
}
/// A notice of Windows. It needs the name the installer registered; without it nothing is shown, and that is not an error for the app.
pub fn notify(title: &str, text: &str, pressed: impl Fn() + Send + Sync + 'static) -> windows::core::Result<()> {
    if stays_in(&format!("tell {title}: {text}")) {
        return Ok(());
    }
    let safe = |s: &str| {
        s.chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let x = XmlDocument::new()?;
    x.LoadXml(&HSTRING::from(format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        safe(title),
        safe(text)
    )))?;
    let t = ToastNotification::CreateToastNotification(&x)?;
    t.Activated(&windows::Foundation::TypedEventHandler::new(move |_, _| {
        pressed();
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    #[test]
    fn a_second_one_calls_the_first() {
        let name = format!("batriq-test-{}", std::process::id());
        let (tell, heard) = channel();
        let end = tell.clone();
        assert!(!ask_to_close(&name), "nobody is there yet");
        let one = first(&name).expect("the sign is made").expect("nobody was there");
        let one = one
            .when_called(
                move || {
                    let _ = tell.send("front");
                },
                move || {
                    let _ = end.send("close");
                },
            )
            .expect("it listens");
        assert!(first(&name).expect("the sign is there").is_none());
        assert_eq!(heard.recv_timeout(Duration::from_secs(5)), Ok("front"));
        assert!(ask_to_close(&name));
        assert_eq!(heard.recv_timeout(Duration::from_secs(5)), Ok("close"));
        one.leave();
        assert!(!is_open(&name), "it gave its name away");
    }
    #[test]
    fn only_pages_and_folders_are_opened() {
        assert!(web("file:///C:/Windows").is_err());
        assert!(web("https://example.com/ \"x").is_err());
        assert!(web("javascript:alert(1)").is_err());
        let f = std::env::temp_dir().join(format!("batriq-{}.cmd", std::process::id()));
        std::fs::write(&f, "").expect("written");
        assert!(open(&f).is_err());
        let _ = std::fs::remove_file(&f);
    }
}
