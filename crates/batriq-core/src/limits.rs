//! What is left of each subscription, only from what each vendor's own program reports. Nothing is estimated: what is not reported stays None.
use crate::model::saved;
use crate::re;
use crate::text::Find;
use crate::when::ms;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const HOURS: &str = "5 ساعات";
pub const WEEK: &str = "الأسبوع";
saved!(
    /// One window of a subscription: how much of it is left, from 0 to 100, and when it is renewed.
    Window { name: String, left: Option<f64>, warn: bool, resets: Option<i64> });
saved!(
    /// A model a program offers this account, in the vendor's own words.
    Offer { id: String, name: String, about: String, main: bool }
);

fn part(n: Option<f64>) -> Option<f64> {
    n.filter(|n| (0.0..=100.0).contains(n)).map(|n| (n + 0.5).floor())
}
fn label(min: f64) -> String {
    let round = |n: f64| (n + 0.5).floor() as i64;
    match min {
        300.0 => HOURS.into(),
        10080.0 => WEEK.into(),
        m if m >= 40000.0 => "الشهر".into(),
        m if m >= 1440.0 => format!("{} أيام", round(m / 1440.0)),
        m => format!("{} ساعات", round(m / 60.0)),
    }
}
fn window(name: String, left: Option<f64>, resets: Option<i64>) -> Window {
    Window { name, left, resets: resets.filter(|r| *r != 0), ..Default::default() }
}
fn seconds(v: &Value) -> Option<i64> {
    v.as_f64().map(|s| (s * 1000.0) as i64)
}
/// A model the vendor itself calls right for simpler work. None when it names none, and then nobody guesses.
pub fn lighter(list: &[Offer]) -> Option<&Offer> {
    list.iter().find(|m| !m.main && re!(r"\b(simpl|easier|lightweight)", "i").is(&m.about))
}
pub fn gemini(text: &str) -> Option<Vec<Window>> {
    let j: Value = serde_json::from_str(text).ok()?;
    let groups = j["command"]["data"]["groups"].as_array().cloned().unwrap_or_default();
    let Some(g) = groups.iter().find(|x| re!("gemini", "i").is(x["name"].as_str().unwrap_or(""))) else {
        return Some(vec![]);
    };
    let one = |b: &Value| {
        let name = match b["window"].as_str() {
            Some("5h") => HOURS.to_string(),
            Some("weekly") => WEEK.to_string(),
            _ => b["name"].as_str().unwrap_or("").to_string(),
        };
        window(name, part(b["remaining_fraction"].as_f64().map(|f| f * 100.0)), b["reset_time"].as_str().and_then(ms))
    };
    let mut l: Vec<Window> = g["buckets"].as_array().into_iter().flatten().map(one).collect();
    l.sort_by_key(|w| w.name != HOURS);
    Some(l)
}
pub fn codex(result: &Value) -> Vec<Window> {
    let r = &result["rateLimits"];
    let one = |w: &Value| {
        window(
            label(w["windowDurationMins"].as_f64().unwrap_or(0.0)),
            part(w["usedPercent"].as_f64().map(|u| 100.0 - u)),
            seconds(&w["resetsAt"]),
        )
    };
    [&r["primary"], &r["secondary"]].into_iter().filter(|w| w.is_object()).map(one).collect()
}
/// An event Claude Code sends while it replies: the state and the time, without a percentage.
pub fn claude_event(info: &Value) -> Option<Window> {
    let name = match info["rateLimitType"].as_str()? {
        "five_hour" => HOURS,
        "seven_day" => WEEK,
        _ => return None,
    };
    let left = (info["status"] == "rejected").then_some(0.0);
    Some(Window { warn: info["status"] == "allowed_warning", ..window(name.into(), left, seconds(&info["resetsAt"])) })
}
pub fn claude(r: &Value) -> Vec<Window> {
    let w = &r["rate_limits"];
    let one = |(name, x): (&str, &Value)| {
        let used = x["utilization"].as_f64()?;
        Some(window(name.into(), part(Some(100.0 - used.min(100.0))), x["resets_at"].as_str().and_then(ms)))
    };
    [(HOURS, &w["five_hour"]), (WEEK, &w["seven_day"])].into_iter().filter_map(one).collect()
}
pub fn claude_models(response: &Value) -> Vec<Offer> {
    let l: Vec<&Value> = response["models"].as_array().into_iter().flatten().collect();
    let usual = l.iter().find(|m| m["value"] == "default").map_or(&Value::Null, |m| &m["resolvedModel"]);
    let word = |v: &Value| v.as_str().unwrap_or("").to_string();
    let one = |m: &&&Value| {
        let id = word(&m["value"]);
        let name = m["displayName"].as_str().unwrap_or(&id).to_string();
        let main = id == "default" || (usual.is_string() && m["resolvedModel"] == *usual);
        Offer { id, name, about: word(&m["description"]), main, ..Default::default() }
    };
    l.iter().filter(|m| m["overflow"] != true).map(|m| one(&m)).collect()
}
pub fn codex_models(result: &Value) -> Vec<Offer> {
    let word = |v: &Value| v.as_str().unwrap_or("").to_string();
    let there = |m: &&Value| m["hidden"] != true && !re!("legacy", "i").is(m["description"].as_str().unwrap_or(""));
    let one = |m: &Value| Offer {
        id: m["model"].as_str().or(m["id"].as_str()).unwrap_or("").to_string(),
        name: m["displayName"].as_str().or(m["id"].as_str()).unwrap_or("").to_string(),
        about: word(&m["description"]),
        main: m["isDefault"] == true,
        ..Default::default()
    };
    result["data"].as_array().into_iter().flatten().filter(there).map(one).collect()
}
/// Families of Gemini models that come in every depth of thinking, so the depth stays the engine's to choose. Models of other companies are not this member.
pub fn gemini_models(text: &str) -> Vec<Offer> {
    let mut seen: Vec<(String, String, Vec<String>)> = vec![];
    for l in text.lines() {
        let Some(m) = re!(r"^(gemini-\S+)-(low|medium|high)\s+(Gemini .+?) \((Low|Medium|High)\)\s*$").find(l) else {
            continue;
        };
        let of = |i: usize| m.group(i).map_or(String::new(), |r| l[r].to_string());
        let at = seen.iter().position(|x| x.0 == of(1)).unwrap_or_else(|| {
            seen.push((of(1), of(3), vec![]));
            seen.len() - 1
        });
        if !seen[at].2.contains(&of(2)) {
            seen[at].2.push(of(2));
        }
    }
    seen.into_iter().filter(|x| x.2.len() == 3).map(|(id, name, _)| Offer { id, name, ..Default::default() }).collect()
}
