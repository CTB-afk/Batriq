#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Batriq as a real window: every pixel is drawn by this program. There is no browser and no web page in it.
mod about;
mod actions;
mod clip;
mod code;
mod desk;
mod drive;
mod export;
mod frame;
mod keys;
mod known;
mod log;
mod math;
mod md;
mod names;
mod net;
mod news;
mod pages;
mod phone;
mod pictures;
mod prefs;
mod privacy;
mod rows;
mod ship;
mod studio;
mod talks;
mod tools;
mod typing;
mod update;
mod voice;

use batriq_core::Read;
use batriq_core::words::Lang;
use batriq_runtime::{Computer, Engine, Setup};
use batriq_storage::{Opened, named};
use batriq_system::shell;
use batriq_system::web::Web;
use batriq_ui::{App, Data, Hand, Nav, Side, Tray};
use desk::Desk;
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor, winit};
use slint::{CloseRequestResponse, ComponentHandle, PhysicalPosition, PhysicalSize};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

/// Where everything of his is kept.
fn data() -> Result<PathBuf, String> {
    let own = std::env::var_os("BATRIQ_DATA").map(PathBuf::from);
    // the portable copy keeps it beside itself
    let here =
        || std::env::current_exe().ok()?.parent().filter(|d| d.join("portable.txt").exists()).map(|d| d.join("data"));
    if let Some(d) = own.or_else(here) {
        return Ok(d);
    }
    let all = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
    let (was, now) = (all.join(named::FOLDER_WAS), all.join("Batriq"));
    if was.is_dir() && !now.join(named::DB).exists() {
        if !closed(&called(named::CALLED_WAS, &was)) {
            return Err(STILL_OPEN.into());
        }
        named::folder(&was, &now).map_err(|e| e.to_string())?;
    }
    Ok(now)
}
/// One name for one place of data, so that a trial never calls the real app.
fn name_of(data: &std::path::Path) -> String {
    called("Batriq", data)
}
const STILL_OPEN: &str = "Another version of Batriq is still open and saving its work. Wait a minute, then open this one again.\n\nنسخة ثانية من بطريق لسه مفتوحة وتحفظ شغلها. انتظر دقيقة ثم افتح هذه مرة ثانية.";
fn called(what: &str, data: &std::path::Path) -> String {
    let s = data.to_string_lossy().to_lowercase();
    let n = s.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{what}-{n:016x}")
}
/// Which build has the data open.
const BUILD: &str = "open.txt";
fn this_build() -> String {
    let file = std::env::current_exe().and_then(std::fs::metadata);
    let at =
        file.as_ref().ok().and_then(|f| f.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    format!("{} {} {}", batriq_system::update::VERSION, file.map_or(0, |f| f.len()), at.map_or(0, |t| t.as_secs()))
}
/// He opened another build than the one that is open, beside the clock maybe: that one is asked to save and close, and this one goes on.
/// It is never forced. False: it did not close in time.
fn take_over(data: &std::path::Path, build: &str) -> bool {
    let same = std::fs::read_to_string(data.join(BUILD)).is_ok_and(|b| b == build);
    closed(&called(named::CALLED_WAS, data)) && (same || closed(&name_of(data)))
}
/// Asks the one with this name to save and close, and waits for it.
fn closed(name: &str) -> bool {
    if !shell::is_open(name) {
        return true;
    }
    tracing::info!("another build is open, and is asked to save and close");
    shell::ask_to_close(name);
    for _ in 0..200 {
        if !shell::is_open(name) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    tracing::warn!("the other build did not close in time");
    false
}
/// It could not begin at all: said in both languages, since his choice may be what is not readable.
fn cannot(why: &str) {
    tracing::error!("the app did not begin: {why}");
    // a trial that nobody sees says it where it was started, and puts nothing on the owner's screen
    if std::env::var_os("BATRIQ_FAKE").is_some() {
        return eprintln!("the app did not begin: {why}");
    }
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Batriq")
        .set_description(format!(
            "Batriq could not start. Nothing of yours was deleted.\nتعذّر بدء بطريق. لم يُحذف شيء من بياناتك.\n\n{why}"
        ))
        .show();
}
fn icon_png(px: u32) -> &'static [u8] {
    match px {
        16 => include_bytes!("../../assets/batriq/icon-16.png"),
        20 => include_bytes!("../../assets/batriq/icon-20.png"),
        24 => include_bytes!("../../assets/batriq/icon-24.png"),
        32 => include_bytes!("../../assets/batriq/icon-32.png"),
        40 => include_bytes!("../../assets/batriq/icon-40.png"),
        48 => include_bytes!("../../assets/batriq/icon-48.png"),
        _ => include_bytes!("../../assets/batriq/icon-64.png"),
    }
}
fn winit_icon(px: u32) -> Option<winit::window::Icon> {
    let (rgba, w, h) = shell::icon_rgba(icon_png(px))?;
    winit::window::Icon::from_rgba(rgba, w, h).ok()
}
fn slint_icon(px: u32) -> Option<slint::Image> {
    let (rgba, w, h) = shell::icon_rgba(icon_png(px))?;
    let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, w, h);
    Some(slint::Image::from_rgba8(buf))
}
fn select_window() -> Result<(), slint::PlatformError> {
    if std::env::var_os("SLINT_BACKEND").is_none() {
        let (sm, big) = shell::icon_sizes();
        let (small_icon, taskbar_icon) = (winit_icon(sm), winit_icon(big));
        slint::BackendSelector::new()
            .backend_name("winit".into())
            .with_winit_window_attributes_hook(move |a| {
                use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
                a.with_corner_preference(CornerPreference::Round)
                    .with_undecorated_shadow(true)
                    .with_window_icon(small_icon.clone())
                    .with_taskbar_icon(taskbar_icon.clone())
            })
            .select()?;
    }
    Ok(())
}
/// Asks for the code he wrote down, until it opens his records or he closes the window.
fn recovered(data: &std::path::Path) -> Result<bool, slint::PlatformError> {
    let w = batriq_ui::Recover::new()?;
    let done = Rc::new(Cell::new(false));
    let (me, data, ok) = (w.as_weak(), data.to_path_buf(), done.clone());
    w.on_open(move || {
        let Some(w) = me.upgrade() else { return };
        match batriq_runtime::sealed::accept(&data, &w.get_code()) {
            Ok(()) => {
                ok.set(true);
                let _ = w.hide();
            }
            Err(e) => w.set_says(e.into()),
        }
    });
    let nav = w.global::<Nav>();
    let me = w.as_weak();
    nav.on_close(move || drop(me.upgrade().map(|w| w.hide())));
    let me = w.as_weak();
    nav.on_minimize(move || {
        if let Some(w) = me.upgrade() {
            w.window().set_minimized(true);
        }
    });
    w.run()?;
    Ok(done.get())
}
/// The window where he left it.
fn place(app: &App, desk: &Desk) {
    let p = desk.prefs.get("place");
    if p.is_null() {
        return;
    }
    let nav = app.global::<Nav>();
    nav.set_side(p.at("side") != false);
    nav.set_panel(p.at("panel") != false);
    let wide = |k: &str, least: f64, most: f64| p.at(k).as_f64().map(|n| n.clamp(least, most) as f32);
    if let Some(n) = wide("side_width", 224.0, 360.0) {
        nav.set_side_width(n);
    }
    if let Some(n) = wide("panel_width", 320.0, 560.0) {
        nav.set_panel_width(n);
    }
    let (x, y, w, h) = (p.n("x") as i32, p.n("y") as i32, p.n("w") as u32, p.n("h") as u32);
    if w < 400 || h < 300 {
        return;
    }
    let win = app.window();
    win.set_size(PhysicalSize::new(w, h));
    win.set_position(PhysicalPosition::new(x, y));
    if p.b("full") {
        win.set_maximized(true);
        nav.set_full(true);
    }
}
/// A window whose bar is on no screen any more, because that screen was taken away, comes back to one.
pub fn reach(w: &winit::window::Window) {
    let Ok(at) = w.outer_position() else { return };
    let wide = w.outer_size().width as i32;
    let seen = w.available_monitors().any(|m| {
        let (m, s) = (m.position(), m.size());
        at.x + 80 < m.x + s.width as i32
            && at.x + wide - 80 > m.x
            && at.y >= m.y - 10
            && at.y + 60 < m.y + s.height as i32
    });
    if !seen && let Some(m) = w.primary_monitor().or_else(|| w.available_monitors().next()) {
        let m = m.position();
        w.set_outer_position(winit::dpi::PhysicalPosition::new(m.x + 60, m.y + 40));
    }
}
fn listen(app: &App, desk: &Desk) {
    let nav = app.global::<Nav>();
    let me = desk.clone();
    let w = app.as_weak();
    nav.on_go(move |p| {
        me.goto(&p);
        // the name of the page he is on takes him back to its top
        if let Some(a) = w.upgrade() {
            a.invoke_page_top();
        }
    });
    let me = desk.clone();
    nav.on_open(move |id| me.open_room(&id));
    let me = desk.clone();
    nav.on_back(move || me.back());
    let w = app.as_weak();
    nav.on_fill(move |on| {
        if let Some(a) = w.upgrade() {
            a.window().set_fullscreen(on);
            a.global::<Nav>().set_screen(on);
        }
    });
    let w = app.as_weak();
    nav.on_minimize(move || {
        if let Some(a) = w.upgrade() {
            a.window().set_minimized(true);
        }
    });
    let w = app.as_weak();
    nav.on_zoom(move || {
        if let Some(a) = w.upgrade() {
            // out of the whole screen first, then its own size
            if a.window().is_fullscreen() {
                a.window().set_fullscreen(false);
                a.global::<Nav>().set_screen(false);
                return;
            }
            let on = !a.window().is_maximized();
            a.window().set_maximized(on);
            a.global::<Nav>().set_full(on);
        }
    });

    hands(&app.global::<Side>(), &app.global::<Hand>(), desk);
    ways(&nav, desk);
    let me = desk.clone();
    nav.on_take_key(move |text, ctrl, shift, alt| {
        let key = keys::said(&text, ctrl, shift, alt);
        // Ctrl alone on its way to the whole key is not an answer yet
        if !key.is_empty() || !text.chars().any(|c| c.is_control() || ('\u{F700}'..'\u{F800}').contains(&c)) {
            me.act(&rows::cmd(&["key-take", &key]));
        }
    });

    let d = app.global::<Data>();
    let me = desk.clone();
    d.on_send(move |text, ask, fresh| {
        let (desk, text) = (me.clone(), text.to_string());
        me.perform(async move {
            // sending while speaking sends everything that was said
            let text = if desk.listening() {
                desk.hush().await;
                desk.kept().text(&if fresh { pages::home::IDEA.to_string() } else { frame::box_key(&desk.ui().room) })
            } else {
                text
            };
            desk.send(text, ask, fresh).await
        });
    });
    let me = desk.clone();
    d.on_speak(move || {
        let desk = me.clone();
        let fresh = me.ui().path.first().is_none_or(|p| p == "start");
        me.perform(async move { desk.listen(fresh).await });
    });
    let me = desk.clone();
    d.on_attach(move |fresh| {
        let desk = me.clone();
        me.perform(async move { desk.attach(fresh).await });
    });
    let me = desk.clone();
    d.on_unattach(move |fresh| {
        if fresh {
            me.ui().start.file = None;
        } else {
            me.ui().image = None;
        }
        me.paint();
    });
    let me = desk.clone();
    d.on_pick_folder(move || {
        let desk = me.clone();
        me.perform(async move { desk.pick_folder().await });
    });
    let me = desk.clone();
    d.on_typed(move |text, cursor, fresh| {
        let key = if fresh { pages::home::IDEA.to_string() } else { frame::box_key(&me.ui().room) };
        me.typed(&key, &text);
        me.assist(&text, usize::try_from(cursor).unwrap_or(0), fresh);
    });
    let (me, w) = (desk.clone(), app.as_weak());
    d.on_choose(move |i, fresh| {
        let Some((text, a, b)) = me.picked(usize::try_from(i).unwrap_or(0)) else { return me.leave_choices() };
        let key = if fresh { pages::home::IDEA.to_string() } else { frame::box_key(&me.ui().room) };
        me.typed(&key, &text);
        if let Some(app) = w.upgrade() {
            app.invoke_put(text.into(), a as i32, b as i32);
        }
    });
    let me = desk.clone();
    d.on_leave_choices(move || me.leave_choices());
    let me = desk.clone();
    d.on_take_picture(move |fresh| {
        let Some(b) = Desk::copied_picture() else { return false };
        let desk = me.clone();
        me.perform(async move { desk.take_picture(b, true, fresh).await });
        true
    });
    let me = desk.clone();
    d.on_paste_outside(move || {
        let desk = me.clone();
        me.perform(async move { desk.paste_outside().await });
    });
    let me = desk.clone();
    d.on_moved(move || me.moved());
    let (me, w) = (desk.clone(), app.as_weak());
    d.on_look(move |text| {
        if let Some(a) = w.upgrade() {
            let l = me.ctx(|c| frame::hits(c, &text));
            a.global::<Data>().set_hits(slint::ModelRc::from(Rc::new(slint::VecModel::from(l))));
        }
    });
}
/// What is pressed, written and read from right to left, in any window of the app.
pub fn hands(side: &Side, hand: &Hand, desk: &Desk) {
    side.on_matches(|label, query| label.to_lowercase().contains(&query.trim().to_lowercase()));
    side.on_blank(|text| text.trim().is_empty());
    side.on_right(|text, window| md::from_right(&text, window));
    let me = desk.clone();
    hand.on_act(move |id| me.act(&id));
    let me = desk.clone();
    hand.on_link(move |url| {
        if let Err(e) = shell::web(&url) {
            me.say(e.to_string(), true);
        }
    });
    let me = desk.clone();
    hand.on_typed(move |k, t| me.typed(&k, &t));
    let me = desk.clone();
    hand.on_pointed(move |id, x, y| me.pointed(&id, x, y));
}
/// What a press of keys means, by his own choice.
pub fn ways(nav: &Nav, desk: &Desk) {
    let me = desk.clone();
    nav.on_way(move |text, ctrl, shift, alt| {
        let key = keys::said(&text, ctrl, shift, alt);
        if key.is_empty() {
            return "".into();
        }
        keys::way_of(&me.prefs.get(desk::KEYS), &key).map_or("", |w| w.id).into()
    });
}
/// What the window itself tells: files dropped on it, and whether he looks at it.
fn outside(app: &App, desk: &Desk) {
    let me = desk.clone();
    app.window().on_winit_window_event(move |w, e| {
        match e {
            WindowEvent::Focused(on) => {
                me.focused.store(*on, Relaxed);
                if *on {
                    me.moved();
                }
            }
            WindowEvent::CursorMoved { .. } | WindowEvent::MouseInput { .. } => me.moved(),
            WindowEvent::DroppedFile(f) => {
                let (desk, f) = (me.clone(), f.clone());
                me.perform(async move { desk.dropped(f).await });
            }
            WindowEvent::Resized(_) => {
                // Windows may fill the screen with it by itself, with its own keys
                let (on, all) = (w.is_maximized(), w.is_fullscreen());
                me.with_app(move |a| {
                    a.global::<Nav>().set_full(on);
                    a.global::<Nav>().set_screen(all);
                });
            }
            _ => {}
        }
        EventResult::Propagate
    });
}
/// Closing the window leaves the work going on beside the clock, unless he chose otherwise.
fn close(app: &App, desk: &Desk) {
    let leave = {
        let (me, w) = (desk.clone(), app.as_weak());
        move || {
            let Some(a) = w.upgrade() else { return };
            me.keep_place(&a);
            if desk::TRAY.with_borrow(Option::is_some) && me.prefs.on("keep-open", true) {
                let _ = a.hide();
                me.hide_beside();
                me.focused.store(false, Relaxed);
                if !me.prefs.on("told-tray", false) {
                    me.prefs.set("told-tray", serde_json::json!(true));
                    let text = me.t(
                        "It is still open beside the clock, and the work goes on.",
                        "ما زال مفتوحاً بجانب الساعة، والشغل يكمل.",
                    );
                    let again = me.clone();
                    let _ = shell::notify("Batriq", &text, move || again.front());
                }
            } else {
                me.quit();
            }
        }
    };
    app.global::<Nav>().on_close(leave.clone());
    app.window().on_close_requested(move || {
        leave();
        CloseRequestResponse::KeepWindowShown
    });
}
fn beside_the_clock(desk: &Desk) -> Option<Tray> {
    let t = Tray::new().inspect_err(|e| tracing::warn!("no place beside the clock: {e}")).ok()?;
    let (sm, _) = shell::icon_sizes();
    if let Some(icon) = slint_icon(sm) {
        t.set_tray_icon(icon);
    }
    t.set_open_name(desk.t("Open Batriq", "افتح بطريق").into());
    t.set_quit_name(desk.t("Quit", "اقفل التطبيق").into());
    t.set_stop_name(desk.t("Stop everything", "أوقف الكل").into());
    let me = desk.clone();
    t.on_stop(move || {
        me.act("stop-all");
        me.front();
    });
    let me = desk.clone();
    t.on_open(move || me.front());
    let me = desk.clone();
    t.on_quit(move || me.quit());
    Some(t)
}

fn start() -> Result<(), String> {
    LazyLock::force(&desk::BEGUN);
    let data = data()?;
    let _ = code::DATA.set(data.clone());
    // the setup asks this before it puts a newer one in its place
    if std::env::args().any(|a| a == "--close") {
        shell::ask_to_close(&name_of(&std::path::absolute(&data).unwrap_or(data)));
        return Ok(());
    }
    std::fs::create_dir_all(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    let data = std::path::absolute(&data).unwrap_or(data);
    // another editor asks for a file of his
    code::call::leave(&data, &std::env::args().collect::<Vec<_>>());
    log::begin(&data.join("logs"));
    // only one of them may write there
    let build = this_build();
    if !take_over(&data, &build) {
        let _ = shell::first(&name_of(&data));
        return Err(STILL_OPEN.into());
    }
    let Some(first) = shell::first(&name_of(&data)).map_err(|e| e.to_string())? else { return Ok(()) };
    named::records(&data).map_err(|e| e.to_string())?;
    // he said it and the app could not finish it then
    if let Some(left) = privacy::erase(&data).filter(|l| !l.is_empty()) {
        return Err(format!(
            "Some of your data could not be deleted, because another program holds it. Close it, then open Batriq again.\nلم نقدر نحذف كل بياناتك، لأن برنامجاً آخر يستخدمها. اقفله ثم افتح بطريق مرة ثانية.\n\n{}",
            left.join("\n")
        ));
    }
    let _ = std::fs::write(data.join(BUILD), &build);
    tracing::info!("Batriq {} begins", batriq_system::update::VERSION);
    let run = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("work")
        .build()
        .map_err(|e| e.to_string())?;
    let setup = || -> Result<Setup, String> {
        let web = Web::new().map_err(|e| e.to_string())?;
        let mut setup = Setup::new(data.clone(), Arc::new(Computer { web }));
        setup.seed = Some(batriq_core::pack::Files::Packed(actions::CAME_WITH, "seed/"));
        setup.back = std::env::args().any(|a| a == "--back");
        Ok(setup)
    };
    select_window().map_err(|e| e.to_string())?;
    let (engine, opened) = {
        let _in = run.enter();
        match Engine::start(setup()?) {
            Err(batriq_storage::StoreError::Locked) => {
                if !recovered(&data).map_err(|e| e.to_string())? {
                    return Ok(());
                }
                Engine::start(setup()?)
            }
            r => r,
        }
        .map_err(|e| e.to_string())?
    };
    let prefs = prefs::Prefs::open(&data);
    let lock = privacy::Lock::open(&data);

    // the way for the browser's extension
    let host = std::env::current_exe().ok().map(|p| p.with_file_name("BatriqLink.exe"));
    if let Err(e) = engine.listen(batriq_bridge::pipe(), host) {
        tracing::error!("the extension cannot reach the app: {e}");
    }

    let app = App::new().map_err(|e| e.to_string())?;
    let desk = Desk::new(&app, engine, run.handle().clone(), prefs, lock, Web::new().ok());
    listen(&app, &desk);
    outside(&app, &desk);
    desk.phone_at_start();
    desk::TRAY.with(|t| *t.borrow_mut() = beside_the_clock(&desk));
    close(&app, &desk);
    let me = desk.clone();
    let end = desk.clone();
    let called = first
        .when_called(
            move || {
                me.front();
                code::call::take(&me);
            },
            move || end.quit(),
        )
        .map_err(|e| e.to_string())?;
    if let Opened::Restored(copy) = &opened {
        let l = desk.lang();
        let s = match l {
            Lang::En => format!(
                "The database was damaged. Batriq opened the last good copy, {copy}. The damaged one is kept beside it."
            ),
            Lang::Ar => {
                format!("قاعدة البيانات كانت تالفة. فتح بطريق آخر نسخة سليمة، {copy}، والتالفة باقية بجانبها.")
            }
        };
        desk.say(s, true);
    }
    if let Some(s) = pages::health::hurt_words(desk.lang(), &desk.engine().hurt()) {
        desk.say(s, true);
    }
    if let Some(w) = update::opened(&data) {
        desk.say(update::went_words(desk.lang(), &w).0, w.how == "failed");
    }
    desk.first_page();
    code::call::take(&desk);
    app.show().map_err(|e| e.to_string())?;
    desk::OPENED.store(desk::BEGUN.elapsed().as_millis() as u64, Relaxed);
    place(&app, &desk);
    desk.apart_again();
    // the window of Windows is there only once the loop runs
    let (w, me, known) = (app.as_weak(), desk.clone(), Cell::new(false));
    let find = slint::Timer::default();
    // in a trial that presses everything, a window that stood still is written down with how long
    let beat = std::cell::Cell::new(std::time::Instant::now());
    find.start(slint::TimerMode::Repeated, Duration::from_millis(100), move || {
        let still = beat.replace(std::time::Instant::now()).elapsed();
        if still > Duration::from_millis(1200) {
            batriq_system::programs::stays_in(&format!("STOOD STILL {} ms", still.as_millis()));
        }
        if known.get() {
            return;
        }
        let Some(a) = w.upgrade() else { return };
        let handle = a.window().with_winit_window(|w| {
            reach(w);
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            match w.window_handle().ok()?.as_raw() {
                RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
                _ => None,
            }
        });
        if let Some(h) = handle {
            known.set(true);
            if let Some(h) = h {
                me.window.store(h as i64, Relaxed);
            }
        }
    });
    desk.paint();
    // it is drawn and his records are read: whoever waits for this one may go
    let kept = data.clone();
    slint::Timer::single_shot(Duration::from_millis(400), move || update::say_open(&kept));
    slint::run_event_loop_until_quit().map_err(|e| e.to_string())?;
    desk::TRAY.with(|t| drop(t.borrow_mut().take()));
    let saved = run.block_on(desk.close());
    if !saved {
        tracing::error!("the last changes were not saved");
        cannot(&desk.t("The last changes could not be saved.", "لم تُحفظ آخر التغييرات."));
    }
    run.shutdown_timeout(Duration::from_secs(3));
    tracing::info!("Batriq ends");
    drop((app, desk));
    if let Some(p) = update::planned() {
        if !saved {
            // what is not saved does not go through a change
            let _ = std::fs::remove_dir_all(&p.new);
            return Ok(());
        }
        let copied = batriq_storage::copy_closed(&p.db, &p.now);
        // the new one takes the name and the way of the extension
        called.leave();
        if let Err(e) = copied {
            tracing::error!("the records could not be copied: {e}");
            let _ = std::fs::remove_dir_all(&p.new);
            return Err("Your records could not be copied before the update, so nothing was changed. Open Batriq again.\n\nما قدرنا ننسخ سجلاتك قبل التحديث، فما تغيّر شيء. افتح بطريق من جديد.".into());
        }
        batriq_system::update::change(&p);
        return Ok(());
    }
    if let Some(left) = privacy::erase(&data) {
        tracing::info!("everything of his was taken away as he asked; still held: {left:?}");
    }
    Ok(())
}
fn main() {
    if let Err(e) = start() {
        cannot(&e);
        std::process::exit(1);
    }
}
