//! Reads code without running it: a file that cannot even be parsed goes back to its author before a reviewer spends a turn.
use crate::re;
use crate::text::{Find, trim};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;

fn parsed(code: &str, kind: SourceType) -> Option<String> {
    let memory = Allocator::default();
    let read = Parser::new(&memory, code, kind).parse();
    if let Some(e) = read.diagnostics.first() {
        return Some(e.message.to_string());
    }
    // the same name declared twice, and what else is only seen once the whole is read
    let whole = SemanticBuilder::new().with_check_syntax_error(true).build(&read.program);
    whole.diagnostics.first().map(|e| e.message.to_string())
}
/// The syntax error in this JavaScript, or None.
pub fn script_error(code: &str, module: bool) -> Option<String> {
    if !module {
        let e = parsed(code, SourceType::cjs())?;
        if !re!(r"^\s*(import|export)\b|\bawait\b|import\.meta", "m").is(code) {
            return Some(e);
        }
    }
    parsed(code, SourceType::mjs())
}
pub fn problems(name: &str, body: &str) -> Vec<String> {
    if re!(r"\.(js|mjs|cjs)$", "i").is(name) {
        let e = script_error(body, re!(r"\.mjs$", "i").is(name));
        return e.map(|e| format!("خطأ في كتابة الكود داخل {name}: {e}")).into_iter().collect();
    }
    if !re!(r"\.html?$", "i").is(name) {
        return vec![];
    }
    let mut out = vec![];
    for (i, m) in re!(r"<script\b([^>]*)>([\s\S]*?)<\/script>", "i").find_iter(body).enumerate() {
        let part = |n| m.group(n).map_or("", |r| &body[r]);
        let (attrs, code) = (part(1), part(2));
        let kind = re!(r#"\btype\s*=\s*["']?([^"'\s>]+)"#, "i").take(attrs, 1).unwrap_or("").to_lowercase();
        let ours = ["", "module", "text/javascript", "application/javascript"].contains(&kind.as_str());
        if re!(r"\bsrc\s*=", "i").is(attrs) || trim(code).is_empty() || !ours {
            continue;
        }
        if let Some(e) = script_error(code, kind == "module") {
            out.push(format!("خطأ في كتابة السكربت رقم {} داخل {name}: {e}", i + 1));
        }
    }
    out
}
