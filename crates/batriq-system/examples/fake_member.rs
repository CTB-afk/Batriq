//! Stand-in for the three members' programs, so that no test ever spends a subscription. It contacts nobody.
//! Words in the request steer it: SLOW takes long, LIMIT and LOGIN fail as the real ones do, ARGS says what it was given.
use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};

fn say(v: Value) {
    println!("{v}");
    let _ = std::io::stdout().flush();
}
/// What this copy of him was told to be: `{ "claude": { "say": "limit" | "login", "left": 0, "unix": seconds, "iso": "…", "ms": how long, "blank": "words he answers with nothing of use" } }`, in a file beside it.
fn told(id: &str) -> Value {
    let file = std::env::current_exe().unwrap().with_file_name("state.json");
    let all = std::fs::read_to_string(file).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok());
    all.map(|v| v[id].clone()).unwrap_or_default()
}
fn main() {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let (id, a) = (all[0].as_str(), &all[1..]);
    let has = |x: &str| a.iter().any(|y| y == x);
    let after = |x: &str| a.iter().position(|y| y == x).and_then(|i| a.get(i + 1)).cloned().unwrap_or_default();
    if ["ANTHROPIC_API_KEY", "OPENAI_API_KEY", "GEMINI_API_KEY", "BATRIQ_FAKE"]
        .iter()
        .any(|k| std::env::var_os(k).is_some())
    {
        eprintln!("LEAKED ENVIRONMENT");
        std::process::exit(9);
    }
    let me_now = told(id);
    let has_left = |or: f64| me_now["left"].as_f64().unwrap_or(or);
    let iso = me_now["iso"].as_str().unwrap_or("2030-01-01T00:00:00Z");
    let unix = me_now["unix"].as_i64().unwrap_or(1_893_456_000);
    let first = a.first().map_or("", String::as_str);
    if has("status") || has("--status") {
        return println!(
            "{}",
            match id {
                "claude" => r#"{"loggedIn":true,"authMethod":"claude.ai"}"#,
                "chatgpt" => "Logged in using ChatGPT",
                _ => "Signed in as x@example.com (Google OAuth).",
            }
        );
    }
    if first == "models" {
        return println!(
            "gemini-4-neon-high\tGemini Neon (High)\ngemini-4-neon-medium\tGemini Neon (Medium)\ngemini-4-neon-low\tGemini Neon (Low)"
        );
    }
    if first == "usage" {
        let b = json!([{ "window": "weekly", "remaining_fraction": 0.74, "reset_time": "2030-01-05T00:00:00Z" }, { "window": "5h", "remaining_fraction": has_left(12.0) / 100.0, "reset_time": iso }]);
        return say(json!({ "command": { "data": { "groups": [{ "name": "Gemini Models", "buckets": b }] } } }));
    }
    if first == "app-server" || has("--input-format") {
        for l in std::io::stdin().lock().lines().map_while(Result::ok) {
            let j: Value = serde_json::from_str(&l).unwrap();
            let left = json!({ "rateLimits": { "primary": { "usedPercent": 100.0 - has_left(62.0), "windowDurationMins": 300, "resetsAt": unix }, "secondary": { "usedPercent": 55, "windowDurationMins": 10080, "resetsAt": 1_893_800_000 } } });
            match j["id"].as_i64() {
                Some(1) => say(json!({ "id": 1, "result": {} })),
                Some(2) => say(json!({ "id": 2, "result": left })),
                Some(3) => say(
                    json!({ "id": 3, "result": { "data": [{ "model": "gpt-x", "displayName": "GPT X", "isDefault": true }, { "model": "gpt-old", "description": "Legacy" }] } }),
                ),
                _ => {}
            }
            if j["type"] == "control_request" {
                let usage = j["request"]["subtype"] == "get_usage";
                let r = if usage {
                    json!({ "rate_limits": { "five_hour": { "utilization": 100.0 - has_left(75.0), "resets_at": iso }, "seven_day": { "utilization": 18, "resets_at": "2030-01-05T00:00:00Z" } } })
                } else {
                    json!({ "models": [{ "value": "default", "displayName": "Default", "resolvedModel": "m1" }, { "value": "small", "description": "Simple work", "resolvedModel": "m2" }] })
                };
                say(
                    json!({ "type": "control_response", "response": { "subtype": "success", "request_id": j["request_id"], "response": r } }),
                );
            }
        }
        return;
    }
    let mut prompt = String::new();
    if id == "gemini" {
        prompt = after("-p");
        if prompt.contains("request.md") {
            prompt = std::fs::read_to_string("request.md").unwrap();
        }
    } else {
        std::io::stdin().read_to_string(&mut prompt).unwrap();
    }
    // how often he was asked, for a journey that must ask nobody; not one word of what
    let book = std::env::current_exe().unwrap().with_file_name("asked.txt");
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(book) {
        let _ = writeln!(f, "{id}");
    }
    if prompt.contains("SLOW") {
        // it starts another one that would go on without it
        if !prompt.contains("CHILD") {
            let me = std::env::current_exe().unwrap();
            let mut c = std::process::Command::new(me)
                .args(["claude", "-p"])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            c.stdin.take().unwrap().write_all(b"SLOW CHILD").unwrap();
            std::fs::write("child.txt", c.id().to_string()).unwrap();
            std::thread::spawn(move || c.wait());
        }
        std::thread::sleep(std::time::Duration::from_secs(30));
    }
    if prompt.contains("LIMIT") || me_now["say"] == "limit" {
        eprintln!("You've hit your usage limit, someone@example.com");
        std::process::exit(1);
    }
    if prompt.contains("LOGIN") || me_now["say"] == "login" {
        eprintln!("Error: Not logged in");
        std::process::exit(1);
    }
    if prompt.contains("OFFLINE") || me_now["say"] == "net" {
        eprintln!("Error: getaddrinfo ENOTFOUND api.example.com");
        std::process::exit(1);
    }
    let mut text = format!("رد {id}: {} حرفاً", prompt.chars().count());
    // while the window is looked at by hand, they finish whole projects as the first version's made-up members do
    // (nothing of the app's own environment reaches a member, so it is told by where this copy of it stands)
    let me = std::env::current_exe().unwrap();
    let root = me
        .ancestors()
        .nth(3)
        .filter(|_| {
            me.parent().and_then(|d| d.file_name()).is_some_and(|d| d.to_string_lossy().starts_with("look-members"))
        })
        .map(std::path::Path::to_path_buf);
    if let Some(root) = &root {
        std::thread::sleep(std::time::Duration::from_millis(me_now["ms"].as_u64().unwrap_or(1200)));
        let mut c = std::process::Command::new("node");
        c.args(["scripts/pretend/fake-members.mjs", "--once"])
            .current_dir(root)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped());
        let mut c = c.spawn().unwrap();
        writeln!(c.stdin.take().unwrap(), "{}", json!({ "who": id, "text": prompt })).unwrap();
        let mut line = String::new();
        std::io::BufReader::new(c.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let _ = c.kill();
        let _ = c.wait();
        text = serde_json::from_str::<Value>(&line).unwrap()["reply"].as_str().unwrap().into();
    }
    // one thing is not found when the whole is checked
    if me_now["say"] == "miss"
        && let Ok(mut v) = serde_json::from_str::<Value>(&text)
        && let Some(last) = v["coverage"].as_array_mut().and_then(|a| a.last_mut())
    {
        last["ok"] = json!(false);
        last["note"] = json!("غير موجود في الصفحة");
        text = v.to_string();
    }
    // whatever has these words in it gets no useful answer from him
    if me_now["blank"].as_str().is_some_and(|w| prompt.contains(w)) {
        text = "تم.".into();
    }
    // what the leader puts together asks him two things first
    if prompt.contains("ASKME")
        && let Ok(mut v) = serde_json::from_str::<Value>(&text)
        && v["requirements"].is_array()
    {
        v["questions"] = json!([
            { "text": "وش لون الصفحة؟", "options": ["بني دافئ", "أخضر"] },
            { "text": "تبي زر طلب؟", "options": ["نعم", "لا"] }
        ]);
        text = v.to_string();
    }
    if prompt.contains("ولا تقل إن شيئاً نُفذ") {
        text = "الجواب: صفحة وحدة تكفي.\n\nالأسباب: القائمة قصيرة، والزائر يفتحها من الجوال.\n\nالخلاف: Gemini يفضّل صورة كبيرة في الأعلى، وClaude يقول إنها تبطّئ الصفحة.\n\nقرارك: صورة كبيرة أو صغيرة؟".into();
    }
    // a meeting, answers written apart, and what comes of them
    if prompt.contains("هذا اجتماع دعا له") {
        let first = prompt.contains("الجولة 1");
        text = match id {
            "claude" if first => "نؤجل الإطلاق أسبوعاً.\n\nدليلي أن حساب الضريبة لم يُجرّب بعد، وأول طلب خاطئ يكلفنا ثقة العميل.\n\nالموقف: معترض",
            "claude" => "أبقى على التأجيل، وأقبل اقتراح ChatGPT أن نفتح لعشرين عميلاً أولاً حتى نقيس الدفع الحقيقي.\n\nالموقف: موافق",
            "chatgpt" if first => "نطلق لعشرين عميلاً فقط، ونفتح للكل بعد ثلاثة أيام.\n\nالموقف: موافق",
            "chatgpt" => "العدد القليل يكشف خطأ الضريبة بدون خسارة كبيرة، ونوقف الطلبات إذا ظهر.\n\nالموقف: موافق",
            _ if first => "نطلق الآن، فالصفحة جاهزة والعملاء ينتظرون.\n\nالموقف: معترض",
            _ => "ما زلت أرى أن التأخير يضيّع موسم الشتاء كله ومبيعاته.\n\nالموقف: معترض",
        }
        .into();
    }
    if prompt.contains("اكتب محضره لصاحب المشروع") {
        text = "القرار: نفتح المتجر لعشرين عميلاً، ونفتحه للكل بعد أن يثبت حساب الضريبة.\nالأدلة:\n- حساب الضريبة لم يُجرّب بعد\n- عشرون طلباً تكفي لكشف الخطأ\nالخلاف:\n- Gemini يرى أن التأخير يضيّع الموسم\nالمخاطر:\n- تأخير ثلاثة أيام عن المنافسين".into();
    }
    if prompt.contains("يجيب غيرك عن السؤال نفسه") {
        text = match id {
            "claude" => "**نواة**\n\nاسم قصير يناسب مقهى النخلة، ويُقرأ من أول مرة.\n\n- سهل على اللوحة والكوب\n- يحتاج شعاراً يوضح أنه مقهى",
            "chatgpt" => "**مقهى النخلة**\n\nأبقوا الاسم كما هو. العملاء يعرفونه، وتغييره يكلف لوحة جديدة.\n\n- واضح بدون شرح\n- أطول على الكوب",
            _ => "**ظل النخلة**\n\nيوحي بالجلسة الهادئة، ويبقي كلمة النخلة التي يعرفها الناس.\n\n- دافئ وقريب\n- يشبه أسماء موجودة، فابحثوا قبل اعتماده",
        }
        .into();
    }
    if prompt.contains("يريد صاحب المشروع إجابة واحدة") {
        text =
            "**ظل النخلة**، مع «مقهى» تحتها بخط أصغر. أبقى كلمة النخلة التي يعرفها العملاء، وقصر الاسم على الكوب.".into();
    }
    if prompt.contains("ARGS") {
        text = a.join("\u{1f}");
    }
    if prompt.contains("Use your image generation tool") && prompt.contains("WORDS") {
        text = "وصفتها بالكلام فقط.".into();
    } else if prompt.contains("Use your image generation tool") {
        let picture =
            root.map_or_else(|| b"\x89PNG made".to_vec(), |r| std::fs::read(r.join("assets/icon-256.png")).unwrap());
        if prompt.contains("DRY") {
            text = "HTTP 429 RESOURCE_EXHAUSTED: You have exhausted your capacity on this model. Your quota will reset after 4h27m28s.".into();
        } else {
            std::fs::write("made.png", picture).unwrap();
            text = "made.png".into();
        }
    }
    match id {
        "claude" => {
            if has("--include-partial-messages") {
                say(json!({ "type": "stream_event", "event": { "delta": { "type": "text_delta", "text": "نكتب" } } }));
                say(
                    json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "1", "name": "Read", "input": { "file_path": "C:\\x\\a.js" } }] } }),
                );
                say(
                    json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "1" }] } }),
                );
            }
            say(
                json!({ "type": "rate_limit_event", "rate_limit_info": { "rateLimitType": "five_hour", "status": "allowed", "resetsAt": 1_893_456_000 } }),
            );
            say(
                json!({ "type": "result", "result": text, "usage": { "input_tokens": 5, "cache_read_input_tokens": 7, "output_tokens": 3 }, "modelUsage": { "m1": {} } }),
            );
        }
        "chatgpt" => {
            std::fs::write(after("-o"), &text).unwrap();
            say(json!({ "type": "turn.completed", "usage": { "input_tokens": 11, "output_tokens": 2 } }));
        }
        _ => {
            let r = json!({ "status": "SUCCESS", "response": text, "conversation_id": "none" });
            say(if has("stream-json") { json!({ "event": "result", "result": r }) } else { r });
        }
    }
}
