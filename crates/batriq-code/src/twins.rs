//! The same code written in more than one place of a project. Found on this computer, with no model asked.
use crate::files;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Fewer lines than this are alike by chance.
const LEAST: usize = 6;
const MOST: usize = 200;
const NOT_CODE: [&str; 14] =
    ["md", "txt", "json", "lock", "svg", "csv", "xml", "html", "htm", "po", "log", "yml", "yaml", "toml"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub rel: String,
    /// Its first and last line, from 0.
    pub from: usize,
    pub to: usize,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Twin {
    /// How many lines with something in them.
    pub lines: usize,
    pub places: Vec<Place>,
}
/// The lines that say something, and where each stands. Spaces are not a difference.
fn telling(lines: &[String]) -> Vec<(usize, u64)> {
    let one = |(i, l): (usize, &String)| {
        let l = l.trim();
        let begins = ["import ", "from ", "use ", "#include", "using ", "package ", "//", "#", "/*", "*", "--"];
        if l.chars().filter(|c| c.is_alphanumeric()).count() < 2 || begins.iter().any(|b| l.starts_with(b)) {
            return None;
        }
        let mut h = DefaultHasher::new();
        l.split_whitespace().for_each(|w| w.hash(&mut h));
        Some((i, h.finish()))
    };
    lines.iter().enumerate().filter_map(one).collect()
}
/// `open`: what he wrote and did not save is read as he sees it.
pub fn find(root: &Path, open: impl Fn(&str) -> Option<Vec<String>>, stop: &AtomicBool) -> Vec<Twin> {
    let mut all: Vec<(String, Vec<(usize, u64)>)> = vec![];
    let mut total = 0;
    for e in files::walk(root) {
        if stop.load(Ordering::Relaxed) || total > 400_000 {
            break;
        }
        let Some(rel) = files::relative(root, e.path()) else { continue };
        let low = rel.to_lowercase();
        let end = low.rsplit('.').next().unwrap_or("");
        if !low.contains('.')
            || NOT_CODE.contains(&end)
            || low.contains(".min.")
            || e.metadata().map_or(0, |m| m.len()) > 512 << 10
        {
            continue;
        }
        let lines = match open(&rel) {
            Some(l) => l,
            None => match files::read(root, &rel) {
                Ok((t, _)) => t.lines().map(String::from).collect(),
                Err(_) => continue,
            },
        };
        let l = telling(&lines);
        total += l.len();
        if l.len() >= LEAST {
            all.push((rel, l));
        }
    }
    let key = |f: usize, i: usize| -> Option<u64> {
        let w = all[f].1.get(i..i + LEAST)?;
        let mut h = DefaultHasher::new();
        w.iter().for_each(|x| x.1.hash(&mut h));
        Some(h.finish())
    };
    let mut seen: HashMap<u64, Vec<(usize, usize)>> = HashMap::new();
    for (f, (_, l)) in all.iter().enumerate() {
        for i in 0..=l.len() - LEAST {
            if let Some(k) = key(f, i) {
                seen.entry(k).or_default().push((f, i));
            }
        }
    }
    let mut taken: Vec<Vec<bool>> = all.iter().map(|x| vec![false; x.1.len()]).collect();
    let mut out = vec![];
    for f in 0..all.len() {
        for i in 0..=all[f].1.len() - LEAST {
            if stop.load(Ordering::Relaxed) || out.len() >= MOST * 5 {
                break;
            }
            if taken[f][i] {
                continue;
            }
            let Some(l) = key(f, i).and_then(|k| seen.get(&k)).filter(|l| l.len() > 1) else { continue };
            let free = |x: &(usize, usize)| *x != (f, i) && !taken[x.0][x.1];
            let others: Vec<(usize, usize)> = l.iter().copied().filter(free).take(50).collect();
            // as far as at least one of them goes on the same way
            let far = |(g, j): (usize, usize)| {
                let mut n = 0;
                while all[f].1.get(i + n).zip(all[g].1.get(j + n)).is_some_and(|(a, b)| a.1 == b.1)
                    && !(g == f && i.max(j) - i.min(j) <= n)
                {
                    n += 1;
                }
                n
            };
            let with: Vec<((usize, usize), usize)> =
                others.into_iter().map(|x| (x, far(x))).filter(|x| x.1 >= LEAST).collect();
            let Some(n) = with.iter().map(|x| x.1).max() else { continue };
            let mut at: Vec<(usize, usize)> = vec![(f, i)];
            for ((g, j), m) in with {
                if m == n && at.iter().all(|(h, k)| *h != g || k.max(&j) - k.min(&j) >= n) {
                    at.push((g, j));
                }
            }
            for (g, j) in &at {
                taken[*g][*j..j + n].fill(true);
            }
            let places = at.into_iter().map(|(g, j)| Place {
                rel: all[g].0.clone(),
                from: all[g].1[j].0,
                to: all[g].1[j + n - 1].0,
            });
            out.push(Twin { lines: n, places: places.collect() });
        }
    }
    out.sort_by_key(|t| std::cmp::Reverse(t.lines * (t.places.len() - 1)));
    out.truncate(MOST);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::dir;
    #[test]
    fn the_same_lines_are_found_wherever_they_are() {
        let d = dir("twins");
        let one = "  let sum = 0;\n  for (const x of items) {\n    sum += x.price * x.count;\n  }\n\n  const tax = sum * 0.15;\n  const off = sum > 200 ? 0 : 25;\n  log(sum, tax, off);\n  return sum + tax + off;";
        files::write(&d, "src/a.js", &format!("import x from 'y';\nexport function a(items) {{\n{one}\n}}\n"), None)
            .unwrap();
        files::write(
            &d,
            "src/b.js",
            &format!("// غيره\nfunction other() {{ go(); }}\nfunction b(items) {{\n{}\n}}\n", one.replace("  ", "\t")),
            None,
        )
        .unwrap();
        files::write(&d, "c.js", "let a = 1;\nlet b = 2;\nlet c = 3;\n", None).unwrap();
        files::write(&d, "node_modules/z.js", one, None).unwrap();
        files::write(&d, "read.md", one, None).unwrap();
        let no = AtomicBool::new(false);
        let l = find(&d, |_| None, &no);
        assert_eq!(l.len(), 1, "{l:?}");
        assert_eq!(
            l[0].places,
            [Place { rel: "src/a.js".into(), from: 2, to: 10 }, Place { rel: "src/b.js".into(), from: 3, to: 11 }]
        );
        // he changed one of them and did not save it yet
        let open = |r: &str| (r == "src/b.js").then(|| vec!["other();".to_string(); 1]);
        assert!(find(&d, open, &no).is_empty());
        // a line said again and again is one place, not many over each other
        files::write(&d, "src/b.js", &"push(row, 1);\n".repeat(12), None).unwrap();
        let l = find(&d, |_| None, &no);
        assert!(l.len() == 1 && l[0].places.len() == 2 && l[0].lines == 6, "{l:?}");
        std::fs::remove_dir_all(d).unwrap();
    }
}
