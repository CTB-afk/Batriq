//! What is read stays readable: every colour of words against every surface, in both looks.
use std::collections::BTreeMap;

fn light(hex: &str) -> f64 {
    let part = |i: usize| {
        let v = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).expect("a colour")) / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
}
fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn words_can_be_read_on_every_surface() {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/theme.slint");
    let s = std::fs::read_to_string(at).expect("the colours");
    let mut all: BTreeMap<&str, [&str; 2]> = BTreeMap::new();
    for l in s.lines() {
        let Some((name, rest)) = l.trim().strip_prefix("out property <color> ").and_then(|x| x.split_once(": dark ? "))
        else {
            continue;
        };
        if let Some((dark, light)) = rest.trim_end_matches(';').split_once(" : ")
            && dark.len() == 7
            && light.len() == 7
        {
            all.insert(name, [dark, light]);
        }
    }
    let mut low = vec![];
    for words in ["ink", "soft", "faint", "good", "warn", "bad"] {
        for under in ["page", "side", "raised", "well"] {
            for look in 0..2 {
                let n = contrast(all[words][look], all[under][look]);
                if n < 4.5 {
                    low.push(format!("{words} on {under}, look {look}: {n:.1}"));
                }
            }
        }
    }
    assert!(low.is_empty(), "{low:#?}");
}
