//! Makes a picture exactly the size that was asked for, or only a PNG when no size was: scaled to cover it, the overflow cut evenly from the sides,
//! saved as PNG with its transparency.
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, Limits};
use std::io::Cursor;

pub fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    let n = |at: usize| Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?));
    (n(0)? == 0x8950_4e47).then(|| Some((n(16)?, n(20)?)))?
}
/// How big a picture is, read from its beginning only.
pub fn size_of(file: &std::path::Path) -> Option<(u32, u32)> {
    ImageReader::open(file).ok()?.with_guessed_format().ok()?.into_dimensions().ok()
}
/// The picture, and how much it was enlarged when it was.
pub fn fit(bytes: Vec<u8>, size: Option<(u32, u32)>) -> Result<(Vec<u8>, f64), String> {
    let now = png_size(&bytes);
    if now.is_some() && size.is_none_or(|s| Some(s) == now) {
        return Ok((bytes, 1.0));
    }
    let bad = |e: image::ImageError| e.to_string();
    let mut r = ImageReader::new(Cursor::new(&bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut limits = Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(16_384), Some(16_384));
    r.limits(limits);
    let i = r.decode().map_err(bad)?;
    let (was, (w, h)) = ((i.width(), i.height()), size.unwrap_or((i.width(), i.height())));
    let k = (f64::from(w) / f64::from(was.0)).max(f64::from(h) / f64::from(was.1));
    let i: DynamicImage = if was == (w, h) { i } else { i.resize_to_fill(w, h, FilterType::Lanczos3) };
    let mut out = Cursor::new(vec![]);
    i.write_to(&mut out, ImageFormat::Png).map_err(bad)?;
    let out = out.into_inner();
    if png_size(&out) == Some((w, h)) { Ok((out, k)) } else { Err("not resized".into()) }
}

/// A picture as the screen draws it: red, green, blue and how solid, one byte each.
pub struct Small {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}
impl Small {
    /// Half as wide and as tall, each point the middle of four.
    pub fn half(&self) -> Small {
        let (w, h) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let at = |x: u32, y: u32, c: usize| {
            u32::from(self.pixels[((y.min(self.height - 1) * self.width + x.min(self.width - 1)) * 4) as usize + c])
        };
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                for c in 0..4 {
                    pixels.push(
                        ((at(2 * x, 2 * y, c)
                            + at(2 * x + 1, 2 * y, c)
                            + at(2 * x, 2 * y + 1, c)
                            + at(2 * x + 1, 2 * y + 1, c)
                            + 2)
                            / 4) as u8,
                    );
                }
            }
        }
        Small { width: w, height: h, pixels }
    }
}
/// Reads a file, no wider than `most`.
pub fn small(file: &std::path::Path, most: u32) -> Result<Small, String> {
    let mut r = ImageReader::open(file).and_then(ImageReader::with_guessed_format).map_err(|e| e.to_string())?;
    let mut limits = Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(16_384), Some(32_768));
    r.limits(limits);
    let i = r.decode().map_err(|e| e.to_string())?;
    let i = if i.width() > most { i.resize(most, u32::MAX, FilterType::Triangle) } else { i };
    let i = i.into_rgba8();
    Ok(Small { width: i.width(), height: i.height(), pixels: i.into_raw() })
}
/// Pixels as they were copied, as a PNG.
pub fn png(width: u32, height: u32, pixels: Vec<u8>) -> Result<Vec<u8>, String> {
    let i = image::RgbaImage::from_raw(width, height, pixels).ok_or("the picture is not whole")?;
    let mut out = Cursor::new(vec![]);
    i.write_to(&mut out, ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}
/// Any picture as its pixels, to be copied.
pub fn pixels(file: &std::path::Path) -> Result<Small, String> {
    small(file, 16_384)
}
/// The part of a page's picture around one thing, with a red frame on that thing. `at`: left, top, width and height by a page `wide` across.
pub fn around(file: &std::path::Path, at: [f64; 4], wide: f64) -> Result<Vec<u8>, String> {
    let all = small(file, 16_384)?;
    let k = f64::from(all.width) / wide.max(1.0);
    let i = image::RgbaImage::from_raw(all.width, all.height, all.pixels).ok_or("the picture is not whole")?;
    let (w, h) = (f64::from(all.width), f64::from(all.height));
    let [l, t, r, b] = [at[0] * k, at[1] * k, (at[0] + at[2]) * k, (at[1] + at[3]) * k];
    let room = 60.0 * k;
    let (x0, y0) = ((l - room).clamp(0.0, w - 1.0), (t - room).clamp(0.0, h - 1.0));
    let (x1, y1) = ((r + room).clamp(x0 + 1.0, w), (b + room).clamp(y0 + 1.0, h).min(y0 + 1600.0));
    let (cw, ch) = ((x1 - x0).floor().max(1.0) as u32, (y1 - y0).floor().max(1.0) as u32);
    let mut c = image::imageops::crop_imm(&i, x0 as u32, y0 as u32, cw, ch).to_image();
    let red = image::Rgba([0xe0, 0x24, 0x1b, 0xff]);
    let thick = (4.0 * k).max(2.0);
    let (fl, ft, fr, fb) = (l - x0, t - y0, r - x0, b - y0);
    for (x, y, p) in c.enumerate_pixels_mut() {
        let (x, y) = (f64::from(x), f64::from(y));
        let out = x >= fl - thick && x < fr + thick && y >= ft - thick && y < fb + thick;
        let inside = x >= fl && x < fr && y >= ft && y < fb;
        if out && !inside {
            *p = red;
        }
    }
    let c = DynamicImage::from(c);
    let c = if c.width() > 1200 { c.resize(1200, u32::MAX, FilterType::Triangle) } else { c };
    let c = c.into_rgba8();
    png(c.width(), c.height(), c.into_raw())
}

/// How two pictures of the same page differ.
pub struct Differ {
    /// Of the newer one, from 0 to 1.
    pub share: f64,
    /// How many places of it.
    pub places: usize,
    /// The newer one with a red frame around each place that changed.
    pub picture: Vec<u8>,
}
/// Compared in small squares, so that the noise of a saved picture is not a change. What the longer one has more is a change.
pub fn differ(old: &std::path::Path, new: &std::path::Path) -> Result<Differ, String> {
    const SIDE: u32 = 8;
    const NOISE: u32 = 9;
    let (a, b) = (small(old, 700)?, small(new, 700)?);
    let (cols, rows) = (b.width.div_ceil(SIDE), b.height.div_ceil(SIDE));
    let at = |p: &Small, x: u32, y: u32| ((y * p.width + x) * 4) as usize;
    let mut on = vec![false; (cols * rows) as usize];
    for y in 0..rows {
        for x in 0..cols {
            let (mut sum, mut n, mut out) = (0u32, 0u32, false);
            for py in y * SIDE..((y + 1) * SIDE).min(b.height) {
                for px in x * SIDE..((x + 1) * SIDE).min(b.width) {
                    if py >= a.height || px >= a.width {
                        out = true;
                        continue;
                    }
                    let (i, j) = (at(&a, px, py), at(&b, px, py));
                    sum += (0..3).map(|c| u32::from(a.pixels[i + c].abs_diff(b.pixels[j + c]))).sum::<u32>();
                    n += 3;
                }
            }
            on[(y * cols + x) as usize] = out || sum > NOISE * n;
        }
    }
    let changed = on.iter().filter(|x| **x).count();
    let less = f64::from(a.height.saturating_sub(b.height)) / f64::from(a.height.max(1));
    let share = (changed as f64 / on.len().max(1) as f64).max(less);
    // squares that are near each other are one place
    let mut left = on;
    let mut boxes: Vec<[u32; 4]> = vec![];
    for i in 0..left.len() {
        if !left[i] {
            continue;
        }
        left[i] = false;
        let (mut todo, mut f) = (vec![i as u32], [cols, rows, 0, 0]);
        while let Some(k) = todo.pop() {
            let (x, y) = (k % cols, k / cols);
            f = [f[0].min(x), f[1].min(y), f[2].max(x + 1), f[3].max(y + 1)];
            for ny in y.saturating_sub(3)..(y + 4).min(rows) {
                for nx in x.saturating_sub(3)..(x + 4).min(cols) {
                    let k = (ny * cols + nx) as usize;
                    if std::mem::take(&mut left[k]) {
                        todo.push(k as u32);
                    }
                }
            }
        }
        boxes.push(f);
    }
    let mut p = image::RgbaImage::from_raw(b.width, b.height, b.pixels).ok_or("the picture is not whole")?;
    let places = boxes.len();
    for f in boxes {
        let (x0, y0) = ((f[0] * SIDE).saturating_sub(3), (f[1] * SIDE).saturating_sub(3));
        let (x1, y1) = ((f[2] * SIDE + 3).min(b.width), (f[3] * SIDE + 3).min(b.height));
        for y in y0..y1 {
            for x in x0..x1 {
                if x < x0 + 3 || y < y0 + 3 || x + 3 >= x1 || y + 3 >= y1 {
                    p.put_pixel(x, y, image::Rgba([0xe0, 0x24, 0x1b, 0xff]));
                }
            }
        }
    }
    Ok(Differ { share, places, picture: png(p.width(), p.height(), p.into_raw())? })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_of_it_is_the_middle_of_each_four() {
        let p = Small {
            width: 3,
            height: 2,
            pixels: [[0u8, 0, 0, 255], [100, 0, 0, 255], [9, 9, 9, 9], [0, 0, 0, 255], [100, 0, 0, 255], [9, 9, 9, 9]]
                .concat(),
        };
        let h = p.half();
        assert_eq!((h.width, h.height, h.pixels), (1, 1, vec![50, 0, 0, 255]));
        assert_eq!(Small { width: 1, height: 1, pixels: vec![7, 7, 7, 7] }.half().pixels, [7, 7, 7, 7]);
    }
    #[test]
    fn a_place_is_framed_and_cut_out() {
        let file = std::env::temp_dir().join(format!("batriq-around-{}.png", std::process::id()));
        let page = png(800, 4000, vec![255; 800 * 4000 * 4]).expect("a picture");
        std::fs::write(&file, page).expect("written");
        // the page was 400 wide, so each of its points is two here
        let cut = around(&file, [100.0, 1000.0, 50.0, 20.0], 400.0).expect("cut");
        let _ = std::fs::remove_file(&file);
        assert_eq!(png_size(&cut), Some((340, 280)));
        let i = image::load_from_memory(&cut).expect("read").into_rgba8();
        assert_eq!(i.get_pixel(118, 150).0, [0xe0, 0x24, 0x1b, 0xff]);
        assert_eq!(i.get_pixel(150, 140).0, [255; 4]);
        assert_eq!(i.get_pixel(5, 5).0, [255; 4]);
    }
    #[test]
    fn only_what_changed_is_framed() {
        let dir = std::env::temp_dir();
        let name = |n: &str| dir.join(format!("batriq-differ-{n}-{}.png", std::process::id()));
        let page = |box_at: Option<u32>, tall: u32| {
            let mut i = image::RgbaImage::from_pixel(400, tall, image::Rgba([250, 250, 250, 255]));
            for (x, y) in
                box_at.into_iter().flat_map(|at| (0..40).flat_map(move |y| (0..80).map(move |x| (at + x, 100 + y))))
            {
                i.put_pixel(x, y, image::Rgba([20, 90, 200, 255]));
            }
            png(i.width(), i.height(), i.into_raw()).expect("a picture")
        };
        std::fs::write(name("a"), page(None, 800)).expect("written");
        std::fs::write(name("b"), page(Some(104), 800)).expect("written");
        std::fs::write(name("c"), page(None, 1000)).expect("written");
        let same = differ(&name("a"), &name("a")).expect("compared");
        let moved = differ(&name("a"), &name("b")).expect("compared");
        let longer = differ(&name("a"), &name("c")).expect("compared");
        let shorter = differ(&name("c"), &name("a")).expect("compared");
        for n in ["a", "b", "c"] {
            let _ = std::fs::remove_file(name(n));
        }
        assert!(same.share == 0.0, "{}", same.share);
        assert!((moved.share - 0.01).abs() < 0.004, "{}", moved.share);
        assert!((longer.share - 0.2).abs() < 0.02 && (shorter.share - 0.2).abs() < 0.02);
        let i = image::load_from_memory(&moved.picture).expect("read").into_rgba8();
        assert_eq!(i.get_pixel(102, 98).0, [0xe0, 0x24, 0x1b, 0xff]);
        assert_eq!(i.get_pixel(300, 400).0, [250, 250, 250, 255]);
    }
}
