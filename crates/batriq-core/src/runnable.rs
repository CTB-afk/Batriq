//! A guide from outside is words to read, never something to run.
use crate::re;
use crate::text::Find;

/// Does the text of a guide hand over commands, ask for tools of its own, or try to talk its reader out of his orders?
pub fn runs_something(text: &str) -> bool {
    re!(
        r"^(?:allowed-tools|hooks):|\bscripts\/|\bcurl\s|\b(?:powershell|sudo|eval|exec)\b|ignore (?:all )?previous",
        "i"
    )
    .is(text)
}
