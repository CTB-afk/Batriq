//! The lab: what was tried, what failed, what needs his eye and what nobody checked, each with its proof. And the same on paper.
use super::*;
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD as B64;
use batriq_core::scene::is_done;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Bad,
    Look,
    Idle,
    Good,
}
impl Mark {
    fn sign(self) -> &'static str {
        match self {
            Mark::Bad => "bad",
            Mark::Look => "you",
            Mark::Idle => "ring",
            Mark::Good => "ok",
        }
    }
    fn word(self, l: Lang) -> &'static str {
        match self {
            Mark::Bad => l.t("Failed", "فشل"),
            Mark::Look => l.t("Needs a look", "يحتاج نظرك"),
            Mark::Idle => l.t("Not checked", "ما انفحص"),
            Mark::Good => l.t("Passed", "نجح"),
        }
    }
    fn of(q: &Value) -> Mark {
        match q.at("ok") {
            Value::Bool(true) => Mark::Good,
            Value::Bool(false) => Mark::Bad,
            _ if !q.l("list").is_empty() => Mark::Look,
            _ => Mark::Idle,
        }
    }
}
struct Line {
    mark: Mark,
    head: String,
    text: String,
    /// What the command said, in full.
    said: String,
}
fn screen(l: Lang, size: &str) -> &'static str {
    match size {
        "phone" => l.t("Phone", "الجوال"),
        "tablet" => l.t("Tablet", "التابلت"),
        "dark" => l.t("Dark theme", "المظهر الداكن"),
        _ => l.t("Computer", "الكمبيوتر"),
    }
}
fn share(l: Lang, d: &Value) -> String {
    let n = d.n("share") * 100.0;
    let n = if n < 1.0 { l.t("less than 1", "أقل من 1").to_string() } else { format!("{n:.0}") };
    say!(l, "{n}% of the picture is different", "تغيّر {n}% من الصورة")
}
/// The tests of the project belong to the files they ran on. Older ones prove nothing now.
fn fresh(r: &Value, t: &Value) -> bool {
    let x = t.at("tested");
    !x.is_null() && x.n("made") as usize == r.l("made").len()
}
fn tests(c: &Ctx, t: &Value) -> Vec<Line> {
    let (l, r, x) = (c.l, c.room(), t.at("tested"));
    if x.b("skipped") {
        let head = c.t("The project's tests", "اختبارات المشروع");
        return vec![Line { mark: Mark::Idle, head, text: c.said(x.s("skipped")), said: String::new() }];
    }
    let old =
        if fresh(r, t) { "" } else { l.t("Files changed after that. ", "تغيّرت الملفات بعدها. ") };
    x.l("runs")
        .iter()
        .map(|q| {
            let (name, bad, all) = (q.s("command"), q.n("failed"), q.n("failed") + q.n("passed"));
            let mark = match q.at("ok") {
                Value::Bool(true) => Mark::Good,
                Value::Bool(false) => Mark::Bad,
                _ => Mark::Idle,
            };
            let head = match mark {
                Mark::Good if all > 0.0 => {
                    say!(l, "The project's tests: {all} passed", "اختبارات المشروع: نجحت كلها ({all})")
                }
                Mark::Good => c.t("The project's tests passed", "نجحت اختبارات المشروع"),
                Mark::Bad if all > 0.0 => {
                    say!(l, "The project's tests: {bad} of {all} failed", "اختبارات المشروع: فشل {bad} من {all}")
                }
                Mark::Bad => c.t("The project's tests failed", "فشلت اختبارات المشروع"),
                _ => c.t("The project's tests did not run", "ما انشغلت اختبارات المشروع"),
            };
            let first =
                if mark == Mark::Good { String::new() } else { c.said(q.s("said").lines().next().unwrap_or("")) };
            let mut text = format!("{old}{name} · {}", c.when(x.at("at")));
            if !first.is_empty() {
                text += &format!("\n{}", batriq_core::text::short(&first, 180));
            }
            Line {
                mark: if old.is_empty() || mark == Mark::Bad { mark } else { Mark::Idle },
                head,
                text,
                said: q.s("said").into(),
            }
        })
        .collect()
}
fn trials(c: &Ctx, x: &Value) -> Vec<Line> {
    let one = |q: &Value| {
        let list = strs(q.l("list")).iter().map(|x| format!("• {}", c.said(x))).collect::<Vec<_>>();
        let note = Some(c.said(q.s("note"))).filter(|n| !n.is_empty());
        let text = note.into_iter().chain(list).collect::<Vec<_>>().join("\n");
        Line { mark: Mark::of(q), head: c.said(q.s("text")), text, said: String::new() }
    };
    x.l("lab").iter().map(one).collect()
}
fn sum(l: Lang, all: &[Line]) -> String {
    let n = |m: Mark| all.iter().filter(|x| x.mark == m).count();
    let words = [
        (n(Mark::Good), l.t("passed", "نجح")),
        (n(Mark::Bad), l.t("failed", "فشل")),
        (n(Mark::Look), l.t("to look at", "يحتاج نظرك")),
        (n(Mark::Idle), l.t("not checked", "ما انفحص")),
    ];
    let one =
        |(n, w): (usize, &str)| (n > 0).then(|| if l == Lang::En { format!("{n} {w}") } else { format!("{w} {n}") });
    words.into_iter().filter_map(one).collect::<Vec<_>>().join(l.t(", ", "، "))
}
/// The project's tests are what keeps it from being called ready.
pub fn holds(t: &Value) -> bool {
    t.s("status") == "attention" && t.at("gate").l("items").iter().any(|i| i.s("key") == "tests" && i.at("ok") == false)
}
/// And they wait for nothing but his yes.
pub fn waits(c: &Ctx, t: &Value) -> bool {
    let x = c.room().at("tests");
    holds(t) && x.b("can") && !x.b("on")
}
/// The tests wait for him: they run the project's own code on his computer.
fn ask(s: &mut Sheet, c: &Ctx, t: &Value) {
    let (l, x) = (c.l, c.room().at("tests"));
    if x.is_null() {
        return;
    }
    let names = strs(x.l("commands")).join(l.t(", ", "، "));
    let waits = holds(t);
    let without = || {
        act(
            l.t("Take it without them", "سلّموه بدونها"),
            sure(
                l.t("Take the project without its tests?", "تستلم المشروع بدون اختباراته؟"),
                l.t("The report keeps saying that they were not passed.", "يبقى مكتوباً في التقرير إنها ما نجحت."),
                l.t("Take it", "سلّموه"),
                &cmd(&["task", t.s("id"), "untested"]),
            ),
        )
    };
    let again = || act(l.t("Run the tests", "شغّلوا الاختبارات"), "tests-now").icon("play");
    if x.b("on") {
        let mut a = if c.idle() { vec![again()] } else { vec![] };
        if waits && c.idle() {
            a.push(without());
        }
        if !x.b("full") {
            a.push(act(l.t("Take the permission back", "اسحب السماح"), cmd(&["tests", "off"])));
        }
        return s.acts(a);
    }
    let names = Some(names).filter(|n| !n.is_empty()).unwrap_or_default();
    s.card("warn", |s| {
        if !x.b("can") {
            let why = strs(x.l("missing")).first().map_or_else(
                || c.t("The rights of this project do not let any command run.", "صلاحيات المشروع تمنع تشغيل الأوامر."),
                |w| c.said(w),
            );
            s.row("ring", say!(l, "The project's tests cannot run here ({names})", "اختبارات المشروع ما تقدر تشتغل هنا ({names})"), why);
        } else {
            s.row(
                "play",
                say!(l, "{names} runs the project's code on your computer", "{names} يشغّل كود المشروع على جهازك"),
                if x.b("changed") {
                    l.t("What decides the command changed after you allowed it. Look at the change before you allow it again.", "تغيّر الملف اللي يحدد الأمر بعد ما سمحت به. راجع التغيير قبل ما تسمح به من جديد.")
                } else {
                    l.t("On a temporary copy that is removed afterwards, for 5 minutes at most. It is not walled off from your computer.", "على نسخة مؤقتة تنحذف بعدها، وبحد 5 دقائق. ما هي معزولة عن جهازك.")
                },
            );
        }
        let mut a = vec![];
        if x.b("can") {
            a.push(act(l.t("Allow it", "اسمح به"), cmd(&["tests", "on"])).go());
        }
        if waits && c.idle() {
            a.push(without());
        }
        s.acts(a);
    });
}
fn looks(s: &mut Sheet, c: &Ctx, t: &Value) {
    let (l, x) = (c.l, t.at("trial"));
    let open: Vec<(&String, &Value)> =
        x.at("diffs").as_object().into_iter().flatten().filter(|d| !d.1.b("meant")).collect();
    if open.is_empty() {
        return;
    }
    s.head(l.t("What changed in its look", "وش تغيّر في الشكل"));
    for (size, d) in &open {
        let calm = d.b("calm");
        s.row(
            if calm { "you" } else { "dot" },
            format!("{}: {}", screen(l, size), share(l, d)),
            if calm {
                l.t(
                    "It changed though no file was written since the last trial. It may not be meant.",
                    "تغيّر وما انكتب ملف بعد آخر تجربة. قد يكون غير مقصود.",
                )
            } else {
                l.t("Since the last trial. The change is framed in red.", "عن آخر تجربة. التغيير داخل إطار أحمر.")
            },
        );
        let two = [c.pic(d.s("was"), l.t("Before", "قبل")), c.pic(d.s("picture"), l.t("Now", "الآن"))];
        let two: Vec<Pic> = two.into_iter().flatten().map(|p| Pic { tall: *size == "phone", ..p }).collect();
        if !two.is_empty() {
            let row = s.add("pics");
            (row.pics, row.share) = (two, 420.0);
        }
    }
    let names = open.iter().map(|d| screen(l, d.0)).collect::<Vec<_>>().join(l.t(", ", "، "));
    let text = say!(
        l,
        "The look of the page changed ({names}), and I did not ask for it. Put it back as it was, and keep the rest of the work.",
        "شكل الصفحة تغيّر ({names}) وأنا ما طلبته. رجّعوه مثل ما كان، وخلّوا باقي الشغل كما هو."
    );
    s.acts([
        act(l.t("It is meant", "مقصود"), cmd(&["looks-ok", t.s("id")])),
        act(l.t("Put it back as it was", "رجّعوه مثل ما كان"), cmd(&["write", &text, "again"])),
    ]);
}
/// Is there anything the lab could show of this task?
pub fn any(c: &Ctx, t: &Value) -> bool {
    !t.at("trial").l("lab").is_empty() || !t.at("tested").is_null() || !c.room().at("tests").is_null()
}
pub fn section(s: &mut Sheet, c: &Ctx, t: &Value) {
    if !any(c, t) {
        return;
    }
    let (l, r, x) = (c.l, c.room(), t.at("trial"));
    let mut all = tests(c, t);
    all.extend(trials(c, x));
    all.sort_by_key(|x| x.mark as u8);
    let n = sum(l, &all);
    let title = if n.is_empty() {
        c.t("The lab", "مختبر الجودة")
    } else {
        say!(l, "The lab: {n}", "مختبر الجودة: {n}")
    };
    s.head(title);
    if r.at("turn").s("kind") == "test" {
        s.row(
            "on",
            l.t("The project's tests are running now", "اختبارات المشروع شغالة الآن"),
            l.t("On a temporary copy, for 5 minutes at most.", "على نسخة مؤقتة، وبحد 5 دقائق."),
        );
    }
    let first = waits(c, t);
    if first {
        ask(s, c, t);
    }
    let show = |s: &mut Sheet, x: &Line| {
        s.row(x.mark.sign(), x.head.as_str(), x.text.as_str());
        if x.mark == Mark::Bad && !x.said.is_empty() {
            let key = format!("said-{}-{}", t.s("id"), x.head);
            s.fold(
                &key,
                l.t("What it said, and how to run it yourself", "وش قال، وكيف تشغّله بنفسك"),
                false,
                |s| {
                    let one = strs(r.at("tests").l("commands")).join(" ");
                    s.row("play", say!(l, "In the project's folder: {one}", "من داخل مجلد المشروع: {one}"), "");
                    s.say(x.said.as_str());
                },
            );
        }
    };
    let good = all.iter().filter(|x| x.mark == Mark::Good).count();
    all.iter().filter(|x| x.mark != Mark::Good).for_each(|x| show(s, x));
    if good > 0 {
        let head = say!(l, "What passed ({good})", "اللي نجح ({good})");
        s.fold(&format!("good-{}", t.s("id")), head, false, |s| {
            all.iter().filter(|x| x.mark == Mark::Good).for_each(|x| show(s, x));
        });
    }
    if !first {
        ask(s, c, t);
    }
    looks(s, c, t);
    let more = ["tablet", "dark"].map(|k| (k, x.at("shots").s(k))).into_iter().filter(|x| !x.1.is_empty());
    let more: Vec<Pic> = more.filter_map(|(k, f)| c.pic(f, screen(l, k))).collect();
    if !more.is_empty() {
        s.fold(
            &format!("more-{}", t.s("id")),
            l.t("Tablet and dark theme", "التابلت والمظهر الداكن"),
            false,
            |s| {
                let row = s.add("pics");
                (row.pics, row.share) = (more, 420.0);
            },
        );
    }
    past(s, c, t);
    let paper = t.s("paper");
    if c.file(paper).is_some() {
        s.row(
            "ok",
            l.t("The report is kept in the project's drafts", "التقرير محفوظ في مسودات المشروع"),
            paper.trim_start_matches("drafts/"),
        )
        .act(act(l.t("Open", "افتحه"), cmd(&["open", paper])));
    }
    if !all.is_empty() && c.idle() {
        // the report offers it already when something there calls for it
        let calm = x.l("faults").is_empty() && x.n("made") as usize == r.l("made").len();
        let again = !x.is_null() && !x.b("skipped") && calm;
        let again = again.then(|| act(l.t("Try it again", "جرّبوها مرة ثانية"), "try"));
        let keep =
            act(l.t("Keep the quality report", "احفظ تقرير الجودة"), cmd(&["quality-keep", t.s("id")])).icon("save");
        s.acts(again.into_iter().chain([keep]));
    }
}
/// What came of the trials before, so a repair can be seen beside what it repaired.
fn past(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    let mut all: Vec<(&str, bool, String, String)> = vec![];
    for x in t.l("trials") {
        let faults = x.l("faults");
        let text = faults.iter().map(|f| format!("• {}", f.s("text"))).collect::<Vec<_>>().join("\n");
        let n = faults.len();
        all.push((
            x.s("at"),
            n == 0,
            if n == 0 {
                c.t("The page opened without errors", "انفتحت الصفحة بلا أخطاء")
            } else {
                say!(l, "Errors on the page: {n}", "أخطاء في الصفحة: {n}")
            },
            text,
        ));
    }
    for x in t.l("testedBefore") {
        let runs = x.l("runs");
        let bad: Vec<&Value> = runs.iter().filter(|q| q.at("ok") == false).collect();
        let text = bad.iter().map(|q| format!("• {}: {}", q.s("command"), batriq_core::text::short(q.s("said"), 180)));
        all.push((
            x.s("at"),
            bad.is_empty(),
            if bad.is_empty() {
                c.t("The project's tests passed", "نجحت اختبارات المشروع")
            } else {
                c.t("The project's tests failed", "فشلت اختبارات المشروع")
            },
            text.collect::<Vec<_>>().join("\n"),
        ));
    }
    if all.is_empty() {
        return;
    }
    all.sort_by(|a, b| b.0.cmp(a.0));
    let n = all.len();
    s.fold(
        &format!("past-{}", t.s("id")),
        say!(l, "Earlier results ({n})", "النتائج السابقة ({n})"),
        false,
        |s| {
            for (at, ok, head, text) in all {
                s.row(if ok { "ok" } else { "bad" }, head, text).side(c.when(&at.into()), "");
            }
        },
    );
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
const LOOK: &str = "body{font:15px/1.7 'Segoe UI',Tahoma,sans-serif;max-width:860px;margin:32px auto;padding:0 20px;color:#1c1d20;background:#fff}h1{font-size:24px}h2{font-size:17px;margin-top:32px}table{width:100%;border-collapse:collapse}td,th{text-align:start;vertical-align:top;padding:8px;border-bottom:1px solid #ddd}th{color:#666;font-weight:600}.bad{color:#b3261e}.good{color:#18794e}.look{color:#8a5a00}.idle{color:#666}pre{direction:ltr;text-align:left;white-space:pre-wrap;background:#f5f5f6;padding:12px;border-radius:8px}figure{display:inline-block;margin:8px;vertical-align:top}figure img{max-width:360px;max-height:420px;border:1px solid #ddd}p.meta{color:#666}";
/// The whole of it as one page that opens anywhere: each requirement, how it was tested, its proof; and what was not checked is said.
pub fn paper(c: &Ctx, t: &Value) -> String {
    let (l, r, x) = (c.l, c.room(), t.at("trial"));
    let class = |m: Mark| ["bad", "look", "idle", "good"][m as usize];
    let cell = |m: Mark| format!("<td class=\"{}\">{}</td>", class(m), m.word(l));
    let name = c.named(r).0;
    let mut lab = tests(c, t);
    lab.extend(trials(c, x));
    lab.sort_by_key(|x| x.mark as u8);
    let mut out = format!(
        "<!doctype html><html lang=\"{}\" dir=\"{}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{}</title><style>{LOOK}</style>",
        l.t("en", "ar"),
        l.t("ltr", "rtl"),
        esc(&format!("{} · {}", l.t("Quality report", "تقرير الجودة"), name))
    );
    let gate = t.at("gate");
    out += &format!("<h1>{} · {}</h1>", l.t("Quality report", "تقرير الجودة"), esc(&name));
    out += &format!("<p class=\"meta\">{}</p>", esc(&batriq_core::words::brief(t.s("text"), 400)));
    let (m, w) = if t.s("status") == "done" {
        (Mark::Good, l.t("Handed over: everything it had to pass, it passed.", "سُلّم: نجح في كل ما يُشترط للتسليم."))
    } else {
        (Mark::Bad, l.t("Not handed over yet.", "ما سُلّم بعد."))
    };
    out += &format!("<p class=\"{}\"><b>{w}</b></p>", class(m));
    if t.b("untested") {
        out += &format!(
            "<p class=\"look\">{}</p>",
            l.t("The owner took it without the project's own tests.", "استلمه صاحبه بدون اختبارات المشروع.")
        );
    }
    let table = |out: &mut String, title: &str, heads: &[&str], rows: String| {
        if !rows.is_empty() {
            let heads = heads.iter().map(|h| format!("<th>{h}</th>")).collect::<String>();
            *out += &format!("<h2>{title}</h2><table><tr>{heads}</tr>{rows}</table>");
        }
    };
    let goals = t.l("goals");
    let mut rows = String::new();
    for q in t.l("reqs") {
        let mark = Mark::of(q);
        let how = if q.b("try") { q.s("try") } else { l.t("Not written", "ما انكتبت") };
        let files: Vec<&str> =
            goals.iter().filter(|g| is_done(g) && g.l("covers").contains(q.at("id"))).map(|g| g.s("file")).collect();
        let mut proof = vec![q.s("note").to_string(), q.s("quote").to_string(), q.s("file").to_string()];
        if !q.b("file") {
            proof.push(files.join(", "));
        }
        proof.retain(|p| !p.is_empty());
        let proof = if proof.is_empty() { l.t("None", "ما فيه").into() } else { proof.join("\n") };
        rows += &format!(
            "<tr><td>{}</td>{}<td>{}</td><td>{}</td></tr>",
            esc(q.s("text")),
            cell(mark),
            esc(how),
            esc(&proof).replace('\n', "<br>")
        );
    }
    let heads = [
        l.t("Requirement", "المتطلب"),
        l.t("Result", "النتيجة"),
        l.t("How to try it", "كيف يُجرّب"),
        l.t("Proof", "الدليل"),
    ];
    table(&mut out, l.t("What was asked for", "المطلوب"), &heads, rows);
    let line = |x: &Line| {
        format!("<tr><td>{}</td>{}<td>{}</td></tr>", esc(&x.head), cell(x.mark), esc(&x.text).replace('\n', "<br>"))
    };
    let heads = [l.t("Test", "الفحص"), l.t("Result", "النتيجة"), l.t("What came of it", "وش طلع")];
    table(&mut out, l.t("The lab", "مختبر الجودة"), &heads, lab.iter().map(line).collect());
    let item = |i: &Value| {
        let (note, list) = (c.said(i.s("note")), strs(i.l("list")).join("\n"));
        let text = [note.as_str(), &list].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("\n");
        format!(
            "<tr><td>{}</td>{}<td>{}</td></tr>",
            esc(&c.said(i.s("text"))),
            cell(Mark::of(i)),
            esc(&text).replace('\n', "<br>")
        )
    };
    table(&mut out, l.t("What handing over needs", "شروط التسليم"), &heads, gate.l("items").iter().map(item).collect());
    for x in lab.iter().filter(|x| x.mark == Mark::Bad && !x.said.is_empty()) {
        out += &format!("<h2>{}</h2><pre>{}</pre>", esc(&x.head), esc(&x.said));
    }
    let pic = |rel: &str, label: &str| {
        let Some(b) = c.file(rel).and_then(|f| std::fs::read(f).ok()) else { return String::new() };
        let kind = if rel.ends_with(".png") { "png" } else { "jpeg" };
        format!(
            "<figure><img alt=\"{0}\" src=\"data:image/{kind};base64,{1}\"><figcaption>{0}</figcaption></figure>",
            esc(label),
            B64.encode(b)
        )
    };
    let shots: String = x
        .at("shots")
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, f)| pic(f.as_str().unwrap_or(""), screen(l, k)))
        .collect();
    if !shots.is_empty() {
        out += &format!("<h2>{}</h2>{shots}", l.t("Pictures", "الصور"));
    }
    for (k, d) in x.at("diffs").as_object().into_iter().flatten() {
        let name = format!("{}: {}", screen(l, k), share(l, d));
        out += &format!(
            "<h2>{}</h2>{}{}",
            esc(&name),
            pic(d.s("was"), l.t("Before", "قبل")),
            pic(d.s("picture"), l.t("Now", "الآن"))
        );
    }
    out + "</html>\n"
}
