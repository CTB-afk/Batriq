"""Presses the app the way its owner does and looks at what it kept. On a folder opened by look.sh. Usage: try.py <folder under .test-data> talk | choices | work | away | limit | contest | skill | journey | quota | cut, then after (the app is ended between them)"""
import json, os, re, shutil, sqlite3, subprocess, sys, time, pathlib
sys.stdout.reconfigure(encoding="utf8")
at = pathlib.Path(".test-data") / sys.argv[1]
def p(*a):
    r = subprocess.run([sys.executable, "scripts/press.py", *a], capture_output=True, text=True, encoding="utf8"); return (r.stdout + r.stderr).strip()
def q(sql, *a):
    c = sqlite3.connect(f"file:{at.as_posix()}/batriq.db?mode=ro", uri=True, timeout=5); r = c.execute(sql, a).fetchall(); c.close(); return r
def seen(w): return w in p("list")
def until(f, s=8):
    end = time.time() + s
    while time.time() < end:
        try:
            if f(): return True
        except FileNotFoundError: pass  # it is still being written
        time.sleep(0.25)
    return False
n = 0
def ok(what, f, s=8):
    global n; good = until(f, s); n += not good; print("OK  " if good else "FAIL", what, flush=True)
    if not good: (at.parent / f"{at.name}-fail{n}.txt").write_text(p("list"), encoding="utf8")  # what the window showed then
room = lambda t: q("select id from room where title=? and id not in (select room from removed)", t)
first, second = "تجربة: صورة دقيقة", "Voice"

def talk():
    p("click", "الذاكرة"); time.sleep(.6)
    p("write", "مثال: خلّوا النصوص قصيرة", "أحب الواجهات الهادئة"); p("click", "أضف", "0")
    ok("a note is kept", lambda: q("select 1 from note where project='' and text='أحب الواجهات الهادئة'"))
    p("write", "مثال: خلّوا النصوص قصيرة", "password: Abcd1234efgh"); p("click", "أضف", "0"); time.sleep(.6)
    ok("a password is refused, and he is told", lambda: not q("select 1 from note where text like '%Abcd%'") and (seen("سر") or seen("مفتاح")))
    was = len(q("select 1 from note")); p("click", "احفظه")
    ok("a suggestion is kept only when he says so", lambda: len(q("select 1 from note")) == was + 1)

    p("click", first); time.sleep(1); id = room(first)[0][0]
    count = lambda: q("select count(*) from message where room=?", id)[0][0]
    was = count(); p("write", "اكتب تعديلاً، أو اسألهم", "وش رأيكم باللون؟"); time.sleep(.3); p("click", "اسأل فقط")
    ok("a question is sent and answered in the chat", lambda: count() >= was + 2, 20)
    ok("the box is empty again", lambda: "وش رأيكم باللون؟" not in "".join(x for x in p("list").splitlines() if x.startswith("TextInput")))
    ok("asking changed no file and made no task", lambda: len(q("select 1 from task where room=?", id)) == 1)

    p("click", "الملفات"); time.sleep(.6); p("click", "قبل وبعد"); time.sleep(1)
    ok("before and after opens", lambda: seen("fruit.png")); p("key", "\x1b"); time.sleep(.4)

    p("click", second); time.sleep(.8); p("write", "اكتب تعديلاً، أو اسألهم", "مسودة لم أرسلها"); time.sleep(.3)
    p("click", first); time.sleep(.6); p("click", second); time.sleep(.8)
    ok("what he did not send waits in its own project", lambda: "مسودة لم أرسلها" in p("list"))
    ok("the draft did not go to the other project", lambda: (p("click", first), time.sleep(.6), "مسودة لم أرسلها" not in p("list"))[2])

    p("click", "خيارات الطلب"); time.sleep(.4); p("click", "لما تتجدد الحصة"); time.sleep(.3); p("write", "اكتب تعديلاً، أو اسألهم", "كبّر الصورة"); p("click", "نفّذوا")
    ok("a task can wait for later", lambda: q("select 1 from task where room=? and status='paused' and data ->> '$.startAt' is not null", id) or seen("ما فيه حصة"))

def choices():
    get = lambda k: (q("select value from setting where key=?", k) or [("",)])[0][0]
    whole = lambda: " ".join(x[0] for x in q("select value from setting"))
    p("click", "الإعدادات"); time.sleep(.5); p("click", "طريقة العمل"); time.sleep(.5); p("click", "30%")
    ok("the share he keeps for himself", lambda: '"floor":30' in whole().replace(" ", ""))
    p("click", "بدون"); time.sleep(.4); p("click", "رجوع"); time.sleep(.5)
    p("click", "الفريق والحصص"); time.sleep(.6); p("click", "النقل اليدوي", "0")
    ok("a member moves to his website", lambda: "browser" in whole())
    p("click", "جهازي", "0"); time.sleep(.5)
    p("click", "المهارات"); time.sleep(.5); p("click", "المهارات", "0"); p("click", "بحث موثّق بالمصادر"); time.sleep(.8)
    ok("a skill opens with its text", lambda: "إصدار" in p("list") or "النسخة" in p("list")); p("key", "\x1b"); time.sleep(.3)
    p("click", "جاهزة"); time.sleep(1)
    ok("the ready collections are there", lambda: p("list").count("Button") > 15)
    p("click", "الكل"); time.sleep(.6); gone = len(q("select 1 from removed")); p("menu", "0", "إزالة من بطريق"); time.sleep(.6)  # the menu is a small window of its own: by the keyboard
    ok("he is asked first", lambda: len(q("select 1 from removed")) == gone and seen("تشيل هذا المشروع")); p("click", "إزالة من بطريق")
    ok("a project he removes is kept aside", lambda: len(q("select 1 from removed")) == gone + 1)
    if not seen("رجّعه"): p("click", "المُزالة"); time.sleep(.5)
    p("click", "رجّعه")
    ok("and comes back", lambda: len(q("select 1 from removed")) == gone)

def work():
    was = {x[0] for x in q("select id from room")}
    p("click", "مشروع جديد"); time.sleep(.6); p("write", "وش المشروع، ومين", "ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة"); time.sleep(.3); p("click", "ابدأ المشروع")
    until(lambda: {x[0] for x in q("select id from room")} - was); id = ({x[0] for x in q("select id from room")} - was).pop()
    state = lambda: (q("select status from task where room=?", id) or [("",)])[0][0]
    made = lambda: [x[0] for x in q("select status from goal where room=?", id)]
    ok("the plan waits for his yes", lambda: seen("اعتمد الخطة"), 40); ok("nothing is made before it", lambda: made() and "done" not in made())
    p("click", "اعتمد الخطة وابدؤوا"); ok("they begin", lambda: "check" in made() or "done" in made(), 15)
    p("click", "أوقف"); ok("he stops them", lambda: state() == "paused"); before = made().count("done"); time.sleep(2.5)
    ok("and they stay stopped", lambda: state() == "paused" and made().count("done") == before)
    p("click", "أكمل التنفيذ"); ok("they finish from there", lambda: state() == "done", 40)
    ok("the result is offered", lambda: seen("شوف النتيجة")); p("click", "شوف النتيجة"); time.sleep(1); ok("with a picture of the page on a phone", lambda: seen("على الجوال"))

def open_newest(name):
    """The uppermost project of that name in the list. Like names carry a number."""
    l = [x.split("'")[1] for x in p("list").splitlines() if x.startswith("Text") and f"'{name}" in x]
    p("click", l[0] if l else name, "0")
def state(id): return (q("select status from task where room=?", id) or [("",)])[-1][0]
def begin(words, *switches):
    was = {x[0] for x in q("select id from room")}
    p("click", "مشروع جديد"); time.sleep(.6); p("write", "وش المشروع، ومين", words); time.sleep(.3)
    if switches and not seen("وش تبغى منهم؟"): p("click", "خيارات البدء"); time.sleep(.5)
    for x in switches: p("click", x); time.sleep(.3)
    p("click", "ناقشوا" if "يتناقشون" in switches else "ابدأ المشروع"); until(lambda: {x[0] for x in q("select id from room")} - was)
    new = {x[0] for x in q("select id from room")} - was
    return new.pop() if new else ""

def away():
    id = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة", "ينفذون", "أنا رايح: لا تنتظروني")
    ok("a project begins", lambda: id)
    ok("they finish it without waiting for his yes", lambda: state(id) == "done", 40)
    ok("he is told what happened while he was away", lambda: seen("تقرير غيابك"))
    p("click", "ليش سويتوا كذا؟"); time.sleep(.5); print("      why:", p("list").count("Text"), "texts")
    p("click", "مشروع جديد"); time.sleep(.5)

def cut():
    id = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة"); ok("the plan waits", lambda: seen("اعتمد الخطة"), 30)
    p("click", "اعتمد الخطة وابدؤوا"); ok("they are working", lambda: q("select 1 from goal where room=? and status in ('check','done')", id), 15); print(id)

def after():
    id = q("select id from room order by updated desc limit 1")[0][0]; done = {x[0] for x in q("select data ->> '$.id' from goal where room=? and status='done'", id)}
    was = q("select count(*) from message where room=?", id)[0][0]; print("     ", state(id), len(done), "done,", was, "messages")
    open_newest("صفحة لمقهى النخلة"); time.sleep(1)
    ok("it says so and waits for him", lambda: seen("رجعت. نكمل؟")); p("click", "أكمل التنفيذ")
    ok("they finish after the app was cut off", lambda: state(id) == "done", 40)
    files = [x[0] for x in q("select data ->> '$.file' from goal where room=?", id)]
    ok("nothing is made twice", lambda: len(files) == len(set(files)) and len(files) == 4)
    said = [x[0] for x in q("select data ->> '$.text' from message where room=? and data ->> '$.from' != 'app'", id) if x[0].startswith("كتبت ")]
    ok("nor written twice", lambda: len(said) == len(set(said))); print("     ", said)

def journey():
    """From an idea to its result the way a new owner goes, changing the language and the look on the way."""
    name = "ابي صفحة لمقهى النخلة رقم 24 تعرض القائمة والأسعار وأوقات الدوام، وخلّوا كل شيء داخل index.html"
    words = name + "\nالألوان هادئة\nوفيها صورة"
    box = lambda: "".join(x for x in p("list").splitlines() if x.startswith("TextInput"))
    lights = lambda: [x for x in p("list").splitlines() if x.startswith("Button") and x.split("'")[1] in ("أغلق", "Close")][0].split()[1]
    ids = lambda: {x[0] for x in q("select id from room")}
    p("click", "مشروع جديد"); time.sleep(.5); p("write", "وش المشروع، ومين", words); time.sleep(.6); red = lights()
    ok("the draft is in the box", lambda: "رقم 24" in box())
    p("click", "الإعدادات"); time.sleep(.5); p("click", "English"); time.sleep(.6)
    ok("everything turns to English", lambda: seen("Search the settings")); ok("the red button did not move", lambda: lights() == red)
    p("click", "Appearance"); time.sleep(.4); p("click", "Dark"); time.sleep(.4); p("click", "Back"); time.sleep(.5)
    ok("the draft is still there in English", lambda: "رقم 24" in box())
    p("click", "Settings"); time.sleep(.5); p("click", "General"); time.sleep(.3); p("click", "العربية"); time.sleep(.5); p("click", "المظهر"); time.sleep(.3); p("click", "فاتح"); time.sleep(.3); p("click", "رجوع"); time.sleep(.5)
    ok("and back in Arabic", lambda: "رقم 24" in box() and seen("مشروع جديد")); ok("the red button is where it was", lambda: lights() == red)
    was = ids(); p("double", "ابدأ المشروع"); ok("two presses begin a project", lambda: ids() - was); time.sleep(1.5)
    ok("one project only", lambda: len(ids() - was) == 1); id = (ids() - was).pop()
    ok("its short name is in the list", lambda: seen("صفحة لمقهى النخلة رقم 24"))
    ok("the plan waits for his yes", lambda: seen("اعتمد الخطة وابدؤوا"), 40)
    yes = lambda: sum(x.startswith("Button") and "'اعتمد الخطة وابدؤوا'" in x for x in p("list").splitlines())
    ok("one way to say yes beside the talk", lambda: yes() == 1); p("click", "أخفِ الخطة"); time.sleep(.7)
    ok("and one with the plan folded", lambda: yes() == 1); p("click", "أظهر الخطة"); time.sleep(.6)
    p("double", "اعتمد الخطة وابدؤوا"); ok("they finish", lambda: state(id) == "done", 60)
    made = [x[0] for x in q("select data ->> '$.file' from goal where room=?", id)]
    wrote = [x[0] for x in q("select data ->> '$.text' from message where room=? and data ->> '$.from' != 'app'", id) if (x[0] or "").startswith("كتبت ")]
    ok("two presses did the work once", lambda: len(q("select 1 from task where room=?", id)) == 1 and len(made) == len(set(made)) and len(wrote) == len(set(wrote)))
    p("click", "شوف النتيجة"); time.sleep(1); ok("the result counts what was proved", lambda: seen("المتطلبات"))

def members(**who):
    """What the made-up members are from now on: say=limit|login, left=percent, back=hours."""
    out = {}
    for m, x in who.items():
        one = {k: v for k, v in x.items() if k != "back"}
        if "back" in x:
            t = int(time.time() + x["back"] * 3600); one |= {"unix": t, "iso": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(t))}
        out[m] = one
    (pathlib.Path(".test-data") / f"look-members-{sys.argv[1]}" / "state.json").write_text(json.dumps(out), encoding="utf8")
def again():
    """The app is ended and opened on the same data."""
    port = os.environ["LOOK_PORT"]
    subprocess.run(["powershell", "-NoProfile", "-File", "scripts/look-stop.ps1", "-Port", port], capture_output=True)
    subprocess.Popen(["bash", "scripts/look.sh", sys.argv[1], port], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    until(lambda: "Button" in p("list"), 20); time.sleep(1.5)
def lang(to):
    p("click", "Settings" if to == "ar" else "الإعدادات"); time.sleep(.4); p("click", "General" if to == "ar" else "عام"); time.sleep(.3)
    p("click", "العربية" if to == "ar" else "English"); time.sleep(.5); p("click", "رجوع" if to == "ar" else "Back"); time.sleep(.6)
def shots(name):
    """The same state in both languages, for the eye."""
    if len(sys.argv) < 4: return
    out = pathlib.Path(sys.argv[3]); out.mkdir(parents=True, exist_ok=True); time.sleep(.5)
    p("shot", str(out / f"ar-{name}.png")); lang("en"); p("shot", str(out / f"en-{name}.png")); lang("ar")
def states():
    """Whether they can go on is told the same way everywhere, over every way it changes."""
    all3 = lambda **x: {m: dict(x) for m in ("claude", "chatgpt", "gemini")}
    turns = lambda id: q("select count(*) from message where room=?", id)[0][0]
    opened = lambda: (open_newest("صفحة عروض رمضان"), time.sleep(1))
    members(**all3(say="limit"))
    id = begin("صفحة عروض رمضان"); ok("all are out and it stops", lambda: state(id) == "paused", 40); time.sleep(1)
    ok("it says what it waits for", lambda: seen("بانتظار تجدد الحصة") and seen("موعد التجدد غير متاح"))
    ok("nobody is called ready", lambda: not seen("جاهز يكمل")); ok("and nothing says it goes on now", lambda: not seen("أكمل التنفيذ")); shots("1-all-out")
    again(); opened(); was = turns(id)
    ok("closed while waiting: both reasons are told", lambda: seen("انقفل التطبيق وهم ينتظرون") and seen("بانتظار تجدد الحصة"))
    ok("and still nobody is ready", lambda: not seen("جاهز يكمل") and not seen("أكمل التنفيذ")); shots("2-closed-while-waiting")
    p("double", "كمّلوا لما ترجع الحصة"); time.sleep(1)
    ok("the button that waits only waits", lambda: state(id) == "paused" and turns(id) == was and seen("يجربون وحدهم مرة ثانية"))
    members(); again(); opened(); p("click", "جرّبوا الآن"); ok("asked again after the renewal, they go on", lambda: seen("اعتمد الخطة وابدؤوا"), 40)
    time.sleep(1); members(**all3(left=0, back=2)); p("click", "الفريق والحصص"); time.sleep(.6); p("scroll", "500", "500", "-3000"); time.sleep(.4); p("click", "حدّث الحصص والحالة"); time.sleep(3); opened()
    ok("the plan says when nobody can begin it", lambda: seen("اعتمد الخطة، ويبدؤون لما يقدرون") and seen("حصته ترجع")); shots("3-plan-while-out")
    members(); again(); opened(); p("click", "اعتمد الخطة"); ok("they work", lambda: q("select 1 from goal where room=? and status in ('check','done')", id), 25)
    again(); opened(); ok("closed while working, with usage left", lambda: seen("رجعت. نكمل؟") and seen("أكمل التنفيذ") and seen("انقفل التطبيق وهم يشتغلون")); shots("4-closed-while-working")
    members(**all3(left=0, back=2)); again(); opened(); time.sleep(2)
    ok("the same with the usage gone: what happened and what stops it now", lambda: seen("انقفل التطبيق وهم يشتغلون") and seen("بانتظار تجدد الحصة") and seen("تتجدد") and not seen("أكمل التنفيذ") and not seen("جرّبوا الآن")); shots("5-closed-then-out")
    members(claude={"left": 0, "back": 2}); again(); opened(); time.sleep(2)
    ok("one is out and the others can", lambda: seen("أكمل التنفيذ") and seen("حصته ترجع") and seen("ينفذها الباقون")); shots("6-one-out")
    was = turns(id); p("double", "أكمل التنفيذ"); ok("two presses, and they finish", lambda: state(id) == "done", 60)
    files = [x[0] for x in q("select data ->> '$.file' from goal where room=?", id)]
    said = [x[0] for x in q("select data ->> '$.text' from message where room=? and data ->> '$.from' != 'app'", id) if (x[0] or "").startswith("كتبت ")]
    ok("nothing is done twice", lambda: len(files) == len(set(files)) and len(said) == len(set(said)))
    members(**all3(say="login")); id = begin("صفحة عروض العيد"); ok("no sign-in, and it stops", lambda: state(id) == "paused", 40); time.sleep(1)
    ok("it names the sign-in and leads to it", lambda: seen("تسجيل دخول") and seen("افتح تسجيل الدخول")); shots("7-sign-in")
    p("click", "افتح تسجيل الدخول"); time.sleep(1.5); (len(sys.argv) > 3 and p("shot", sys.argv[3] + "/ar-7b-member.png")); ok("to the member himself", lambda: seen("الفريق والحصص") and seen("أعد تسجيل الدخول") or seen("سجّل دخولك"))

def whole():
    """Everything one after the other, as somebody would live it over a day."""
    ids = lambda: {x[0] for x in q("select id from room")}
    box = lambda: "".join(x for x in p("list").splitlines() if x.startswith("TextInput"))
    link, path = "https://example.com/menu?x=1&y=2", r"C:\Users\demo\menu 2026.txt"
    words = f"صفحة عروض مقهى الواحة للصيف، فيها القائمة والأسعار وأوقات الدوام\nالرابط {link} والملف {path}\nواكتبوها كلها في index.html مع صورة واضحة، وخلّوها سهلة على الجوال"
    a = begin("صفحة عروض مقهى الواحة للصيف"); ok("the first of two like names", lambda: state(a) == "approve", 40)
    was = ids(); p("click", "مشروع جديد"); time.sleep(.6); p("write", "وش المشروع، ومين", words); time.sleep(.5)
    card = lambda m: next((x for x in p("list").splitlines() if x[:8].strip() in ("Button", "Checkbox", "CheckBox", "Switch") and f"'{m}" in x and "%" in x), "")
    p("click", "ChatGPT"); time.sleep(.5); ok("choosing who works keeps what is written", lambda: "للصيف، فيها القائمة" in box())
    p("click", "ابدأ المشروع"); ok("the second begins", lambda: ids() - was); id = (ids() - was).pop()
    ok("its words are kept whole", lambda: link in str(q("select data from message where room=? limit 1", id)) or link in str(q("select data from task where room=?", id)))
    ok("the plan waits", lambda: state(id) == "approve", 40)
    team = json.loads(q("select data from room where id=?", id)[0][0]).get("team"); ok("ChatGPT is not in it", lambda: "chatgpt" not in team and len(team) == 2)
    names = [x.split("'")[1].split("،")[0] for x in p("list").splitlines() if x.startswith("Button") and "الواحة" in x]; print("     ", names)
    p("write", "اكتب تعديلاً، أو اسألهم", "مسودة للمشروع الثاني"); time.sleep(.8); lang("en"); lang("ar")
    p("click", "المهارات", "0"); time.sleep(.5); open2 = lambda: (p("click", "وأوقات الدوام (2)", "0"), time.sleep(.9)); open2()
    ok("its draft is where it was", lambda: "مسودة للمشروع الثاني" in box()); p("write", "اكتب تعديلاً، أو اسألهم", "")
    members(claude={"left": 0, "back": 2, "say": "limit"}); p("click", "اعتمد الخطة"); ok("a member stops in the middle and the other goes on", lambda: q("select 1 from goal where room=? and status in ('check','done')", id), 30); time.sleep(2)
    again(); open2(); print("     ", state(id), state(a)); ok("after the restart it waits for him", lambda: seen("متوقف مؤقتاً") and seen("انقفل التطبيق وهم يشتغلون") and state(a) == "approve")
    members(**{m: {"say": "miss"} for m in ("claude", "chatgpt", "gemini")}); again(); open2()
    p("double", "أكمل التنفيذ") if seen("أكمل التنفيذ") else p("double", "جرّبوا الآن"); ok("they go on to a result that lacks something", lambda: state(id) in ("attention", "done"), 90); print("     ", state(id)); time.sleep(1)
    ok("and it says so", lambda: state(id) == "attention" and seen("كمّلوا الناقص")); p("click", "شوف تقرير الجودة"); time.sleep(1)
    ok("the evidence says what is missing", lambda: seen("غير موجود في الصفحة") or (p("scroll", "180", "500", "-500"), seen("غير موجود في الصفحة"))[1]); shots("8-missing")
    members(); again(); open2(); p("click", "كمّلوا الناقص"); time.sleep(1)
    if state(id) == "attention": p("click", "نفّذوا")
    ok("what was missing is asked for", lambda: len(q("select 1 from task where room=?", id)) == 2, 15)
    ok("and it is finished", lambda: (p("click", "اعتمد الخطة") if state(id) == "approve" else None, state(id) == "done")[1], 90)
    ok("the other project was not touched", lambda: state(a) == "approve" and len(q("select 1 from task where room=?", a)) == 1)

def quota():
    id = begin("صفحة عروض رمضان LIMIT"); ok("it stops when the usage ends", lambda: state(id) == "paused", 30)
    ok("and says who and why", lambda: seen("وصل Claude إلى حد الاستخدام") or seen("حصة")); ok("with a way to go on", lambda: seen("جرّبوا الآن"))
    ok("the result does not claim success", lambda: (p("click", "النتيجة"), time.sleep(.5), not seen("مشروعك جاهز"))[2])

def limit():
    open_newest("صفحة لمقهى النخلة"); time.sleep(.8); id = q("select id from room order by updated desc limit 1")[0][0]
    for _ in range(12): # what is out of sight is not drawn
        if seen("ملفاته، اختياري"): break
        p("scroll", "180", "500", "-600"); time.sleep(.2)
    p("scroll", "180", "500", "-120"); time.sleep(.3)
    kept = lambda: (q("select data from room where id=?", id) or [("",)])[0][0]
    p("write", "مثال: لا تغيّروا صفحة الدفع", "لا تغيّروا الأسعار"); p("write", "ملفاته، اختياري", "menu.js"); time.sleep(.3); p("click", "امنعه")
    ok("a limit with its file is kept", lambda: "لا تغيّروا الأسعار" in kept() and "menu.js" in kept()); ok("and shown as blocked by the app", lambda: seen("يمنعه التطبيق: menu.js"))

def contest():
    id = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة", "منافسة تصاميم: 3 اتجاهات")
    ok("a contest begins", lambda: q("select 1 from task where room=? and data like '%contest%'", id), 15); print("     ", id)
    p("click", "مشروع جديد"); time.sleep(.5); p("click", "منافسة تصاميم: 3 اتجاهات")

def skill():
    form = lambda: (p("click", "المهارات"), time.sleep(.5), p("click", "أضف مهارة"), time.sleep(.6), p("click", "اختر", "3"), time.sleep(.7), p("write", "اسم المهارة", "ترتيب الأقسام"), p("write", "متى يستخدمونها", "عند بناء أقسام القائمة"), p("write", "الخطوات، كل خطوة", "رتّب الأصناف حسب القسم\nاكتب السعر بجانب كل صنف"), time.sleep(.3), p("scroll", "500", "600", "-1500"), time.sleep(.4))
    kept = lambda: q("select 1 from known where kind='skill' and data like '%عند بناء أقسام القائمة%'")
    form(); p("click", "إلغاء"); time.sleep(.5); ok("he is asked before what he wrote goes", lambda: seen("تطلع بدون حفظ")); p("click", "اطلع"); time.sleep(.6); ok("a skill he leaves is not kept", lambda: not kept())
    form(); p("click", "احفظها"); ok("a skill he writes is kept", kept)
    p("click", "المهارات"); time.sleep(.5); ok("and stands in his library", lambda: (p("scroll", "500", "600", "-500"), seen("ترتيب الأقسام"))[1])

def rights():
    """What a member may do: refused, asked, given for one task and ended with it; the record; the lock; and taking everything away."""
    room = lambda: __import__("json").loads((q("select data from room where id=?", id) or [("{}",)])[0][0])
    page = lambda: (p("click", "الإعدادات"), time.sleep(.5), p("click", "الصلاحيات"), time.sleep(.5), p("click", "افتحها"), time.sleep(.7))
    here = lambda: (p("click", "ارجع للمشروع"), time.sleep(.8))
    id = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة. كلمة السر: Noor#4471z")
    ok("the plan waits", lambda: seen("اعتمد الخطة وابدؤوا"), 40)
    ok("what looked like a password was hidden", lambda: q("select 1 from message where room=? and data like '%حجبنا كلمات سر%'", id))
    page(); ok("the project's own permissions open", lambda: seen("صلاحيات المشروع") and seen("للقراءة فقط"))
    p("click", "ما أثق بكود هذا المشروع"); ok("a project is marked as not trusted", lambda: room().get("rights", {}).get("shut") is True); p("click", "القراءة والحذف"); ok("what cannot be divided is said", lambda: seen("خارج المشروع"))
    if len(sys.argv) > 3: os.makedirs(sys.argv[3], exist_ok=True); p("shot", sys.argv[3] + "/shut.png")
    p("click", "ما أثق بكود هذا المشروع"); ok("and trusted again", lambda: not room().get("rights", {}).get("shut"))
    p("click", "للقراءة فقط"); ok("read only is kept", lambda: room().get("rights", {}).get("readOnly") is True)
    here(); p("click", "اعتمد الخطة وابدؤوا"); ok("it stops before anything is written", lambda: state(id) == "paused", 20)
    ok("and says why", lambda: seen("للقراءة فقط")); ok("nothing was made", lambda: not room().get("made"))
    page(); p("click", "للقراءة فقط"); time.sleep(.4)
    p("click", "اسمح", "1"); time.sleep(.5); ok("commands without asking are explained first", lambda: seen("فهمت، اسمح")); p("click", "لا، ارجع"); time.sleep(.4)
    ok("and not given by looking", lambda: "commands" not in room().get("rights", {}).get("rules", {}))
    p("click", "اسألني", "1"); ok("he is to be asked", lambda: room()["rights"]["rules"].get("commands") == "ask")
    here(); p("click", "أكمل التنفيذ"); ok("a member asks", lambda: seen("يطلب إذنك"), 30)
    if len(sys.argv) > 3: os.makedirs(sys.argv[3], exist_ok=True); p("shot", sys.argv[3] + "/ask.png")
    one = [x for x in room()["rights"]["asks"]][0]
    p("double", "اسمح لهذه المهمة"); ok("his yes is kept once", lambda: len([g for g in room()["rights"].get("grants", []) if g["member"] == one["member"]]) == 1, 10)
    page(); ok("what is given now stands at the top", lambda: seen("أذونات مؤقتة الآن"))
    p("click", "اسحبه"); ok("and is taken back at once", lambda: not [g for g in room()["rights"].get("grants", []) if g["member"] == one["member"]])
    here()
    for _ in range(60):
        if state(id) != "running": break
        if seen("ارفض"): p("click", "ارفض")
        time.sleep(.5)
    ok("they finish without commands", lambda: state(id) in ("done", "attention"), 10); print("     ", state(id))
    ok("what was asked for is over with the task", lambda: not room()["rights"].get("grants") and not room()["rights"].get("asks"))
    p("click", "المحضر"); time.sleep(.6); p("scroll", "180", "600", "-1500"); time.sleep(.3); p("click", "سجل الأفعال والأذونات"); time.sleep(.6)
    log = room()["log"]; print("     ", sorted({x["kind"] for x in log}), len(log))
    ok("the record holds it", lambda: {"ask", "yes", "back", "rule", "file", "secret"} <= {x["kind"] for x in log}); ok("and no secret", lambda: "Noor#4471z" not in str(log))
    if len(sys.argv) > 3: p("shot", sys.argv[3] + "/log.png")
    p("click", "الإعدادات"); time.sleep(.5); p("click", "الصلاحيات"); time.sleep(.4); p("click", "شغّل القفل"); time.sleep(.4); p("scroll", "500", "600", "-3000"); time.sleep(.3)
    p("write", "رمز من أربعة", "4821"); p("write", "نفسه مرة ثانية", "4822"); p("click", "شغّله"); ok("two that differ are refused", lambda: seen("غير متطابقين"))
    p("write", "نفسه مرة ثانية", "4821"); p("scroll", "500", "600", "-3000"); time.sleep(.3); p("click", "شغّله"); ok("the lock is on", lambda: seen("اقفله الآن")); p("click", "اقفله الآن")
    ok("it hides everything of his", lambda: seen("بطريق مقفل") and not seen("النخلة"))
    if len(sys.argv) > 3: p("shot", sys.argv[3] + "/locked.png")
    p("write", "الرمز", "1111"); p("click", "افتح"); ok("a wrong code does not open it", lambda: seen("الرمز غير صحيح"))
    p("write", "الرمز", "4821"); p("click", "افتح"); ok("his code does", lambda: not seen("بطريق مقفل"), 10)
    p("click", "بياناتك"); time.sleep(.4); p("scroll", "500", "600", "-3000"); time.sleep(.3); p("click", "احذف كل بياناتي"); time.sleep(.4); p("scroll", "500", "600", "-3000"); time.sleep(.3); p("scroll", "500", "600", "-3000"); time.sleep(.3); p("click", "احذف كل شيء واقفل"); ok("nothing goes without the word", lambda: seen("اكتب كلمة"))
    p("write", "للتأكيد اكتب", "احذف"); p("scroll", "500", "600", "-3000"); time.sleep(.3); p("click", "احذف كل شيء واقفل"); base = f".test-data/{sys.argv[1]}"
    ok("everything of his goes, once he wrote it", lambda: not os.path.exists(base + "/batriq.db") and not os.path.exists(base + "/rooms"), 20)

def history():
    """Every version: a point he names, his own edit, going back, two sides, a project from a point, a file two changed, and the copies of the records."""
    import glob, json
    room = lambda: json.loads((q("select data from room where id=?", id) or [("{}",)])[0][0])
    goals = lambda: [json.loads(x[0]) | {"status": x[1]} for x in q("select data, status from goal where room=?", id)]
    shot = lambda n: len(sys.argv) > 3 and (time.sleep(.4), p("shot", f"{sys.argv[3]}/{n}.png"))
    id = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة"); ok("the plan waits", lambda: seen("اعتمد الخطة وابدؤوا"), 40)
    p("click", "اعتمد الخطة وابدؤوا"); ok("they finish", lambda: state(id) == "done", 60)
    out = f".test-data/{sys.argv[1]}/rooms/{id}/output/"
    ok("a point was kept before they began", lambda: any(x["kind"] == "start" for x in room().get("points", [])) or not os.path.exists(out))
    p("click", "الملفات"); time.sleep(.6); p("click", "الخط الزمني"); time.sleep(.5); ok("the line of time is there", lambda: seen("الخط الزمني"))
    p("click", "احفظ نقطة الآن"); time.sleep(.5); p("click", "احفظها"); ok("a point needs a name", lambda: seen("اكتب اسماً للنقطة"))
    print("     ", p("write", "الاسم", "قبل تغيير الألوان")); time.sleep(.3); shot("name"); print("     ", p("click", "احفظها")); shot("named"); ok("the point is kept", lambda: any(x["kind"] == "named" and x["name"] == "قبل تغيير الألوان" for x in room()["points"]))
    name = next(x["file"] for x in room()["made"] if x["file"].endswith((".html", ".css", ".js"))); was = open(out + name, encoding="utf8", newline="").read()
    open(out + name, "w", encoding="utf8", newline="").write(was + "\n<!-- لمستي -->\n"); open(out + "mine.txt", "w", encoding="utf8").write("لي")
    shot("line"); p("click", "افتح", "0"); time.sleep(.6)
    ok("it says what going back would do", lambda: seen("إذا رجعت لها") and seen(name) and seen("mine.txt")); shot("point")
    p("click", "ارجع لها كلها"); ok("the file is as it was", lambda: open(out + name, encoding="utf8", newline="").read() == was)
    ok("what he added stays, and what he had is a point", lambda: os.path.exists(out + "mine.txt") and room()["points"][-1]["kind"] == "back")
    p("click", "افتح", "0"); time.sleep(.6); p("click", "قارنها بنقطة ثانية"); time.sleep(.5); ok("he is asked for the other one", lambda: seen("اختر النقطة الثانية"))
    p("click", "قارن بها", "0"); time.sleep(.7); ok("the two points beside each other", lambda: seen("سطر") or seen(name) and not seen("ما فيه فرق")); shot("points"); p("key", "\x1b"); time.sleep(.4)
    p("click", "قارن", "0"); time.sleep(.7); ok("two versions of one file", lambda: seen("النسخ") and seen("النسخة الحالية")); shot("sides"); p("click", "قارن", "0"); time.sleep(.6); ok("another version is put beside it", lambda: seen("النسخ")); shot("sides2"); p("key", "\x1b"); time.sleep(.4)

    was_ = {x[0] for x in q("select id from room")}; [open(out + x, "w", encoding="utf8").write("/* قديم */\n") for x in ("menu.js", "style.css")]
    p("write", "اكتب تعديلاً، أو اسألهم", "غيّروا ألوان الصفحة"); time.sleep(.3); p("click", "نفّذوا")
    begun = lambda: [g for g in goals() if g.get("file") in ("menu.js", "style.css") and g.get("base") and not g.get("draft") and g["status"] not in ("done",)]
    until(lambda: seen("اعتمد الخطة وابدؤوا") or begun(), 40)
    if seen("اعتمد الخطة وابدؤوا"): p("click", "اعتمد الخطة وابدؤوا")
    ok("somebody writes in a file that is there", lambda: begun(), 40)
    if begun():
        f = begun()[0]["file"]; open(out + f, "w", encoding="utf8").write("/* تعديلي أنا */\n"); print("     ", f)
        ok("the two meet and nothing is written over", lambda: room().get("clashes") and open(out + f, encoding="utf8").read() == "/* تعديلي أنا */\n", 40)
        ok("he is told", lambda: seen("تغيّر من جهتين")); shot("card"); p("click", "شوفه واحسمه"); time.sleep(.8); ok("both are shown", lambda: seen("خذ حقي") and seen("خلّ الاثنين")); shot("clash")
        p("click", "خذ حق ChatGPT" if seen("خذ حق ChatGPT") else "خذ حق Claude"); time.sleep(.3); p("click", "اعتمد الدمج"); ok("his answer is what is written", lambda: not room().get("clashes") and open(out + f, encoding="utf8").read() != "/* تعديلي أنا */\n")
        ok("and the work goes to its end", lambda: state(id) in ("done", "attention"), 60); print("     ", state(id))
    p("click", "الملفات"); time.sleep(.6)
    p("click", "افتح", "0"); time.sleep(.6); p("click", "ابدأ منها مشروعاً ثانياً"); ok("a project of its own", lambda: len({x[0] for x in q("select id from room")} - was_) == 1)

    p("click", "الإعدادات"); time.sleep(.5); p("click", "بياناتك"); time.sleep(.6); p("click", "14"); p("click", "كل أسبوع"); whole = lambda: " ".join(x[0] for x in q("select value from setting")).replace(" ", "")
    ok("how many copies stay, and how often", lambda: '"copies":14' in whole() and '"weekly":true' in whole())
    n = len(glob.glob(f".test-data/{sys.argv[1]}/backups/*.db")); p("click", "سوّ نسخة الآن"); ok("a copy now", lambda: len(glob.glob(f".test-data/{sys.argv[1]}/backups/*.db")) == n + 1)
    time.sleep(.5); p("click", "جرّب الاستعادة", "0"); ok("and it is tried", lambda: seen("انفتحت وانقرت كاملة")); shot("copies")

def health():
    """How the app is: the page, cleaning what it left, the report without anything of his, and saving power."""
    shot = lambda n: len(sys.argv) > 3 and (time.sleep(.4), p("shot", f"{sys.argv[3]}/{n}.png"))
    room_ = q("select id from room limit 1")[0][0]; old = at / "rooms" / room_ / "work" / "old"; old.mkdir(parents=True, exist_ok=True); (old / "a.bin").write_bytes(b"1" * 3_000_000)
    p("click", "الإعدادات"); time.sleep(.6); p("click", "عن التطبيق"); time.sleep(.5); p("click", "شوفها"); ok("the page is there", lambda: seen("فحص بطريق") and seen("قاعدة البيانات سليمة") and seen("الجهاز كامل")); shot("health")
    ok("what it costs is measured", lambda: seen("الذاكرة ") and seen("المعالج ")); ok("what is left is counted", lambda: seen("بقايا: 3"))
    p("click", "نظّفها"); ok("it is cleaned, and he is told", lambda: seen("فضت") and seen("ما فيه بقايا") and not old.exists()); ok("nothing of his is", lambda: len(list((at / "rooms").iterdir())) == len(q("select id from room")))
    p("scroll", "620", "400", "-3000"); time.sleep(.3); p("click", "شوف التقرير"); ok("the report opens", lambda: seen("تقرير الحالة")); shot("report"); ok("without a name of his", lambda: not seen("النخلة لوحدها")); p("key", "\x1b"); time.sleep(.4)
    p("click", "عام"); time.sleep(.5); p("click", "اقتصادي"); kept = lambda: " ".join(x[0] for x in q("select value from setting")).replace(" ", ""); ok("power is saved at once", lambda: "\"power\":\"always\"" in kept()); shot("power"); p("click", "عالي"); ok("and no more", lambda: "\"power\":\"never\"" in kept())

def board():
    """Projects as a list, a board and a line of time; a task that waits for another; tags, a copy, the archive, a template; and removing one leaves its files."""
    shot = lambda n: len(sys.argv) > 3 and (time.sleep(.4), p("shot", f"{sys.argv[3]}/{n}.png"))
    task = lambda id: json.loads(q("select json_patch(data, json_object('status', status)) from task where room=? order by pos desc limit 1", id)[0][0])
    room = lambda id: json.loads(q("select data from room where id=?", id)[0][0])
    pick = lambda *a: (print("     ", p("pick", *a)), time.sleep(.6))
    menu = lambda i, what: (print("     ", p("menu", str(i), what)), time.sleep(.7))
    page = lambda v: (p("click", "كل المشاريع", "0"), time.sleep(.6), p("click", v), time.sleep(.6))
    one = begin("ابي صفحة لمقهى الأولى تعرض القائمة والأسعار وفيها صورة"); ok("the first waits for his yes", lambda: seen("اعتمد الخطة وابدؤوا"), 40)

    was = {x[0] for x in q("select id from room")}; p("click", "مشروع جديد"); time.sleep(.6); p("write", "وش المشروع، ومين", "ابي صفحة لمقهى الثانية تعرض القائمة والأسعار وفيها صورة"); p("click", "خيارات البدء"); time.sleep(.5)
    p("scroll", "500", "600", "-600"); time.sleep(.3); p("click", "الشروط والموعد والترتيب"); time.sleep(.5); p("write", "متى تعتبرها خلصت", "تفتح على الجوال بدون تمرير جانبي\nالأسعار بالريال")
    p("scroll", "500", "600", "-600"); time.sleep(.4); pick("موعد التسليم", "بكرة"); pick("تبدأ بعد", "الأولى"); shot("ahead")
    p("click", "كل أسبوع"); time.sleep(.3); p("scroll", "500", "400", "3000"); time.sleep(.4); p("click", "ابدأ المشروع"); until(lambda: {x[0] for x in q("select id from room")} - was)
    two = ({x[0] for x in q("select id from room")} - was).pop(); t = task(two)
    ok("the second waits for the first", lambda: task(two)["status"] == "queued" and task(two)["after"]["room"] == one); print("     ", t.get("why"))
    ok("with his conditions, its day and how often", lambda: len(t["accept"]) == 2 and t["due"] > time.time() * 1000 and t["repeat"] == "week")

    page("لوحة"); ok("the board has four columns", lambda: all_in("جاية", "شغّالة", "تنتظرك", "خلصت")); shot("board"); ok("the card says for what it waits", lambda: seen("تنتظر «ابي صفحة"))
    p("write", "ابحث باسم المشروع", "الثانية"); time.sleep(.6); cards = lambda: [x for x in p("list").splitlines() if "Button" in x and "لمقهى" in x and int(x.split()[1].split(",")[0]) < 900]
    ok("the search holds on the board", lambda: len(cards()) == 1); p("click", "زمني"); time.sleep(.6); ok("and on the line of time", lambda: len(cards()) == 1); shot("line")
    p("click", "قائمة"); time.sleep(.5); ok("and in the list", lambda: "الثانية" in next(x for x in p("list").splitlines() if x.startswith("TextInput"))); p("write", "ابحث باسم المشروع", ""); time.sleep(.4)

    p("click", "صفحة لمقهى الأولى", "0"); time.sleep(.8); p("click", "رتّبها", "0"); time.sleep(.7); ok("a task is arranged", lambda: seen("رتّب المهمة")); p("click", "قبل غيرها"); ok("this one comes first", lambda: task(one).get("rank") == 1); shot("place"); p("click", "تم"); time.sleep(.4)
    p("click", "صفحة لمقهى الثانية", "0"); time.sleep(.8); p("click", "رتّبها", "0"); time.sleep(.7); shot("place2"); p("key", "\x1b"); time.sleep(.3)

    p("click", "صفحة لمقهى الأولى", "0"); time.sleep(.6); p("click", "اعتمد الخطة وابدؤوا"); ok("the first is finished", lambda: task(one)["status"] in ("done", "attention"), 90)
    if task(one)["status"] == "attention": p("click", "جرّبته"); time.sleep(.5)
    print("     ", task(one)["status"]); 
    if task(one)["status"] == "done": ok("and the second begins by itself", lambda: task(two)["status"] != "queued" or task(two).get("goals"), 30)

    page("قائمة"); rows = lambda: [x for x in p("list").splitlines() if "'المزيد'" in x and int(x.split()[1].split(",")[0]) < 900]
    menu(0, "وسومه"); ok("the tags open", lambda: seen("وسوم المشروع")); p("write", "افصل بينها بفاصلة", "مقهى، #عميل"); shot("tags"); p("click", "احفظ"); tagged = lambda: [x[0] for x in q("select id from room") if room(x[0]).get("tags")]
    ok("the tags are kept", lambda: len(tagged()) == 1 and room(tagged()[0])["tags"] == ["مقهى", "عميل"]); pick("الوسم", "مقهى"); ok("one tag shows its own", lambda: len(rows()) == 1); shot("tag")
    p("click", "لوحة"); time.sleep(.7); ok("on the board too", lambda: len(cards()) == 1); page("قائمة"); pick("الوسم", "الكل")
    now = {x[0] for x in q("select id from room")}; last = len(rows()) - 1; menu(last, "نسخة للتجربة"); p("click", "انسخه"); ok("a copy to try things in", lambda: len({x[0] for x in q("select id from room")} - now) == 1)
    new = ({x[0] for x in q("select id from room")} - now or {""}).pop(); ok("it has the files, and says what it is", lambda: "تجربة" in room(new)["title"] and any((at / "rooms" / new / "output").iterdir())); shot("copy")
    page("قائمة"); put = lambda: [x[0] for x in q("select id from room") if room(x[0]).get("archived")]; menu(0, "أرشفه"); ok("one goes to the archive", lambda: len(put()) == 1 and seen("الأرشيف (1)")); p("click", "الأرشيف (1)"); time.sleep(.5); shot("archive"); p("click", "رجّعه", "0"); ok("and back", lambda: not put())
    files = sorted(x.name for x in (at / "rooms" / new / "output").iterdir()); page("قائمة"); menu(0, "إزالة من بطريق"); ok("removing says the files stay", lambda: seen("تشيل هذا المشروع من القائمة؟")); shot("gone"); p("click", "إزالة من بطريق", "0")
    ok("it is gone from the list, and its files are there", lambda: seen("المُزالة") and sorted(x.name for x in (at / "rooms" / new / "output").iterdir()) == files)
    p("click", "المُزالة"); time.sleep(.5); p("scroll", "500", "600", "-2000"); time.sleep(.4); p("click", "رجّعه", "0"); ok("and it is brought back", lambda: not q("select 1 from removed where room=?", new)); page("لوحة")
    p("click", "صفحة لمقهى الأولى", "0"); time.sleep(.7); p("scroll", "180", "500", "-3000"); time.sleep(.4); p("scroll", "180", "500", "-3000"); time.sleep(.4); p("click", "احفظها قالباً", "0"); time.sleep(.6)
    if not seen("اسمه، مثل"): p("click", "احفظها قالباً"); time.sleep(.5)
    p("write", "اسمه، مثل", "صفحة مقهى"); p("click", "احفظه"); ok("a template is kept", lambda: any('"frames"' in x[0] and "صفحة مقهى" in x[0] for x in q("select value from setting"))); page("قائمة"); p("scroll", "500", "600", "-2000"); time.sleep(.4); p("click", "القوالب (1)"); time.sleep(.4); p("scroll", "500", "600", "-2000"); time.sleep(.3); shot("frames"); p("click", "ابدأ منه"); ok("and a project begins from it", lambda: any("صفحة لمقهى الأولى" in x for x in p("list").splitlines() if x.startswith("TextInput"))); shot("from")

def leave():
    """Before he leaves, while he is away and when he is back: only talking, only reviewing, a limit, stopping everything and putting it back, a lost connection, the hours, and the summary."""
    shot = lambda n: len(sys.argv) > 3 and (time.sleep(.4), p("shot", f"{sys.argv[3]}/{n}.png"))
    all3 = lambda **x: {m: dict(x) for m in ("claude", "chatgpt", "gemini")}
    last = lambda id: json.loads((q("select json_patch(data, json_object('status', status)) from task where room=? order by pos desc limit 1", id) or [("{}",)])[0][0])
    files = lambda id: sorted(x.name for x in (at / "rooms" / id / "output").glob("*")) if (at / "rooms" / id / "output").exists() else []
    settings = lambda: " ".join(x[0] for x in q("select value from setting"))
    a = begin("وش الأفضل لمقهى الواحة: صفحة وحدة أو موقع كامل؟", "يتناقشون"); ok("a discussion begins", lambda: last(a).get("mode") == "talk")
    ok("it ends with a summary", lambda: state(a) == "done" and seen("خلصوا النقاش"), 90); ok("and no file was made", lambda: files(a) == [] and not q("select 1 from goal where room=?", a) and seen("ما تغيّر أي ملف")); shot("talk")
    p("click", "خلّهم ينفذونها"); time.sleep(.7); ok("it can become the next request", lambda: "نفّذوا اللي اتفقتوا" in "".join(x for x in p("list").splitlines() if x.startswith("TextInput"))); p("write", "اكتب تعديلاً، أو اسألهم", "")
    was = {x[0] for x in q("select id from room")}; p("click", "مشروع جديد"); time.sleep(.6); p("write", "وش المشروع، ومين", "راجعوا الموقع"); p("click", "يراجعون"); time.sleep(.5); ok("the button says what it does", lambda: any("راجعوا" in x and x.startswith("Button") for x in p("list").splitlines())); shot("kinds")
    p("click", "راجعوا"); time.sleep(.6); ok("nothing to review is said, and nothing begins", lambda: seen("اختر أول مجلد المشروع") and {x[0] for x in q("select id from room")} == was); p("click", "يخططون"); time.sleep(.3); p("write", "وش المشروع، ومين", "")

    b = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة"); ok("a plan waits", lambda: state(b) == "approve", 60); p("click", "اعتمد الخطة وابدؤوا")
    ok("they work", lambda: q("select 1 from goal where room=? and status in ('check','done')", b), 30)
    print("     ", p("menu", str(p("list").count("'المزيد'") - 1), "أنا رايح، كمّلوا بدوني")); time.sleep(.8)
    shot("leaving"); ok("before he leaves he sees what goes on", lambda: seen("يكملون:") and seen("تقدر توقفهم")); p("key", "\x1b"); time.sleep(.4)
    p("click", "أوقف الكل"); ok("everything is stopped at once", lambda: state(b) == "paused" and last(b).get("halted")); ok("and he is told how much", lambda: seen("أوقفت كل شيء")); shot("stopped")
    done = len(q("select 1 from goal where room=? and status='done'", b)); time.sleep(3); ok("nothing goes on by itself", lambda: state(b) == "paused" and len(q("select 1 from goal where room=? and status='done'", b)) == done)
    again(); p("click", "كل المشاريع", "0"); time.sleep(.6); ok("after a restart it is still so", lambda: seen("أوقفت كل شيء") and state(b) == "paused")
    p("click", "رجّعهم مثل ما كانوا"); ok("put back, they finish", lambda: state(b) == "done", 90); ok("the card is gone", lambda: not seen("أوقفت كل شيء"))
    said = [x[0] for x in q("select data ->> '$.file' from goal where room=?", b)]; ok("nothing was made twice", lambda: len(said) == len(set(said)))

    members(**all3(say="net")); c = begin("صفحة عروض رمضان"); ok("without a connection they stop", lambda: state(c) == "paused", 40); time.sleep(1)
    ok("it says it is the connection, not the share", lambda: seen("ما نقدر نوصل") and seen("ما فيه اتصال") and not seen("خلصت حصته")); ok("and that they go on by themselves", lambda: last(c).get("resumeAt")); shot("net")
    p("click", "الفريق والحصص"); time.sleep(.8); ok("the team page says it too", lambda: seen("ما فيه اتصال")); shot("team")
    members(); open_newest("صفحة عروض رمضان"); time.sleep(.8); p("click", "جرّبوا الآن"); ok("back again, they go on", lambda: state(c) == "approve", 60)

    p("click", "الإعدادات"); time.sleep(.5); p("click", "طريقة العمل"); time.sleep(.5); p("click", "ساعات العمل"); time.sleep(.5); ok("the hours are kept", lambda: '"on":true' in settings().replace(" ", ""))
    h = time.localtime().tm_hour; name = lambda x: f"{x % 12 or 12} {'ص' if x < 12 else 'م'}"
    print("     ", p("pick", "من", name((h + 2) % 24)), p("pick", "إلى", name((h + 4) % 24))); time.sleep(.5); ok("it says now is outside them", lambda: seen("الآن خارجها")); shot("hours") # the same hour twice is the whole day
    p("click", "رجوع"); time.sleep(.5); open_newest("صفحة عروض رمضان"); time.sleep(.8); p("click", "اعتمد الخطة"); ok("outside them nothing begins, whatever he pressed", lambda: state(c) == "paused" and last(c).get("shut"), 20); ok("and it says when", lambda: seen("خارج ساعات العمل") and seen("غيّر ساعات العمل")); shot("shut")
    p("click", "غيّر ساعات العمل"); time.sleep(.8); p("click", "ساعات العمل"); ok("without the hours they go on", lambda: state(c) in ("running", "done"), 20); p("click", "رجوع"); ok("and finish", lambda: state(c) == "done", 90)

    port = os.environ["LOOK_PORT"]; subprocess.run(["powershell", "-NoProfile", "-File", "scripts/look-stop.ps1", "-Port", port], capture_output=True)
    f = at / "window.json"; j = json.loads(f.read_text(encoding="utf8")); j["here"] = int((time.time() - 3600 * 9) * 1000); f.write_text(json.dumps(j, ensure_ascii=False), encoding="utf8")
    again(); ok("back after a while, one line tells of it", lambda: seen("من يوم رحت")); shot("back"); p("click", "شوف الملخص"); time.sleep(.8); ok("what is finished, each with its button", lambda: seen("خلصت") and seen("شوف النتيجة")); shot("return")
    p("click", "شوف النتيجة", "0"); time.sleep(.8); ok("it leads to the result", lambda: seen("على الجوال") or seen("مشروعك جاهز")); p("click", "مشروع جديد"); time.sleep(.5); p("click", "شوف الملخص"); time.sleep(.6); p("click", "أخفِ الملخص"); time.sleep(.5); ok("and it is put away", lambda: not seen("من يوم رحت"))

def lab():
    """A project with a test of its own and a fault planted in it: it waits for his yes, the test catches the fault and keeps the project, and lets it go once it is mended. Then its look changes without a file being written."""
    shot = lambda n: len(sys.argv) > 3 and (time.sleep(.5), p("shot", f"{sys.argv[3]}/{n}.png"))
    top = lambda: p("scroll", "180", "500", "6000")
    def see(*w):
        """Anywhere in the result, from its top to its end."""
        top(); left = set(w)
        for _ in range(14):
            l = p("list"); left = {x for x in left if x not in l}
            if not left: return True
            p("scroll", "180", "500", "-350"); time.sleep(.15)
        return False
    def press(w): see(w); time.sleep(.3); p("click", w); time.sleep(.6)
    task = lambda id: json.loads(q("select json_patch(data, json_object('status', status)) from task where room=? order by pos desc limit 1", id)[0][0])
    a = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة"); ok("a plan waits", lambda: state(a) == "approve", 60)
    out = at / "rooms" / a / "output"; out.mkdir(parents=True, exist_ok=True); put = lambda f, t: (out / f).write_text(t, encoding="utf8")
    put("package.json", '{"scripts":{"test":"node --test"}}'); put("price.txt", "10")
    put("price.test.js", "const t=require('node:test'),a=require('node:assert'),fs=require('fs');t('the tax is counted',()=>a.equal(fs.readFileSync('price.txt','utf8').trim(),'11.5'));t('the price is a number',()=>a.ok(+fs.readFileSync('price.txt','utf8')))")
    p("click", "اعتمد الخطة وابدؤوا"); ok("they finish, and it is not called ready", lambda: state(a) == "attention", 90)
    if not seen("مختبر الجودة"): p("click", "النتيجة"); time.sleep(.7)
    ok("he is told what the test needs", lambda: see("يشغّل كود المشروع على جهازك", "ما هي معزولة عن جهازك")); ok("and nothing ran", lambda: not task(a).get("tested")); shot("ask")
    p("click", "اسمح به"); ok("the test runs and catches the fault", lambda: seen("فشل 1 من 2"), 30); ok("the project stays with him, and why", lambda: state(a) == "attention" and seen("ما سلّموه، لأن فيه اختباراً فشل")); shot("failed")
    press("وش قال، وكيف"); ok("its own words are there, and how to run it", lambda: see("من داخل مجلد المشروع: npm test")); shot("said")
    drafts = lambda: sorted((at / "rooms" / a / "drafts").glob("quality-*.html")); press("احفظ تقرير الجودة"); ok("the report is kept", lambda: len(drafts()) == 1)
    page = drafts()[0].read_text(encoding="utf8"); ok("each requirement with its test and proof, and what failed", lambda: all(w in page for w in ("المتطلب", "كيف يُجرّب", "الدليل", "11.5", "ما سُلّم بعد", "ما انفحص")) and page.count("data:image/") >= 2)
    again(); open_newest("صفحة لمقهى النخلة"); time.sleep(1)
    if not seen("مختبر الجودة"): p("click", "النتيجة"); time.sleep(.7)
    ok("after a restart it is all still there", lambda: see("فشل 1 من 2", "التقرير محفوظ في مسودات المشروع"))
    put("price.txt", "11.5"); press("شغّلوا الاختبارات"); ok("mended, the same test passes and it is handed over", lambda: state(a) == "done", 30); ok("the result before it is kept", lambda: len(task(a).get("testedBefore", [])) == 1 and see("النتائج السابقة")); shot("passed")
    css = out / "style.css"; css.write_text(css.read_text(encoding="utf8") + "\nbody{padding-top:90px;background:#fde}", encoding="utf8")
    press("جرّبوها مرة ثانية"); ok("a look that changed though nobody wrote a file is caught", lambda: see("وش تغيّر في الشكل", "قد يكون غير مقصود"), 120); shot("looks")
    see("'مقصود'"); p("click", "مقصود"); time.sleep(.6); ok("he says it is meant, and it goes", lambda: not see("قد يكون غير مقصود"))
    press("اسحب السماح"); ok("the permission is taken back", lambda: see("يشغّل كود المشروع على جهازك"))

def recall():
    """What they remember, with its source; two notes that disagree; a search over everything; what he keeps from them; and which file leans on which."""
    shot = lambda n: len(sys.argv) > 3 and (time.sleep(.5), p("shot", f"{sys.argv[3]}/{n}.png"))
    def see(x, *w):
        """Anywhere on the page under this point, from its top to its end."""
        p("scroll", x, "500", "9000"); left = set(w)
        for _ in range(16):
            l = p("list"); left = {k for k in left if k not in l}
            if not left: return True
            p("scroll", x, "500", "-350"); time.sleep(.15)
        return False
    side, page = "180", "480"
    def press(x, w, *n): see(x, w); time.sleep(.3); p("click", w, *n); time.sleep(.6)
    def note(box, text): see(page, box); p("enter", box, text); time.sleep(.6)
    has = lambda t: q("select project from note where text=?", t)
    a = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة"); ok("a plan waits", lambda: state(a) == "approve", 60)
    out = at / "rooms" / a / "output"; (out / "contracts").mkdir(parents=True, exist_ok=True); put = lambda f, t: (out / f).write_text(t, encoding="utf8")
    put("contracts/deal.md", "# عقد التوريد\nسعر توريد البن 73915 ريال\n"); put("prices.json", '{"coffee": 12, "tea": 5}'); put("order.js", "fetch('prices.json')")
    p("click", "اعتمد الخطة وابدؤوا"); ok("they finish", lambda: state(a) == "done", 90)
    p("click", "الملفات"); time.sleep(.8); p("click", "الخريطة"); time.sleep(.8)
    ok("the map says who uses whom", lambda: see(side, "style.css", "يستخدمه index.html", "prices.json", "يستخدمه order.js")); p("scroll", side, "500", "9000"); time.sleep(.3)
    press(side, "يستخدمه order.js"); ok("and how far a change goes", lambda: see(side, "تعديله يوصل إلى")); shot("map")

    p("click", "الخطة"); time.sleep(.6); press(side, "ممنوع قراءته"); see(side, "ملف أو مجلد، مثل"); p("enter", "ملف أو مجلد، مثل", "contracts/"); time.sleep(.6)
    room_ = lambda: json.loads(q("select data from room where id=?", a)[0][0])
    ok("a folder is kept from them", lambda: room_().get("blind") == ["contracts"])
    see(side, "كلمة أو اسم، مثل"); p("enter", "كلمة أو اسم، مثل", "شركة الأفق"); ok("and a name", lambda: room_().get("veil") == ["شركة الأفق"])
    ok("he sees what is kept and what is searchable", lambda: see(side, "ملف واحد", "يدخل في البحث", "مستثنى 1")); shot("kept")

    p("click", "الذاكرة"); time.sleep(.8)
    note("مثال: خلّوا النصوص قصيرة", "سعر القهوة 12 ريال"); press(page, "لمشروع واحد"); note("شيء يخص هذا المشروع", "سعر القهوة 15 ريال")
    ok("two notes are kept, each in its place", lambda: len(has("سعر القهوة 12 ريال")) == 1 and has("سعر القهوة 15 ريال")[0][0] != "")
    ok("that they disagree is said", lambda: see(page, "هاتان متعارضتان", "كتبتها أنت")); p("scroll", page, "500", "9000"); shot("clash")
    press(page, "لعضو واحد"); note("شيء يوصل لهذا العضو وحده", "لا يستخدم خطوطاً من الإنترنت"); ok("a note for one member alone", lambda: has("لا يستخدم خطوطاً من الإنترنت")[0][0] == "@claude")
    p("scroll", page, "500", "9000"); time.sleep(.3); p("click", "خلّ هذي", "0"); ok("he keeps the one that is right", lambda: len(q("select 1 from note where text like 'سعر القهوة%'")) == 1 and not seen("هاتان متعارضتان"))
    p("write", "ابحث في الملاحظات", "أسعار البن"); time.sleep(1.2)
    ok("a search finds notes and files by meaning, with their place", lambda: see(page, "نتائج", "prices.json") and see(page, "ملاحظة")); p("scroll", page, "500", "9000"); shot("find")
    ok("and never what he keeps from them", lambda: not see(page, "73915") and not see(page, "deal.md"))
    p("write", "ابحث في الملاحظات", "73915"); time.sleep(1); ok("not even by its own number", lambda: not seen("نتائج") and not seen("نتيجة") and not seen("افتحه")); shot("nothing")
    again(); p("click", "الذاكرة"); time.sleep(1); ok("after a restart it is all still there", lambda: see(page, "لا يستخدم خطوطاً من الإنترنت"))
    open_newest("صفحة لمقهى النخلة"); time.sleep(1); p("click", "الخطة"); time.sleep(.5); see(side, "يدخل في البحث"); press(side, "أوقفه"); ok("he turns the search off and the index is empty", lambda: see(side, "البحث في ملفات المشروع موقوف") and room_().get("unread") is True); shot("off")

def all_in(*w):
    l = p("list"); return all(x in l for x in w)

def models():
    """Models beside the subscriptions: one on this computer is added and stands in for all three; a service with a key is asked about before anything goes to it; and local mode."""
    shot = lambda n: len(sys.argv) > 3 and (time.sleep(.5), p("shot", f"{sys.argv[3]}/{n}.png"))
    import socket
    def free():
        x = socket.socket(); x.bind(("127.0.0.1", 0)); n = x.getsockname()[1]; x.close(); return n
    page, side = "480", "180"; run = {}; one, two, none = free(), free(), free()
    def service(port):
        run[port] = subprocess.Popen(["node", str(pathlib.Path("scripts/model-service.mjs").resolve()), str(port)], cwd=at); time.sleep(1)
    asked = lambda port: (at / f"{port}.asked").read_text().splitlines() if (at / f"{port}.asked").exists() else []
    told = lambda port: sum("/chat" in x for x in asked(port))
    kept = lambda k: (q("select value from setting where key='settings'") or [("{}",)])[0][0]
    def see(x, *w):
        p("scroll", x, "500", "9000"); left = set(w)
        for _ in range(16):
            l = p("list"); left = {k for k in left if k not in l}
            if not left: return True
            p("scroll", x, "500", "-350"); time.sleep(.15)
        return False
    def press(x, w, *n): see(x, w); time.sleep(.3); p("click", w, *n); time.sleep(.8)
    try:
        service(one); service(two)
        p("click", "الفريق والحصص"); time.sleep(.6); ok("the way to them is in the team's page", lambda: see(page, "نماذج إضافية")); press(page, "افتحها")
        ok("nothing is there at first", lambda: seen("ما فيه شيء بعد")); shot("empty")
        press(page, "أضف نموذجاً"); see(page, "العنوان"); p("write", "العنوان", f"http://127.0.0.1:{none}"); press(page, "اتصل واعرض نماذجه")
        ok("a program that is closed is told in words", lambda: seen("ما قدرنا نوصل")); shot("closed")
        p("write", "العنوان", f"http://127.0.0.1:{one}"); press(page, "اتصل واعرض نماذجه"); ok("its models are listed", lambda: see(page, "qwen-coder:7b", "tiny:1b")); shot("list")
        press(page, "أضفه"); ok("added, with what it said of itself", lambda: see(page, "على جهازك", "131 ألف رمز", "نص فقط")); shot("added")
        press(page, "خله بديلاً"); ok("it stands in", lambda: see(page, "1. qwen-coder:7b", "في كل المشاريع"))
        press(page, "أضف نموذجاً"); p("click", "خدمة خارجية"); time.sleep(.5); p("click", "غيرها"); time.sleep(.5)
        ok("an outside service asks for a key", lambda: see(page, "مفتاحك")); see(page, "العنوان")
        p("write", "العنوان", "http://example.com/v1"); press(page, "اتصل واعرض نماذجه"); ok("an address that is not locked is refused", lambda: see(page, "https")); shot("open-address")
        p("write", "العنوان", f"http://127.0.0.1:{two}/v1"); p("write", "مفتاحك", "wrong"); press(page, "اتصل واعرض نماذجه"); ok("a wrong key is told", lambda: see(page, "لم يقبل المفتاح"))
        p("write", "مفتاحك", "made-up"); p("write", "اسم يميّزه", "حساب العمل"); press(page, "اتصل واعرض نماذجه"); ok("and the right one lists forty", lambda: see(page, "النماذج هناك: 40"))
        p("write", "ابحث في النماذج", "model-33"); time.sleep(.6); ok("he finds one by a word", lambda: see(page, "lab/model-33") and not seen("lab/model-12")); shot("find")
        press(page, "أضفه"); ok("both are there", lambda: see(page, "حساب العمل", "qwen-coder:7b"))
        db = lambda: b"".join(f.read_bytes() for f in at.glob("batriq.db*"))
        ok("the key is in no record", lambda: b"made-up" not in db() and b"made-up" not in (at / "keys.bin").read_bytes()); shot("two")
        press(page, "شف المتوفر عندك"); ok("the one that finds by meaning is found", lambda: see(page, "small-embed:latest")); press(page, "استعمله")
        ok("he uses it", lambda: json.loads(kept("")).get("sense", {}).get("model") == "small-embed:latest" and sum("/api/embed" in x for x in asked(one)) > 0); ok("and it is said", lambda: see(page, "أوقفه")); shot("meaning")
        a = begin("صفحة عروض رمضان"); ok("the project plans with the members", lambda: state(a) == "approve", 40); was = told(one)
        ok("nobody stood in while they could work", lambda: was == 0)
        see(side, "وين تروح بيانات هذا المشروع"); p("click", "وين تروح بيانات هذا المشروع"); time.sleep(.6)
        ok("the project says where its words go", lambda: see(side, "جهازي فقط", "حساباتي وجهازي")); shot("reach")
        press(side, "كل ما أضفته"); ok("he is asked before they go out", lambda: seen("تسمح بإرسال بيانات هذا المشروع") and q("select 1 from room where id=? and coalesce(data ->> '$.reach','usual') != 'wide'", a)); shot("ask"); p("click", "لا، ارجع"); time.sleep(.5)
        press(side, "جهازي فقط"); ok("only this computer", lambda: q("select 1 from room where id=? and data ->> '$.reach'='here'", a))
        press(side, "اعتمد الخطة وابدؤوا"); ok("it finishes with the model on this computer", lambda: state(a) in ("done", "attention"), 120); ok("and nobody else was asked", lambda: told(one) > 3 and told(two) == 0)
        p("scroll", page, "250", "9000"); time.sleep(.3); ok("each reply says who wrote it", lambda: (p("scroll", page, "250", "-500"), seen("كتبه qwen-coder:7b"))[1], 40); shot("talk")
        (at / f"{one}.off").write_text(""); p("write", "اكتب تعديلاً، أو اسألهم", "كبّر العنوان"); time.sleep(.3); p("click", "نفّذوا"); ok("when it is closed they stop, and say why", lambda: state(a) == "paused", 60); shot("off"); ok("nothing went out", lambda: told(two) == 0)
        (at / f"{one}.off").unlink(); p("click", "الفريق والحصص"); time.sleep(.6); press(page, "افتحها"); press(page, "جرّبه"); ok("he tries it again and it answers", lambda: seen("رد، والنموذج موجود"))
        ok("and they go on by themselves", lambda: state(a) in ("approve", "done", "attention"), 120)
        see(page, "عدّله"); p("menu", "0", "شيله"); time.sleep(.6); ok("he is asked before it goes", lambda: seen("تشيل هذا النموذج؟")); p("click", "شيله", "0"); time.sleep(.6)
    finally:
        for x in run.values(): x.kill()

def usage():
    """What was used and the limits: what is not known is said, a small budget stops them with the reason, and raising it lets them go on by themselves."""
    page, side = "480", "180"; pic = lambda n: len(sys.argv) > 3 and (time.sleep(.5), p("shot", f"{sys.argv[3]}/{n}.png"))
    def see(x, *w):
        p("scroll", x, "500", "9000"); left = set(w)
        for _ in range(16):
            l = p("list"); left = {k for k in left if k not in l}
            if not left: return True
            p("scroll", x, "500", "-350"); time.sleep(.15)
        return False
    def press(x, w, *n): see(x, w); time.sleep(.3); p("click", w, *n); time.sleep(.8)
    def pick(x, *a): see(x, "كل دور لعضو طلب واحد"); time.sleep(.3); r = p("pick", *a); print("     ", r); time.sleep(.6); return "took" in r
    def open_(): p("click", "الفريق والحصص"); time.sleep(.6); see(page, "كم استهلك كل واحد"); r = p("click", "افتحه"); time.sleep(.6)
    p("click", "مشروع جديد"); time.sleep(.5); p("click", "خيارات البدء"); time.sleep(.5)
    ok("the start asks how much to put into it", lambda: see(page, "اقتصادي", "متوازن", "أعلى جودة"))
    press(page, "اقتصادي"); ok("what a saver leaves out is said", lambda: see(page, "رأي واحد قبل الخطة")); pic("start")
    open_(); ok("nothing is counted before the first request", lambda: seen("ما أُرسل شيء في هذه المدة")); pic("empty")
    ok("a budget of ten for the day", lambda: pick(page, "الطلبات", "10")); ok("is kept", lambda: '"asks":10' in " ".join(x[0] for x in q("select value from setting where key='settings'")).replace(" ", "")); pic("limits")
    a = begin("صفحة عروض رمضان"); ok("the plan waits", lambda: state(a) == "approve", 60)
    t = lambda: json.loads((q("select json_patch(data, json_object('status', status)) from task where room=? order by pos desc limit 1", a) or [("{}",)])[0][0])
    ok("what is left to do is told as not known, and whose usage is silent", lambda: see(side, "المدة غير معروفة")); pic("before")
    p("click", "اعتمد الخطة وابدؤوا"); ok("they stop at it and say why", lambda: state(a) == "paused" and seen("اكتملت ميزانية اليوم من الطلبات: 10 من 10"), 90); pic("stopped")
    used = lambda: sum(u["asks"] for x in q("select value from setting where key like 'used-%'") for u in json.loads(x[0]))
    ok("not one more was sent", lambda: (time.sleep(2), used() == 10)[1]); p("click", "أكمل"); time.sleep(1.5); ok("nor when he presses", lambda: used() == 10 and state(a) == "paused")
    open_(); ok("the page says it first", lambda: seen("اكتملت ميزانية اليوم من الطلبات: 10 من 10") and see(page, "10 طلبات", "حسب من كتب", "Claude", "صفحة عروض رمضان")); p("scroll", page, "500", "9000"); pic("full"); see(page, "الجودة مقابل"); pic("fit")
    ok("he raises it", lambda: pick(page, "الطلبات", "200")); ok("and they go on by themselves", lambda: state(a) in ("done", "attention"), 120); ok("all of it is counted", lambda: used() > 10)
    p("click", "صفحة عروض رمضان"); time.sleep(.8); p("click", "النتيجة"); time.sleep(.6); ok("the end says what it took", lambda: see(side, "كم استهلكوا في هذه المهمة")); press(side, "كم استهلكوا في هذه المهمة"); pic("end")
    p("click", "الخطة"); time.sleep(.5); press(side, "ميزانية المشروع"); ok("the project has its own", lambda: see(side, "المستهلك حتى الآن")); ok("and it is kept", lambda: pick(side, "الطلبات", "100") and '"asks":100' in q("select data from room where id=?", a)[0][0].replace(" ", "")); pic("project")
    again(); open_(); ok("it is all there after a restart", lambda: used() > 10 and see(page, "حسب من كتب", "صفحة عروض رمضان"))

def staff():
    """Specialists, a team, a meeting with its minutes, and answers compared without names. What he sets is kept after a restart."""
    page, side = "480", "180"; pic = lambda n: len(sys.argv) > 3 and (time.sleep(.5), p("shot", f"{sys.argv[3]}/{n}.png"))
    def top(x): [p("scroll", x, "500", "9000") for _ in range(3)]  # a long page finds its top by steps
    def see(x, *w):
        top(x); left = set(w)
        for _ in range(16):
            l = p("list"); left = {k for k in left if k not in l}
            if not left: return True
            p("scroll", x, "500", "-350"); time.sleep(.15)
        return False
    def press(x, w, *n): see(x, w); p("scroll", x, "500", "-120"); time.sleep(.3); r = p("click", w, *n); time.sleep(.8); return r
    def form(): see(side, "اعقد اجتماعاً"); p("scroll", side, "500", "-120"); time.sleep(.3); p("click", "افتحه"); time.sleep(.8)
    kept = lambda k: (json.loads((q("select value from setting where key='settings'") or [("{}",)])[0][0]) or {}).get(k) or []
    task = lambda id: json.loads((q("select json_patch(data, json_object('status', status)) from task where room=? order by pos desc limit 1", id) or [("{}",)])[0][0])
    p("click", "الفريق والحصص"); time.sleep(.6); ok("the way to them is in the team's page", lambda: see(page, "الموظفون والفرق")); press(page, "افتحهم")
    ok("there is nobody at first, and they are optional", lambda: seen("ما عندك موظفون بعد") and seen("اختياريون")); pic("empty")
    see(page, "فريق البرمجة"); pic("ready"); press(page, "أضفه"); ok("a ready team brings its people", lambda: len(kept("crews")) == 1 and len(kept("staff")) > 2); pic("staff")
    n = len(kept("staff")); press(page, "موظف جديد"); ok("one of his own is written", lambda: seen("بعقل") or see(page, "يشتغل بعقل")); press(page, "احفظه")
    ok("without a name he is told so", lambda: seen("اكتب اسم الموظف") and len(kept("staff")) == n); top(page); time.sleep(.4)
    p("write", "الاسم", "سارة"); p("write", "التخصص", "صفحات تشتغل على الجوال"); p("write", "الشخصية والأسلوب", "دقيقة، وتطلب دليلاً"); time.sleep(.4); pic("one")
    see(page, "وش يجيه"); p("scroll", page, "500", "-300"); time.sleep(.3); print("      kind:", p("click", "صفحات", "0")[:80]); time.sleep(.4); pic("one-2"); press(page, "احفظه")
    ok("and kept with her specialty", lambda: any(s["name"] == "سارة" and "pages" in (s.get("kinds") or []) for s in kept("staff"))); ok("she is in the list", lambda: see(page, "سارة"))
    a = begin("صفحة عروض رمضان"); ok("the plan waits", lambda: task(a).get("status") == "approve", 60)
    press(side, "الموظفون والقائد والجولات"); ok("the project says who may work in it", lambda: see(side, "سارة", "يقود الخطة", "جولات النقاش")); see(side, "سارة"); pic("project")
    see(side, "سارة"); p("click", "سارة"); time.sleep(.6); room = lambda: json.loads(q("select data from room where id=?", a)[0][0]); ok("she works here now", lambda: len(room().get("staff") or []) == 1)
    see(side, "جولات النقاش"); r = p("pick", "جولات النقاش", "1"); print("     ", r); time.sleep(.6); ok("the rounds he set are kept", lambda: room().get("talks") == 1)
    top(side); time.sleep(.4); see(side, "الخطة"); pic("assign")
    r = p("pick", "سارة"); print("      give:", r)
    form(); ok("a meeting is called from it", lambda: seen("وش موضوعه")); press(page, "ابدأ الاجتماع")
    ok("without a topic he is told so", lambda: seen("اكتب الموضوع أولاً")); top(page); time.sleep(.4); p("write", "وش موضوعه", "نفتح المتجر الآن أو نؤجل؟"); time.sleep(.4); pic("meet")
    b = begin("صفحة لمقهى النخلة"); ok("another project for the talk", lambda: task(b).get("status") == "approve", 60); p("click", "ألغِ") if seen("ألغِ الطلب") else None
    p("click", "اعتمد الخطة وابدؤوا"); ok("its work ends", lambda: task(b).get("status") in ("done", "attention"), 90)
    p("click", "النتيجة"); time.sleep(.6); ok("he may say how it was", lambda: see(side, "كيف كانت؟")); p("click", "مو زينة"); time.sleep(.6); ok("and it is kept", lambda: task(b).get("liked") is False)
    p("click", "الخطة"); time.sleep(.5); form(); p("write", "وش موضوعه", "نفتح المتجر الآن أو نؤجل؟"); press(page, "ابدأ الاجتماع")
    ok("they meet", lambda: (task(b).get("meet") or {}).get("lines"), 40); time.sleep(.5); pic("meeting"); ok("the table shows who came", lambda: see(side, "الجولة"))
    ok("and it ends by itself with minutes", lambda: task(b).get("status") == "done" and (task(b)["meet"].get("minutes") or {}).get("decided"), 90); ok("in no more than its rounds", lambda: max(x["round"] for x in task(b)["meet"]["lines"]) <= 2)
    ok("decision, proof, difference and risk are told", lambda: see(side, "القرار", "الدليل", "الخلاف", "المخاطر")); top(side); pic("minutes")
    form(); p("click", "إجابات مستقلة"); time.sleep(.5); p("write", "السؤال", "وش اسم المقهى الأنسب؟"); time.sleep(.3); pic("rival"); press(page, "اسألهم")
    ok("the answers wait for him", lambda: task(b).get("status") == "approve", 60); time.sleep(.6)
    ok("without their names", lambda: see(side, "الإجابة أ", "الإجابة ب", "اكشف الأسماء")); top(side); time.sleep(.4); l = p("list"); ok("no answer tells whose it is", lambda: "الإجابة أ" in l and task(b)["meet"].get("shown") is not True); pic("compare")
    press(side, "هذه الأفضل", "0"); ok("he chooses one", lambda: task(b).get("status") == "done" and task(b)["meet"].get("pick") is not None); ok("then the names show", lambda: see(side, "اختيارك")); top(side); pic("chosen")
    form(); p("click", "إجابات مستقلة"); time.sleep(.5); p("write", "السؤال", "وش اسم المقهى الأنسب؟"); press(page, "اسألهم")
    ok("again", lambda: task(b).get("status") == "approve", 60); time.sleep(.6); press(side, "ادمجوها في وحدة"); ok("they make one of them", lambda: task(b).get("status") == "done" and task(b)["meet"].get("merge"), 60)
    p("click", "المحضر"); time.sleep(.6); ok("the minutes page keeps the meeting", lambda: see(side, "الاجتماعات", "نفتح المتجر الآن")); pic("kept")
    p("click", "الفريق والحصص"); time.sleep(.6); see(page, "الموظفون والفرق"); press(page, "افتحهم"); press(page, "كيف كان شغلهم"); ok("their record is by model and kind", lambda: see(page, "انقبلت من أول مراجعة", "تقييمك")); pic("marks")
    again(); ok("all of it is there after a restart", lambda: len(kept("staff")) == n + 1 and task(b)["meet"].get("merge") and room().get("talks") == 1)

def work_map():
    """The map of a task: who has what and what waits for what, one given to somebody else, and the record played again after a restart."""
    page, side = "480", "180"; pic = lambda n: len(sys.argv) > 3 and (time.sleep(.5), p("shot", f"{sys.argv[3]}/{n}.png"))
    def top(x): [p("scroll", x, "500", "9000") for _ in range(3)]
    def see(x, *w):
        top(x); left = set(w)
        for _ in range(16):
            l = p("list"); left = {k for k in left if k not in l}
            if not left: return True
            p("scroll", x, "500", "-350"); time.sleep(.15)
        return False
    def press(x, w, *n): see(x, w); p("scroll", x, "500", "-120"); time.sleep(.3); r = p("click", w, *n); time.sleep(.8); return r
    goals = lambda: [json.loads(x[0]) for x in q("select json_patch(data, json_object('status', status)) from goal where room=? order by pos", a)]
    a = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة"); ok("the plan waits", lambda: state(a) == "approve", 60)
    press(side, "شوفها خريطة"); ok("the map opens from the plan", lambda: seen("النقاش والخطة") and seen("التدقيق والتسليم")); pic("plan")
    g = next(x for x in goals() if x.get("type") != "image" and x["status"] == "todo"); p("click", g["title"]); time.sleep(.6); ok("a piece says what waits for it", lambda: see(page, "ما تبدأ قبلها")); pic("piece")
    other = next(n for n in ("Gemini", "ChatGPT", "Claude") if n.lower() != g["member"]); p("scroll", page, "500", "-200"); time.sleep(.4); r = p("click", other); time.sleep(.6)
    ok("it is given to another", lambda: next(x for x in goals() if x["id"] == g["id"])["member"] == other.lower())
    ok("the map in words is there too", lambda: see(page, "الخريطة بالكلمات", "وش صار، بالوقت"))
    p("click", "ابي صفحة لمقهى النخلة", "0"); time.sleep(.6); open_newest("صفحة لمقهى"); time.sleep(.6); members(**{m: {"ms": 5000} for m in ("claude", "chatgpt", "gemini")}); p("click", "اعتمد الخطة وابدؤوا"); time.sleep(1.5); press(side, "شوفها خريطة"); time.sleep(1); pic("work")
    ok("somebody is at it on the map", lambda: seen("ينكتب الآن") or seen("يُراجع الآن"), 20); ok("the members say what they are at", lambda: see(page, "الأعضاء")); members()
    top(page); ok("and it ends there", lambda: state(a) in ("done", "attention"), 90); time.sleep(1); pic("end"); ok("every piece is done", lambda: all(x["status"] == "done" for x in goals()) or state(a) == "attention")
    p("click", "أعد عرضها"); ok("the record is played", lambda: seen("وقّف")); time.sleep(5); pic("play"); p("click", "وقّف"); time.sleep(.5); ok("and stops where he stops it", lambda: seen("اللي بعد")); first = p("list"); time.sleep(2); ok("it stays there", lambda: [x for x in p("list").splitlines() if " من " in x][:1] == [x for x in first.splitlines() if " من " in x][:1])
    p("click", "نهايتها"); time.sleep(.5); press(page, "وش صار، بالوقت"); ok("every step has its time", lambda: see(page, "بدأ العمل")); pic("record")
    again(); open_newest("صفحة لمقهى"); time.sleep(1); press(side, "شوفها خريطة"); ok("after a restart it is the same map", lambda: seen("النقاش والخطة") and seen(g["title"][:20])); press(page, "الخريطة بالكلمات"); pic("words")

def ways():
    """His own keys, all the commands, notices, learning, the simple view, the plan in its own window, and all of it there after a restart."""
    from look import call
    page, side = "480", "180"; pic = lambda n: len(sys.argv) > 3 and (time.sleep(.5), p("shot", f"{sys.argv[3]}/{n}.png"))
    his = lambda k: json.load(open(f".test-data/{sys.argv[1]}/window.json", encoding="utf8")).get(k)
    windows = lambda: json.loads(call("list_windows", {}))["windowHandles"]
    def chord(h, k): p("chord", h, k); time.sleep(.5)
    def order(words): chord("ctrl+shift", "P"); p("write", "وش تبي تسوي", words); time.sleep(.3); p("key", "\n"); time.sleep(.7)
    chord("ctrl+shift", "؛"); ok("all the commands open, with the Arabic keyboard too", lambda: seen("الخطة في نافذة مستقلة")); ok("what needs a project is not there without one", lambda: not seen("ابحث في المحادثة")); pic("commands"); p("key", "\x1b"); time.sleep(.4)
    p("click", "الإعدادات"); time.sleep(.5); p("click", "الاختصارات"); time.sleep(.5); p("menu", "4", "غيّره"); time.sleep(.5); ok("it asks for the new key", lambda: seen("اضغط الاختصار الجديد"))
    chord("ctrl", "k"); ok("a key that is taken is refused, and by whom", lambda: seen("مستخدم لـ")); pic("taken"); chord("ctrl", "c"); ok("and what belongs to writing", lambda: seen("محجوز"))
    chord("ctrl+shift", "B"); ok("another is kept", lambda: (his("keys") or {}).get("side") == "Ctrl Shift B"); pic("keys")
    p("click", "المظهر"); time.sleep(.4); p("scroll", page, "500", "-120"); p("click", "Tahoma"); ok("another font", lambda: his("font") == "tahoma"); pic("font"); p("click", "Segoe UI"); time.sleep(.3)
    p("click", "عام"); time.sleep(.4); p("click", "آخر مكان كنت فيه"); ok("he begins where he was", lambda: his("begin") == "last"); p("click", "رجوع"); time.sleep(.5)
    wide = lambda: seen("كل المشاريع") or seen("الفريق والحصص"); ok("the list is in sight", wide); chord("ctrl", "b"); ok("the old key does nothing", wide); chord("ctrl+shift", "B"); ok("the new one does it", lambda: not seen("الفريق والحصص")); chord("ctrl+shift", "B")
    b = begin("صفحة عروض رمضان"); ok("another project waits for him", lambda: state(b) == "approve", 60); time.sleep(.6); p("click", "اعتمد الخطة وابدؤوا"); time.sleep(.4); p("click", "الذاكرة"); ok("it ends while he looks elsewhere", lambda: state(b) in ("done", "attention"), 90); ok("a notice says so, and is counted", lambda: seen("الإشعارات، ")); pic("bell")
    chord("ctrl+shift", "N"); ok("the notices tell which project", lambda: seen("افتحه") and "'جديد'" in p("list")); pic("news"); p("click", "الذاكرة"); time.sleep(.5); ok("read once they are not new", lambda: not seen("الإشعارات، "))
    a = begin("صفحة لمقهى النخلة"); ok("it waits for him", lambda: state(a) == "approve", 60); time.sleep(.6)
    order("مبسط"); ok("a command does it", lambda: his("simple") is True); p("click", "صفحة لمقهى النخلة"); open_newest("صفحة لمقهى"); time.sleep(.8)
    for _ in range(12): p("scroll", side, "500", "-500")
    ok("the simple view says that some is hidden", lambda: seen("أظهر كل شيء")); ok("and hides it", lambda: not seen("الموظفون والقائد")); pic("simple"); ok("what waits for him stays", lambda: seen("اعتمد الخطة وابدؤوا")); p("click", "أظهر كل شيء"); ok("everything is back", lambda: his("simple") is False)
    chord("ctrl+shift", "O"); ok("the plan has its own window", lambda: len(windows()) == 2); time.sleep(1); len(sys.argv) > 3 and call("take_screenshot", {"windowHandle": windows()[1]}, f"{sys.argv[3]}/apart.png"); pic("beside")
    p("right", "صفحة عروض رمضان"); time.sleep(.5); [p("key", x) for x in ("\uf729", *["\uf701"] * 4, "\n")]; time.sleep(1); ok("the second window stays with another project", lambda: his("apart-room") == b and seen("اعتمد الخطة وابدؤوا")); len(sys.argv) > 3 and call("take_screenshot", {"windowHandle": windows()[1]}, f"{sys.argv[3]}/apart-other.png")
    order("تعلّم"); ok("there is something to learn", lambda: seen("جرّبت 0 من 8")); p("click", "جرّبها", "3"); ok("a lesson opens the real thing", lambda: seen("الموظفون")); ok("and is counted", lambda: his("learned") == ["staff"]); p("click", "صفحة لمقهى النخلة"); open_newest("صفحة لمقهى"); time.sleep(1.5)
    again(); time.sleep(1.5); ok("after a restart he is where he was", lambda: seen("اعتمد الخطة وابدؤوا")); ok("with both windows", lambda: len(windows()) == 2); ok("and his keys and font", lambda: his("keys")["side"] == "Ctrl Shift B" and his("font") == "segoe"); pic("again")
    chord("ctrl+shift", "O"); ok("the second one closes with the same key", lambda: his("apart") is False)

def code():
    """The editor on a project of its own: open, write, undo, save, find, replace, run a test, stop at a line, compare, keep in Git, a file changed from outside, and everything there again after the window was ended at once. On the data of code-sample.py."""
    pic = lambda n: len(sys.argv) > 3 and (time.sleep(.6), p("shot", f"{sys.argv[3]}/{n}.png"))
    root = next(x.parent for x in (at / "rooms").glob("*/output/.git")); read = lambda f: (root / f).read_text(encoding="utf8")
    git = lambda *a: subprocess.run(["git", *a], cwd=root, capture_output=True, text=True, encoding="utf8").stdout
    F = lambda n: chr(0xf703 + n); up, down, home, end, esc = "\uf700", "\uf701", "\uf729", "\uf72b", "\x1b"
    def keys(*l):
        for k in l: p("chord", *k.split(" ", 1)) if k.split(" ")[0].split("+")[0] in ("ctrl", "alt", "shift") and " " in k else p("key", k); time.sleep(.12)
        time.sleep(.3)
    def ask(what, words): time.sleep(.3); p("write", what, words); time.sleep(.5); p("key", "\n"); time.sleep(.7)
    def file(name): keys("ctrl p"); ask("اسم الملف، أو جزء منه", name)
    def line(n): keys("ctrl g"); ask("رقم السطر", str(n))
    now = lambda: next((x.split("'", 2)[2] for x in p("list").splitlines() if x.startswith("TextInput    ") and ("'src/" in x or "'test/" in x or "'data" in x or "'اق" in x or "'new" in x)), "")

    p("click", "متجر تمور النخلة"); time.sleep(1); p("click", "المحرر"); ok("the editor opens beside the council", lambda: seen("data.json"))
    file("cart"); ok("a file opens by a part of its name", lambda: seen("أغلق cart.js")); first_was = read("src/cart.js")
    line(9); keys(end, "\n", "x", "(", "ن"); ok("what is written is on its line, and closes itself", lambda: "x(ن)" in now()); ok("the file on the disk waits for his save", lambda: read("src/cart.js") == first_was and seen("1 ما انحفظ")); pic("written")
    keys(esc, *["ctrl z"] * 6); ok("undo leads back to the beginning", lambda: not seen("ما انحفظ")); keys("ctrl s")
    line(16); keys("ctrl+shift " + chr(0xf703)); keys("ctrl d"); keys("k"); ok("two places are written at once", lambda: seen("مؤشر") or seen("ما انحفظ")); keys("ctrl z", "ctrl z", "ctrl z", esc)
    line(7); keys("ctrl /", "ctrl s"); ok("a line becomes a remark and is saved", lambda: "// let sum" in read("src/cart.js")); keys("ctrl /", "ctrl s"); ok("and is a line again", lambda: read("src/cart.js") == first_was)
    keys("ctrl h"); p("write", "ابحث في هذا الملف", "sum"); time.sleep(.4); p("write", "استبدل بـ", "all_of"); time.sleep(.4); ok("what is found is counted", lambda: seen("من 3") or seen("نتيجة") or seen("نتائج")); pic("find"); p("click", "الكل", "0") if not seen("استبدل الكل") else p("click", "استبدل الكل"); time.sleep(.4); keys(esc, "ctrl s")
    ok("all in the file are replaced", lambda: read("src/cart.js").count("all_of") >= 3); keys("ctrl z", "ctrl s"); ok("with one step back", lambda: read("src/cart.js") == first_was)

    keys("ctrl+shift F"); p("write", "ابحث في المشروع", "DELIVERY"); p("write", "استبدل بـ", "SHIPPING"); time.sleep(1); ok("the change is shown before it is made", lambda: seen("const SHIPPING = 25")); ok("and nothing is changed by looking", lambda: not git("status", "-s")); pic("replace")
    p("click", "فرّق بين الحروف"); time.sleep(.8); p("click", "استبدل سطرين"); time.sleep(.6); ok("he is asked", lambda: seen("أستبدل سطرين")); p("click", "استبدل", "0"); ok("it is replaced in the files", lambda: "SHIPPING" in read("src/cart.js")); p("click", "تراجع عن آخر استبدال"); ok("and put back", lambda: read("src/cart.js") == first_was)

    p("click", "شغّل أو اختبر"); time.sleep(.6); p("click", "npm test"); time.sleep(.5); ok("a program begins only after his yes", lambda: seen("أشغّل هذا في المشروع")); p("click", "شغّله"); ok("the project's own test runs", lambda: "pass 2" in p("value", "المخرجات"), 20); pic("tested")
    p("click", "شغّل أو اختبر"); time.sleep(.6); p("click", "npm test"); ok("the same is not asked twice", lambda: not seen("أشغّل هذا في المشروع")); time.sleep(1.5)
    keys("ctrl `"); ok("a terminal opens in the project", lambda: "PS " in p("value", "الطرفية"), 12); [p("key", c) for c in "node -p 6*7"]; p("key", "\n"); ok("and answers him", lambda: "42" in p("value", "الطرفية").split()); pic("terminal"); keys("ctrl j")

    file("main"); line(7); keys(F(9), F(5)); time.sleep(.5); p("click", "شغّله"); ok("a run stops at the mark", lambda: seen("واقف عند السطر 7"), 15); keys(F(11), F(10)); ok("goes on by lines, and says what is held", lambda: seen("base, 170"), 6); pic("stopped")
    p("enter", "قيمة، أو عبارة", "items.length + 1"); time.sleep(.8); keys("shift " + F(5)); ok("and ends", lambda: seen("انتهى"), 6); keys("ctrl j")

    file("cart"); line(3); keys(end, " ", "/", "/", " ", "ن", "ع", "م", "ctrl s"); keys("ctrl+shift G"); ok("what changed is listed", lambda: seen("src/cart.js, معدّل")); p("click", "src/cart.js, معدّل"); ok("and compared", lambda: seen("cart.js ↔ Git")); pic("compared")
    p("write", "وش سويت؟", "ملاحظة على التوصيل"); time.sleep(.4); p("click", "احفظ 1"); ok("it is kept in Git with his words", lambda: "ملاحظة على التوصيل" in git("log", "-1", "--format=%s")); ok("on this computer only", lambda: not git("remote"))
    p("click", "main", "0"); time.sleep(.8); p("click", "فرع جديد"); ask("اسم الفرع", "try-1"); ok("a new branch", lambda: "try-1" in git("branch", "--show-current"))

    file("cart"); keys("ctrl " + end, "/", "/", "س"); (root / "src/cart.js").write_text(read("src/cart.js").replace("0.15", "0.16"), encoding="utf8", newline="\n"); ok("a change from outside is said, his own stays", lambda: seen("تغيّر برا بطريق") and seen("ما انحفظ"), 6); pic("outside")
    p("click", "خلّ حقي"); time.sleep(.5); keys("ctrl s"); ok("his is kept", lambda: "0.15" in read("src/cart.js") and "//س" in read("src/cart.js")); ok("and a copy of the other", lambda: any("0.16" in x.read_text(encoding="utf8") for x in (at / "code").glob("*/kept/**/cart.js")))

    p("click", "الملفات", "0"); time.sleep(.4); p("click", "ملف جديد"); ask("اسم الملف الجديد", "new/خطة العمل.md"); ok("a new file in a new folder", lambda: (root / "new/خطة العمل.md").exists()); keys("#", " ", "أ", "ب"); time.sleep(1.8)
    file("data"); ok("a large file opens", lambda: seen("أغلق data.json"), 8); t = time.time(); keys("ctrl " + end); ok("down to its end", lambda: seen("سطر 270002"), 4); pic("large")
    keys("ctrl \\"); ok("two beside each other", lambda: p("list").count("أغلق data.json") >= 2); pic("two"); room_code = next((at / "code").glob("*/session.json"))
    id = q("select id from room")[0][0]; time.sleep(1.5); again(); time.sleep(1); p("click", "متجر تمور النخلة"); time.sleep(1); p("click", "المحرر"); time.sleep(1.5); ok("after the window was ended at once: the same files", lambda: p("list").count("أغلق data.json") >= 2 and seen("خطة العمل.md")); ok("and what was not saved", lambda: seen("1 ما انحفظ")); pic("again")
    p("click", "المجلس", "0") if not seen("المحرر") else None; keys("alt 6"); ok("the studio is the next one", lambda: not seen("أغلق data.json")); keys("alt 6"); ok("the council is one more key away", lambda: seen("اكتب تعديلاً")); keys("alt 6"); ok("and the editor again", lambda: seen("أغلق data.json"))

def aide():
    """The assistant beside the code: from chosen lines to a question, changes in several files taken and refused one by one while he writes in the same file, an error asked about, more than one way out, a model of his own that stops answering, and the next words while he writes. On the data of code-sample.py."""
    pic = lambda n: len(sys.argv) > 3 and (time.sleep(.6), p("shot", f"{sys.argv[3]}/{n}.png"))
    root = next(x.parent for x in (at / "rooms").glob("*/output/.git")); read = lambda f: (root / f).read_text(encoding="utf8"); end, down, F = "\uf72b", "\uf701", lambda n: chr(0xf703 + n)
    id = lambda: q("select id from room")[0][0]; said = lambda: [json.loads(r[0]) for r in q("select data from message where room=? order by pos", id())]
    sent = lambda: sorted((at / "rooms" / id() / "code").glob("*.txt"), key=lambda f: f.stat().st_mtime)[-1].read_text(encoding="utf8")
    def keys(*l):
        for k in l: p("chord", *k.split(" ", 1)) if k.split(" ")[0].split("+")[0] in ("ctrl", "alt", "shift") and " " in k else p("key", k); time.sleep(.12)
        time.sleep(.3)
    def pick(words): time.sleep(.4); p("write", box, words); time.sleep(.4); p("key", "\n"); time.sleep(.8)
    def file(name): keys("ctrl p"); p("write", "اسم الملف، أو جزء منه", name); time.sleep(.6); p("key", "\n"); time.sleep(.8)
    def line(n, more=0): keys("ctrl g"); p("write", "رقم السطر", str(n)); time.sleep(.3); p("key", "\n"); time.sleep(.5); keys(*["shift " + down] * more, "shift " + end)
    def ask(words): p("write", "اسأل المساعد", words); time.sleep(.3); p("key", "\n")
    def mode(name): p("click", "كيف يرد"); time.sleep(.5); p("click", name, "0"); time.sleep(.6)
    def mark(w, n="0"): time.sleep(.3); r = p("click", w, n); time.sleep(.9); return r
    box = "وش تبي منه؟"

    p("click", "متجر تمور النخلة"); time.sleep(1); p("click", "المحرر"); time.sleep(1); file("cart.js"); first_was = read("src/cart.js"); test_was = read("test/cart.test.js")
    line(16); keys("ctrl i"); ok("one key asks what he wants with the chosen lines", lambda: seen("اسأل عنه بكلامي") and seen("cart.js:16")); pic("menu"); pick("اسأل عنه")
    ok("the assistant opens with the lines beside the box", lambda: seen("شيل cart.js · 16 من السؤال") and seen("يقرأ فقط")); had = len(said()); ask("ليش 200؟"); ok("he answers in the project's own talk", lambda: len(said()) == had + 2, 20); pic("answered")
    ok("the lines went with it, each by its number", lambda: "16| " in sent() and "حدّد صاحب المشروع" in sent()); ok("nothing is changed by asking", lambda: read("src/cart.js") == first_was); time.sleep(.6); pic("asked")
    mark("cart.js:3"); ok("a place he names is one press away", lambda: seen("سطر 3،"))

    mode("عدّل"); ok("the box says what this way may do", lambda: seen("ما ينكتب شيء لين تقبله")); ask("أعط الحد اسماً وحدّث الاختبار"); ok("changes come back in parts", lambda: seen("اقبل الكل"), 20); ok("and nothing is written yet", lambda: read("src/cart.js") == first_was and read("test/cart.test.js") == test_was); pic("offered")
    file("cart.js"); line(16); keys("ctrl i"); keys("\x1b"); line(16); keys(end, " ", "/", "/", "ل", "ي")  # his own words in the line the second part is for
    ok("he writes on meanwhile", lambda: seen("1 ما انحفظ")); mark("تعريف الحد باسمه"); ok("a part is seen among its lines", lambda: seen("جزء 1 من 4") and seen("اقتراح: cart.js")); pic("see")
    mark("اقبل"); ok("taken, and the next one comes", lambda: seen("تغيّرت بعد سؤالك")); pic("clash"); mark("التالي"); ok("his own line stands as he wrote it", lambda: "//لي" not in read("src/cart.js")); ok("the next is of another file", lambda: seen("جزء 3 من 4")); mark("ارفض")
    ok("refused, that file is as it was", lambda: read("test/cart.test.js") == test_was and seen("جزء 4 من 4")); mark("اقبل"); ok("a new file is made", lambda: "مجاني فوق 200" in read("docs/delivery.md")); time.sleep(.8)
    done = lambda: [m for m in said() if (m.get("code") or {}).get("done")][-1]["code"]["done"]; ok("what became of each is kept", lambda: done() == {"0": "yes", "2": "no", "3": "yes"} or print("     ", done()))
    file("cart.js"); keys("ctrl s"); t = lambda: read("src/cart.js"); ok("his words and the taken part are in the file together", lambda: "FREE_FROM = 200" in t() and "base > 200 ? 0 : DELIVERY; //لي" in t()); time.sleep(.5); pic("decided")

    keys("ctrl `"); ok("a terminal opens", lambda: "PS " in p("value", "الطرفية"), 12); [p("key", c) for c in "node nope.js"]; p("key", "\n"); ok("something goes wrong in it", lambda: "MODULE_NOT_FOUND" in p("value", "الطرفية") or "Cannot find" in p("value", "الطرفية"), 8)
    [p("key", c) for c in "echo token=ghp_Z9y8X7w6V5u4T3s2R1q0P9o8N7m6L5k4J3h2"]; p("key", "\n"); time.sleep(1); mark("اسأل المساعد عنه"); ok("what was written goes with the question, its secrets hidden", lambda: seen("آخر مخرجات · انخفى سر")); pic("error")
    keys("\n"); ok("and is not in what was sent", lambda: "nope.js" in sent() and "ghp_Z9y8" not in sent(), 20); ok("two ways out come", lambda: seen("حلّين، خذ واحداً"), 20); time.sleep(.5); pic("ways"); mark("خذ هذا الحل"); ok("one is taken and the other let go", lambda: "Number(item.price)" in read("src/main.js") and sorted(done().values()) == ["no", "yes"]); keys("ctrl j")

    file("cart.js"); keys("ctrl i"); pick("مكرر"); ok("repeated code is looked for on this computer", lambda: seen("مكتوب مرتين")); keys("\x1b"); n = len(said()); keys("ctrl i"); pick("المجلس كله"); ok("the council answers, then each other", lambda: len(said()) >= n + 5, 40); pic("council")

    import socket; x = socket.socket(); x.bind(("127.0.0.1", 0)); port = x.getsockname()[1]; x.close(); run = subprocess.Popen(["node", str(pathlib.Path("scripts/model-service.mjs").resolve()), str(port)], cwd=at); time.sleep(1)
    try:
        p("click", "الفريق والحصص"); time.sleep(.6)
        def press(w, *n): 
            p("scroll", "480", "500", "9000")
            for _ in range(16):
                if w in p("list"): break
                p("scroll", "480", "500", "-350"); time.sleep(.15)
            time.sleep(.3); p("click", w, *n); time.sleep(.8)
        press("افتحها"); press("أضف نموذجاً"); p("write", "العنوان", f"http://127.0.0.1:{port}"); press("اتصل واعرض نماذجه"); press("أضفه"); time.sleep(.5)
        p("click", "متجر تمور النخلة"); time.sleep(.8); p("click", "المحرر"); time.sleep(1); file("cart.js"); keys("ctrl+alt I"); mode("اسأل"); p("click", "مين يرد"); time.sleep(.6); pic("who"); p("click", "qwen-coder:7b"); time.sleep(.6); n = len(said())
        ask("وش هذا؟"); ok("a model of his own answers", lambda: len(said()) == n + 2 and (said()[-1].get("work") or {}).get("via"), 20)
        keys("ctrl i"); pick("الإكمال"); ok("the next words are off until he chooses who writes them", lambda: seen("مقفل") and not seen("إكمال: qwen")); pic("next"); p("click", "qwen-coder:7b", "0"); ok("the bottom line says who", lambda: seen("إكمال: qwen-coder:7b"))
        line(11); keys(end, "\n", " ", "r"); time.sleep(1.6); pic("ghost"); was = p("value", "src/cart.js"); keys("\t"); ok("Tab takes the next words", lambda: "return sum + 1;" in p("value", "src/cart.js")); keys("ctrl z", "ctrl z", "ctrl z", "ctrl z", "ctrl s")
        run.kill(); run.wait(); time.sleep(.5); keys("ctrl+alt I"); n = len(said()); ask("وهذا؟"); ok("when it stops, the question goes to nobody else, and he is told", lambda: "ما راح لغيره" in said()[-1]["text"] and len(said()) == n + 2, 25); ok("with the ways on", lambda: seen("جرّبه ثاني") and seen("اسأل غيره")); pic("lost")
        mark("اسأل غيره"); p("click", "Claude", "0"); ok("another is asked only when he says so", lambda: len(said()) == n + 3 and said()[-1]["from"] == "claude", 20)
    finally: run.kill()
    n = said(); time.sleep(1); again(); time.sleep(1); p("click", "متجر تمور النخلة"); time.sleep(1); up = lambda w: any(seen(w) or p("scroll", "480", "400", "350") and False for _ in range(60)); ok("the council's talk has all of it", lambda: said() == n and up("في 3 ملفات"), 1); p("click", "المحرر"); time.sleep(1); ok("and the assistant is where he left it", lambda: seen("اسأل المساعد")); pic("again")

def studio():
    """The studio on the made-up shop of studio-sample.py: a thing is pressed, dragged and drawn around, the notes become one task, the page follows, it is compared on three screens and gone back from, its colours, its check, a version, a plan, and all of it is there after the app is opened again."""
    pic = lambda n: len(sys.argv) > 3 and (time.sleep(.7), p("shot", f"{sys.argv[3]}/{n}.png"))
    id = q("select id from room limit 1")[0][0]; root = at / "rooms" / id / "output"; css = lambda: (root / "style.css").read_text(encoding="utf8"); first = css()
    board = lambda: json.loads((at / "rooms" / id / "easel" / "board.json").read_text(encoding="utf8")); page = "كمبيوتر · 1366"
    def press(w, *n): time.sleep(.3); r = p("click", w, *n); time.sleep(.7); return r
    def size(w): p("pick", "الشاشة", w); time.sleep(1)
    def there(w):
        for _ in range(12):
            if seen(w): return True
            p("scroll", "780", "400", "-300"); time.sleep(.15)
        return seen(w)
    p("click", "متجر تمور النخلة"); time.sleep(.8); press("الاستوديو"); ok("the page is seen, and said to be live", lambda: seen(page) and seen("حية: تتحدث مع كل حفظ"), 25); pic("live")
    p("on", "545", "234"); ok("a press says what is under it", lambda: seen("زر «اطلب الآن»") and seen("button.buy")); p("write", "وش تبي هنا؟", "كبّر الزر وخلّه أخضر"); pic("pick"); press("أضف الملاحظة"); ok("the note is kept with its place", lambda: board()["notes"][0]["place"]["tag"] == "button.buy")
    press("انقل"); p("pull", "490", "345", "310", "185"); ok("a thing is dragged to where another is", lambda: seen("كلمة عنه إذا حبيت")); pic("move"); press("أضف الملاحظة"); ok("and that is a note by itself", lambda: board()["notes"][1]["kind"] == "move")
    press("ارسم"); p("pull", "View::main", "420", "200"); ok("he draws on it", lambda: seen("وش تبي هنا؟")); pic("draw"); p("write", "وش تبي هنا؟", "قرّب البطاقات من بعضها"); press("أضف الملاحظة"); ok("what he drew is kept as a line", lambda: len(board()["notes"][2]["line"][0]) > 2)
    press("علّق"); p("on", "545", "234"); ok("a point is one too", lambda: seen("هذي النقطة")); press("ألغ"); pic("notes")
    press("نفّذوا 3 ملاحظات"); ok("they go as one task, with how it was", lambda: len(q("select id from task where room=?", id)) == 1 and len(board()["versions"]) == 1 and len(board()["versions"][0]["shots"]) == 3, 40)
    t = json.loads(q("select data from task where room=?", id)[0][0]); ok("with a picture that has their numbers", lambda: (at / "rooms" / id / t["image"]).stat().st_size > 5000 and "3. قرّب" in t["text"])
    ok("the work ends", lambda: state(id) == "done", 90); ok("the file changed", lambda: "#2e6b4a" in css()); ok("the notes say so", lambda: seen("تمت"), 20); pic("done")
    press("قارن بالوضع السابق"); ok("before and after are told apart by their numbers", lambda: seen("مقارنة بالآن") and "منها" in p("list"), 20); size("الكل"); ok("on three screens", lambda: seen("جوال · 390") and seen("تابلت · 768") and p("list").count("% منها") >= 3, 40); pic("compare"); press("جنب"); pic("beside"); press("فوق"); pic("over"); press("أنه المقارنة")
    size("جوال"); press("الفحص"); ok("a check finds what is wrong", lambda: seen("صورة بلا وصف") and seen("صغير على الإصبع"), 20); pic("check"); press("صورة بلا وصف"); press("حوّلها كلها ملاحظات"); ok("which become notes", lambda: sum(n["kind"] == "fix" for n in board()["notes"]) == 2)
    press("الهوية"); ok("the colours of its files are there", lambda: seen("--brown") and seen("#2e6b4a")); press("--brown"); p("write", "قيمته الجديدة", "ليس لوناً"); press("غيّره في كل مكان"); ok("what is no colour is refused", lambda: "--brown: #6b4a2b" in css() and seen("اكتب اللون")); p("write", "قيمته الجديدة", "#5a3d8a"); press("غيّره في كل مكان"); ok("another value goes in the file", lambda: "--brown: #5a3d8a" in css()); time.sleep(2.5); pic("colour")
    there("اكتبها ملف Design Tokens"); press("اكتبها ملف Design Tokens"); ok("its colours are written as tokens", lambda: json.loads((root / "design/tokens.json").read_text(encoding="utf8"))); ok("Figma is said not to be there", lambda: there("غير موصول")); pic("figma")
    press("النسخ"); p("write", "اسم للوضع الحالي", "بنفسجي"); press("احفظ الوضع الحالي"); ok("a version is kept by its name", lambda: board()["versions"][-1]["name"] == "بنفسجي", 30); p("menu", "0", "اعتمدها"); ok("and approved", lambda: board()["versions"][-1]["steps"][-1]["what"] == "approved"); pic("versions")
    p("menu", "1", "شف صورها"); ok("an old picture says it is one", lambda: seen("لقطة محفوظة")); pic("kept"); press("ارجع للصفحة الحية"); press("ارجع لها", "1"); ok("he is asked before going back", lambda: seen("لا، ارجع")); pic("ask"); p("click", "ارجع لها", "-1"); ok("the files are as they were", lambda: css() == first, 10); time.sleep(2.5); pic("back")
    press("الخط الزمني") if seen("الخط الزمني") else None
    press("مخطط أولي"); p("pull", "Plan::hint", "560", "400"); ok("a box is drawn", lambda: len(board()["plan"]) == 1); p("write", "وش فيه", "عروض الشتاء"); press("اكتبه"); press("أضف صندوقاً"); ok("and one is added without the mouse", lambda: len(board()["plan"]) == 2 and board()["plan"][0]["text"] == "عروض الشتاء"); pic("plan")
    n = len(q("select id from task")); press("ابنوا عليه"); ok("they are asked to build on it", lambda: len(q("select id from task")) == n + 1, 30)
    ok("that ends too", lambda: all(r[0] in ("done", "attention") for r in q("select status from task where room=?", id)), 90)
    time.sleep(1); again(); time.sleep(1); p("click", "متجر تمور النخلة"); time.sleep(.8); press("الاستوديو"); ok("after it is opened again his notes are there", lambda: seen("نفّذوا الملاحظتين"), 20); press("النسخ"); ok("and the versions", lambda: seen("بنفسجي") and "معتمدة" in p("list")); pic("again")

def hub():
    """An add-on is pasted in, looked at, tried and installed without its write permission; a member asks for it, is stopped, is allowed; a new version, the old one again, off, and all of it after a restart. Then an MCP server tool by tool, one project left out, and a workflow begun. On the data of long-talk.py."""
    pic = lambda n: len(sys.argv) > 3 and (time.sleep(.7), p("shot", f"{sys.argv[3]}/{n}.png")); box = "اكتب تعديلاً، أو اسألهم"; store = "متجر تمور النخلة"
    id = q("select id from room limit 1")[0][0]; root = at / "rooms" / id / "output"; root.mkdir(parents=True, exist_ok=True); (root / "menu.md").write_text("سكري القصيم بخمسة وأربعين. عجوة المدينة بثمانين!\n", encoding="utf8")
    src = pathlib.Path("sdk/examples/word-counter"); about = json.loads((src / "addon.json").read_text(encoding="utf8")); about.pop("main"); about["code"] = (src / "main.js").read_text(encoding="utf8")
    def press(w, *n): time.sleep(.3); r = p("click", w, *n); time.sleep(.8); return r
    def there(w):
        for _ in range(10):
            if seen(w): return True
            p("scroll", "480", "500", "-250"); time.sleep(.2)
        return seen(w)
    def tools(): press("المهارات"); press("الأدوات")
    def paste(v, **more): tools(); press("أضف إضافة"); seen("محتواها") and press("أو الصق محتواها") if not seen("اقرأها") else None; p("write", "محتوى الملف", json.dumps({**about, "version": v, **more}, ensure_ascii=False)); press("اقرأها")
    def said(): return [json.loads(r[0]) for r in q("select data from message where room=? order by pos", id)]
    def ask(words, then=None, more=()):
        """Asks the three, and answers each wish the same way until they have all replied. Tells how many wishes there were."""
        press(store); was = len(said()); p("write", box, words); time.sleep(.4); p("click", "اسأل فقط"); n = 0; end = time.time() + 60
        busy = lambda: (lambda r: bool(r.get("turn") or r.get("chat") or r.get("side")))(json.loads(q("select data from room where id=?", id)[0][0]))
        while time.time() < end and (len(said()) < was + 4 or busy()):
            if then and seen("إذا رفضت يكمل الرد بدونها"):
                if not n: [f() for f in more]
                n += 1; p("click", then); time.sleep(1.5)
            time.sleep(.3)
        time.sleep(.8); return n
    used = lambda: [t for m in said()[-3:] for t in ((m.get("work") or {}).get("tools") or m.get("tools") or [])]
    tools(); ok("nothing is there before he adds it", lambda: seen("Blender") and not seen("إضافة معزولة")); pic("tools")
    paste("1.0.0"); ok("an add-on is shown before anything is installed", lambda: seen("تركّب «عدّاد الكلمات»؟") and not list((at / "addons").glob("*/*")) if (at / "addons").exists() else seen("تركّب «عدّاد الكلمات»؟")); press("جرّبها معزولة", "0"); ok("and tried shut in", lambda: seen("على ملفات تجريبية"), 25); pic("review")
    press("ركّبها"); ok("it is installed", lambda: seen("المستخدمة الآن") or there("المستخدمة الآن")); p("scroll", "480", "400", "3000"); ok("what was not allowed is stopped, and why", lambda: seen("متوقفة: ما عندها إذن الكتابة")); pic("stopped")
    n = ask("كم كلمة في القائمة؟", "مرة وحدة", [lambda: pic("ask")]); ok("each asks him first", lambda: n >= 3); ok("and answers with what it gave", lambda: "وصلتني نتيجة الأداة" in said()[-1]["text"] and seen("استخدم «عدّاد الكلمات»")); pic("used")
    n = ask("كم كلمة في القائمة؟", "ارفض"); ok("a refusal does not stop the answer", lambda: n >= 3 and "بدونها" in said()[-1]["text"] and seen("ما حصّل «عدّاد الكلمات»")); pic("refused")
    n = ask("اكتب تقرير الكلمات", "مرة وحدة"); ok("a tool without its permission is not even offered", lambda: n == 0 and "وصلتني" not in said()[-1]["text"] and not (root / "words.md").exists())
    tools(); press("افتحها", "0"); press("أعطها الإذن"); ok("he gives it", lambda: not seen("متوقفة: ما عندها")); n = ask("اكتب تقرير الكلمات", "مرة وحدة"); ok("and it writes, when he says so", lambda: n >= 1 and (root / "words.md").exists())
    paste("1.1.0", batriq="1.1", needs=["read", "write", "web"], hosts=["example.com"]); ok("a new version says from what to what", lambda: seen("من 1.0.0 إلى 1.1.0")); pic("update"); press("حدّثها"); ok("what it newly wants is not given by itself", lambda: there("تتصل بالإنترنت")); there("ارجع لها"); pic("versions"); press("ارجع لها"); ok("he goes back to the first", lambda: seen("1.0.0 · المستخدمة"))
    paste("1.0.0", author="somebody"); press("ركّبها") if seen("'ركّبها'") else press("حدّثها"); ok("the same number with other content is refused", lambda: seen("مركّبة عندك") or seen("بمحتوى مختلف"))
    tools(); press("افتحها", "0"); press("مشغّلة"); n = ask("كم كلمة في القائمة؟", "مرة وحدة"); ok("switched off, nobody can use it", lambda: n == 0 and "وصلتني" not in said()[-1]["text"])
    here = pathlib.Path.cwd().as_posix(); tools(); press("وصّل خادم"); p("write", "اسمه", "ملاحظات"); p("write", "الأمر", f'node "{here}/scripts/mcp-notes.mjs"'); press("قيمة سرية يحتاجها"); p("write", "اسم القيمة", "NOTES_KEY"); p("write", "قيمتها السرية", "hush-hush-123"); press("اختبر الاتصال"); ok("a server is tested before it is kept", lambda: seen("رد، وعنده"), 25); pic("server")
    press("وصّله واحفظه"); ok("and kept, every tool asking", lambda: seen("add_note"), 25); pic("mcp"); hush = lambda: any(b"hush-hush" in f.read_bytes() for f in at.rglob("*") if f.is_file() and f.stat().st_size < 9_000_000); ok("its secret value is written nowhere to be read", lambda: not hush())
    n = ask("سجّل ملاحظة بالسعر", "مرة وحدة", [lambda: pic("mcp-ask")]); ok("its tool is used the same way", lambda: n >= 3 and seen("استخدم «ملاحظات»"))
    oauth = subprocess.Popen(["node", "scripts/mcp-notes.mjs", "--oauth", "--http", str(int(os.environ["LOOK_PORT"]) + 700)]); services = subprocess.Popen(["node", "scripts/keyed-services.mjs", str(int(os.environ["LOOK_PORT"]) + 701), "made-up-key-9"], stdout=subprocess.DEVNULL)
    try:
        tools(); press("وصّل خادم"); p("write", "اسمه", "بحساب"); press("عنوان"); p("write", "العنوان", f"http://127.0.0.1:{int(os.environ['LOOK_PORT']) + 700}/mcp"); press("اختبر الاتصال"); ok("a server that wants him to sign in says so", lambda: seen("سجّل دخولك فيه"), 25); press("سجّل دخولك"); ok("he signs in on its own page", lambda: seen("داخل بحسابك هناك"), 25); pic("signed"); press("وصّله واحفظه"); ok("and it is kept with that", lambda: seen("add_note"), 25)
        tools(); there("Blender"); pic("connectors"); press("وصّله", "1"); ok("Figma asks for a key of his", lambda: seen("File content")); p("write", "المفتاح", "wrong-key"); press("وصّله واحفظه"); ok("a key its service does not know is not kept", lambda: seen("ما قبلت المفتاح"), 25); pic("figma"); p("write", "المفتاح", "made-up-key-9"); press("وصّله واحفظه"); ok("Figma is connected with his own key", lambda: seen("styles"), 25)
        ok("which is written nowhere to be read", lambda: not any(b"made-up-key" in f.read_bytes() for f in at.rglob("*") if f.is_file() and f.stat().st_size < 9_000_000))
    finally: oauth.kill(); services.kill()
    press(store); p("menu", "خيارات المشروع", "لاحيات"); time.sleep(1); ok("a project has a say of its own", lambda: there("أي أدوات تُستخدم هنا")); press("أي أدوات تُستخدم هنا"); p("scroll", "480", "500", "-900"); time.sleep(.4); pic("rights"); p("click", "ملاحظات", "-1"); time.sleep(.8); p("click", "بحساب", "-1"); time.sleep(.8); ok("it is left out here", lambda: json.loads(q("select data from room where id=?", id)[0][0]).get("noTools")); n = ask("سجّل ملاحظة بالسعر", "مرة وحدة"); ok("and not offered here any more", lambda: n == 0)
    press("المهارات"); press("القوالب"); ok("there are ways to begin", lambda: seen("من الفكرة للإطلاق")); pic("templates"); press("سيرة ذاتية"); press("افتحه", "1"); press("حطه في صندوق البداية"); ok("a project template goes in the start box", lambda: seen("ابدأ المشروع") and not seen("فحص ثغرات مشروعي")); pic("start")
    press("المهارات"); press("القوالب"); press("مسارات عمل"); press("افتحه", "2"); pic("flow"); rooms = len(q("select id from room")); there("في مشروع جديد"); press("في مشروع جديد"); time.sleep(1); ok("a workflow with a gap in it waits for him, or begins as tasks in line", lambda: seen("عبّ مكان النقاط") or len(q("select id from room")) == rooms + 1); pic("flow-begun")
    again(); time.sleep(1); tools(); ok("after a restart they are as he left them", lambda: seen("معطّلة، فما يستخدمها أحد") and seen("ملاحظات")); pic("again"); press("افتحها", "0"); there("أزلها"); press("أزلها"); ok("he is asked before it goes", lambda: seen("القيم السرية اللي أعطيتها")); p("click", "أزلها", "-1"); time.sleep(1); ok("then it is gone with its files", lambda: seen("انزالت") and not (at / "addons" / "word-counter").exists())

def chats():
    """A long talk in two languages: one message answered, pinned, branched and said differently, carried on, kept as a request, read, and taken out as files. On the data of long-talk.py."""
    pic = lambda n: len(sys.argv) > 3 and (time.sleep(.5), p("shot", f"{sys.argv[3]}/{n}.png")); box = "اكتب تعديلاً، أو اسألهم"; opts = "خيارات المشروع"
    say = lambda id: [json.loads(r[0]) for r in q("select data from message where room=? order by pos", id)]
    data = lambda id: json.loads(q("select data from room where id=?", id)[0][0]); ids = lambda: {r[0] for r in q("select id from room")}
    def menu(n, w): r = p("menu", n, w); time.sleep(1); return r
    def order(words): p("chord", "ctrl+shift", "P"); time.sleep(.5); p("write", "وش تبي تسوي", words); time.sleep(.3); p("key", "\n"); time.sleep(.9)
    store = "متجر تمور النخلة"; p("click", store); time.sleep(1); id = room(store)[0][0]; was = say(id); [p("scroll", "480", "250", "3000") for _ in range(5)]; time.sleep(.5); pic("top")
    menu("1", "ثبّته"); ok("a message is pinned", lambda: data(id).get("pins") == [was[1]["id"]]); menu("1", "رد عليه"); ok("the box says whom he answers", lambda: seen("رد على Claude")); pic("answer")
    p("write", box, "والتوصيل مجاني؟"); time.sleep(.3); p("click", "اسأل فقط"); ok("one is asked and answers", lambda: len(say(id)) == len(was) + 2, 20); ok("with what he answers kept", lambda: say(id)[-2].get("reply") == was[1]["id"]); ok("the box answers nobody now", lambda: not seen("إلغاء الرد"))
    time.sleep(1); pic("answered"); p("click", "رد على Claude: «"); time.sleep(1.2); ok("a press goes to the first message", lambda: seen("مثبّتة")); pic("jump"); p("click", "المحضر"); time.sleep(.5); ok("the pinned are in the minutes", lambda: seen("روح لها")); pic("pinned"); p("click", "الخطة"); time.sleep(.4)
    p("write", box, "مسودة ما أرسلتها"); time.sleep(.4); whole = say(id); had = ids(); menu("1", "محادثة جديدة من هنا"); ok("a branch opens", lambda: len(ids() - had) == 1); b = (ids() - had).pop()
    ok("with the same beginning", lambda: 1 < len(say(b)) < 5 and [m["text"] for m in say(b)] == [m["text"] for m in whole[:len(say(b))]]); ok("it says where it came from", lambda: seen("ارجع لها")); ok("the draft did not come along", lambda: "مسودة ما أرسلتها" not in p("list")); pic("branch")
    p("click", "ارجع لها"); time.sleep(1.4); ok("and leads back", lambda: seen("مثبّتة")); ok("where the draft waits", lambda: "مسودة ما أرسلتها" in p("list")); ok("the first is as it was", lambda: say(id) == whole); p("write", box, "")
    [p("scroll", "480", "250", "3000") for _ in range(5)]; time.sleep(.4); had = ids(); menu("0", "عدّله وأعد إرساله"); ok("his words are in a new box", lambda: len(ids() - had) == 1 and was[0]["text"][:20] in p("list")); ok("and nothing before them", lambda: say((ids() - had).pop()) == []); pic("again")
    p("click", store + "،"); time.sleep(1); menu(opts, "كمّل في محادثة جديدة"); ok("it is summed up from the record", lambda: "اللي طلبته" in p("list")); pic("carry"); had = ids(); p("click", "افتح المحادثة الجديدة"); time.sleep(1); ok("a new one begins with it", lambda: len(ids() - had) == 1 and "اللي طلبته" in say((ids() - had).pop())[0]["text"]); pic("carried")
    p("click", store + "،"); time.sleep(1); menu(opts, "كمّل في محادثة جديدة"); n = len(say(id)); p("click", "يكتبه"); ok("a member may write it", lambda: len(say(id)) == n + 2, 20); time.sleep(.6); ok("and a button takes it on", lambda: seen("افتح به محادثة جديدة"))
    p("write", box, "خلوه أسرع"); time.sleep(.4); n = len(say(id)); p("click", "خيارات الطلب"); time.sleep(.5); pic("better"); p("click", "حسّنه"); ok("a request is made clearer", lambda: len(say(id)) == n + 2, 20); ok("what he wrote stays till he chooses", lambda: "خلوه أسرع" in p("list")); time.sleep(.6); p("click", "حطه في الصندوق"); time.sleep(.6); ok("then it is in the box", lambda: "وصلنا إلى آخر مهمة" in p("value", "اكتب تعديلاً")); pic("clearer"); p("write", box, "")
    [p("scroll", "480", "250", "3000") for _ in range(6)]; time.sleep(.4); menu("0", "احفظه في طلباتي"); ok("he names what he keeps", lambda: seen("طلب تحفظه")); p("write", "الاسم", "متجر"); time.sleep(.3); p("click", "احفظه"); time.sleep(.6); his = lambda: json.load(open(f".test-data/{sys.argv[1]}/window.json", encoding="utf8")).get("prompts") or []; ok("it is kept", lambda: [x["name"] for x in his()] == ["متجر"])
    order("طلباتي"); ok("in a page of its own", lambda: seen("استخدمه")); pic("library"); p("click", "استخدمه"); time.sleep(.8); ok("and is used", lambda: was[0]["text"][:20] in p("list")); p("write", box, "")
    menu("1", "اقرأه بصوت"); time.sleep(1); r = menu("1", "وقّف القراءة"); ok("a reply is read, and stopped", lambda: r.startswith("took") or print("     ", r))
    menu(opts, "صدّر المحادثة"); pic("export"); p("click", "صدّر", "0"); ok("it is taken out", lambda: seen("المحادثة انحفظت"), 40); pic("exported"); p("click", "تم"); time.sleep(.4)
    out = sorted((at / "exports").iterdir())[-1]; f = {x.name: x for x in out.rglob("*") if x.is_file()}; md = f["المحادثة.md"].read_text(encoding="utf8")
    ok("all of it is in the text", lambda: all(m["text"].strip() in md for m in say(id) if m["from"] != "app")); ok("a PDF beside it", lambda: f["المحادثة.pdf"].read_bytes()[:4] == b"%PDF"); ok("and its picture, whole", lambda: f["01.png"].read_bytes() == pathlib.Path("scripts/pretend/picture.png").read_bytes()); ok("nothing half made is left", lambda: "page.html" not in f and not list((at / "exports").glob("*.part")))
    p("chord", "ctrl", "k"); time.sleep(.4); p("write", "وين تبي تروح", "شعار"); time.sleep(.8); ok("the search finds what was said", lambda: seen("هذا الشعار")); pic("search"); p("click", "هذا الشعار"); time.sleep(1.3); ok("and goes to it", lambda: seen("للأحدث")); pic("found")
    p("click", store + "،"); time.sleep(1); [p("scroll", "480", "250", "3000") for _ in range(8)]; time.sleep(.5); whole = say(id)
    menu("1", "رجّع المحادثة إلى هنا"); ok("going back says what goes aside", lambda: seen("تروح على جنب")); pic("rewind"); p("click", "المحادثة فقط"); ok("the talk went back in its place", lambda: 0 < len(say(id)) < len(whole) and say(id) == whole[:len(say(id))]); kept = say(id)[-1]["text"]; ok("and what came after waits there", lambda: seen("على جنب من هنا")); pic("aside")
    p("click", "رجّعها"); ok("one press brings it back whole", lambda: say(id) == whole); ok("nothing is aside now", lambda: not data(id).get("asides"))
    [p("scroll", "480", "250", "3000") for _ in range(8)]; time.sleep(.4); menu("1", "احفظه مصدراً للمشروع"); ok("an answer is a file of the project", lambda: any(any(m["text"].strip()[:30] in f.read_text(encoding="utf8") for m in whole if m["from"] not in ("user", "app")) for f in at.rglob("sources/*.md")))
    carried = at / "exports" / "carried"; carried.mkdir(parents=True, exist_ok=True); (at / "pick.txt").write_text(str(carried.resolve()), encoding="utf8"); menu(opts, "احفظ المشروع في ملف"); ok("the project goes into one file", lambda: seen("انحفظ المشروع في ملف واحد") and len(list(carried.glob("*.zip"))) == 1); pic("parcel"); p("click", "تم"); time.sleep(.3)
    whole = say(id); again(); time.sleep(1); ok("after a restart all of it is there", lambda: say(id) == whole and data(id).get("pins") == [was[1]["id"]] and len(say(b)) > 1 and len(his()) == 1); p("click", store + "، "); time.sleep(1); pic("restart")

def ship():
    """A project is made ready to be handed over: its build fails and makes nothing, it is mended and tried again, and the package is unpacked by itself. A commit on this computer, the draft of a pull request, a planted key that stops it, a stop half way, and all of it after a restart. On the data of ship-sample.py."""
    import subprocess, zipfile
    pic = lambda n: len(sys.argv) > 3 and (time.sleep(.7), p("shot", f"{sys.argv[3]}/{n}.png")); store = "متجر تمور النخلة"
    id = q("select id from room limit 1")[0][0]; root = at / "rooms" / id / "output"; read = lambda f: (root / f).read_text(encoding="utf8"); put = lambda f, t: (root / f).write_text(t, encoding="utf8", newline="\n")
    zips = lambda: sorted((at / "rooms" / id / "deliveries").glob("*/*.zip")); git = lambda *a: subprocess.run(["git", *a], cwd=root, capture_output=True, encoding="utf8").stdout.strip()
    ships = lambda: json.loads(q("select data from room where id=?", id)[0][0]).get("ships", [])
    def press(w, *n): time.sleep(.3); r = p("click", w, *n); time.sleep(.8); return r
    def there(w):
        for _ in range(10):
            if seen(w): return True
            p("scroll", "480", "500", "-250"); time.sleep(.2)
        return seen(w)
    top = lambda: (p("scroll", "480", "400", "3000"), time.sleep(.3))
    press(store); p("menu", "خيارات المشروع", "جهّز للتسليم"); time.sleep(1); ok("he sees what will happen first", lambda: seen("npm run build") and seen("إضافة 1.1.0") and not zips() and not ships()); pic("plan")
    ok("and that its code will run here", lambda: there("يشغّل كود المشروع على جهازك")); there("اسمح وابدأ"); press("اسمح وابدأ"); ok("a build that fails is said to have failed", lambda: seen("ما تجهزت") and seen("فشل npm run build"), 60); pic("failed")
    ok("no package, and the project is as it was", lambda: not zips() and '"version": "1.0.0"' in read("package.json") and not (root / "CHANGELOG.md").exists()); ok("its tests did pass", lambda: there("نجحت كلها (1)")); top()
    put("src/app.js", "const price = 45\ndocument.getElementById('p').textContent = price + ' ريال'\n"); press("أعد المحاولة"); time.sleep(.5); pic("going"); ok("mended, it is ready", lambda: seen("date-shop-1.1.0.zip"), 90); pic("done")
    ok("only what was built, and its papers", lambda: sorted(n.split("/", 1)[1] for n in zipfile.ZipFile(zips()[0]).namelist()) == ["CHANGELOG.md", "README.md", "THIRD_PARTY.md", "app.js", "index.html"]); ok("with a report beside it", lambda: "SHA-256" in (zips()[0].parent / "REPORT.md").read_text(encoding="utf8"))
    ok("the number and the changes are in the project", lambda: '"version": "1.1.0"' in read("package.json") and "## 1.1.0" in read("CHANGELOG.md")); ok("the package was opened in an empty folder", lambda: there("انفكت في مجلد نظيف، وانفتحت الصفحة بدون أخطاء")); ok("what stayed out is named", lambda: seen("store.db")); pic("done-2")
    ok("nothing was sent", lambda: there("ما انرفع شيء") and not git("remote")); there("جهّز Commit"); press("جهّز Commit"); ok("a commit is shown before it is made", lambda: there("اللي يدخل فيه") and git("rev-list", "--count", "HEAD") == "1"); pic("commit"); there("احفظه على جهازي"); press("احفظه على جهازي")
    ok("it is kept here, without the private files", lambda: git("rev-list", "--count", "HEAD") == "2" and "1.1.0" in git("log", "-1", "--format=%s") and not {".env", "store.db"} & set(git("ls-files").split())); there("مسودة Pull Request"); press("مسودة Pull Request"); ok("the draft is a text to copy", lambda: there("كيف تأكدنا")); pic("pull")
    key = "sk-" + "ant-api03-" + "Zx81Qw92Er73Ty64Ui55Op46As37Df28Gh19Jk"; put("src/app.js", f"const key = '{key}'\ndocument.title = 'x'\n"); there("جهّز إصداراً ثانياً"); press("جهّز إصداراً ثانياً"); top(); there("اسمح وابدأ"); press("اسمح وابدأ")
    ok("a planted key stops it, and says where", lambda: seen("src/app.js، السطر 1"), 60); pic("secret"); ok("its value is not shown nor kept", lambda: "Zx81Qw92" not in p("list") and "Zx81Qw92" not in json.dumps(ships()) and len(zips()) == 1)
    put("src/app.js", "// slow\ndocument.title = 'x'\n"); top(); press("أعد المحاولة"); ok("it goes on", lambda: seen("نجهّزها") and seen("أوقفه")); time.sleep(3); press("أوقفه"); ok("he stops it, and nothing is left", lambda: seen("توقفت") and len(zips()) == 1 and len(list((at / "rooms" / id / "deliveries").iterdir())) == 1, 20); pic("stopped")
    press("أعد المحاولة"); time.sleep(4); again(); time.sleep(1); press(store); p("menu", "خيارات المشروع", "جهّز للتسليم"); ok("closed half way, it says so", lambda: seen("توقفت") and seen("انقفل التطبيق"))
    put("src/app.js", "document.title = 'x'\n"); press("أعد المحاولة"); ok("and another is made beside the first", lambda: seen("date-shop-1.2.0.zip") and len(zips()) == 2, 90); there("اللي قبلها"); press("اللي قبلها"); ok("the first is still there", lambda: there("date-shop-1.1.0.zip")); pic("again")

def phone():
    """His phone, beside the app: a wrong code, the pairing with the same number on both, a plan allowed and a request that ended too late, words and a stop, the app closed and back, and the access taken back. The phone is target/companion/debug/BatriqCompanion.exe on 127.0.0.1."""
    import socket
    exe, mcp, home = pathlib.Path("target/companion/debug/BatriqCompanion.exe").resolve(), str(int(os.environ["LOOK_PORT"]) + 500), at / "phone"
    def m(*a):
        r = subprocess.run([sys.executable, "scripts/press.py", *a], capture_output=True, text=True, encoding="utf8", env={**os.environ, "LOOK_PORT": mcp}); return (r.stdout + r.stderr).strip()
    on = lambda w: w in m("list"); kept = lambda: json.loads((home / "companion.json").read_text(encoding="utf8"))
    pic = lambda n, f=m: len(sys.argv) > 3 and (time.sleep(.6), f("shot", f"{sys.argv[3]}/{n}.png"))
    def press(w, *n): time.sleep(.2); r = p("click", w, *n); time.sleep(.7); return r
    def tap(w, *n): time.sleep(.2); r = m("click", w, *n); time.sleep(.6); return r
    room = lambda id: json.loads(q("select data from room where id=?", id)[0][0])
    def find(w):
        for _ in range(8):
            if seen(w): return True
            p("scroll", "500", "500", "-300"); time.sleep(.2)
        return seen(w)
    page = lambda: (press("الإعدادات"), press("جوالك"))
    def start(**look): return subprocess.Popen([str(exe)], env={**os.environ, **look, "COMPANION_DATA": str(home.resolve()), "SLINT_BACKEND": "headless", "SLINT_MCP_PORT": mcp, "SLINT_EMIT_DEBUG_INFO": "1"}, stdout=subprocess.DEVNULL, stderr=open(at / "phone.log", "w"))
    app = start()
    try:
        ok("the phone opens at the pairing", lambda: on("اربط بكمبيوترك"), 20); pic("phone-join")
        page(); ok("it is off until he switches it on", lambda: seen("ما يقدر أي جوال يوصل لهذا الجهاز")); pic("off", p); press("شغّله"); ok("he is told what it opens", lambda: seen("على شبكتك الخاصة فقط")); pic("ask", p); press("شغّله", "-1")
        ok("it listens", lambda: seen("يسمع على شبكتك الخاصة فقط")); press("اربط جوالاً"); ok("a code is there", lambda: seen("اكتب هذي في تطبيق الجوال")); pic("code", p)
        text = p("list"); code = re.search(r"(?:[0-9A-Z]{4}-){3}[0-9A-Z]{4}", text)[0]; door = re.search(r"127\.0\.0\.1:\d+", text)[0]
        m("write", "العنوان", door); m("write", "الرمز", "AAAA-AAAA-AAAA-AAAA"); m("write", "اسم هذا الجوال", "جوال التجربة"); tap("اربط"); ok("a wrong code does not pair", lambda: on("الرمز غير صحيح"), 15); pic("phone-wrong")
        ok("and nobody is at the door", lambda: not seen("يبي يقترن")); m("write", "الرمز", code); tap("اربط"); ok("the right one knocks", lambda: seen("«جوال التجربة» يبي يقترن"), 15)
        digits = lambda t: set(re.findall(r"\d{3} \d{3}(?!\d)", t.replace("\\u2066", ""))); ok("both show the same number", lambda: digits(m("list")) & digits(p("list"))); pic("knock", p); pic("phone-wait")
        press("يوافق ويرفض"); press("اقبله"); ok("it is in", lambda: on("مشاريعك") and on("متصل بكمبيوترك"), 15); ok("and named here", lambda: seen("متصل الآن") and seen("جوال التجربة")); pic("list", p)
        press("رجوع"); id = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار"); ok("the plan waits here and there", lambda: seen("اعتمد الخطة وابدؤوا") and on("ينتظرك 1"), 40); pic("phone-home")
        press("الإعدادات"); press("الصلاحيات"); press("افتحها"); press("اسألني", "1"); press("ارجع للمشروع")
        tap("ينتظرك 1"); ok("he reads what is asked", lambda: on("الخطة جاهزة وتنتظر موافقتك") and on("لهذا الطلب فقط")); pic("phone-plan"); m("double", "اسمح مرة"); ok("his yes begins the work, once", lambda: state(id) == "running", 20)
        ok("a member asks, and the phone shows it", lambda: seen("يطلب إذنك") and on("يبي يشغّل أمراً على الكمبيوتر"), 40); pic("phone-request")
        press("ارفض"); ok("answered here, it is over there", lambda: on("انتهى الطلب قبل ما ترد"), 10); pic("phone-late"); ok("and cannot be pressed", lambda: "اسمح مرة" not in m("list") or on("ينتظرك 1"))
        ok("the next one comes", lambda: on("اسمح مرة"), 40); was = len(room(id)["log"]); tap("اسمح مرة"); ok("allowed from the phone, and the record says so", lambda: any(x["kind"] == "phone" for x in room(id)["log"]), 10)
        tap("المشاريع"); tap("مقهى النخلة"); ok("the project is there with its goals", lambda: on("أوقف المهمة") and on("اكتب لهم"), 10); pic("phone-project")
        tap("أوقف المهمة"); ok("a stop is asked about first", lambda: on("متأكد؟ اضغط مرة ثانية") and state(id) == "running"); tap("متأكد؟ اضغط مرة ثانية"); ok("and then it stops", lambda: state(id) != "running", 15)
        m("write", "اكتب لهم", "خلّوا الأسعار بالريال"); tap("أرسل"); ok("his words arrive once", lambda: q("select count(*) from message where room=? and data like '%خلّوا الأسعار بالريال%'", id)[0][0] == 1, 15); pic("phone-said")
        subprocess.run(["powershell", "-NoProfile", "-File", "scripts/look-stop.ps1", "-Port", os.environ["LOOK_PORT"]], capture_output=True); ok("the app closed: the phone says so and keeps what it had", lambda: on("انقطع الاتصال") and on("اكتب لهم"), 20); pic("phone-cut")
        m("write", "اكتب لهم", "رسالة وقت الانقطاع"); tap("أرسل"); ok("what he writes then waits", lambda: on("ترسل أول ما يرجع"))
        subprocess.Popen(["bash", "scripts/look.sh", sys.argv[1], os.environ["LOOK_PORT"]], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); until(lambda: "Button" in p("list"), 20)
        ok("it comes back by itself", lambda: not on("انقطع الاتصال"), 30); ok("and what he wrote is sent, once", lambda: q("select count(*) from message where room=? and data like '%رسالة وقت الانقطاع%'", id)[0][0] == 1, 15)
        app.kill(); app.wait(); app = start(COMPANION_LOOK="360x640 dark"); ok("the phone closed and opened is still paired", lambda: on("متصل بكمبيوترك"), 30)
        tap("الحصص"); tap("English"); ok("in English, dark, on a small phone", lambda: on("Usage") and on("Projects")); pic("phone-small-usage"); tap("Projects"); pic("phone-small-home"); tap("مقهى النخلة"); ok("the project fits it", lambda: on("Steps") and on("Talk")); pic("phone-small-project"); tap("Talk"); pic("phone-small-talk")
        app.kill(); app.wait(); app = start(); tap("الحصص") if until(lambda: on("الحصص"), 3) else tap("Usage"); tap("العربية"); tap("المشاريع"); ok("and back in Arabic", lambda: on("متصل بكمبيوترك"), 20)
        def stranger():
            try:
                with socket.create_connection(("127.0.0.1", int(door.split(":")[1])), 5) as c: c.sendall(b"GET / HTTP/1.1\r\n\r\n"); c.settimeout(15); return c.recv(500)
            except OSError: return b""
        got = stranger(); ok("a stranger is told nothing", lambda: b"HTTP" not in got and b"Batriq" not in got and len(got) < 8); print("     ", got)
        page(); find("ألغِ وصوله"); press("ألغِ وصوله"); press("ألغِه"); ok("taken back, it is out at once", lambda: on("انلغى وصول هذا الجوال"), 10); pic("phone-gone"); ok("and nothing of the computer stays on it", lambda: not kept()["pc"] and not kept()["secret"] and not on("مقهى"))
        app.kill(); app.wait(); app = start(); ok("and it does not come back", lambda: on("اربط بكمبيوترك"), 20)
        text = "".join(f.read_text(encoding="utf8", errors="ignore") for f in at.glob("logs/*")); ok("no code in the logs", lambda: code not in text)
    finally: app.kill()

def update():
    """The app's own next version: every bad package is refused, a good one is put in and opens, he goes back, and one that does not open gives way by itself. On the folder of update-sample.py; LOOK_EXE is the app in its "here"."""
    top = pathlib.Path(os.environ["LOOK_EXE"]).parent.parent; here, packs = top / "here", top / "packs"
    pic = lambda n: len(sys.argv) > 3 and (time.sleep(.7), p("shot", f"{sys.argv[3]}/{n}.png"))
    went = lambda: json.loads((at / "update.json").read_text(encoding="utf8")) if (at / "update.json").exists() else {}
    news = lambda: (here / "docs/NEWS.md").read_text(encoding="utf8"); titles = lambda: [r[0] for r in q("select title from room order by title")]
    def press(w, *n): time.sleep(.3); r = p("click", w, *n); time.sleep(.8); return r
    def there(w):
        p("scroll", "480", "400", "3000"); time.sleep(.3)
        for _ in range(8):
            if seen(w): return True
            p("scroll", "480", "500", "-250"); time.sleep(.2)
        return seen(w)
    page = lambda: (press("الإعدادات"), press("عن التطبيق"))
    pick = lambda f: (at / "pick.txt").write_text(str(f), encoding="utf8")
    was, exe = titles(), (here / "Batriq.exe").read_bytes(); page()
    ok("it says which version it is, and that nothing is downloaded", lambda: seen("الإصدار 3.0.0") and seen("ما ينبحث عن شيء ولا ينزل شيء وحده")); pic("find")
    for f, why in (("Batriq-3.0.1-changed", None), ("Batriq-half", "مو حزمة سليمة"), ("Batriq-3.0.3-stranger", "غير موقّعة"), ("Batriq-2.9.0", "أقدم من نسختك"), ("Batriq-3.1.0-beta", "الحزمة تجريبية")):
        pick(packs / f"{f}.batriq"); there("اختر ملفاً…"); press("اختر ملفاً…")
        if why: ok(f"refused: {f}", lambda: there(why) and there("نسختك ما تغيّرت")); pic("refused") if "stranger" in f else None; press("تمام")
        else: there("حدّث"); press("حدّث", "0"); ok("a file changed after it was signed", lambda: seen("ملف مختلف عن اللي توقّع") and not list(here.glob("new-*")), 30); pic("changed"); press("تمام")
    ok("the app is as it was", lambda: news() == "3.0.0" and (here / "Batriq.exe").read_bytes() == exe)
    pick(packs); there("اختره…"); press("اختره…"); ok("the folder shows what is in it", lambda: there("3.0.1") and there("شوفها")); pic("folder")
    there("شوفها"); names = [x for x in p("list").splitlines() if "شوفها" in x]; print("     ", len(names))
    pick(packs / "Batriq-3.0.1.batriq"); there("اختر ملفاً…"); press("اختر ملفاً…"); ok("he reads what is new and what will happen", lambda: there("المتابعة من الجوال على نفس الشبكة") and there("نسخة من سجلاتك")); pic("new")
    port = os.environ["LOOK_PORT"]
    def opened(v, s=60):
        """The one that opened has said so itself; it is then opened by hand on the port of the trial."""
        good = until(lambda: went().get("how") in ("opened", "failed") and v in (at / "open.txt").read_text(encoding="utf8"), s); time.sleep(3); return good
    def reopen():
        # the one that opened by itself found the port of the trial taken: it is asked to close, and opened again where it can be seen
        subprocess.run([str(here / "Batriq.exe"), "--close"], env={**os.environ, "BATRIQ_DATA": str(at.resolve())}, timeout=40); time.sleep(3)
        subprocess.run(["powershell", "-NoProfile", "-File", "scripts/look-stop.ps1", "-Port", port], capture_output=True); subprocess.Popen(["bash", "scripts/look.sh", sys.argv[1], port], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); until(lambda: "Button" in p("list"), 20); time.sleep(1)
    there("حدّث"); press("حدّث", "0"); ok("the new one is there and opened by itself", lambda: opened("3.0.1") and news() == "3.0.1", 90); print("     ", went())
    if not seen("الإعدادات"): reopen()
    page(); ok("it says that it was updated", lambda: seen("الإصدار 3.0.1") and seen("تحدّث بطريق إلى الإصدار 3.0.1") and there("ارجع له")); pic("done"); ok("his projects are all there", lambda: titles() == was); ok("and what is not the app's stayed", lambda: (here / "his.txt").exists() and not list(here.glob("old-*")))
    ok("a copy of the records was made", lambda: list((at / "backups").glob("update-3.0.0-*.db")) and list((at / "backups").glob("last-*.db")))
    there("ارجع له"); press("ارجع له"); ok("going back is asked about", lambda: seen("ترجع للإصدار 3.0.0؟") and seen("سجلاتك تبقى")); pic("back"); press("ارجع له", "-1")
    ok("the old one is back", lambda: opened("3.0.0") and news() == "3.0.0", 90)
    if not seen("الإعدادات"): reopen()
    ok("with the same bytes and the same records", lambda: (here / "Batriq.exe").read_bytes() == exe and titles() == was); page(); ok("and says so", lambda: seen("الإصدار 3.0.0") and there("3.0.1")); pic("returned")
    pick(packs / "Batriq-3.0.2-broken.batriq"); there("اختر ملفاً…"); press("اختر ملفاً…"); there("حدّث"); press("حدّث", "0")
    ok("one that does not open gives way", lambda: went().get("how") == "failed" and news() == "3.0.0", 120); time.sleep(4)
    if not seen("الإعدادات"): reopen()
    page(); ok("he is told, and has everything", lambda: there("ما فتح الإصدار 3.0.2") and titles() == was); pic("failed"); ok("nothing is left beside the app", lambda: not list(here.glob("new-*")) and not list(here.glob("old-*")))

def own():
    """What is his alone: a second account of one member, and his records locked on the disk, opened on a computer that does not know them, and unlocked again."""
    pic = lambda n: len(sys.argv) > 3 and (time.sleep(.7), p("shot", f"{sys.argv[3]}/{n}.png")); work = lambda: json.loads(q("select value from setting where key='settings'")[0][0])
    def press(w, *n): time.sleep(.3); r = p("click", w, *n); time.sleep(.8); return r
    def there(w):
        p("scroll", "480", "400", "5000"); time.sleep(.3)
        for _ in range(16):
            if seen(w): p("scroll", "480", "500", "-120"); return True
            p("scroll", "480", "500", "-250"); time.sleep(.2)
        return seen(w)
    def member(): p("click", "الفريق والحصص"); time.sleep(.8);
    member(); ok("his accounts are in the member's page", lambda: there("حساباته")); press("حساباته")
    ok("the usual one is in use", lambda: there("حساب البرنامج المعتاد") and seen("المستخدم الآن")); there("أضفه"); p("write", "حساب ثاني، مثل: العمل", "العمل"); press("أضفه")
    ok("another one is added and used", lambda: [a["name"] for a in work().get("accounts", [])] == ["العمل"] and work()["account"]["claude"] == work()["accounts"][0]["id"])
    ok("with an empty place of its own", lambda: [list(f.iterdir()) for f in (at / "accounts").iterdir()] == [[]]); there("حساباته"); pic("accounts")
    again(); ok("after a restart it is still the one", lambda: work()["account"].get("claude")); member(); there("استعمله"); press("استعمله"); ok("he goes back to the usual one", lambda: not work().get("account"))
    there("حساب البرنامج المعتاد"); [p("menu", str(k), "شيله") for k in range(6) if not seen("نشيل هذا الحساب؟")]; ok("he is asked before it goes", lambda: seen("نشيل هذا الحساب؟")); press("شيله", "-1"); ok("and it is gone with its place", lambda: not work().get("accounts") and not list((at / "accounts").iterdir()))
    raw = lambda: b"".join(f.read_bytes() for f in at.glob("batriq.db*")); word = q("select title from room where length(title) > 5 limit 1")[0][0]; rows = len(q("select 1 from message"))
    press("الإعدادات"); press("بياناتك"); ok("the encryption is off until he wants it", lambda: there("شفّر سجلاتي على القرص") and word.encode() in raw()); pic("open")
    press("شفّر سجلاتي على القرص"); ok("it is on", lambda: (at / "records.key").exists(), 30); ok("his words are not on the disk any more", lambda: word.encode() not in raw(), 20); ok("nothing went missing", lambda: len(q("select 1 from message")) == rows)
    ok("the code is shown to be written down", lambda: there("رمز الاسترداد")); code = lambda: next(iter(re.findall(r"\b(?:[0-9A-Z]{4}-){7}[0-9A-Z]{4}\b", p("list"))), ""); ok("in full", lambda: code()); mine = code(); pic("locked")
    again(); ok("it opens by itself on his computer", lambda: seen(word[:20]))
    port = os.environ["LOOK_PORT"]; subprocess.run(["powershell", "-NoProfile", "-File", "scripts/look-stop.ps1", "-Port", port], capture_output=True); os.replace(at / "records.key", at / "elsewhere.key"); locked = lambda: q("select id, data from room order by id") + q("select value from setting order by key"); before = locked()
    subprocess.Popen(["bash", "scripts/look.sh", sys.argv[1], port], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    ok("where Windows does not know the code, he is asked for it", lambda: seen("سجلاتك مشفرة"), 20); ok("and nothing was changed", lambda: locked() == before); pic("recover")
    p("write", "رمز الاسترداد", "ABCD EFGH"); press("افتح · Open"); ok("a short code is refused", lambda: seen("32")); p("write", "رمز الاسترداد", "A" * 32); press("افتح · Open"); ok("so is a wrong one", lambda: seen("لا يفتح هذه السجلات")); pic("wrong")
    p("write", "رمز الاسترداد", mine); press("افتح · Open"); ok("the right one opens everything", lambda: seen(word[:20]), 20)
    press("الإعدادات"); press("بياناتك"); there("شفّر سجلاتي على القرص"); press("شفّر سجلاتي على القرص"); ok("he turns it off, and it is all there", lambda: word.encode() in raw() and len(q("select 1 from message")) == rows, 30)

def hand():
    """A project whose three members he carries by hand, from what they think to a picture he brings; and then a place he presses on the picture of a finished page."""
    side = "180"; pic = lambda n: len(sys.argv) > 3 and (time.sleep(.7), p("shot", f"{sys.argv[3]}/{n}.png")); modes = lambda: json.loads(q("select value from setting where key='settings'")[0][0]).get("modes", {})
    def press(w, *n): time.sleep(.2); r = p("click", w, *n); time.sleep(.5); return r
    press("الفريق والحصص"); time.sleep(.5); p("scroll", "480", "400", "9000")
    for _ in range(14):
        for k in range(p("list").count("Button") and 3):
            if sum(v == "browser" for v in modes().values()) < 3: p("click", "النقل اليدوي", str(k)); time.sleep(.15)
        if sum(v == "browser" for v in modes().values()) == 3: break
        p("scroll", "480", "500", "-300"); time.sleep(.2)
    ok("all three are carried by hand", lambda: sum(v == "browser" for v in modes().values()) == 3)
    id = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة"); room_ = lambda: json.loads(q("select data from room where id=?", id)[0][0]); state = lambda: (q("select status from task where room=? order by pos desc limit 1", id) or [("",)])[0][0]
    ok("the app waits for what he brings", lambda: room_().get("waiting"), 15); pic("asked"); png = str(next(at.resolve().glob("rooms/*/output/*.png"), "")) or str((pathlib.Path("assets") / "icon-256.png").resolve())
    went, drew, end = [], 0, time.time() + 200
    def bring(t):
        nonlocal drew
        k = f"{t['kind']}"
        want = "اختر ملف الصورة" if k == "draw" else "أضف الرد"; opened = lambda: seen(want) or seen("أو الصق رد") or seen("انسخ الصورة المرفقة")
        for _ in range(12):
            if seen("طرق ثانية، ونص الرسالة"): break
            p("scroll", "660", "500", "-300"); time.sleep(.15)
        for _ in range(3):
            if opened(): break
            press("طرق ثانية، ونص الرسالة"); p("scroll", "660", "400", "-80"); time.sleep(.2)
        for _ in range(8):
            if seen(want): p("scroll", "660", "400", "-40"); time.sleep(.2); break
            p("scroll", "660", "400", "-60"); time.sleep(.15)
        if k == "draw": (at / "pick.txt").write_text(png, encoding="utf8"); r = press("اختر ملف الصورة"); drew += 1
        else:
            a = json.loads(subprocess.run(["node", "scripts/pretend/fake-members.mjs", "--once"], input=json.dumps({"who": t["member"], "text": t["prompt"]}) + "\n", capture_output=True, text=True, encoding="utf8").stdout.splitlines()[0]); p("write", "أو الصق رد", a if isinstance(a, str) else a.get("reply") or json.dumps(a, ensure_ascii=False)); time.sleep(.2); until(lambda: seen(want) or p("scroll", "660", "500", "-250") is None, 6); p("scroll", "660", "400", "-40"); r = press("أضف الرد")
        went.append(f"{t['member']} {k}"); return until(lambda: all(x["id"] != t["id"] for x in room_().get("waiting") or []), 6)
    while time.time() < end and state() not in ("done", "attention"):
        if state() == "approve": time.sleep(.6); pic("plan"); until(lambda: (p("scroll", side, "500", "-250"), seen("اعتمد الخطة وابدؤوا"))[1], 6); press("اعتمد الخطة وابدؤوا"); until(lambda: state() != "approve", 6); continue
        w = room_().get("waiting") or []
        if not w: time.sleep(.3); continue
        if not bring(w[0]): print("     not taken:", went[-1], w[0]["prompt"][:80]); pic("stuck"); break
    print("     ", len(went), "carried:", ", ".join(went)); ok("it goes from what they think to its end with nothing but what he carried", lambda: state() in ("done", "attention")); ok("a picture he brought is in it", lambda: drew > 0 and list((at / "rooms" / id / "output").rglob("*.png"))); pic("end")
    open_ = lambda: open_newest("موقع لمقهى النخلة"); open_(); time.sleep(1); press("النتيجة"); b = q("select id from room where title like 'موقع لمقهى النخلة%'")[0][0]; tasks = lambda: q("select data from task where room=? order by pos", b); was = len(tasks())
    spot = lambda: next(([int(n) for n in re.split("[,x]", ",".join(x.split()[1:3]))] for x in p("list").splitlines() if x.startswith("Image") and "على الكمبيوتر" in x), None)
    for _ in range(10):
        if (g := spot()) and g[1] + g[3] < 780: break
        p("scroll", side, "735", "-120"); time.sleep(.2)
    # pressed in its middle and let go over the name of the shop, at its top
    g = spot(); p("pull", "Picture::t", str(g[0] + g[2] // 2), str(g[1] + 5), "1"); ok("he presses a place on the picture, and it is taken out", lambda: seen("وش يتغيّر هنا؟") and seen("«مقهى النخلة»")); pic("place")
    p("write", "مثال: كبّر الزر", "كبّر هذا الجزء"); pic("place-said"); press("أرسل التعديل"); ok("and it goes to them with its place and its picture", lambda: len(tasks()) == was + 1 and "كبّر هذا الجزء" in tasks()[-1][0] and "المكان:" in tasks()[-1][0] and json.loads(tasks()[-1][0]).get("image"))

def rest():
    """What no other journey presses: his answers before the work, names, a member's model, copies of his data, skills from files, and small things of the settings."""
    out = (at.parent / "out-rest").resolve(); shutil.rmtree(out, ignore_errors=True); out.mkdir(); had = lambda *k: set(k) <= set((at / "pressed.txt").read_text(encoding="utf8").split())
    def press(w, *n): time.sleep(.3); r = p("click", w, *n); time.sleep(.7); return r
    pick = lambda f: (at / "pick.txt").write_text(str(pathlib.Path(f).resolve()), encoding="utf8"); one = lambda id: json.loads(q("select data from task where room=? order by pos desc limit 1", id)[0][0])
    def there(w, x=480):
        for _ in range(14):
            if any(w in x and 60 < int(x.split()[1].split(",")[1]) < 740 for x in p("list").splitlines() if len(x.split()) > 1 and re.match(r"-?\d+,-?\d+$", x.split()[1])): return True
            p("scroll", str(x), "450", "-220"); time.sleep(.2)
        return seen(w)
    a = begin("ابي صفحة لمقهى الياسمين ASKME"); ok("they ask him before the work", lambda: seen("وش لون الصفحة؟"), 60); time.sleep(1.5); press("\u200fأخضر"); there("اعتمد إجاباتي", 660); press("\u200fلا"); press("اعتمد إجاباتي"); ok("his answers are kept as he chose", lambda: "أخضر" in json.dumps(one(a).get("answered"), ensure_ascii=False)); ok("and the plan comes", lambda: state(a) == "approve", 60)
    b = begin("ابي صفحة لمقهى الورد ASKME"); ok("another asks too", lambda: seen("وش لون الصفحة؟"), 60); there("اعتمد اقتراحاتهم", 660); press("اعتمد اقتراحاتهم"); ok("their own suggestion is taken", lambda: "بني دافئ" in json.dumps(one(b).get("answered"), ensure_ascii=False)); ok("and its plan comes", lambda: state(b) == "approve", 60)
    p("menu", "خيارات المشروع", "غيّر الاسم في القائمة"); time.sleep(.6); p("write", "\u200fالاسم", "مقهى الورد الجديد"); time.sleep(.3); press("احفظ الاسم"); ok("a project has the name he gave", lambda: seen("مقهى الورد الجديد"))
    press("الفريق والحصص"); whole = lambda: " ".join(x[0] for x in q("select value from setting")); was = whole()
    p("pick", "الموديل", "small")
    ok("a member's model is what he chose", lambda: whole() != was and had("model"))
    press("الإعدادات"); press("بياناتك"); there("احفظ نسخة"); pick(out); press("احفظ نسخة"); ok("all his data is copied where he said", lambda: list(out.glob("Batriq */batriq.db")), 30)
    press("رجوع"); press("الإعدادات"); press("عن التطبيق"); there("أصحاب المهارات"); press("افتحها", "1"); ok("the licences and the owners open", lambda: had("credits")); p("key", "\x1b")
    press("رجوع"); press("الإعدادات"); press("جوالك"); press("شغّله"); press("شغّله", "1"); ok("the door for his phone opens", lambda: seen("اقفله")); press("اقفله"); ok("and closes", lambda: seen("شغّله"))
    bring = at / "bring"; bring.mkdir(exist_ok=True); (bring / "SKILL.md").write_text("---\nname: palm-menu\ndescription: Write a menu\n---\n1. اكتب اسم كل صنف\n2. اكتب سعره بجانبه\n", encoding="utf8")
    press("رجوع"); press("المهارات"); press("أضف مهارة"); press("اختر", "2"); pick(bring / "SKILL.md"); press("اختر ملفاً"); ok("a skill comes from a file", lambda: had("bring-files") and seen("قرأنا ملفاً واحداً"), 20)
    press("المهارات"); press("بحث موثّق بالمصادر"); there("احفظها كملف"); pick(out / "skill.md"); press("احفظها كملف"); ok("a skill is kept as a file", lambda: (out / "skill.md").exists() and (out / "skill.md").stat().st_size > 100)
    there("أوقفها"); press("أوقفها"); ok("a skill is stopped", lambda: seen("شغّلها")); there("شغّلها"); press("شغّلها"); ok("and used again", lambda: seen("أوقفها"))
    there("حذفا"); press("حذفا"); press("حذفا", "1") if seen("ما يستخدمونها بعد الآن") else None; ok("one he takes away can be brought back", lambda: had("skill-remove")); press("المهارات"); there("المحذوفة"); press("المحذوفة"); there("رجّعها"); press("رجّعها"); ok("and is back", lambda: had("skill-restore"))

def settings():
    """His settings in a file: saved, changed, brought back in parts, undone and put back to how the app came."""
    win = lambda: json.loads((at / "window.json").read_text(encoding="utf8")); work = lambda: json.loads(q("select value from setting where key='settings'")[0][0]); file = (at / "mine.json").resolve()
    pic = lambda n: len(sys.argv) > 3 and (time.sleep(.7), p("shot", f"{sys.argv[3]}/{n}.png"))
    def press(w, *n): time.sleep(.3); r = p("click", w, *n); time.sleep(.7); return r
    def there(w):
        p("scroll", "480", "400", "3000"); time.sleep(.3)
        for _ in range(8):
            # whole in sight, so that a press reaches it
            if any(w in x and int(x.split()[1].split(",")[1]) < 740 for x in p("list").splitlines() if len(x.split()) > 1 and "," in x.split()[1]): return True
            p("scroll", "480", "500", "-250"); time.sleep(.2)
        return seen(w)
    pick = lambda: (at / "pick.txt").write_text(str(file), encoding="utf8"); more = lambda w: (there("إعداداتك في ملف"), next((n for n in range(8) if "is not one of" not in (r := p("menu", str(n), w)) and "no list" not in r), print), time.sleep(.6))
    press("الإعدادات"); press("المظهر"); press("داكن"); press("طريقة العمل"); press("30%"); press("بياناتك"); there("احفظها…"); pic("settings"); pick(); press("احفظها…")
    ok("they are in the file", lambda: file.exists() and json.loads(file.read_text(encoding="utf8"))["window"].get("look") == "dark" and json.loads(file.read_text(encoding="utf8"))["work"].get("floor") == 30)
    text = file.read_text(encoding="utf8"); ok("and nothing private is", lambda: not any(w in text for w in ("key-", "phones", "links", "full", "rooms", str(at))))
    press("المظهر"); press("فاتح"); press("طريقة العمل"); press("بدون"); press("بياناتك"); v = json.loads(text); v["work"]["full"] = True; v["work"]["local"] = True; v["window"]["hue"] = {"x": 1}; file.write_text(json.dumps(v), encoding="utf8")
    pick(); more("افتح ملف إعدادات"); ok("he chooses the parts", lambda: there("إعدادات من ملف") and there("طبّقها")); pic("settings-in"); there("طبّقها"); press("طبّقها"); ok("what he took is in use", lambda: win().get("look") == "dark" and work().get("floor") == 30)
    ok("a file gives no permission, and nothing broken", lambda: not work().get("full") and not work().get("local") and win().get("hue") in (None, "")); more("رجّع اللي قبلها"); ok("the ones before come back", lambda: win().get("look") == "light" and work().get("floor") == 0)
    more("كلها لوضعها الأصلي"); ok("putting all back is asked about", lambda: seen("مشاريعك وتصريحاتك")); press("رجّعها"); ok("and done", lambda: win().get("look") is None)
    file.write_text('{"app":"other"}', encoding="utf8"); pick(); more("افتح ملف إعدادات"); ok("another file is refused", lambda: seen("ما فيه إعدادات لبطريق"))

def drive():
    """Three projects handed over whole, each from one sentence: an app that waits only for what is his, a tool without a window that runs only with his yes and is cut in the middle, and a report with a picture nobody can draw and then a limit. The plans, the evidence and the words at the end differ."""
    pic = lambda n: len(sys.argv) > 3 and (time.sleep(.7), p("shot", f"{sys.argv[3]}/{n}.png"))
    task = lambda id: json.loads(q("select data from task where room=? order by pos", id)[-1][0]); d = lambda id: task(id)["drive"]
    def press(w, *n): time.sleep(.3); r = p("click", w, *n); time.sleep(.7); return r
    top = lambda: (p("scroll", "480", "400", "5000"), time.sleep(.3))
    def there(w):
        for _ in range(14):
            if seen(w): return True
            p("scroll", "480", "500", "-260"); time.sleep(.2)
        return seen(w)
    def new(text):
        was = {x[0] for x in q("select id from room")}; press("مشروع جديد"); press("سلّمهم المشروع"); p("write", "وش تبيهم يسوّون؟", text); time.sleep(.6)
        return was
    def go(was):
        p("scroll", "480", "500", "-3000"); time.sleep(.4); press("سلّمهم"); until(lambda: {x[0] for x in q("select id from room")} - was); return ({x[0] for x in q("select id from room")} - was or {""}).pop()
    was = new("تطبيق مواعيد عربي لصالون: حجز موعد ومنع تعارض موعدين وإلغاء موعد"); ok("one sentence, and the choices", lambda: seen("مستوى التنفيذ") and seen("التصميم") and seen("متى يرجعون لك")); pic("start")
    press("كمّلوا بدوني"); ok("being away is not a yes", lambda: seen("وغيابك مو موافقة")); ok("its kind is from his words", lambda: there("عرفناه من كلامك: تطبيق")); ok("what waits for him is said first", lambda: there("النشر، والشراء")); pic("start-2")
    there("احفظ الاختيارات"); press("احفظ الاختيارات"); there("اسم لهذه الاختيارات"); p("write", "اسم لهذه الاختيارات", "وأنا نايم"); there("احفظه"); press("احفظه"); ok("the choices are kept", lambda: there("اختياراتك المحفوظة")); top()
    app = go(was); ok("it goes on by itself, stage by stage", lambda: seen("المرحلة"), 20); pic("going")
    ok("it ends with what is his to say", lambda: state(app) == "attention", 90); top(); ok("ready to try, and not to hand over", lambda: seen("جاهز للتجربة") and not seen("جاهز للتسليم")); pic("app")
    x = d(app); ok("four lines are proven, one waits for him", lambda: [l["state"] for l in x["list"]].count("ok") == 4 and not x["open"][0].get("pick"))
    ok("the taken hour was found by trying, and mended", lambda: "هذا الوقت محجوز" in (at / "rooms" / app / "output" / "index.html").read_text(encoding="utf8")); ok("the steps are shown as they were done", lambda: there("زبون: يحجز موعداً ويجده بعد إعادة الفتح")); pic("app-2"); ok("nothing was published", lambda: there("ما انتشر شيء")); pic("app-3"); top()
    press("9 صباحاً إلى 9 مساءً"); ok("his answer finishes what rested on it", lambda: (at / "rooms" / app / "output" / "contact.html").exists(), 60); until(lambda: state(app) in ("attention", "done"), 60); top(); there("لا ننشر الآن"); press("لا ننشر الآن"); ok("all decided and proven, it is ready to hand over", lambda: state(app) == "done", 40); top(); ok("and the page says so", lambda: seen("جاهز للتسليم")); pic("app-done")
    was = new("أداة سطر أوامر تحوّل CSV إلى JSON وترفض البيانات التالفة"); ok("a tool has no look to choose", lambda: seen("يشغّلون البرامج") and not seen("التصميم")); pic("start-tool"); there("اختياراتك المحفوظة"); press("اختياراتك المحفوظة"); there("وأنا نايم"); press("استخدمه"); top(); ok("what he kept is used", lambda: seen("وغيابك مو موافقة"))
    tool = go(was); until(lambda: q("select 1 from goal where room=?", tool), 40); again(); press("أداة سطر أوامر"); time.sleep(.6); p("menu", "خيارات المشروع", "سلّمهم المشروع"); time.sleep(1); pic("cut")
    if seen("متوقفين"): press("أكمل التنفيذ")
    ok("cut in the middle, it goes on to its end", lambda: state(tool) == "attention", 90); top(); ok("untried is not told as done", lambda: seen("ما اكتمل") and there("تحتاج إذنك")); pic("tool-untried"); ok("no window was made for it", lambda: not list((at / "rooms" / tool / "output").glob("*.html")))
    there("اسمح بتشغيل البرامج"); press("اسمح بتشغيل البرامج"); ok("he is asked, and told it is not walled off", lambda: seen("غير معزولة عن الجهاز")); press("اسمح", "-1"); ok("the good and the damaged data are both tried", lambda: state(tool) == "done" and [l["state"] for l in d(tool)["list"]] == ["ok"] * 3, 40); top(); ok("with the exit code it gave", lambda: there("رمز الخروج 3")); pic("tool-done")
    was = new("تقرير عن استهلاك المياه في المنزل قابل للتصدير، مع صورة الغلاف"); press("كمّلوا بدوني"); paper = go(was); ok("a missing picture is not hidden", lambda: state(paper) == "attention" and any(a.get("missing") for a in d(paper).get("assets", [])), 90); top(); ok("and is named", lambda: there("cover.png")); pic("paper-missing")
    import zlib, struct; ch = lambda k, v: struct.pack(">I", len(v)) + k + v + struct.pack(">I", zlib.crc32(k + v)); (at / "rooms" / paper / "output" / "cover.png").write_bytes(b"\x89PNG\r\n\x1a\n" + ch(b"IHDR", struct.pack(">IIBBBBB", 640, 320, 8, 2, 0, 0, 0)) + ch(b"IDAT", zlib.compress((b"\0" + bytes((122, 62, 29)) * 640) * 320)) + ch(b"IEND", b""))
    there("جرّبوا القائمة من جديد"); press("جرّبوا القائمة من جديد"); ok("he puts it there, and it is ready", lambda: state(paper) == "done", 40); top(); ok("exported to PDF, with its size", lambda: there("ك.ب")); pic("paper-done")
    kinds = [d(i)["kinds"][0] for i in (app, tool, paper)]; proofs = [{l["proof"] for l in d(i)["list"]} for i in (app, tool, paper)]; ok("three kinds, three ways of proof", lambda: kinds == ["app", "cli", "paper"] and proofs == [{"page"}, {"run"}, {"file"}])
    there("سلّمهم شيئاً ثانياً"); press("سلّمهم شيئاً ثانياً"); p("write", "وش تبيهم يسوّون؟", "أداة سطر أوامر تحوّل CSV إلى JSON"); time.sleep(.6); there("تفاصيل أكثر"); press("تفاصيل أكثر"); there("الطلبات للأعضاء"); press("الوقت"); time.sleep(.2); p("key", "\x1b"); p("pick", "الطلبات للأعضاء", "12"); ok("few requests, and what that means", lambda: there("بهذا العدد يتكلم واحد")); pic("limits")

def steer():
    """He speaks to them while they work, takes it back, stops them, and hands on what they are stuck at."""
    slow = {"ms": 5000}; members(claude=slow, chatgpt=slow, gemini=slow); box = "اكتب تعديلاً، أو اسألهم"
    words = lambda: [x["text"] for x in json.loads(q("select data from task where room=?", id)[0][0]).get("steers", []) if not x.get("dropped")]
    id = begin("صفحة لمقهى النخلة فيها قائمة وطلب"); ok("they begin", lambda: seen("أوقف"), 15); time.sleep(7)
    ok("nothing about it before he writes", lambda: not seen("مع أول طلب")); p("write", box, "ألوان داكنة"); ok("he chooses when and for whom", lambda: seen("قاطعهم الآن") and seen("لمين؟"))
    p("click", "وجّههم"); p("click", "اسحبه"); ok("he can take it back before anybody has it", lambda: seen("سحبته قبل ما ينرسل") or words() == [], 4); p("write", box, "استلام من الفرع فقط"); p("click", "وجّههم")
    ok("it is kept once", lambda: words()[-1:] == ["استلام من الفرع فقط"], 3); ok("no other task is made of it", lambda: len(q("select 1 from task where room=?", id)) == 1)
    ok("what became of it stays in sight", lambda: seen("توجيهك «استلام من الفرع فقط»"), 3); ok("they answer what has it in it", lambda: seen("رد على طلب فيه هذا التوجيه"), 25)
    p("write", box, "الأسعار بالريال"); time.sleep(.3); p("click", "قاطعهم الآن"); time.sleep(.3); p("click", "قاطع ووجّه")
    ok("stopping them says what is known of it", lambda: seen("ما عندنا تأكيد"), 6); p("write", box, "س"); ok("stopping is not what comes next time", lambda: seen("وجّههم"), 3)
    useless = {"ms": 300, "blank": "أنت قائد هذا الطلب"}; members(claude=useless, chatgpt=useless, gemini=useless)
    ok("the same fault from all of them stops the work", lambda: state(id) == "paused", 60); ok("one card says the step and the tries", lambda: seen("الخطوة: توزيع"))  # press.py cuts a long text short
    members(); to = next((x.split("'")[1] for x in p("list").splitlines() if x.startswith("Button") and "يسويها'" in x), ""); ok("and offers another member", lambda: to); p("click", to)
    ok("who goes on from there", lambda: seen("اعتمد الخطة"), 40); ok("with his words still there", lambda: words()[-2:] == ["استلام من الفرع فقط", "الأسعار بالريال"])

def net():
    """The map of a project: what it says is what is kept, the past can only be looked at, and nothing on it asks a member for anything."""
    shop = "متجر النخلة"; id = room(shop)[0][0]
    kept = lambda: (q("select data from task where room=?", id), q("select count(*) from message where room=?", id))
    text = lambda: [x.split("'")[1].replace("\\u200f", "") for x in p("list").splitlines() if x.count("'") > 1]
    has = lambda w: any(w in x for x in text()); was = kept(); box = "اكتب تعديلاً، أو اسألهم"
    many = lambda kind: next((int(x.split()[-1]) for x in text() if re.fullmatch(kind + r" \d+", x)), 0)
    p("click", shop); time.sleep(1); p("write", box, "مسودة قبل الشبكة"); time.sleep(.3)
    p("click", "الشبكة"); ok("the map opens", lambda: has("خريطة الشبكة"), 5); ok("it says how the work stands", lambda: has("يحتاج نظرك") and has("product-card.mjs") and has("متعثر"), 4)
    asked = at.parent / f"look-members-{at.name}/asked.txt"; asked.write_text("", encoding="utf8")  # the made-up members write in it each time that they are asked
    files = many("ملفات"); ok("and counts what is kept", lambda: files > 100 and many("رسائل") == was[1][0][0]); ok("each member is on it", lambda: all(has(w) for w in ("Claude", "ChatGPT", "Gemini")))
    p("click", "حل التعثر"); ok("what is stuck says why", lambda: has("ينتظر عقد الطلبات") and has("متوقف وراه"), 4); ok("and what can be done", lambda: has("جرّبوها مرة ثانية") and has("سلّمها لـ"))
    for mode, says in (("مباشر", "آخر ما صار"), ("النماذج", "الأشياء اللي عنده"), ("المهارات", "مهارات هذا المشروع"), ("الملفات", "آخر ما تغيّر"), ("الذاكرة", "القرارات"), ("الأداء", "وين راح الوقت")):
        p("click", "أغلق"); p("click", mode); ok("the view " + mode, lambda: has(says) or mode == "الأداء" and has("تنتظر"), 4)
    p("click", "نظرة عامة"); time.sleep(.4)
    p("write", "ابحث في الشبكة", "schema.sql"); ok("the search finds it on the map", lambda: has("schema.sql"), 4); p("click", "قائمة"); ok("and in the list", lambda: has("schema.sql، ملف، Claude"), 4)
    ok("the list has only what was asked for", lambda: not has("cart.css، ملف")); p("write", "ابحث في الشبكة", "لا يوجد شيء كذا"); ok("nothing found is said", lambda: not has("schema.sql، ملف"), 4)
    p("write", "ابحث في الشبكة", ""); p("click", "خريطة"); time.sleep(.6)
    p("click", "أول تعثر"); ok("it goes to the first stall", lambda: has("تشوف لحظة مضت") and has("ارجع للمباشر"), 4); ok("nothing of the future is there", lambda: 0 < many("ملفات") < files, 4)
    ok("the past offers nothing that changes the work", lambda: not any(has(w) for w in ("جرّبوها مرة ثانية", "سلّمها لـ", "أوقف دوره", "حل التعثر")))
    at_ = {}
    for share, clock in ((31.5, "2:0"), (81.4, "5:1")):
        p("set", "الوقت في التسجيل", str(share)); ok(f"the recording stands at {clock}", lambda: any(x.startswith(clock) and "/" in x for x in text()) and has("تشوف لحظة مضت"), 4); time.sleep(.5); at_[clock] = [many(k) for k in ("ملفات", "رسائل", "قرارات")]
    ok("each moment counts only what was there then", lambda: at_["2:0"][0] < at_["5:1"][0] <= files and all(a <= b for a, b in zip(at_["2:0"], at_["5:1"])))
    ok("and offers nothing that changes the work", lambda: not any(has(w) for w in ("جرّبوها مرة ثانية", "سلّمها لـ", "حل التعثر")))
    p("click", "السرعة 1×"); time.sleep(.3); p("click", "شغّل التسجيل"); ok("the recording plays", lambda: has("التسجيل يمشي"), 3); early = many("ملفات"); ok("and more comes as time goes", lambda: many("ملفات") > early, 15)
    ok("only the view can be paused", lambda: has("أوقف العرض"), 3); p("click", "ارجع للمباشر"); ok("and back to now", lambda: many("ملفات") == files and not has("ارجع للمباشر"), 5)
    p("click", "الشات بجانب الخريطة"); ok("the talk stands beside it with what he was writing", lambda: "مسودة قبل الشبكة" in p("list"), 4); p("click", "الشات بجانب الخريطة"); time.sleep(.4)
    p("menu", "خيارات الشبكة", "أخفِ المكتمل"); ok("what is finished can be hidden", lambda: 0 < many("ملفات") < files or has("اعرض الكل") or not has("map.svg"), 4)
    p("click", "المجلس"); time.sleep(.6); ok("the council is as he left it", lambda: "مسودة قبل الشبكة" in p("list"), 4)
    ok("nothing on the record was changed by looking", lambda: kept() == was); ok("nobody was asked for anything", lambda: asked.read_text(encoding="utf8") == "")
    p("click", "اسأل فقط"); ok("and that would have been seen: a real question is counted", lambda: asked.read_text(encoding="utf8") != "", 15); asked.unlink()
    p("click", "الشبكة"); time.sleep(.8); p("click", "حل التعثر"); ok("the small map says where he is", lambda: has("الخريطة المصغرة"), 4)
    p("write", "ابحث في الشبكة", "schema.sql"); time.sleep(.7); p("click", "schema.sql، ملف"); time.sleep(.8); p("write", "ابحث في الشبكة", ""); p("scroll", "170", "600", "-900"); time.sleep(.6)
    ok("the file tells its life from the start", lambda: has("سجل حياته"), 4)
    p("click", "من Claude إلى"); ok("a transfer tells its version, its size and which time it is", lambda: has("رقم المحاولة") and has("الإصدار") and has("الحجم"), 4)
    p("click", "روح للحظتها"); ok("and takes him to its moment", lambda: has("تشوف لحظة مضت"), 4); p("click", "ارجع للمباشر"); time.sleep(.5)
    sent = lambda: sum(1 for t in kept()[0] for c in json.loads(t[0]).get("clock") or [] if c.get("gave")); files2 = lambda: [json.loads(t[0]).get("goals") for t in kept()[0]]; before = files2()
    ok("transfers are on the record", lambda: sent() > 0); p("menu", "خيارات الشبكة", "امسح سجل الحركة"); ok("clearing it is asked about first", lambda: has("تمسح سجل الحركة؟") and sent() > 0, 4)
    p("click", "امسحه"); ok("then only the transfers go", lambda: sent() == 0 and files2() == before, 6)
    p("click", "المجلس"); time.sleep(.6); p("click", "أظهر القائمة"); time.sleep(.5); p("click", "مشروع فاضي"); time.sleep(.8); p("click", "الشبكة"); ok("an empty project says how it begins", lambda: has("الشبكة تبدأ مع أول مهمة"), 4)
    ok("with no time and no stall that never were", lambda: not has("أول تعثر") and not has("شغّل التسجيل") and not has("الوقت في التسجيل"))

{"net": net, "steer": steer, "rest": rest, "own": own, "hand": hand, "drive": drive, "update": update, "settings": settings, "phone": phone, "ship": ship, "hub": hub, "studio": studio, "aide": aide, "code": code, "chats": chats, "ways": ways, "map": work_map, "staff": staff, "usage": usage, "models": models, "recall": recall, "lab": lab, "leave": leave, "board": board, "health": health, "history": history, "rights": rights, "talk": talk, "choices": choices, "work": work, "away": away, "cut": cut, "after": after, "limit": limit, "contest": contest, "skill": skill, "journey": journey, "quota": quota, "states": states, "whole": whole}[sys.argv[2]]()
print(n, "failed"); sys.exit(n > 0)
