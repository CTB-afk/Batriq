//! The part of the settings about his phone: shut, open, a new phone at the door, and the ones he let in.
use super::{Ctx, sure, sure_risk, when};
use crate::rows::{Sheet, act, cmd};
use batriq_core::words::Lang;
use batriq_remote::Right;

/// What he chose for the phone that waits, as a list of words. Nothing written means the usual.
pub const PICKED: &str = "phone-rights";
const USUAL: &str = "write,stop";

pub fn picked(kept: &str) -> Vec<Right> {
    let l = if kept.is_empty() { USUAL } else { kept };
    l.split(',').filter_map(Right::read).collect()
}
fn words(l: Lang, r: Right) -> (&'static str, &'static str, &'static str) {
    match r {
        Right::Write => (
            l.t("Write to them", "يكتب لهم"),
            l.t("Send words and questions in a project.", "يرسل تعليمات وأسئلة داخل المشروع."),
            l.t("writes", "يكتب"),
        ),
        Right::Answer => (
            l.t("Allow and refuse", "يوافق ويرفض"),
            l.t("Answer one request at a time, while it holds.", "يرد على طلب واحد في كل مرة، ما دام صالحاً."),
            l.t("allows", "يوافق"),
        ),
        Right::Stop => {
            (l.t("Stop", "يوقف"), l.t("One task, or everything.", "مهمة وحدة، أو كل شيء."), l.t("stops", "يوقف"))
        }
    }
}
fn may(l: Lang, rights: &[Right]) -> String {
    let all: Vec<&str> = rights.iter().map(|r| words(l, *r).2).collect();
    if all.is_empty() {
        l.t("only sees", "يشوف فقط").into()
    } else {
        format!("{}{}{}", l.t("sees", "يشوف"), l.t(", ", "، "), all.join(l.t(", ", "، ")))
    }
}
pub fn page(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let p = c.e.phone_state();
    let (on, local, phones) = c.e.see(|r| (r.set.phone, r.set.local, r.phones().to_vec()));
    s.dim(l.t(
        "Follow your projects from your phone on the same network, write to them, and answer what waits for you.",
        "تابع مشاريعك من جوالك على نفس الشبكة، واكتب لهم، ورد على اللي ينتظرك.",
    ));
    if let Some(k) = &p.knock {
        let name = if k.hello.name.is_empty() { c.t("A phone", "جوال") } else { format!("«{}»", k.hello.name) };
        s.card("you", |s| {
            s.row(
                "you",
                say!(l, "{name} wants to pair", "{name} يبي يقترن"),
                say!(
                    l,
                    "Accept it only if the phone shows this number too: {}",
                    "اقبله فقط إذا الجوال يعرض نفس الرقم: {}",
                    format!("\u{2066}{}\u{2069}", k.digits)
                ),
            );
            let now = picked(&s.kept.text(PICKED));
            s.row("ok", l.t("See projects, chats and what is left", "يشوف المشاريع والمحادثات والحصص"), "");
            for r in Right::ALL {
                s.switch(&cmd(&["phone-pick", r.id()]), words(l, r).0, words(l, r).1, now.contains(&r));
            }
            s.acts([act(l.t("Accept it", "اقبله"), "phone-yes").go(), act(l.t("No", "لا"), "phone-no")]);
        });
    }
    if let Some(at) = p.at {
        s.row(
            "ok",
            l.t("On", "شغّال"),
            say!(
                l,
                "It listens on your own network only: {}",
                "يسمع على شبكتك الخاصة فقط: {}",
                format!("\u{2066}{at}\u{2069}")
            ),
        )
        .act(act(l.t("Switch it off", "اقفله"), "phone-off"));
    } else if local {
        s.row(
            "ring",
            l.t("Off in local mode", "مقفل في الوضع المحلي"),
            l.t(
                "Local mode keeps everything on this computer. Switch it off under Permissions first.",
                "الوضع المحلي يخلي كل شيء على جهازك. أوقفه من «الصلاحيات» أولاً.",
            ),
        );
    } else {
        let why = p.fault.as_deref().filter(|_| on).map(|f| c.said(f));
        let bad = why.is_some();
        s.row(
            if bad { "bad" } else { "ring" },
            if bad { l.t("The connection did not open", "ما انفتح الاتصال") } else { l.t("Off", "مقفل") },
            why.unwrap_or_else(|| c.t("No phone can reach this computer.", "ما يقدر أي جوال يوصل لهذا الجهاز.")),
        )
        .act(
            act(
                if bad { l.t("Try again", "جرّب مرة ثانية") } else { l.t("Switch it on", "شغّله") },
                if bad {
                    "phone-on".into()
                } else {
                    sure(
                        l.t("Let your phone reach this computer?", "تخلي جوالك يوصل لهذا الجهاز؟"),
                        l.t(
                            "Batriq listens on your own network only, and hears only phones you accept here. Nothing is opened to the internet. If Windows asks about the network, allow private networks only.",
                            "يسمع بطريق على شبكتك الخاصة فقط، ومن جوالات تقبلها هنا. ما ينفتح شيء على الإنترنت. إذا سألك ويندوز عن الشبكة، اسمح للشبكات الخاصة فقط.",
                        ),
                        l.t("Switch it on", "شغّله"),
                        "phone-on",
                    )
                },
            )
            .go(),
        );
    }
    if let Some((code, until)) = &p.code {
        s.card("", |s| {
            s.dim(l.t("Write these in the app on the phone:", "اكتب هذي في تطبيق الجوال:"));
            s.row(
                "dot",
                format!("\u{2066}{}\u{2069}", p.at.map_or(String::new(), |a| a.to_string())),
                l.t("Address", "العنوان"),
            );
            s.row("dot", format!("\u{2066}{code}\u{2069}"), l.t("Code", "الرمز"));
            s.dim(&say!(l, "Good for one phone, until {}.", "صالح لجوال واحد، إلى {}.", when(l, *until)));
            s.acts([act(l.t("Cancel", "ألغِ"), "phone-uncode")]);
        });
    } else if p.at.is_some() && p.knock.is_none() {
        s.acts([act(l.t("Pair a phone", "اربط جوالاً"), "phone-code").go().icon("plus")]);
    }
    if !phones.is_empty() {
        s.head(l.t("Phones you accepted", "جوالات قبلتها"));
    }
    for d in &phones {
        let rights: Vec<Right> = d.rights.iter().filter_map(|r| Right::read(r)).collect();
        let here = p.on.contains(&d.id);
        let seen = if here {
            c.t("Connected now", "متصل الآن")
        } else {
            d.seen.map_or(String::new(), |t| say!(l, "Last seen {}", "آخر مرة {}", when(l, t)))
        };
        let r = s.row(if here { "ok" } else { "ring" }, d.name.clone(), format!("{seen} · {}", may(l, &rights)));
        r.act(
            act(
                l.t("Take its access back", "ألغِ وصوله"),
                sure_risk(
                    &say!(l, "Take back the access of “{}”?", "تلغي وصول «{}»؟", d.name),
                    l.t(
                        "It is cut off now, and has to be paired again to come back.",
                        "ينقطع الآن، وما يرجع إلا باقتران جديد.",
                    ),
                    l.t("Take it back", "ألغِه"),
                    &cmd(&["phone-out", &d.id]),
                ),
            )
            .risk(),
        );
        for x in Right::ALL {
            let has = rights.contains(&x);
            let name = words(l, x).0;
            r.menu(
                act(
                    if has {
                        say!(l, "Take back: {name}", "اسحب: {name}")
                    } else {
                        say!(l, "Give: {name}", "اسمح: {name}")
                    },
                    cmd(&["phone-right", &d.id, x.id(), if has { "off" } else { "on" }]),
                )
                .icon(if has { "x" } else { "plus" }),
            );
        }
    }
    s.gap(6.0);
    s.row(
        "ring",
        l.t("The app for the phone", "تطبيق الجوال"),
        l.t(
            "Not in the stores. It is made from the “companion” folder of the project, and its Android and iPhone builds need tools this computer does not have.",
            "مو موجود في المتاجر. ينبني من مجلد companion في المشروع، ونسختا أندرويد وآيفون تحتاجان أدوات بناء غير موجودة على هذا الجهاز.",
        ),
    );
}
