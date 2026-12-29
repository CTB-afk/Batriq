//! A phone he let in. What is kept of it is the open half of its key, so nothing here opens anything.
use crate::model::saved;
use serde::{Deserialize, Serialize};

saved!(Device {
    id: String,
    /// The open half of its key.
    key: String,
    name: String,
    /// `android`, `ios` or `windows`.
    kind: String,
    /// What it may do beside looking: `write`, `answer`, `stop`.
    rights: Vec<String>,
    added: String,
    seen: Option<i64>,
});
