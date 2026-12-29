//! The engine of Batriq, without any screen. What each part does is the same as in the first version; only the language is new.
pub mod aide;
pub mod alike;
pub mod answers;
pub mod chat;
pub mod clock;
pub mod context;
pub mod drive;
pub mod easel;
pub mod effort;
pub mod errors;
pub mod experts;
pub mod gate;
pub mod guard;
pub mod hub;
pub mod keep;
pub mod lab;
pub mod limits;
pub mod link;
pub mod links;
pub mod live;
pub mod map;
pub mod members;
pub mod memory;
pub mod merge;
pub mod mind;
pub mod model;
pub mod net;
pub mod orders;
pub mod outside;
pub mod pack;
pub mod phone;
pub mod project;
pub mod prompts;
pub mod reply;
pub mod research;
pub mod runnable;
pub mod scene;
pub mod school;
pub mod secrets;
pub mod shelf;
pub mod ship;
pub mod skills;
pub mod sources;
pub mod staff;
pub mod studio;
pub mod syntax;
pub mod text;
pub mod usage;
pub mod when;
pub mod words;

use serde_json::Value;

/// Short ways to read saved data. A missing part reads as empty, never as an error.
pub trait Read {
    fn at(&self, key: &str) -> &Value;
    fn s(&self, key: &str) -> &str;
    fn n(&self, key: &str) -> f64;
    fn b(&self, key: &str) -> bool;
    fn l(&self, key: &str) -> &[Value];
    fn some(&self) -> Option<&Value>;
}
static NOTHING: Value = Value::Null;
impl Read for Value {
    fn at(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&NOTHING)
    }
    fn s(&self, key: &str) -> &str {
        self.at(key).as_str().unwrap_or("")
    }
    fn n(&self, key: &str) -> f64 {
        self.at(key).as_f64().unwrap_or(0.0)
    }
    /// True the way the first version means it: present, and not false, zero or empty.
    fn b(&self, key: &str) -> bool {
        match self.at(key) {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64() != Some(0.0),
            Value::String(s) => !s.is_empty(),
            _ => true,
        }
    }
    fn l(&self, key: &str) -> &[Value] {
        self.at(key).as_array().map_or(&[], |v| v)
    }
    fn some(&self) -> Option<&Value> {
        (!self.is_null()).then_some(self)
    }
}
