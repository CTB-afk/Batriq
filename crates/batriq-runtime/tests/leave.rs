//! While he is away: what is only talked over, what ends when the internet does, how long they may work and at what hours, and one press that stops everything. Everything is made up.
mod common;
use batriq_core::model::{Room, Task, TaskState, TurnState, Who};
use batriq_core::when::{Hours, now_ms};
use batriq_engine::{Cause, NewRoom, NewTask, StartAt, TaskAct};
use batriq_runtime::Engine;
use batriq_system::programs::{MemberError, Trouble};
use common::{Members, World, away, dir, reply};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MIN: i64 = 60_000;
type Asked = Arc<Mutex<Vec<(Who, String)>>>;
/// Everybody answers what `f` says, after a moment.
fn say(f: impl Fn(Who, &str) -> Result<String, Trouble> + Send + Sync + 'static) -> (Arc<World>, Asked) {
    let (w, asked) = (World::default(), Asked::default());
    let seen = asked.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        let r = f(a.who, &a.prompt);
        seen.lock().unwrap().push((a.who, a.prompt.clone()));
        let stop = a.stop.clone();
        Box::pin(async move {
            tokio::select! {
                () = stop.cancelled() => Err(MemberError::new("أوقفته أنت.", Trouble::Stopped)),
                () = tokio::time::sleep(Duration::from_millis(15)) => match r {
                    Ok(s) => reply(s),
                    Err(Trouble::Slow) => {
                        stop.cancelled().await;
                        Err(MemberError::new("أوقفته أنت.", Trouble::Stopped))
                    }
                    Err(k) => Err(MemberError::new("ما قدر يوصل لخدمته: الاتصال مقطوع.", k)),
                },
            }
        })
    }));
    (Arc::new(w), asked)
}
async fn open(d: &Path, w: Arc<World>) -> Engine {
    let e = common::engine(d, w, &Who::MEMBERS).await;
    e.act(|r| {
        r.can.try_pages = false;
        r.set_study(false);
    });
    e
}
fn room(e: &Engine, title: &str, folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let new = NewRoom {
        title: title.into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    e.act(|r| r.create(new)).unwrap()
}
fn ask(e: &Engine, id: &str, n: NewTask) -> String {
    let text = if n.text.is_empty() {
        "صفحة لمقهى النخلة فيها صورة وقائمة".into()
    } else {
        n.text.clone()
    };
    e.act(|r| r.add_task(id, NewTask { text, ..n })).unwrap();
    get(e, id).tasks.last().unwrap().id.clone()
}
fn get(e: &Engine, id: &str) -> Room {
    e.see(|r| r.get(id).unwrap().clone())
}
fn first(e: &Engine, id: &str) -> Task {
    get(e, id).tasks[0].clone()
}
async fn until(what: &str, f: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !f() {
        assert!(Instant::now() < end, "never {what}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}
/// Every file of a folder with what is in it.
fn files(d: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut l = BTreeMap::new();
    let mut next = vec![d.to_path_buf()];
    while let Some(p) = next.pop() {
        for f in std::fs::read_dir(p).unwrap().flatten() {
            if f.path().is_dir() {
                next.push(f.path());
            } else {
                l.insert(f.path().strip_prefix(d).unwrap().display().to_string(), std::fs::read(f.path()).unwrap());
            }
        }
    }
    l
}

#[tokio::test(flavor = "multi_thread")]
async fn a_talk_ends_in_one_text_and_a_review_reads_the_files_and_neither_writes() {
    let d = dir("talk-only");
    let (w, asked) = say(|m, p| {
        Ok(if p.contains("اكتب خلاصة النقاش") {
            "الخلاصة: ابدؤوا بقاعدة واحدة.".into()
        } else if p.contains("اجمع ملاحظات الفريق") {
            "المراجعة: ملاحظة واحدة في app.js.".into()
        } else if p.contains("هذا نقاش بينكم") {
            format!("الموقف: موافق\nأتفق مع زملائي، وأضيف نقطة عن {}.", m.name())
        } else {
            let why = match m {
                Who::Claude => "قاعدة بيانات محلية تكفي متجراً صغيراً وتعمل بدون شبكة",
                Who::Chatgpt => "الأفضل خدمة سحابية حتى يزامن الموظفون الطلبات فوراً",
                _ => "ابدؤوا بجدول بسيط ثم انقلوا السجلات عندما يكبر الزبائن",
            };
            format!("رأي {}: {why}", m.name())
        })
    });
    let e = open(&d, w).await;
    let p = d.join("p");
    let id = room(&e, "متجر", &p);
    std::fs::write(p.join("app.js"), "export const price = (n) => n * 1.15; // الضريبة\n").unwrap();
    let was = files(&p);
    // `preview` and competing designs belong to work, not to words
    let talk = NewTask { mode: "talk".into(), preview: true, contest: true, ..Default::default() };
    ask(&e, &id, talk);
    until("the talk is over", || first(&e, &id).status == TaskState::Done).await;
    let t = first(&e, &id);
    assert_eq!(t.report, "الخلاصة: ابدؤوا بقاعدة واحدة.");
    assert!(t.goals.is_empty() && t.reqs.is_none() && !t.preview && !t.contest && t.ended.is_some());
    assert_eq!(t.opinions.len(), 3, "each of them was heard");
    assert!(get(&e, &id).messages.iter().any(|m| m.text == t.report));
    let l: Vec<String> = std::mem::take(&mut *asked.lock().unwrap()).into_iter().map(|x| x.1).collect();
    assert!(l.iter().all(|p| !p.contains("قبل التخطيط")), "nobody is told of a plan");
    assert!(l.iter().any(|p| p.contains("ثم رد بعضكم على بعض")), "the one who writes the end has read the answers");

    let review =
        NewTask { text: "راجعوا حساب السعر".into(), mode: "review".into(), ..Default::default() };
    ask(&e, &id, review);
    until("the review is over", || get(&e, &id).tasks[1].status == TaskState::Done).await;
    let t = get(&e, &id).tasks[1].clone();
    assert!(t.report.starts_with("المراجعة:") && t.debate.is_empty());
    let l = std::mem::take(&mut *asked.lock().unwrap());
    assert_eq!(l.len(), 4, "one look each, and one text of it");
    assert!(l[..3].iter().all(|x| x.1.contains("n * 1.15")), "each of them read the file himself");
    assert!(l[..3].iter().all(|x| !x.1.contains("رأي الأعضاء")), "without the others' words");
    assert!(files(&p) == was, "no file was changed or made");
    e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn when_the_internet_ends_they_wait_and_go_on_by_themselves() {
    let d = dir("net");
    let gone = Arc::new(AtomicBool::new(true));
    let off = gone.clone();
    let (w, asked) = say(move |_, _| if off.load(Ordering::SeqCst) { Err(Trouble::Net) } else { Err(Trouble::Slow) });
    w.cut.store(true, Ordering::SeqCst);
    let e = open(&d, w.clone()).await;
    let id = room(&e, "متجر", &d.join("p"));
    ask(&e, &id, NewTask::default());
    until("they stop", || first(&e, &id).status == TaskState::Paused).await;
    let t = first(&e, &id);
    assert!(t.why.starts_with("انقطع الإنترنت"), "{}", t.why);
    assert!(t.held && t.resume_at.is_some() && t.errors == 0, "it is nobody's mistake");
    let (out, now) = e.see(|r| (r.out_of(Who::Claude).unwrap(), r.view(&id).unwrap().now));
    assert_eq!(out.cause, Cause::Net);
    assert!(out.until <= now_ms() + MIN, "he is asked again after a minute");
    assert!(!now.can && now.cut);
    let before = asked.lock().unwrap().len();
    // it is back
    gone.store(false, Ordering::SeqCst);
    w.cut.store(false, Ordering::SeqCst);
    e.act(|r| r.set_online(true));
    until("somebody is asked", || asked.lock().unwrap().len() > before).await;
    assert_eq!(first(&e, &id).status, TaskState::Running);
    assert!(e.see(|r| r.out_of(Who::Claude)).is_none());
    e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_that_fails_is_asked_again_later_each_time() {
    let d = dir("delay");
    let (w, asked) = say(|_, _| Err(Trouble::Other));
    let e = open(&d, w).await;
    e.act(|r| r.waits.retry = 60);
    let id = room(&e, "متجر", &d.join("p"));
    let at = Instant::now();
    ask(&e, &id, NewTask { mode: "talk".into(), ..Default::default() });
    // opinions are not asked for twice: with none of them it says so
    until("they stop", || first(&e, &id).status == TaskState::Paused).await;
    assert!(first(&e, &id).why.contains("ما وصل رأي أي أحد"));
    assert_eq!(asked.lock().unwrap().len(), 3);
    asked.lock().unwrap().clear();
    ask(&e, &id, NewTask { text: "صفحة ثانية للحجز".into(), ..Default::default() });
    let second = || get(&e, &id).tasks[1].clone();
    until("they give up", || second().status == TaskState::Paused).await;
    // two tries each to lead the way there, and never one right after the other: 60 + 240 ms and more
    assert!(at.elapsed() >= Duration::from_millis(1200), "{:?}", at.elapsed());
    assert!(second().why.contains("لم تنجح هذه الخطوة"), "{}", second().why);
    assert!(asked.lock().unwrap().len() <= 10, "a limit to the tries");
    e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_press_stops_every_project_and_one_puts_them_back() {
    let d = dir("stop-all");
    let (w, asked) = say(|_, _| Err(Trouble::Slow));
    let e = open(&d, w).await;
    let (a, b) = (room(&e, "الأول", &d.join("a")), room(&e, "الثاني", &d.join("b")));
    ask(&e, &a, NewTask::default());
    ask(&e, &a, NewTask { text: "تنتظر دورها".into(), ..Default::default() });
    let at = now_ms() + 90 * MIN;
    ask(&e, &b, NewTask { start: Some(StartAt::At(at)), ..Default::default() });
    e.act(|r| r.send(&b, "وش رأيكم؟", &Who::MEMBERS, None)).unwrap();
    until("both are at work", || asked.lock().unwrap().len() >= 2).await;
    assert_eq!(e.stop_all(), 3);
    until("nobody writes", || !e.see(|r| r.working())).await;
    let all = || [get(&e, &a), get(&e, &b)].concat_tasks();
    assert!(all().iter().all(|t| t.status == TaskState::Paused && t.resume_at.is_none() && t.start_at.is_none()));
    assert!(all().iter().all(|t| t.why == "أوقفت الكل."));
    let r = get(&e, &b);
    assert!(r.chat.is_empty() && r.turn.is_none() && r.side.is_empty(), "no question is left behind");
    assert!(r.messages.last().unwrap().text.contains("ما اكتمل رد"));
    // nothing of it begins by itself, not later and not after a restart
    let n = asked.lock().unwrap().len();
    e.act(|r| r.wake());
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(asked.lock().unwrap().len(), n);
    assert_eq!(e.see(|r| r.halted()), 3);
    e.close().await;
    let (w, asked) = say(|_, _| Err(Trouble::Slow));
    let e = open(&d, w).await;
    assert_eq!(e.see(|r| r.halted()), 3, "it is still known what was stopped");
    assert_eq!(e.act(|r| r.resume_all()), 3);
    until("the first goes on", || !asked.lock().unwrap().is_empty()).await;
    let r = get(&e, &a);
    assert_eq!([r.tasks[0].status, r.tasks[1].status], [TaskState::Running, TaskState::Queued]);
    let t = first(&e, &b);
    assert!(t.status == TaskState::Paused && t.start_at == Some(at) && t.resume_at == Some(at), "its own time is back");
    assert_eq!(e.see(|r| r.halted()), 0);
    assert_eq!(e.act(|r| r.resume_all()), 0, "a second press changes nothing");
    assert!(r.turn.is_some_and(|q| q.status == TurnState::Running));
    e.close().await;
    away(&d);
}
trait Tasks {
    fn concat_tasks(self) -> Vec<Task>;
}
impl Tasks for [Room; 2] {
    fn concat_tasks(self) -> Vec<Task> {
        self.into_iter().flat_map(|r| r.tasks).collect()
    }
}

/// Hours that are over now, whatever the clock says, and begin again in about two hours.
fn shut() -> Hours {
    use chrono::Timelike;
    let t = chrono::Local::now();
    let now = t.hour() * 60 + t.minute();
    Hours { on: true, from: (now + 120) % 1440, to: (now + 180) % 1440, week: false }
}
#[tokio::test(flavor = "multi_thread")]
async fn outside_the_hours_nothing_begins_and_a_press_does_not_change_that() {
    let d = dir("hours");
    let (w, asked) = say(|_, _| Err(Trouble::Slow));
    let e = open(&d, w).await;
    let id = room(&e, "متجر", &d.join("p"));
    e.act(|r| r.set_hours(shut())).unwrap();
    let t = ask(&e, &id, NewTask::default());
    let x = first(&e, &id);
    assert!(x.status == TaskState::Paused && x.shut && x.why.starts_with("خارج ساعات العمل"), "{x:?}");
    let at = x.resume_at.unwrap();
    assert!(x.start_at == Some(at) && (at - now_ms() - 120 * MIN).abs() <= 61_000, "{}", at - now_ms());
    // he says go on, or a member is back: the hours still hold
    e.act(|r| r.act(&id, &t, TaskAct::Resume)).unwrap();
    e.act(|r| r.back_to_work(Who::Claude));
    let x = first(&e, &id);
    assert!(x.status == TaskState::Paused && x.shut && x.resume_at.is_some());
    assert!(asked.lock().unwrap().is_empty(), "nobody was asked");
    e.close().await;
    // it keeps its time over a restart, and a question can be asked at any hour
    let (w, asked) = say(|_, _| Err(Trouble::Slow));
    let e = open(&d, w).await;
    assert!(e.see(|r| r.set.hours) == shut_as(&e) && first(&e, &id).resume_at == Some(at));
    e.act(|r| r.send(&id, "سؤال", &[Who::Claude], None)).unwrap();
    until("he answers", || !asked.lock().unwrap().is_empty()).await;
    e.stop_all();
    until("nobody writes", || !e.see(|r| r.working())).await;
    e.act(|r| r.resume_all());
    let n = asked.lock().unwrap().len();
    // without hours they begin
    e.act(|r| r.set_hours(Hours::default())).unwrap();
    until("they begin", || asked.lock().unwrap().len() > n).await;
    assert!(first(&e, &id).status == TaskState::Running && !first(&e, &id).shut);
    e.close().await;
    away(&d);
}
fn shut_as(e: &Engine) -> Hours {
    e.see(|r| r.set.hours)
}

/// The acceptance of this part: cut off in the middle, begun again, and nothing is written twice.
#[tokio::test(flavor = "multi_thread")]
async fn cut_off_in_the_middle_it_goes_on_and_writes_nothing_twice() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("middle");
    let world = || {
        let w = World::default();
        let seen = Asked::default();
        *w.answer.lock().unwrap() = Some(m.answer(Duration::from_millis(25), seen.clone()));
        let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png");
        *w.picture.lock().unwrap() = std::fs::read(picture).ok();
        (Arc::new(w), seen)
    };
    let (w, _) = world();
    let e = open(&d, w).await;
    let p = d.join("p");
    let id = room(&e, "مقهى", &p);
    let t = ask(&e, &id, NewTask { solo: true, ..Default::default() });
    until("something is written", || !get(&e, &id).made.is_empty()).await;
    e.stop_all();
    until("nobody writes", || !e.see(|r| r.working())).await;
    let (cut, there) = (get(&e, &id), files(&p));
    let done: Vec<String> = cut.tasks[0].goals.iter().filter(|g| g.done()).filter_map(|g| g.file.clone()).collect();
    assert!(!done.is_empty());
    e.close().await;

    let (w, _) = world();
    let e = open(&d, w).await;
    assert!(files(&p) == there, "closing writes nothing");
    assert_eq!(e.act(|r| r.resume_all()), 1);
    until("it is over", || matches!(first(&e, &id).status, TaskState::Done | TaskState::Attention)).await;
    let r = get(&e, &id);
    assert!(r.tasks[0].id == t && r.tasks.len() == 1);
    // what was finished before is not made again
    for f in &done {
        let times = |r: &Room| r.made.iter().filter(|x| x.file == *f).count();
        assert_eq!(times(&r), times(&cut), "{f}");
    }
    assert!(there.iter().all(|(f, b)| files(&p).get(f).is_some_and(|x| !x.is_empty() || b.is_empty())));
    e.close().await;
    away(&d);
}
