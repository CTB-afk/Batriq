//! What a project's own tests said, read from what their program wrote: how many passed, how many did not, and the lines that tell why.
use crate::re;
use crate::text::{Find, short};

fn n(re: &regress::Regex, s: &str) -> Option<u32> {
    let all: Vec<u32> = re.find_iter(s).filter_map(|m| s[m.group(1)?].parse().ok()).collect();
    (!all.is_empty()).then(|| all.iter().sum())
}
/// Passed and failed. None when it says nothing we know.
pub fn count(out: &str) -> Option<(u32, u32)> {
    let s = plain(out);
    // Node: «# pass 5», «# fail 1», or with a small sign in place of the hash
    let node = (n(re!(r"^\W+pass (\d+)\s*$", "m"), &s), n(re!(r"^\W+fail (\d+)\s*$", "m"), &s));
    if let (Some(p), Some(f)) = node {
        return Some((p, f));
    }
    // Rust: one line for every program of tests
    if re!(r"^test result: ", "m").is(&s) {
        let p = n(re!(r"^test result: .*?(\d+) passed", "m"), &s);
        return Some((p.unwrap_or(0), n(re!(r"^test result: .*?(\d+) failed", "m"), &s).unwrap_or(0)));
    }
    // unittest: the whole number, and what went wrong
    if let Some(all) = n(re!(r"^Ran (\d+) tests?", "m"), &s) {
        let bad = n(re!(r"(?:failures|errors)=(\d+)"), &s).unwrap_or(0);
        return Some((all.saturating_sub(bad), bad));
    }
    // Go: no numbers, only what each of them said
    if re!(r"^(ok|FAIL|---)\s", "m").is(&s) && re!(r"^(ok|FAIL)\s+\S+", "m").is(&s) {
        let many = |r: &regress::Regex| r.find_iter(&s).count() as u32;
        return Some((many(re!(r"^(ok\s+\S+|--- PASS)", "m")), many(re!(r"^--- FAIL", "m"))));
    }
    // Vitest and Jest say «Tests: 1 failed, 5 passed», and a line about files that is not counted
    let line = re!(r"^\s*Tests:?\s.*$", "m").find_iter(&s).last().map(|m| s[m.range()].to_string());
    let of = line.as_deref().unwrap_or(&s);
    let p = n(re!(r"(\d+) (?:passed|passing)"), of).or_else(|| n(re!(r"Passed:\s*(\d+)"), of));
    let f = n(re!(r"(\d+) (?:failed|failing)"), of).or_else(|| n(re!(r"Failed:\s*(\d+)"), of));
    let e = n(re!(r"(\d+) errors?\b"), of);
    (p.is_some() || f.is_some()).then(|| (p.unwrap_or(0), f.unwrap_or(0) + e.unwrap_or(0)))
}
/// Without the colours of a terminal.
pub fn plain(s: &str) -> String {
    re!(r"\x1b\[[0-9;?]*[A-Za-z]").swap(s, "").replace('\r', "")
}
/// The lines that say what went wrong. When none does, the last ones.
pub fn why(out: &str, most: usize) -> String {
    let s = plain(out);
    let all: Vec<&str> = s.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    let tells = re!(
        r"^\s*(not ok|✖|×|●|FAIL|--- FAIL|E\s{2,})|\b(AssertionError|Error:|panicked at|expected|actual|assertion|left:|right:)|test result: FAILED",
        "i"
    );
    let noise = re!(r"node:internal|^\s+at .*(node_modules|node:)|^\s*(#|ℹ) |failureType|^\s*duration_ms");
    // the sign before a line, how long it took and the comma after it say nothing to him
    let bare = |x: &str| {
        let x = re!(r"^\s*[✖×●•]\s*").swap(x, "");
        re!(r"\s*\([\d.]+ ?m?s\)\s*$|,\s*$").swap(&x, "").trim().to_string()
    };
    let mut l: Vec<String> = vec![];
    for x in all.iter().filter(|x| tells.is(x) && !noise.is(x)).map(|x| bare(x)) {
        if !x.is_empty() && !l.contains(&x) && !re!(r"^failing tests:?$", "i").is(&x) {
            l.push(x);
        }
    }
    if l.is_empty() {
        l = all[all.len().saturating_sub(12)..].iter().map(|x| x.trim().to_string()).collect();
    }
    l.truncate(14);
    // line by line: `short` alone makes one line of them
    let mut out = String::new();
    for x in l.iter().map(|x| short(x, 220)) {
        if out.chars().count() + x.chars().count() > most {
            break;
        }
        out += if out.is_empty() { "" } else { "\n" };
        out += &x;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_numbers_of_every_kind_of_tests_are_read() {
        for (said, want) in [
            ("ok 1 - a\nnot ok 2 - b\n# tests 2\n# pass 1\n# fail 1\n", Some((1, 1))),
            ("ℹ tests 6\nℹ pass 6\nℹ fail 0\n", Some((6, 0))),
            ("Test Suites: 1 failed, 1 passed, 2 total\nTests:       1 failed, 5 passed, 6 total\n", Some((5, 1))),
            (" Test Files  1 passed (1)\n\x1b[2m      Tests \x1b[22m \x1b[32m4 passed\x1b[39m (4)\n", Some((4, 0))),
            ("  5 passing (8ms)\n  1 failing\n", Some((5, 1))),
            (
                "test result: ok. 3 passed; 0 failed; 0 ignored\ntest result: FAILED. 2 passed; 1 failed; 0 ignored\n",
                Some((5, 1)),
            ),
            ("======= 1 failed, 4 passed, 1 error in 0.12s =======\n", Some((4, 2))),
            ("Ran 6 tests in 0.001s\n\nFAILED (failures=1, errors=1)\n", Some((4, 2))),
            ("Ran 0 tests in 0.000s\n\nOK\n", Some((0, 0))),
            ("--- FAIL: TestTax (0.00s)\nFAIL\tcafe/total\t0.2s\nok  \tcafe/menu\t0.1s\n", Some((1, 1))),
            ("Failed!  - Failed:     1, Passed:     5, Skipped:     0, Total:     6\n", Some((5, 1))),
            ("npm error code ENOENT\n", None),
        ] {
            assert_eq!(count(said), want, "{said}");
        }
    }
    #[test]
    fn what_went_wrong_is_told_without_the_rest() {
        let out = "TAP version 13\nok 1 - opens\nnot ok 2 - the tax is counted\n  error: 'Expected values to be strictly equal'\n  expected: 11.5\n  actual: 10\n    at node:internal/test:1\n# pass 1\n# fail 1\n";
        let w = why(out, 400);
        assert!(w.contains("the tax is counted") && w.contains("expected: 11.5") && w.contains("actual: 10"), "{w}");
        assert!(!w.contains("node:internal") && !w.contains("TAP"), "{w}");
        let w = why(
            "✖ the tax is counted (1.0566ms)\n✖ failing tests:\n✖ the tax is counted (1.0566ms)\n  AssertionError: '10' == '11.5'\n  actual: '10',\n",
            400,
        );
        assert_eq!(w, "the tax is counted\nAssertionError: '10' == '11.5'\nactual: '10'");
        assert_eq!(why("could not start\n", 400), "could not start");
    }
}
