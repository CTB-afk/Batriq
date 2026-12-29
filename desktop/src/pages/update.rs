//! In "about": which version this is, a newer one from a file, and the one before. In "your data": the settings in a file.
use super::{Ctx, many, sure, when};
use crate::rows::{Sheet, act, cmd};
use crate::update::{self, BROUGHT, FOLDER, TAKE, keys_in};
use batriq_core::words::Lang;
use batriq_system::update::{Channel, Fault, KEY, Release, VERSION, went};
use serde_json::Value;

fn ltr(s: &str) -> String {
    format!("\u{2066}{s}\u{2069}")
}
/// What is wrong with it, and what he can do.
pub fn fault_words(l: Lang, f: &Fault) -> String {
    match f {
        Fault::NoKey => l
            .t(
                "This build has no key to check packages with, so it takes none.",
                "هذا البناء ما فيه مفتاح يتحقق به من الحزم، فما يقبل أي حزمة.",
            )
            .into(),
        Fault::NotOne => l.t("This is not a whole Batriq package.", "هذا الملف مو حزمة سليمة لبطريق.").into(),
        Fault::Signature => {
            l.t("It is not signed by the maker of this app.", "الحزمة غير موقّعة من صاحب هذا التطبيق.").into()
        }
        Fault::OtherApp => l.t("It belongs to another app or another system.", "الحزمة لتطبيق أو نظام ثاني.").into(),
        Fault::Changed(f) => {
            say!(l, "A file in it is not the one that was signed: {}", "فيها ملف مختلف عن اللي توقّع: {}", ltr(f))
        }
        Fault::Extra(f) => say!(l, "It holds a file that was not signed: {}", "فيها ملف ما توقّع: {}", ltr(f)),
        Fault::Missing(f) => say!(l, "Something is missing from it: {}", "ناقصها: {}", ltr(f)),
        Fault::Old(v) => say!(
            l,
            "It is older than yours: {v}. To go back, use the versions kept here.",
            "أقدم من نسختك: {v}. للرجوع استخدم النسخ المحفوظة هنا."
        ),
        Fault::Same => l.t("You have this version already.", "عندك هذا الإصدار.").into(),
        Fault::Beta => l
            .t("It is a beta version, and you chose stable ones only.", "الحزمة تجريبية، وأنت مختار المستقر فقط.")
            .into(),
        Fault::Records => l.t("It cannot read records as new as yours.", "ما تقدر تقرأ سجلاتك لأنها أحدث منها.").into(),
        Fault::Step(v) => say!(l, "Update to {v} first, then to this one.", "حدّث إلى {v} أولاً، ثم إلى هذه."),
        Fault::Room => l.t("There is not enough room on the disk.", "مساحة القرص ما تكفي.").into(),
        Fault::Busy(f) => {
            say!(l, "Another program holds a file of the app: {}", "برنامج ثاني ماسك ملفاً من التطبيق: {}", ltr(f))
        }
        Fault::File(f) => say!(l, "A file could not be read or written: {}", "ملف ما انقرأ أو ما انكتب: {}", ltr(f)),
    }
}
fn channel_name(l: Lang, c: Channel) -> &'static str {
    if c == Channel::Beta { l.t("Beta", "تجريبي") } else { l.t("Stable", "مستقر") }
}
/// Two sentences: the first may end with the name of a file.
fn ended(a: &str, b: &str) -> String {
    format!("{a}{} {b}", if a.ends_with('.') { "" } else { "." })
}
fn mb(n: u64) -> String {
    ltr(&format!("{} MB", n.div_ceil(1_000_000)))
}
/// The package he looks at: what is new in it, and what will happen.
fn one(s: &mut Sheet, l: Lang, r: &Release) {
    s.row(
        "ok",
        say!(l, "Version {}", "الإصدار {}", r.version),
        say!(
            l,
            "{} · {} · signed, and yours is {VERSION}",
            "{} · {} · موقّعة، ونسختك {VERSION}",
            channel_name(l, r.channel),
            when(l, r.at)
        ),
    );
    let notes = if l == Lang::En || r.notes.ar.is_empty() { &r.notes.en } else { &r.notes.ar };
    s.card("", |s| {
        s.head(l.t("What is new", "وش الجديد"));
        if notes.is_empty() {
            s.dim(l.t("Nothing was written about it.", "ما انكتب عنها شيء."));
        }
        for n in notes.iter().take(30) {
            s.row("dot", n.clone(), "");
        }
    });
    let size: u64 = r.files.iter().map(|f| f.size).sum();
    s.row(
        "save",
        l.t("First a copy of your records and of the app you have", "أول شيء نسخة من سجلاتك ومن التطبيق الحالي"),
        say!(
            l,
            "The new one takes {}. Your projects and sign-ins are not touched.",
            "الجديد يأخذ {}. ومشاريعك وتسجيلات دخولك ما تنلمس.",
            mb(size)
        ),
    );
    s.row(
        "back",
        l.t("If it does not open, yours comes back by itself", "إذا ما انفتح، ترجع نسختك وحدها"),
        l.t(
            "Batriq closes and opens again. It takes less than two minutes.",
            "ينقفل بطريق وينفتح من جديد. أقل من دقيقتين.",
        ),
    );
    s.acts([act(l.t("Update", "حدّث"), "update-go").go(), act(l.t("Not now", "مو الحين"), "update-not")]);
}
pub fn page(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let (x, data, ch) = (update::shown(), c.e.data(), update::channel(c.prefs));
    s.head(l.t("Update", "التحديث"));
    if let Some(w) = went(data).filter(|w| w.how == "failed" || (w.how == "opened" && w.to == VERSION)) {
        let (t, n) = update::went_words(l, &w);
        s.row(if w.how == "failed" { "bad" } else { "ok" }, t, n).act(act(l.t("Got it", "تمام"), "update-heard"));
    }
    if x.step > 0 {
        let steps = [
            (l.t("A copy of your records", "نسخة من سجلاتك"), 1),
            (l.t("A copy of the app you have", "نسخة من التطبيق الحالي"), 2),
            (l.t("The new one is unpacked and checked", "نفك الجديد ونفحصه"), 3),
            (l.t("Batriq closes and opens again", "ينقفل بطريق وينفتح من جديد"), 4),
        ];
        for (t, n) in steps {
            s.row(
                if n < x.step {
                    "ok"
                } else if n == x.step {
                    "on"
                } else {
                    "ring"
                },
                t,
                "",
            );
        }
        return;
    }
    if let Some(f) = &x.bad {
        let r = s.row(
            "bad",
            l.t("This package is not used", "ما استخدمنا هذه الحزمة"),
            ended(&fault_words(l, f), l.t("Your version did not change.", "نسختك ما تغيّرت.")),
        );
        r.act(act(l.t("Got it", "تمام"), "update-not"));
    }
    if let Some((_, r)) = &x.chosen {
        return one(s, l, r);
    }
    if KEY.is_empty() {
        s.row(
            "ring",
            l.t("This build takes no packages", "هذا البناء ما يقبل حزم تحديث"),
            l.t("It was made without a key to check them with. A newer version is installed by its setup, and your data stays.", "انبنى بدون مفتاح يتحقق به منها. الإصدار الأحدث يتركّب بمثبّته، وبياناتك تبقى."),
        );
    } else {
        s.row(
            "file",
            l.t("Update from a file", "حدّث من ملف"),
            l.t(
                "Nothing is looked for or downloaded by itself, and a package has to be signed.",
                "ما ينبحث عن شيء ولا ينزل شيء وحده، والحزمة لازم تكون موقّعة.",
            ),
        )
        .act(act(l.t("Choose a file…", "اختر ملفاً…"), "update-file").go());
        let folder = c.prefs.text(FOLDER);
        if folder.is_empty() {
            s.row(
                "folder",
                l.t("A folder of updates", "مجلد للتحديثات"),
                l.t("If you keep the packages in one place.", "إذا كانت الحزم تجيك في مكان واحد."),
            )
            .act(act(l.t("Choose it…", "اختره…"), "update-folder"));
        } else {
            let r = s.row("folder", l.t("The folder of updates", "مجلد التحديثات"), ltr(&folder));
            r.act(act(l.t("Look in it", "ابحث فيه"), "update-look"));
            r.menu(act(l.t("Another folder…", "مجلد ثاني…"), "update-folder").icon("folder"));
        }
        if x.looked && x.found.is_empty() {
            s.dim(l.t("There are no packages in it.", "ما فيه حزم."));
        }
        for (f, r) in x.found.iter().take(10) {
            let name = f.file_name().unwrap_or_default().to_string_lossy();
            match r {
                Ok(r) => {
                    let fits = batriq_system::update::fits(r, VERSION, ch, batriq_storage::SCHEMA);
                    let note = match &fits {
                        Ok(()) => {
                            say!(l, "{} · {} · signed", "{} · {} · موقّعة", channel_name(l, r.channel), when(l, r.at))
                        }
                        Err(f) => fault_words(l, f),
                    };
                    let row = s.row(if fits.is_ok() { "dot" } else { "ring" }, r.version.clone(), note);
                    if fits.is_ok() {
                        row.act(act(l.t("Look at it", "شوفها"), cmd(&["update-see", &f.display().to_string()])));
                    }
                }
                Err(e) => {
                    s.row("bad", ltr(&name), fault_words(l, e));
                }
            }
        }
        s.choice(
            "update-channel",
            l.t("Which versions", "أي إصدارات"),
            l.t("A beta version comes earlier and may have faults.", "التجريبي يجي قبل، وممكن يكون فيه أخطاء."),
            vec![l.t("Stable", "المستقر").into(), l.t("Beta too", "والتجريبي").into()],
            i32::from(ch == Channel::Beta),
        );
    }
    let kept = batriq_system::update::kept(data);
    let kept: Vec<_> = kept.iter().filter(|o| o.version != VERSION).collect();
    if !kept.is_empty() {
        s.head(l.t("Versions kept here", "إصدارات محفوظة هنا"));
    }
    for o in kept {
        let size: u64 = o.files.iter().map(|f| f.size).sum();
        let what = if batriq_storage::SCHEMA > o.schema {
            say!(
                l,
                "It cannot read your records as they are now, so they go back to {}. What came after is kept as a copy among your copies.",
                "ما يقدر يقرأ سجلاتك بشكلها الحالي، فترجع مثل ما كانت {}. واللي بعدها ينحفظ مع نسخك.",
                when(l, o.at)
            )
        } else {
            l.t(
                "Your records stay as they are now. Batriq closes and opens again.",
                "سجلاتك تبقى مثل ما هي الآن. ينقفل بطريق وينفتح من جديد.",
            )
            .into()
        };
        s.row("back", o.version.clone(), say!(l, "Left {} · {}", "تركته {} · {}", when(l, o.at), mb(size))).act(act(
            l.t("Go to it", "ارجع له"),
            sure(
                &say!(l, "Go to version {}?", "ترجع للإصدار {}؟", o.version),
                &what,
                l.t("Go to it", "ارجع له"),
                &cmd(&["update-back", &o.version]),
            ),
        ));
    }
    s.dim(&say!(
        l,
        "Extension {} · protocol {} · the websites' definitions come with it",
        "الإضافة {} · البروتوكول {} · وتعريفات المواقع تجي معها",
        ltr(batriq_runtime::extension_version()),
        batriq_bridge::PROTOCOL
    ));
}
/// Is this a value that setting may have? A file may come from anywhere.
pub fn fine(k: &str, v: &Value) -> bool {
    let short = |v: &Value| v.as_str().is_some_and(|s| s.len() < 60 && !s.chars().any(char::is_control));
    if k == crate::desk::KEYS {
        return v
            .as_object()
            .is_some_and(|o| o.len() < 200 && o.iter().all(|(a, b)| a.len() < 40 && (short(b) || b.is_null())));
    }
    v.is_boolean() || v.is_number() || short(v)
}
pub fn settings(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let brought = s.kept.text(BROUGHT);
    let not = l.t(
        "Not carried: keys, sign-ins, phones and permissions. Specialists and templates have their own sharing in the tools.",
        "ما ينتقل: المفاتيح وتسجيلات الدخول والجوالات والتصريحات. والأخصائيون والقوالب لهم مشاركة خاصة في الأدوات.",
    );
    if let Ok(v) = serde_json::from_str::<Value>(&brought) {
        let take = s.kept.text(TAKE);
        s.card("you", |s| {
            s.row(
                "file",
                l.t("Settings from a file", "إعدادات من ملف"),
                l.t(
                    "Choose what you want of them. The ones you have are kept first.",
                    "اختر اللي تبغاه منها. وإعداداتك الحالية تنحفظ قبلها.",
                ),
            );
            for (part, name) in [
                ("look", l.t("The look", "المظهر")),
                ("general", l.t("General", "عام")),
                ("keys", l.t("Shortcuts", "الاختصارات")),
                ("work", l.t("How they work", "طريقة العمل")),
            ] {
                let n = if part == "work" {
                    v["work"].as_object().map_or(0, |o| o.len())
                } else {
                    keys_in(part).iter().filter(|k| !v["window"][**k].is_null()).count()
                };
                let note = if n == 0 {
                    l.t("As the app came", "مثل ما جاء التطبيق").into()
                } else {
                    many(l, n, ("choice", "choices"), ("اختيار واحد", "اختياران", "اختيارات", "اختياراً"))
                };
                s.switch(&cmd(&["settings-take", part]), name, note, take.split(',').any(|x| x == part));
            }
            s.dim(not);
            s.acts([act(l.t("Use them", "طبّقها"), "settings-use").go(), act(l.t("No", "لا"), "settings-not")]);
        });
        return;
    }
    let r = s.row("list", l.t("Your settings in a file", "إعداداتك في ملف"), not);
    r.act(act(l.t("Save them…", "احفظها…"), "settings-out"));
    r.menu(act(l.t("Open a settings file…", "افتح ملف إعدادات…"), "settings-in").icon("folder"));
    if update::may_undo(c.e.data()) {
        r.menu(act(l.t("Bring back the ones before", "رجّع اللي قبلها"), "settings-undo").icon("back"));
    }
    r.menu(
        act(
            l.t("All to how the app came", "كلها لوضعها الأصلي"),
            sure(
                l.t("Put every setting back to how the app came?", "ترجّع كل الإعدادات لوضعها الأصلي؟"),
                l.t("The look, shortcuts and how they work. Your projects, permissions, keys and members stay. You can bring your settings back.", "المظهر والاختصارات وطريقة العمل. ومشاريعك وتصريحاتك ومفاتيحك وأعضاؤك تبقى. وتقدر ترجّع إعداداتك."),
                l.t("Put them back", "رجّعها"),
                "settings-reset",
            ),
        )
        .icon("wipe"),
    );
}
