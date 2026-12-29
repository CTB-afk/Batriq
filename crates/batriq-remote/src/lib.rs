//! What a phone and this computer say to each other, and the locked way between them. Both sides are made from this one file, so they cannot drift apart.
pub mod says;
pub mod wire;
pub use says::*;

/// The version of this talk. It is said first and in the open, so that an older side can say why it does not go on.
pub const PROTOCOL: u8 = 1;
pub const PORT: u16 = 48900;
/// So long the door for a new phone stays open, and so many wrong tries close it.
pub const PAIR_FOR: std::time::Duration = std::time::Duration::from_secs(120);
pub const TRIES: u32 = 3;
/// So long a request may be answered after it was shown on the phone.
pub const ANSWER_FOR: i64 = 10 * 60_000;
