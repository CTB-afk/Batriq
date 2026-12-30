//! The project folder the owner chose. Everything read from it or written to it goes through here:
//! a path must stay inside the folder (links included), and secrets and build output are never read, listed or written.
use crate::re;
use crate::text::{Find, by_name, len, trim};
use std::collections::VecDeque;
use std::fs;
use std::path::{Component, Path, PathBuf};

const SKIP: [&str; 14] = [
    "node_modules",
    "dist",
    "build",
    "out",
    "target",
    "bin",
    "obj",
    "venv",
    "env",
    "__pycache__",
    "vendor",
    "coverage",
    "library",
    "temp",
];
fn skipped(name: &str) -> bool {
    SKIP.contains(&name.to_lowercase().as_str())
}
fn text_file(name: &str) -> bool {
    re!(r"\.(md|txt|html?|css|scss|sass|less|js|mjs|cjs|jsx|ts|tsx|mts|cts|webmanifest|vue|svelte|json|csv|svg|xml|ya?ml|toml|ini|py|lua|php|rb|go|rs|java|kt|cs|c|cpp|h|sql|gd|dart|swift|csproj|fsproj|sln|slnx|fs|xaml|razor|cshtml|mod|gradle|graphql|proto|tex|iss)$", "i").is(name)
}
pub fn picture(name: &str) -> bool {
    re!(r"\.(png|jpg|webp)$").is(name)
}
/// A picture of any kind, wherever it came from.
pub fn any_picture(name: &str) -> bool {
    re!(r"\.(png|jpe?g|webp|gif)$", "i").is(name)
}
fn hidden(name: &str) -> bool {
    name.starts_with('.')
        || (re!(r"(^|[ ._-])(secrets?|credentials?|passwords?|tokens?|private[._-]?key|service[._-]?account)([ ._-]|$)|\.(pem|key|pfx|p12|kdbx|keystore|jks)$|^id_(rsa|ed25519)", "i").is(name)
            && !re!(r"^(design[._-])?tokens?\.(css|scss|js|ts|json)$", "i").is(name))
}

pub fn clean_parts(name: &str) -> Option<String> {
    let t = trim(name).replace('\\', "/");
    let t = t.strip_prefix("./").unwrap_or(&t);
    let parts: Vec<&str> = t.split('/').collect();
    if parts.len() > 8 || len(t) > 180 {
        return None;
    }
    for (i, p) in parts.iter().enumerate() {
        if !re!(r"^[\p{L}\p{N}_@()[\]\-][\p{L}\p{N} ._@()[\]\-]*$", "u").is(p)
            || p.contains("..")
            || p.ends_with(['.', ' '])
            || re!(r"^(con|prn|aux|nul|com\d|lpt\d)(\.|$)", "i").is(p)
            || hidden(p)
            || (i + 1 < parts.len() && skipped(p))
        {
            return None;
        }
    }
    Some(t.to_string())
}
/// Why a goal cannot write this file, in words a member can act on. None when it can.
pub fn refused(name: &str) -> Option<String> {
    if safe_name(name).is_some() {
        return None;
    }
    let t = trim(name).replace('\\', "/");
    let parts: Vec<&str> = t.strip_prefix("./").unwrap_or(&t).split('/').collect();
    let dirs = &parts[..parts.len() - 1];
    Some(if let Some(d) = dirs.iter().find(|p| skipped(p)) {
        format!("مجلد {d} لا يُكتب فيه، فاختر مجلداً باسم آخر")
    } else if parts.iter().any(|p| p.starts_with('.')) {
        "ما يبدأ بنقطة لا يكتبه التطبيق، فاحذف الهدف أو ضع ما فيه في README.md".into()
    } else if parts.iter().any(|p| hidden(p)) {
        "اسمه يشبه اسم ملف سري، فسمّه باسم آخر، مثل auth-hash.js بدل password.js".into()
    } else if clean_parts(name).is_some() {
        "نوعه لا يكتبه التطبيق، فاحذف الهدف أو أدِّ غرضه بملف نصي. أمر التشغيل مكانه scripts في package.json".into()
    } else {
        "المسار لا يصلح: اكتب مسار ملف واحد بالإنجليزية داخل المشروع".into()
    })
}
/// A relative path of any type, never of something hidden or secret.
pub fn safe_path(name: &str) -> Option<String> {
    clean_parts(name)
}
/// A relative path of a known text type with nothing odd in it.
pub fn safe_name(name: &str) -> Option<String> {
    clean_parts(name).filter(|p| text_file(p))
}
pub fn safe_picture(name: &str) -> Option<String> {
    clean_parts(name).filter(|p| re!(r"\.(png|jpe?g|webp|gif)$", "i").is(p))
}
pub fn safe_stem(name: &str) -> Option<String> {
    clean_parts(&re!(r"\.\w+$").swap(name, "").to_lowercase()).filter(|p| re!(r"^[a-z0-9/_-]+$").is(p))
}

/// The path without `.` and `..`, whether it exists or not.
pub fn resolve(root: &Path, rel: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for c in root.join(rel).components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}
/// The real place on the disk, written the usual way.
pub fn real(p: &Path) -> std::io::Result<PathBuf> {
    let full = fs::canonicalize(p)?;
    let s = full.to_string_lossy();
    Ok(match (s.strip_prefix(r"\\?\UNC\"), s.strip_prefix(r"\\?\")) {
        (Some(net), _) => PathBuf::from(format!(r"\\{net}")),
        (None, Some(own)) => PathBuf::from(own),
        _ => full,
    })
}
/// The full path of `rel` inside `root`, or None when a link would lead outside. The file need not exist.
pub fn inside(root: &Path, rel: &str) -> Option<PathBuf> {
    let (full, top) = (resolve(root, rel), real(root).ok()?);
    let mut p = full.as_path();
    while !p.exists() {
        if fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()) {
            return None;
        }
        p = p.parent()?;
    }
    real(p).ok()?.starts_with(&top).then_some(full)
}
pub fn has(root: &Path, rel: &str) -> bool {
    inside(root, rel).is_some_and(|f| f.is_file())
}
pub const READ_MOST: u64 = 400_000;
/// Text of a project file, or None when it is missing, too large or not text.
pub fn read_text(root: &Path, rel: &str, max: u64) -> Option<String> {
    let name = safe_name(rel)?;
    let f = inside(root, &name).filter(|f| f.is_file())?;
    if fs::metadata(&f).ok()?.len() > max {
        return None;
    }
    let b = fs::read(f).ok()?;
    (!b.contains(&0)).then(|| String::from_utf8_lossy(&b).into_owned())
}

/// Why this folder cannot be used.
pub fn folder_problem(dir: &str) -> Option<&'static str> {
    let p = Path::new(dir);
    if !p.is_absolute() || dir.starts_with(r"\\") {
        return Some("اكتب المسار كاملاً، مثل F:\\Projects\\cafe.");
    }
    match fs::metadata(p) {
        Ok(m) if !m.is_dir() => return Some("هذا ليس مجلداً."),
        Err(_) => return Some("المجلد غير موجود."),
        Ok(_) => {}
    }
    let low = |p: PathBuf| PathBuf::from(p.to_string_lossy().to_lowercase());
    let canon = |p: PathBuf| low(real(&p).unwrap_or(p));
    let at = low(real(p).ok()?);
    let env = |k: &str| std::env::var_os(k).map(|v| canon(PathBuf::from(v)));
    let home = env("USERPROFILE").unwrap_or_default();
    let temp = canon(std::env::temp_dir());
    let own = [
        env("SystemRoot"),
        env("ProgramFiles"),
        env("ProgramFiles(x86)"),
        env("ProgramData"),
        Some(home.join("appdata")),
    ];
    let system = own.into_iter().flatten().any(|s| at == s || (at.starts_with(&s) && !at.starts_with(&temp)));
    (at.parent().is_none() || home.starts_with(&at) || system)
        .then_some("اختر مجلد مشروع محدداً، لا قرصاً كاملاً ولا مجلداً للنظام.")
}

/// File names in the project, nearest the top first.
pub fn list_files(root: &Path, limit: usize) -> Vec<String> {
    let (mut out, mut queue) = (vec![], VecDeque::from([String::new()]));
    while let Some(at) = queue.pop_front() {
        if out.len() >= limit {
            break;
        }
        let Ok(items) = fs::read_dir(root.join(&at)) else { continue };
        let mut items: Vec<_> =
            items.flatten().filter_map(|e| Some((e.file_name().into_string().ok()?, e.file_type().ok()?))).collect();
        items.sort_by(|a, b| by_name(&a.0, &b.0));
        for (name, kind) in items {
            if hidden(&name) || kind.is_symlink() {
                continue;
            }
            let rel = if at.is_empty() { name.clone() } else { format!("{at}/{name}") };
            if kind.is_dir() {
                if !skipped(&name) && rel.split('/').count() < 8 {
                    queue.push_back(rel);
                }
            } else if kind.is_file() && out.len() < limit {
                out.push(rel);
            }
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileText {
    pub name: String,
    pub text: String,
    /// The request itself is about this file.
    pub named: bool,
}
/// The files that explain a project best, for whoever plans the work.
pub fn key_files(root: &Path, files: &[String], about: &str) -> Vec<FileText> {
    let said = about.to_lowercase();
    let mentioned: Vec<&String> = files
        .iter()
        .filter(|f| {
            let base = f.rsplit('/').next().unwrap_or(f).to_lowercase();
            said.contains(&f.to_lowercase()) || (len(&base) > 4 && base.contains('.') && said.contains(&base))
        })
        .collect();
    let usual = re!(
        r"^(readme[^/]*\.(md|txt)|package\.json|fxmanifest\.lua|pyproject\.toml|cargo\.toml|index\.html|(src\/)?(main|app|index)\.\w+|(project_state|roadmap|todo|parking_lot|agents|claude)\.md)$",
        "i"
    );
    let mut left = 60_000;
    let mut take = |list: &[&String]| -> Vec<FileText> {
        let mut out = vec![];
        for name in list {
            if let Some(text) = (left > 0).then(|| read_text(root, name, READ_MOST)).flatten()
                && !text.is_empty()
                && len(&text) <= left
            {
                left -= len(&text);
                out.push(FileText { name: name.to_string(), text, named: true });
            }
        }
        out
    };
    // what the request itself is about is never talked over unseen
    let first = if about.is_empty() { vec![] } else { take(&mentioned[..mentioned.len().min(8)]) };
    let mut got = first.clone();
    for name in files.iter().filter(|f| usual.is(f)).take(9).filter(|f| !first.iter().any(|x| x.name == **f)) {
        if let Some(text) = read_text(root, name, READ_MOST).filter(|t| !t.is_empty()) {
            got.push(FileText { name: name.clone(), text, named: false });
        }
    }
    let texts: Vec<&String> = files
        .iter()
        .filter(|f| {
            re!(
                r"\.(?:[cm]?[jt]sx?|py|rb|go|rs|java|kt|cs|php|lua|sql|html?|css|md|txt|json|ya?ml|toml|csv|sh|ps1)$",
                "i"
            )
            .is(f)
                && !re!(
                    r"(^|\/)(package-lock\.json|.*\.min\.\w+|.*(secret|credential|password|token|private)[^/]*)$",
                    "i"
                )
                .is(f)
        })
        .collect();
    if about.is_empty() || !first.is_empty() || texts.len() > 12 {
        return got; // a project of a few small files is read whole
    }
    let rest: Vec<&String> = texts.into_iter().filter(|f| !got.iter().any(|x| x.name == **f)).collect();
    let others = take(&rest);
    if others.iter().map(|f| len(&f.text)).sum::<usize>() > 40_000 {
        return got;
    }
    got.iter_mut().for_each(|f| f.named = true);
    got.extend(others);
    got
}
/// The kind of a picture by its first bytes, whatever its name says.
pub fn image_type(b: &[u8]) -> Option<&'static str> {
    if b.len() > 8 && b.starts_with(&[0x89, 0x50, 0x4e, 0x47]) {
        Some("png")
    } else if b.len() > 3 && b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if b.len() > 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}
