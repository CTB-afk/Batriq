//! Pictures of a page: read from the disk away from the screen, made as small as they are shown, and kept while they are the same file.
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Default)]
pub struct Picture {
    pub image: Image,
    /// Its width by its height.
    pub ratio: f32,
}
const MOST: usize = 80;
/// By file and width: when the file was written, and its picture once it is read.
type Kept = HashMap<(PathBuf, u32), (Option<SystemTime>, Option<Picture>)>;
thread_local! {
    static KEPT: RefCell<Kept> = RefCell::default();
    static TOLD: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}
/// Who draws the page again when a picture has arrived.
pub fn when_arrived(f: impl Fn() + 'static) {
    TOLD.with(|t| *t.borrow_mut() = Some(Box::new(f)));
}
/// The picture, no wider than `most`, or an empty place until it is read. Shown much smaller than it is, it would look rough.
pub fn of(file: &Path, most: u32) -> Picture {
    let at = std::fs::metadata(file).and_then(|m| m.modified()).ok();
    let known = KEPT.with(|k| k.borrow().get(&(file.to_path_buf(), most)).filter(|x| x.0 == at).cloned());
    if let Some((_, p)) = known {
        return p.unwrap_or(Picture { ratio: 1.6, ..Picture::default() });
    }
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        if k.len() > MOST {
            k.clear();
        }
        k.insert((file.into(), most), (at, None));
    });
    let file = file.to_path_buf();
    std::thread::spawn(move || {
        let read = read(&file, most);
        let _ = slint::invoke_from_event_loop(move || {
            let Some((buffer, ratio)) = read else { return };
            KEPT.with(|k| {
                k.borrow_mut().insert((file, most), (at, Some(Picture { image: Image::from_rgba8(buffer), ratio })))
            });
            TOLD.with(|t| t.borrow().iter().for_each(|f| f()));
        });
    });
    Picture { ratio: 1.6, ..Picture::default() }
}
fn read(file: &Path, most: u32) -> Option<(SharedPixelBuffer<Rgba8Pixel>, f32)> {
    let p = batriq_system::picture::small(file, most)
        .inspect_err(|e| tracing::warn!("a picture was not read: {e}"))
        .ok()?;
    let ratio = p.width as f32 / p.height.max(1) as f32;
    Some((SharedPixelBuffer::clone_from_slice(&p.pixels, p.width, p.height), ratio))
}
