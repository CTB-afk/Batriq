//! What is copied and pasted. A trial has a clipboard of its own, so that his is never read or written over.
use batriq_system::programs::stays_in;
use std::sync::{Mutex, PoisonError};

static OF_TRIAL: Mutex<String> = Mutex::new(String::new());

pub fn text() -> Option<String> {
    if stays_in("paste") {
        return Some(OF_TRIAL.lock().unwrap_or_else(PoisonError::into_inner).clone()).filter(|t| !t.is_empty());
    }
    arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok()
}
pub fn set(text: &str) -> Result<(), String> {
    if stays_in("copy") {
        *OF_TRIAL.lock().unwrap_or_else(PoisonError::into_inner) = text.into();
        return Ok(());
    }
    arboard::Clipboard::new().and_then(|mut c| c.set_text(text)).map_err(|e| e.to_string())
}
pub fn set_picture(width: u32, height: u32, pixels: Vec<u8>) -> Result<(), String> {
    if stays_in("copy a picture") {
        return Ok(());
    }
    let i = arboard::ImageData { width: width as usize, height: height as usize, bytes: pixels.into() };
    arboard::Clipboard::new().and_then(|mut c| c.set_image(i)).map_err(|e| e.to_string())
}
/// The clipboard itself, for a picture or a file in it.
pub fn whole() -> Option<arboard::Clipboard> {
    if stays_in("paste a picture") { None } else { arboard::Clipboard::new().ok() }
}
