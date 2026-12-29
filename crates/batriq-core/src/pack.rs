//! Many small files in one piece, so that what came with the app is inside the program itself and can never be left behind.
//! Only the standard library: the program that builds the app uses this file too.
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

/// Where the files that came with the app are read from.
#[derive(Debug, Clone)]
pub enum Files {
    Folder(PathBuf),
    /// What `pack` made, and the folder in it.
    Packed(&'static [u8], &'static str),
}
impl From<PathBuf> for Files {
    fn from(d: PathBuf) -> Files {
        Files::Folder(d)
    }
}
impl Files {
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        match self {
            Files::Folder(d) => std::fs::read(d.join(name)).ok(),
            Files::Packed(all, at) => find(all, &format!("{at}{name}")).map(<[u8]>::to_vec),
        }
    }
}
/// Each file: the length of its name, its name, the length of its bytes, its bytes.
pub fn pack(files: &[(String, PathBuf)]) -> Result<Vec<u8>> {
    let mut out = vec![];
    for (name, path) in files {
        let bytes = std::fs::read(path)?;
        out.extend(u32::try_from(name.len()).map_err(Error::other)?.to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(u32::try_from(bytes.len()).map_err(Error::other)?.to_le_bytes());
        out.extend(bytes);
    }
    Ok(out)
}
/// The files right inside a folder, by name, with `at` before each.
pub fn inside(dir: &Path, at: &str) -> Result<Vec<(String, PathBuf)>> {
    let mut all = vec![];
    for f in std::fs::read_dir(dir)? {
        let f = f?;
        if f.file_type()?.is_file() {
            all.push((format!("{at}{}", f.file_name().to_string_lossy()), f.path()));
        }
    }
    all.sort();
    Ok(all)
}
pub fn each(mut all: &[u8]) -> impl Iterator<Item = (&str, &[u8])> {
    std::iter::from_fn(move || {
        let name = std::str::from_utf8(piece(&mut all)?).ok()?;
        Some((name, piece(&mut all)?))
    })
}
pub fn find<'a>(all: &'a [u8], name: &str) -> Option<&'a [u8]> {
    each(all).find(|(n, _)| *n == name).map(|x| x.1)
}
fn piece<'a>(all: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (n, rest) = all.split_first_chunk::<4>()?;
    let (one, rest) = rest.split_at_checked(u32::from_le_bytes(*n) as usize)?;
    *all = rest;
    Some(one)
}
