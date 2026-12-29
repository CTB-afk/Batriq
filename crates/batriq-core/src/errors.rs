/// Something to tell the owner in plain words.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
#[error("{text}")]
pub struct UserError {
    pub text: String,
    /// A reply came in the wrong form and may be asked for again.
    pub form: bool,
}
pub type Told<T> = Result<T, UserError>;
impl UserError {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), form: false }
    }
    pub fn form(text: impl Into<String>) -> Self {
        Self { text: text.into(), form: true }
    }
}
/// Goes on only when `ok`, and otherwise tells the owner why not.
pub fn need(ok: bool, text: &str) -> Told<()> {
    if ok { Ok(()) } else { Err(UserError::new(text)) }
}
