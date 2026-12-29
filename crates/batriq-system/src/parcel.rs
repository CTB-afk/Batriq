//! A project in one file, to carry to another computer or another account of Windows, and out of it again.
//! A file that holds a key does not go in, and nothing is written outside the folder it is opened in.
use batriq_core::secrets::find;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;

/// What the project is, beside its files.
const PAPER: &str = "batriq-project.json";
const FILES: &str = "files/";
/// A larger one is not a project carried by hand.
const MOST: u64 = 2_000_000_000;
const MANY: usize = 20_000;
/// A text above this is not looked through for keys, so it does not go either.
const LOOKED: usize = 4_000_000;

fn bad(e: impl std::fmt::Display) -> String {
    format!("ما انكتب ملف المشروع: {e}")
}
fn closed(e: impl std::fmt::Display) -> String {
    format!("ما انفتح ملف المشروع: {e}")
}
/// Does this file hold a key? What cannot be read as words has none that can be seen.
fn keyed(b: &[u8]) -> bool {
    match std::str::from_utf8(b) {
        Ok(t) => b.len() > LOOKED || !find(t).is_empty(),
        Err(_) => false,
    }
}
/// Writes the project in one file. Gives back how many files went in, and the names of those left out because of a key.
pub fn write(root: &Path, files: &[String], paper: &str, to: &Path) -> Result<(usize, Vec<String>), String> {
    let half = to.with_extension("part");
    let made = (|| {
        let mut z = zip::ZipWriter::new(File::create(&half).map_err(bad)?);
        let how = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
        z.start_file(PAPER, how).map_err(bad)?;
        z.write_all(paper.as_bytes()).map_err(bad)?;
        let (mut n, mut whole, mut left) = (0, 0, vec![]);
        for f in files {
            let b = fs::read(root.join(f)).map_err(bad)?;
            if keyed(&b) {
                left.push(f.clone());
                continue;
            }
            whole += b.len() as u64;
            if whole > MOST {
                return Err("المشروع أكبر من 2 غيغابايت. انسخ مجلده بنفسك.".into());
            }
            z.start_file(format!("{FILES}{f}"), how).map_err(bad)?;
            z.write_all(&b).map_err(bad)?;
            n += 1;
        }
        z.finish().map_err(bad)?.sync_all().map_err(bad)?;
        fs::rename(&half, to).map_err(bad)?;
        Ok((n, left))
    })();
    if made.is_err() {
        let _ = fs::remove_file(&half);
    }
    made
}
fn open(file: &Path) -> Result<zip::ZipArchive<File>, String> {
    zip::ZipArchive::new(File::open(file).map_err(closed)?).map_err(closed)
}
/// What it says about itself. Nothing is written.
pub fn paper(file: &Path) -> Result<String, String> {
    let mut z = open(file)?;
    let f = z.by_name(PAPER).map_err(|_| "هذا الملف ليس مشروعاً محفوظاً من بطريق.".to_string())?;
    let mut s = String::new();
    f.take(5_000_000).read_to_string(&mut s).map_err(closed)?;
    Ok(s)
}
/// Its files, into a folder that is not there yet. When one of them cannot be written, none stays.
pub fn open_into(file: &Path, to: &Path) -> Result<usize, String> {
    if to.exists() {
        return Err("فيه مجلد بهذا الاسم. اختر مكاناً ثانياً.".into());
    }
    let mut z = open(file)?;
    if z.len() > MANY {
        return Err(closed("فيه ملفات أكثر من اللازم"));
    }
    fs::create_dir_all(to).map_err(closed)?;
    let made = (|| {
        let (mut n, mut whole) = (0, 0);
        for i in 0..z.len() {
            let f = z.by_index(i).map_err(closed)?;
            let name = f.enclosed_name().ok_or_else(|| closed("اسم ملف يخرج عن المجلد"))?;
            let Ok(rel) = name.strip_prefix(FILES) else { continue };
            if f.is_dir() || rel.as_os_str().is_empty() {
                continue;
            }
            let at = to.join(rel);
            fs::create_dir_all(at.parent().unwrap_or(to)).map_err(closed)?;
            // what it says of its own size is not believed
            let mut out = File::create_new(&at).map_err(closed)?;
            whole += std::io::copy(&mut f.take(MOST - whole + 1), &mut out).map_err(closed)?;
            if whole > MOST {
                return Err(closed("أكبر من 2 غيغابايت"));
            }
            n += 1;
        }
        Ok(n)
    })();
    if made.is_err() {
        // this folder was made a moment ago, by this
        let _ = fs::remove_dir_all(to);
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_project_goes_out_and_comes_in_without_its_keys() {
        let d = std::env::temp_dir().join(format!("batriq-parcel-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("a/صور")).unwrap();
        fs::write(d.join("a/index.html"), "<h1>مقهى</h1>").unwrap();
        fs::write(d.join("a/صور/1.png"), [0u8, 159, 146, 150]).unwrap();
        // made up, and put together here so that it stands nowhere whole
        fs::write(
            d.join("a/config.js"),
            format!("const k = \"{}{}\";", "ghp_", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8"),
        )
        .unwrap();
        let files: Vec<String> = ["index.html", "صور/1.png", "config.js"].map(String::from).into();
        let to = d.join("p.zip");
        let (n, left) = write(&d.join("a"), &files, "{\"x\":1}", &to).unwrap();
        assert_eq!((n, left), (2, vec!["config.js".to_string()]));
        assert_eq!(paper(&to).unwrap(), "{\"x\":1}");
        assert_eq!(open_into(&to, &d.join("b")).unwrap(), 2);
        assert_eq!(fs::read(d.join("b/صور/1.png")).unwrap(), [0u8, 159, 146, 150]);
        assert!(open_into(&to, &d.join("b")).is_err(), "a folder that is there is not written over");

        // a name that leads out writes nothing, and leaves nothing behind
        let evil = d.join("evil.zip");
        let mut z = zip::ZipWriter::new(File::create(&evil).unwrap());
        z.start_file("files/ok.txt", SimpleFileOptions::default()).unwrap();
        z.write_all(b"x").unwrap();
        z.start_file("files/../../out.txt", SimpleFileOptions::default()).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
        assert!(open_into(&evil, &d.join("in/c")).is_err());
        assert!(!d.join("in/c").exists() && !d.join("out.txt").exists() && !d.join("in/out.txt").exists());
        assert!(paper(&evil).is_err());
        fs::remove_dir_all(&d).unwrap();
    }
}
