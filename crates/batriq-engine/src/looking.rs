//! What was looked up, opening the result in a browser, and the gate at the end of a task.
use crate::desk::name;
use crate::kit::{reason, slip};
use crate::rights::May;
use crate::*;
use batriq_core::answers::{Cited, Studied, lacks_picture, local_problems};
use batriq_core::clock::note;
use batriq_core::errors::need;
use batriq_core::gate::{Door, judge};
use batriq_core::memory::secret;
use batriq_core::model::{Advice, Fault, Gate, GateItem, Good, Op, Slip};
use batriq_core::orders::orders;
use batriq_core::project::{has, inside, read_text};
use batriq_core::re;
use batriq_core::skills::Proposal;
use batriq_core::sources::field_guide;
use batriq_core::text::{Find, head, short, trim};
use batriq_core::words::nof;
use batriq_system::trial::{LEFT, MOST_PAGES, PAGES, SHOP};

/// Proposals that wait for the owner. Beyond this nobody adds one by himself.
const MAX_WAIT: usize = 30;

/// What somebody brought from the internet, after the app opened each source itself.
pub(crate) struct Got {
    pub said: Studied,
    pub found: Vec<Fact>,
    pub dead: u32,
}
pub(crate) fn to_open(l: &[Cited]) -> Vec<Fact> {
    let one = |c: &Cited| Fact {
        text: c.text.clone(),
        url: c.url.clone(),
        title: c.title.clone(),
        quote: c.quote.clone(),
        ..Default::default()
    };
    l.iter().map(one).collect()
}
impl Got {
    pub fn new(said: Studied, l: Vec<Fact>) -> Got {
        let names: Vec<String> = said.found.iter().map(|c| c.title.clone()).collect();
        let (found, dead) = batriq_core::links::opened(&names, l);
        Got { said, dead: dead as u32, found }
    }
}
fn clean(x: &str) -> bool {
    !orders(x) && !secret(x)
}
fn delivered(f: &str) -> bool {
    re!(r"\.(html?|css|scss|m?js|jsx|tsx?|vue|svelte|json|svg|png|jpe?g|webp|gif)$", "i").is(f)
}
/// Is this path in the project, or planned?
pub(crate) fn known<'a>(root: Option<&'a Path>, t: &'a Task) -> impl Fn(&str) -> bool + 'a {
    move |f| {
        let stem = |x: &str| re!(r"\.\w+$").swap(f, "") == x;
        let planned = |g: &batriq_core::model::Goal| {
            g.file.as_deref() == Some(f)
                || g.awaited.as_deref() == Some(f)
                || (!g.done() && g.stem.as_deref().is_some_and(stem))
        };
        let Some(root) = root else { return false };
        inside(root, f).is_some() && (root.join(f).exists() || t.goals.iter().any(planned))
    }
}
fn blocks(g: Option<&Gate>) -> String {
    let l: Vec<_> = g.iter().flat_map(|g| &g.items).filter(|i| i.ok == Some(false)).collect();
    serde_json::to_string(&l).unwrap_or_default()
}

impl Rooms {
    // ---- what was looked up ----
    pub(crate) fn found(&mut self, room: &mut Room, t: usize, by: Who, g: Got) {
        let task = &mut room.tasks[t];
        let id = task.id.clone();
        let s = task.study.get_or_insert_default();
        s.heard.push(by);
        if !g.said.needed {
            let text = format!("هذا الطلب ما يحتاج بحثاً. {}", g.said.why);
            self.say(room, by, trim(&text), json!({ "task": id, "study": true }));
            return;
        }
        let bad = g.found.iter().filter(|f| !clean(&f.text)).count() as u32;
        let mine = add_facts(&mut s.found, g.found, by);
        s.dead += g.dead;
        s.lost += g.said.lost + bad;
        let advice = g.said.advice;
        if !advice.is_empty() && clean(&advice) {
            s.advice.push(Advice { by: Some(by), text: advice.clone(), ..Default::default() });
        }
        s.unknown.extend(g.said.unknown.into_iter().filter(|x| clean(x)));
        if let Some(Value::Object(mut k)) = g.said.skill {
            k.insert("by".into(), json!(by));
            s.skill = Some(k.into());
        }
        let first = if mine.is_empty() {
            "بحثت وما رجعت بمصدر ينفتح.".to_string()
        } else {
            let l = mine.iter().map(|f| format!("{} ({})", f.text, f.site));
            format!("بحثت ورجعت بهذه المعلومات:\n{}", dashes(l))
        };
        let text = parts([Some(first), Some(advice)], "\n\n");
        self.say(room, by, text, json!({ "task": id, "study": true }));
    }
    /// Sources that came with an opinion from a website: opened by the app like any other, before the next one speaks.
    pub(crate) fn cited(&mut self, room: &mut Room, t: usize, by: Who, g: Got) {
        let task = &mut room.tasks[t];
        let id = task.id.clone();
        let s = task.study.get_or_insert_default();
        let bad = g.found.iter().filter(|f| !clean(&f.text)).count() as u32;
        let mine = add_facts(&mut s.found, g.found, by);
        let out = g.dead + g.said.lost + bad;
        s.dead += g.dead;
        s.lost += out - g.dead;
        let n = |state: &str| mine.iter().filter(|f| f.state == state).count();
        let kept = if mine.is_empty() {
            "ما بقي منها شيء".to_string()
        } else {
            let shut = match n("closed") {
                0 => String::new(),
                n => format!("، و{n} موقعها ما سمح لنا نفتحها"),
            };
            format!("بقي {}، و{} منها وجدنا نصها في الصفحة{shut}", mine.len(), n("read"))
        };
        let gone = if out > 0 {
            format!(". شلنا {out} لأن رابطها ما يعمل أو نصها ما يصلح")
        } else {
            String::new()
        };
        let text = format!("فتحنا مصادر {}: {kept}{gone}.", by.name());
        self.say(room, Who::App, text, json!({ "task": id, "study": true }));
    }
    /// What was gathered, counted by the app; and a skill made of it, which waits for the owner like any other.
    pub(crate) fn studied(&mut self, room: &mut Room, t: usize) {
        let title = name(room);
        let task = &mut room.tasks[t];
        let id = task.id.clone();
        let s = task.study.get_or_insert_default();
        s.found.sort_by_key(|f| match f.state.as_str() {
            "read" => 0,
            "open" => 1,
            _ => 2,
        });
        s.unknown = unique(std::mem::take(&mut s.unknown));
        s.unknown.truncate(8);
        let draft = s.skill.take();
        let said = Studied { skill: draft.clone(), ..Default::default() };
        let steps = field_guide(&said, &s.found, |x| orders(x) || secret(x));
        let (found, dead, lost) = (s.found.clone(), s.dead, s.lost);
        if !steps.is_empty() {
            let text = format!(
                "نستخدم {} إرشادات في هذه المهمة تلقائياً. تقدر تراجعها في الخطة. موافقتك تخص حفظ المهارة للمستقبل فقط.",
                steps.len()
            );
            task.field_guide = steps;
            self.say(room, Who::App, text, json!({ "task": id, "study": true }));
        }
        if found.is_empty() && dead == 0 && lost == 0 {
            return;
        }
        let sites = |l: &[&Fact]| unique(l.iter().map(|f| f.site.as_str())).len();
        let open: Vec<&Fact> = found.iter().filter(|f| f.state != "closed").collect();
        let mut kept = String::new();
        if let Some(mut d) = draft.filter(|_| sites(&open) > 1 && self.skills.proposals.len() < MAX_WAIT) {
            for k in ["steps", "avoid"] {
                let l = d[k].as_array().into_iter().flatten();
                let l: Vec<Value> = l.filter(|x| !x.as_str().is_some_and(orders)).cloned().collect();
                d[k] = l.into();
            }
            d["facts"] = json!(open);
            let p = Proposal {
                kind: Some("study".into()),
                by: d["by"].as_str().and_then(Who::read),
                room: Some(room.id.clone()),
                title: Some(title),
                task: Some(id.clone()),
                ..Default::default()
            };
            let refused = batriq_core::skills::shape(&d)
                .is_ok_and(|draft| self.skills.refused.contains(&Proposal { draft, ..Default::default() }.mark()));
            if !refused && self.skills.offer(p, &d).is_ok() {
                self.dirty.skills = true;
                let name = head(d["name"].as_str().unwrap_or(""), 80).to_string();
                kept = format!(" وجهزوا منها مهارة «{name}» تنتظر موافقتك في صفحة المهارات.");
            }
        }
        let n = |state: &str| found.iter().filter(|f| f.state == state).count();
        let some = |n: usize, s: &str| if n > 0 { format!("، و{n} {s}") } else { String::new() };
        let first = if found.is_empty() {
            "ما طلع من البحث مصدر ينفتح، فيشتغلون بخبرتهم العامة.".to_string()
        } else {
            format!(
                "جمعوا {} معلومات من {} مواقع. فتحنا المصادر وتأكدنا: {} وجدنا نصها في الصفحة{}{}.",
                found.len(),
                sites(&found.iter().collect::<Vec<_>>()),
                n("read"),
                some(n("open"), "انفتحت وما لقينا النص حرفياً"),
                some(n("closed"), "ما سمح موقعها نفتحها")
            )
        };
        let gone = if dead + lost > 0 {
            format!(" شلنا {} لأن رابطها ما يعمل أو نصها ما يصلح.", dead + lost)
        } else {
            String::new()
        };
        let learned = !kept.is_empty();
        let text = format!("{first}{gone}{kept}");
        self.say(room, Who::App, text, json!({ "task": id, "study": true, "learned": learned }));
    }

    // ---- the end of a task ----
    pub(crate) fn end(&mut self, room: &mut Room, t: usize) -> Act {
        let id = room.tasks[t].id.clone();
        if room.tasks[t].status == TaskState::Running && crate::steer::unheard(&room.tasks[t]) {
            let x = &mut room.tasks[t];
            x.steers.iter_mut().for_each(|s| s.again = true);
            crate::project::reopen(x);
            self.say(room, Who::App, "وصل توجيهك وهم يخلصون، فيدققون مرة ثانية وهو معهم.", json!({ "task": id }));
            self.save(room);
            self.later.push_back(Later::Next(room.id.clone()));
            return Ok(());
        }
        room.waiting.retain(|q| q.task.as_ref() != Some(&id));
        let _ = std::fs::remove_file(self.dir(room, REFUSED));
        self.drop_turns(room, |q| q.task.as_ref() == Some(&id) && q.kind == Kind::Study);
        let root = self.base(room)?;
        let task = &room.tasks[t];
        let crew = self.crew(room, task.solo);
        let limits = self.limits(room, Some(task));
        let late: Vec<String> =
            room.made.iter().skip(task.base.unwrap_or(room.made.len())).map(|m| m.file.clone()).collect();
        let bad = |f: &str| {
            let body = read_text(&root, f, 2_000_000);
            let mut bad = body.map_or(vec![], |b| local_problems(f, &b, known(Some(&root), task)));
            // a whole project handed over tells its missing pictures by themselves
            bad.retain(|b| task.drive.is_none() || !lacks_picture(b));
            bad
        };
        let mut gate = judge(
            task,
            &Door {
                root: &root,
                limits: &limits,
                late: &late,
                alone: &|m| !crew.iter().any(|x| *x != m && self.auto(*x)),
                bad: &bad,
                can_try: self.can.try_pages,
                tests: self.tests_at_the_door(room, task),
            },
        );
        self.verdict(room, t, &mut gate);
        let task = &room.tasks[t];
        let same = blocks(task.gate.as_ref()) == blocks(Some(&gate)) && task.gate.is_some();
        if gate.pass {
            room.good =
                Some(Good { made: room.made.len(), at: gate.at.clone(), kind: "gate".into(), ..Default::default() });
        } else if !same && task.drive.is_none() {
            let line = |i: &batriq_core::model::GateItem| {
                let note = if i.note.is_empty() { String::new() } else { format!(": {}", i.note) };
                let some: Vec<&str> = i.list.iter().take(4).map(String::as_str).collect();
                let list =
                    if some.is_empty() || i.key == "reqs" { String::new() } else { format!(" ({})", some.join("، ")) };
                format!("{}{note}{list}", i.text)
            };
            let l = dashes(gate.items.iter().filter(|i| i.ok == Some(false)).map(line));
            // each on a line of its own, short: the whole of it is in the result
            let lacks = task.reqs.iter().flatten().filter(|r| r.ok != Some(true) && !r.owner);
            let lacks: Vec<String> = lacks.map(|r| reason(&short(&r.text, 70), &short(&r.note, 130))).collect();
            let more = if lacks.len() > 8 { format!("\nو{} غيرها.", lacks.len() - 8) } else { String::new() };
            let lacks = dashes(lacks.into_iter().take(8));
            let lacks = if lacks.is_empty() {
                lacks
            } else {
                format!("\n\nالناقص:\n{lacks}{more}\nوالتفاصيل كاملة في «النتيجة».")
            };
            let his = task.reqs.iter().flatten().filter(|r| r.owner && r.ok != Some(true));
            let his = dashes(his.map(|r| reason(&short(&r.text, 70), &r.note)));
            let his = if his.is_empty() {
                his
            } else {
                format!("\n\nهذا ينتظر قرارك، وما يصلحه تعديل ملف:\n{his}")
            };
            let text = format!("ما سلّمناه كمشروع جاهز. الذي منع التسليم:\n{l}{lacks}{his}");
            self.say(room, Who::App, text, json!({ "task": id, "gate": true }));
        }
        let task = &mut room.tasks[t];
        task.status = if gate.pass { TaskState::Done } else { TaskState::Attention };
        task.gate = Some(gate);
        task.ended = Some(now());
        if !same {
            self.came_back(room, t);
        }
        self.experience(room, t);
        self.finished(room, t);
        self.save(room);
        Ok(())
    }

    // ---- opening the result before anyone calls it ready ----
    /// Something this task delivered can change the page, and it was not tried since.
    pub(crate) fn due_a_trial(&mut self, room: &mut Room, t: usize) -> bool {
        let task = &room.tasks[t];
        let made = room.made.len();
        let tried = task.trial.as_ref().is_some_and(|x| x.made == made);
        if !self.can.try_pages || tried || !task.goals.iter().any(|g| g.done() && delivered(g.path())) {
            return false;
        }
        let task = task.id.clone();
        if self.wants(room, Who::App, Op::Pages, t, None) == May::No {
            let why = "ما فتحنا الصفحة للتجربة، لأن صلاحيات المشروع تمنعها.";
            room.tasks[t].trial = Some(Trial { made, at: now(), skipped: Some(why.into()), ..Default::default() });
            return false;
        }
        if self.dev_state(room).is_some_and(|d| d.changed) {
            let why = "تغيّر package.json أو إعدادات vite بعد أن سمحت بالتشغيل، فلم أشغّله. راجع التغيير، ثم اسمح به من جديد من تبويب الملفات.";
            let id = task;
            room.tasks[t].trial = Some(Trial { made, at: now(), skipped: Some(why.into()), ..Default::default() });
            self.say(room, Who::App, why, json!({ "task": id, "trial": true }));
            return false;
        }
        !self.pages(room).is_empty()
    }
    /// No member and no subscription is involved: the app itself opens the page in a hidden browser.
    pub(crate) fn try_out(&mut self, room: &mut Room, t: usize) -> Act {
        if self.wants(room, Who::App, Op::Pages, t, None) != May::Yes {
            self.save(room);
            return Ok(());
        }
        let root = self.base(room)?;
        let pages = self.pages(room);
        let dev = if self.dev_state(room).is_some_and(|d| d.on) {
            batriq_system::dev::dev_of(&root).map(|d| d.mark)
        } else {
            None
        };
        let task = &room.tasks[t];
        let coming = task.goals.iter().filter(|g| !g.done()).filter_map(|g| g.awaited.clone()).collect();
        let mut q = Turn {
            id: fresh(),
            since: now(),
            kind: Kind::Try,
            member: Some(Who::App),
            task: Some(task.id.clone()),
            ..Default::default()
        };
        q.more.insert("made".into(), room.made.len().into());
        self.running.insert(q.id.clone());
        self.out.push(Do::Try { turn: q.id.clone(), root, pages, coming, dev });
        room.turn = Some(q);
        self.save(room);
        Ok(())
    }
    /// The page was opened, or could not be.
    pub fn tried(&mut self, turn: &str, r: Result<Seen, Fail>) {
        self.running.remove(turn);
        let Some(id) = self.room_of(turn) else { return };
        self.with(&id, |s, room| {
            let q = room.turn.take_if(|q| q.id == turn);
            let task = q.as_ref().and_then(|q| room.tasks.iter().position(|t| Some(&t.id) == q.task.as_ref()));
            if let (Some(q), Some(t)) = (q, task) {
                let r = match r {
                    Ok(r) => Some(r),
                    // the owner stopped the task: it is tried again when they go on
                    Err(e) if e.kind == Trouble::Stopped || q.dropped => None,
                    Err(e) => {
                        tracing::error!("{}", e.text);
                        let why = "تعثّرت التجربة قبل أن تكتمل. افتح الصفحة وجرّبها بنفسك.";
                        Some(Seen {
                            trial: Trial { skipped: Some(why.into()), ..Default::default() },
                            ..Default::default()
                        })
                    }
                };
                if let Some(r) = r
                    && let Err(e) = s.take_trial(room, t, &q, r)
                {
                    e.log();
                    let text = e.told().text;
                    s.say(room, Who::App, text, Value::Null);
                }
            }
            s.save(room);
        });
        self.later.push_back(Later::Next(id));
        self.settle();
    }
    fn take_trial(&mut self, room: &mut Room, t: usize, q: &Turn, r: Seen) -> Act {
        let made = q.more.get("made").and_then(Value::as_u64).unwrap_or(0) as usize;
        let stamp = now_ms();
        let mut x = r.trial;
        if room.tasks[t].drive.is_some() {
            // its maker was told once: asking again only spends requests, and the list of pictures says it is missing
            x.faults.retain(|f| !lacks_picture(&f.text));
        }
        x.shots.clear();
        for (size, bytes) in &r.shots {
            let rel = format!("drafts/try-{stamp}-{size}.jpg");
            write(&self.dir(room, &rel), bytes)?;
            x.shots.insert(size.clone(), rel);
        }
        if let Some(m) = &r.marks {
            let rel = format!("drafts/try-{stamp}-marks.json");
            write(&self.dir(room, &rel), m.to_string().as_bytes())?;
            x.marks = Some(rel);
        }
        x.made = made;
        x.at = now();
        x.since = Some(q.since.clone());
        x.page = self.pages(room).first().cloned();
        self.compare_looks(room, &mut x, stamp);
        if x.skipped.is_none() && !x.unfinished && x.faults.is_empty() {
            room.good = Some(Good { made, at: x.at.clone(), kind: "page".into(), ..Default::default() });
        }
        let on = |f: &Fault| if x.pages > 1 { format!("{}: {}", f.page, f.text) } else { f.text.clone() };
        let text = if let Some(why) = &x.skipped {
            format!("لم تُجرَّب الصفحة: {why}")
        } else {
            let count = match x.faults.len() {
                1 => "خطأ واحد".to_string(),
                2 => "خطآن".into(),
                n => format!("{n} أخطاء"),
            };
            let given = self.pages(room).len().min(MOST_PAGES);
            format!(
                "{}{}{}{}. {}{}{}",
                if x.dev { "شغّلنا المشروع ثم أوقفناه. " } else { "" },
                opened(&x, given),
                if x.pressed > 0 { "، وضغطنا أزرارها الظاهرة" } else { "" },
                if x.pages as usize > given && of_lab(&x, PAGES).is_some() {
                    "، وبقية ما فتحناه بدون ضغط أزراره"
                } else {
                    ""
                },
                if !x.faults.is_empty() {
                    format!("طلع {count}:\n{}", dashes(x.faults.iter().map(on)))
                } else if of_lab(&x, PAGES).is_some() {
                    "ما طلع خطأ فيما جرّبناه.".into()
                } else {
                    "ما طلع أي خطأ.".into()
                },
                beyond(&x),
                if x.unfinished { "\nانتهى الوقت قبل تجربة كل شيء." } else { "" }
            )
        };
        let task = &mut room.tasks[t];
        if task.status == TaskState::Running {
            for f in &x.faults {
                slip(
                    task,
                    Slip {
                        what: f.text.clone(),
                        place: f.page.clone(),
                        from: Some(Who::App),
                        kind: "browser".into(),
                        ..Default::default()
                    },
                );
            }
        }
        note(task, q, x.skipped.is_none(), "");
        let told = json!({ "task": task.id, "trial": true, "shots": x.shots });
        crate::project::keep_trial(task);
        task.trial = Some(x);
        let again = task.status == TaskState::Attention && task.gate.is_some();
        self.say(room, Who::App, text, told);
        if again {
            if self.due_tests(room, t) {
                return self.test_out(room, t);
            }
            self.end(room, t)?; // what kept it back may have been exactly this
        }
        Ok(())
    }
    /// The owner asks for the page to be tried now, for example after changing it.
    pub fn try_now(&mut self, id: &str) -> Told<()> {
        self.go(id, |s, room| {
            let over = |t: &Task| matches!(t.status, TaskState::Done | TaskState::Attention);
            let t = room.tasks.iter().rposition(over).filter(|_| s.can.try_pages && !s.pages(room).is_empty());
            let t = t.ok_or_else(|| UserError::new("لا توجد صفحة لتجربتها بعد."))?;
            let on = |t: &Task| matches!(t.status, TaskState::Running | TaskState::Queued);
            let busy = room.turn.is_some() || room.tasks.iter().any(on);
            need(!busy, "الفريق يعمل الآن. جرّبها بعد أن ينتهوا.")?;
            s.try_out(room, t)
        })
    }
    /// A name for a picture that no file has and no goal waits for.
    pub(crate) fn picture_name(&self, room: &mut Room, t: usize, g: usize) -> Act<String> {
        let task = &room.tasks[t];
        let x = &task.goals[g];
        if let Some(f) = &x.file {
            return Ok(re!(r"\.\w+$").swap(f, ""));
        }
        if let Some(stem) = &x.stem {
            let base = self.base(room)?;
            let there = ["png", "jpg", "jpeg", "webp"].iter().any(|e| has(&base, &format!("{stem}.{e}")));
            let png = format!("{stem}.png");
            let waited = task.goals.iter().enumerate().any(|(i, o)| i != g && o.awaited.as_ref() == Some(&png));
            if !there && !waited {
                return Ok(stem.clone());
            }
        }
        room.pictures += 1;
        Ok(format!("image-{}", room.pictures))
    }
}
/// One thing the trial looked at. The trials of earlier versions have none for the pages of the site.
fn of_lab<'a>(x: &'a Trial, key: &str) -> Option<&'a GateItem> {
    x.lab.iter().find(|i| i.key == key)
}
/// How much of it was opened, and how the first of it was. `given`: the pages that were known before.
fn opened(x: &Trial, given: usize) -> String {
    let sizes = if x.shots.contains_key("tablet") {
        "الجوال والتابلت والكمبيوتر"
    } else {
        "الجوال والكمبيوتر"
    };
    let (n, left) = (x.pages as usize, of_lab(x, LEFT).is_some());
    if of_lab(x, PAGES).is_none() || (n < 2 && !left) {
        return format!("فتحنا الصفحة بمقاس {sizes}");
    }
    let n = nof(n.max(1), "صفحة واحدة فقط", "صفحتين", "صفحات", "صفحة");
    if given > 1 {
        return format!("فتحنا {n} من الموقع بمقاس {sizes}");
    }
    format!("فتحنا {n} من الموقع. الأولى بمقاس {sizes}")
}
/// What came of the shopping, what somebody has to look at, and what was not tried.
fn beyond(x: &Trial) -> String {
    let (site, shop) = (of_lab(x, PAGES), of_lab(x, SHOP));
    let mut out = shop.map_or(String::new(), |i| format!("\n{}: {}", i.text, i.note));
    // what failed for certain is among the faults already
    let unsure = site.into_iter().filter(|i| i.ok.is_none()).chain(shop).flat_map(|i| &i.list);
    let unsure: Vec<String> = unsure.take(8).cloned().collect();
    if !unsure.is_empty() {
        out += &format!("\nيحتاج نظرك:\n{}", dashes(unsure));
    }
    if let Some(l) = of_lab(x, LEFT).map(|i| &i.list).filter(|l| !l.is_empty()) {
        let more = l.len().saturating_sub(6);
        let more = if more > 0 { format!("، و{more} غيرها") } else { String::new() };
        out += &format!("\nما جرّبنا: {}{more}.", l[..l.len().min(6)].join("، "));
    }
    out
}
/// The ones that are new and fit to be read, now in the list too.
fn add_facts(all: &mut Vec<Fact>, l: Vec<Fact>, by: Who) -> Vec<Fact> {
    let new = l.into_iter().filter(|f| clean(&f.text) && !all.iter().any(|x| x.url == f.url && x.text == f.text));
    let new: Vec<Fact> = new.map(|f| Fact { by: Some(by), ..f }).collect();
    all.extend(new.iter().cloned());
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_said_how_much_was_opened_and_what_was_not() {
        let item = |key: &str, ok, list: &[&str]| GateItem {
            key: key.into(),
            ok,
            list: list.iter().map(|x| x.to_string()).collect(),
            ..Default::default()
        };
        let of = |pages, lab| Trial { pages, lab, ..Default::default() };
        // only one page of more was opened: that is said, whatever came of it
        let one = of(1, vec![item(PAGES, Some(true), &[]), item(LEFT, None, &["/cart", "/pay"])]);
        assert!(opened(&one, 1).contains("صفحة واحدة فقط"));
        assert_eq!(beyond(&one), "\nما جرّبنا: /cart، /pay.");
        let lost = item(SHOP, None, &["الكوبون اختفى"]);
        let more = of(6, vec![item(PAGES, Some(false), &["/a: خطأ"]), lost]);
        assert!(opened(&more, 1).starts_with("فتحنا 6 صفحات من الموقع."));
        let said = beyond(&more);
        assert!(said.contains("يحتاج نظرك:\n- الكوبون اختفى") && !said.contains("/a"), "{said}");
        // a page that leads nowhere, and a trial of an earlier version
        for x in [of(1, vec![item(PAGES, Some(true), &[])]), of(2, vec![])] {
            assert!(opened(&x, 1).starts_with("فتحنا الصفحة بمقاس") && beyond(&x).is_empty());
        }
    }
}
