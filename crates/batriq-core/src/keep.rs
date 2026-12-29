//! When members work directly in the project, every file is kept first, so each change can be shown and undone.
//! Hidden files, secrets and build output are neither read nor kept (`project` decides), and neither is a file over 20 MB.
use crate::project::list_files;
use crate::text::{head, len, trim_end};
use indexmap::IndexMap;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

/// Name of each project file → its kept copy, relative to the room's folder. The same content is kept once.
pub type Copies = IndexMap<String, String>;
pub fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
pub fn keep(root: &Path, room: &Path) -> std::io::Result<Copies> {
    let mut out = Copies::new();
    fs::create_dir_all(room.join("drafts/kept"))?;
    for f in list_files(root, 5000) {
        let at = root.join(&f);
        if fs::metadata(&at).is_ok_and(|m| m.len() > 20_000_000) {
            continue;
        }
        let Ok(bytes) = fs::read(&at) else { continue }; // open in another program
        let kind =
            Path::new(&f).extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
        let rel = format!("drafts/kept/{}{kind}", &hex(&bytes)[..32]);
        if room.join(&rel).exists() || fs::write(room.join(&rel), &bytes).is_ok() {
            out.insert(f, rel);
        }
    }
    Ok(out)
}
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub file: String,
    pub draft: Option<String>,
    pub backup: Option<String>,
}
/// What differs between two of these: what changed, and what is gone.
pub fn changes(before: &Copies, after: &Copies, root: &Path) -> (Vec<Change>, Vec<Change>) {
    let changed = after
        .iter()
        .filter(|(f, k)| before.get(*f) != Some(k))
        .map(|(f, k)| Change { file: f.clone(), draft: Some(k.clone()), backup: before.get(f).cloned() })
        .collect();
    let gone = before
        .iter()
        .filter(|(f, _)| !after.contains_key(*f) && !root.join(f).exists())
        .map(|(f, k)| Change { file: f.clone(), draft: None, backup: Some(k.clone()) })
        .collect();
    (changed, gone)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Diff {
    pub text: String,
    /// Lines that stayed as they were, of how many, and how many changed lines did not fit.
    pub same: usize,
    pub of: usize,
    pub left: usize,
}
/// What an edit did to a text, line by line, and how much of it stayed as it was. None: nothing changed. `most`: characters shown.
pub fn line_diff(before: &str, after: &str, most: usize) -> Option<Diff> {
    let (one, two) = (before.replace("\r\n", "\n"), after.replace("\r\n", "\n"));
    let (a, b): (Vec<&str>, Vec<&str>) = (one.split('\n').collect(), two.split('\n').collect());
    let s = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let e = a[s..].iter().rev().zip(b[s..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[s..a.len() - e], &b[s..b.len() - e]);
    if x.is_empty() && y.is_empty() {
        return None;
    }
    let (mut same, mut out) = (s + e, vec![]);
    if x.len() * y.len() > 4_000_000 {
        out.extend(x.iter().map(|l| format!("- {l}")));
        out.extend(y.iter().map(|l| format!("+ {l}")));
    } else {
        // longest common lines
        let w = y.len() + 1;
        let mut t = vec![0u32; (x.len() + 1) * w];
        for i in (0..x.len()).rev() {
            for j in (0..y.len()).rev() {
                t[i * w + j] =
                    if x[i] == y[j] { t[(i + 1) * w + j + 1] + 1 } else { t[(i + 1) * w + j].max(t[i * w + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < x.len() || j < y.len() {
            if i < x.len() && j < y.len() && x[i] == y[j] {
                same += 1;
                i += 1;
                j += 1;
            } else if j >= y.len() || (i < x.len() && t[(i + 1) * w + j] >= t[i * w + j + 1]) {
                out.push(format!("- {}", x[i]));
                i += 1;
            } else {
                out.push(format!("+ {}", y[j]));
                j += 1;
            }
        }
    }
    let (mut text, mut used, mut n) = (String::new(), 0, 0);
    for l in &out {
        let cut = if len(l) > 600 { format!("{}…", head(l, 600)) } else { l.clone() };
        if used + len(&cut) > most {
            break;
        }
        used += len(&cut) + 1;
        text += &cut;
        text.push('\n');
        n += 1;
    }
    Some(Diff { text: trim_end(&text).to_string(), same, of: a.len(), left: out.len() - n })
}
