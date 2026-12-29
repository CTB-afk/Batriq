//! Specialists he writes: each has a name, a manner and duties, and works with the mind of one of the members. And what is said in a meeting.
use crate::experts::kind_of;
use crate::model::{Goal, Op, Rule, Who, saved};
use crate::text::{head, trim};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

saved!(Staff {
    id: String,
    name: String,
    /// Which of the ready ones it was made from.
    trade: String,
    /// Its picture: a drawn sign and a colour, as a skill has.
    icon: String,
    hue: String,
    about: String,
    manner: String,
    duties: Vec<String>,
    /// The kinds of pieces that go to it, by `KINDS`.
    kinds: Vec<String>,
    /// It looks at the others' work.
    checks: bool,
    by: Option<Who>,
    /// Whose mind it takes when the first is out.
    other: Option<Who>,
    /// A model of the first one's own.
    model: Option<String>,
    /// These only narrow what the project allows.
    rules: IndexMap<Op, Rule>,
    at: String,
});
saved!(Crew { id: String, name: String, staff: Vec<String>, lead: Option<String> });

saved!(Seat { by: Option<Who>, staff: Option<String>, name: String });
saved!(Line { seat: usize, round: u32, text: String, ok: Option<bool>, lost: bool, by: Option<Who> });
saved!(
    /// What came of a meeting. Whatever its writer left out stays empty.
    Minutes { decided: String, proofs: Vec<String>, apart: Vec<String>, risks: Vec<String>, yes: u32, no: u32 }
);
saved!(
    /// A meeting, or answers that were written apart.
    Meet {
        seats: Vec<Seat>,
        /// They stop there even if they do not agree.
        rounds: u32,
        /// Each answers alone, and he chooses.
        rival: bool,
        /// Without their names until he chose.
        blind: bool,
        shown: bool,
        lines: Vec<Line>,
        /// How the answers are laid before him, so that the place tells nothing.
        order: Vec<usize>,
        pick: Option<usize>,
        /// They are being made into one.
        merge: bool,
        /// What the project's own tests said when they met: this comes before any vote.
        facts: Vec<String>,
        minutes: Option<Minutes>,
    }
);

pub const KINDS: [&str; 4] = ["pages", "style", "code", "docs"];
pub const MOST: usize = 24;
pub const ROUNDS: u32 = 4;

/// The kind of a piece, as a specialist is chosen by it. None: nobody writes it.
pub fn kind(g: &Goal) -> Option<&'static str> {
    if g.image() {
        return None;
    }
    Some(match kind_of(g) {
        "صفحات" => "pages",
        "تنسيق" | "أيقونات" | "شعارات" => "style",
        "برمجة" => "code",
        _ => "docs",
    })
}
impl Staff {
    pub fn never(&self, op: Op) -> bool {
        self.rules.get(&op) == Some(&Rule::Never)
    }
    pub fn makes(&self, g: &Goal) -> bool {
        !self.never(Op::Write) && kind(g).is_some_and(|k| self.kinds.iter().any(|x| x == k))
    }
    /// What is told before every turn of it. The rules of the team stay above it.
    pub fn role(&self) -> String {
        let mut l = vec![format!(
            "تعمل في هذا الدور بصفة «{}»{}.",
            self.name,
            if self.about.is_empty() { String::new() } else { format!("، والتخصص: {}", self.about) }
        )];
        if !self.manner.is_empty() {
            l.push(format!("الأسلوب: {}", self.manner));
        }
        if !self.duties.is_empty() {
            l.push(format!("المسؤوليات:\n- {}", self.duties.join("\n- ")));
        }
        l.push("هذه الصفة تحدد ما تنتبه له، ولا تغيّر المطلوب منك ولا شكل الرد ولا حدودك المكتوبة تحت.".into());
        l.join("\n")
    }
    /// What he wrote, in its place and of a length that can be sent each time.
    pub fn tidy(mut self) -> Staff {
        let one = |s: &str, n: usize| trim(head(trim(s), n)).replace('\n', " ");
        self.name = one(&self.name, 40);
        self.about = one(&self.about, 160);
        self.manner = one(&self.manner, 240);
        self.duties = self.duties.iter().map(|d| one(d, 160)).filter(|d| !d.is_empty()).take(8).collect();
        self.kinds.retain(|k| KINDS.contains(&k.as_str()));
        self.kinds.dedup();
        if self.other == self.by {
            self.other = None;
        }
        self
    }
}

/// Ready ones he can take and change. In both languages, for they are shown before they are his.
pub struct Ready {
    pub trade: &'static str,
    pub icon: &'static str,
    pub name: (&'static str, &'static str),
    pub about: (&'static str, &'static str),
    pub manner: (&'static str, &'static str),
    pub duties: (&'static [&'static str], &'static [&'static str]),
    pub kinds: &'static [&'static str],
    pub checks: bool,
    pub by: Who,
    pub other: Who,
}
pub const READY: [Ready; 8] = [
    Ready {
        trade: "lead",
        icon: "flag",
        name: ("Project manager", "مدير المشروع"),
        about: ("Dividing the work and keeping to what was asked", "توزيع الشغل والالتزام بالمطلوب"),
        manner: ("Short and decided, and gives a reason for each choice", "مختصر وحاسم، ويذكر سبب كل قرار"),
        duties: (
            &[
                "Turns the request into pieces that can each be checked",
                "Leaves out what was not asked for",
                "Says early what may delay the work",
            ],
            &["يحوّل الطلب إلى مهام يقدر أحد يفحصها", "يستبعد ما لم يُطلب", "يذكر مبكراً ما قد يؤخر الشغل"],
        ),
        kinds: &[],
        checks: false,
        by: Who::Claude,
        other: Who::Chatgpt,
    },
    Ready {
        trade: "analyst",
        icon: "chart",
        name: ("Analyst", "محلل"),
        about: ("Requirements, numbers and comparisons", "المتطلبات والأرقام والمقارنات"),
        manner: ("Asks what each number stands on", "يسأل عن أساس كل رقم"),
        duties: (
            &["Writes what is known apart from what is assumed", "Shows how each result was reached"],
            &["يفصل المعروف عن المفترض", "يبيّن كيف وصل لكل نتيجة"],
        ),
        kinds: &["docs"],
        checks: false,
        by: Who::Gemini,
        other: Who::Claude,
    },
    Ready {
        trade: "engineer",
        icon: "layers",
        name: ("Software architect", "مهندس الحل"),
        about: ("The parts of the system and how they meet", "أجزاء النظام وكيف تتصل"),
        manner: ("Chooses the simplest that lasts", "يختار أبسط حل يدوم"),
        duties: (
            &["Looks at whether the files agree with each other", "Refuses a part that is not needed now"],
            &["يفحص اتفاق الملفات مع بعضها", "يرفض أي جزء ما له حاجة الآن"],
        ),
        kinds: &["code"],
        checks: true,
        by: Who::Claude,
        other: Who::Chatgpt,
    },
    Ready {
        trade: "designer",
        icon: "palette",
        name: ("Interface designer", "مصمم واجهات"),
        about: ("Layout, colour and reading, in Arabic and English", "الترتيب والألوان والقراءة، بالعربي والإنجليزي"),
        manner: ("Calm, and counts the spaces", "هادئ، ويحسب المسافات"),
        duties: (
            &["Every size from a phone to a wide screen", "Contrast that can be read, and one clear button"],
            &["كل المقاسات من الجوال إلى الشاشة العريضة", "تباين مقروء وزر أساسي واحد واضح"],
        ),
        kinds: &["style"],
        checks: false,
        by: Who::Gemini,
        other: Who::Claude,
    },
    Ready {
        trade: "coder",
        icon: "code",
        name: ("Programmer", "مبرمج"),
        about: ("Pages and logic that work as they are asked to", "صفحات ومنطق يشتغل كما طُلب"),
        manner: ("Careful, and leaves nothing half done", "دقيق وما يترك شيء ناقص"),
        duties: (
            &["Handles what is empty, wrong or slow", "Adds no library without a reason"],
            &["يتعامل مع الفارغ والخاطئ والبطيء", "ما يضيف مكتبة بلا سبب"],
        ),
        kinds: &["pages", "code"],
        checks: false,
        by: Who::Claude,
        other: Who::Chatgpt,
    },
    Ready {
        trade: "tester",
        icon: "check",
        name: ("Tester", "مختبِر"),
        about: ("Rare cases, and what a person really presses", "الحالات النادرة، وما يضغطه الشخص فعلاً"),
        manner: ("Wants a proof for each judgement", "يطلب دليلاً على كل حكم"),
        duties: (
            &["Goes through each condition by itself", "Writes how the fault can be seen again"],
            &["يمر على كل شرط وحده", "يكتب كيف يتكرر العيب"],
        ),
        kinds: &[],
        checks: true,
        by: Who::Chatgpt,
        other: Who::Gemini,
    },
    Ready {
        trade: "security",
        icon: "lock",
        name: ("Security reviewer", "مراجع أمان"),
        about: ("Secrets, unchecked input and wide permissions", "الأسرار والمدخلات غير المفحوصة والصلاحيات الواسعة"),
        manner: ("Suspicious, and precise about the line", "شكّاك، ويحدد السطر بالضبط"),
        duties: (
            &["Looks for keys and personal data in the files", "Follows each input to where it is used"],
            &["يدوّر على المفاتيح والبيانات الشخصية في الملفات", "يتتبع كل مدخل إلى مكان استخدامه"],
        ),
        kinds: &[],
        checks: true,
        by: Who::Claude,
        other: Who::Chatgpt,
    },
    Ready {
        trade: "release",
        icon: "box",
        name: ("Release keeper", "مسؤول الإصدار"),
        about: ("What is handed over, and how it is put back", "ما يُسلَّم، وكيف يُرجع عنه"),
        manner: ("Orderly, with a list for everything", "مرتب، وعنده قائمة لكل شيء"),
        duties: (
            &["Writes how to run it and what changed", "Publishes nothing: that is the owner's"],
            &["يكتب طريقة التشغيل وما تغيّر", "ما ينشر شيئاً: النشر لصاحب المشروع"],
        ),
        kinds: &["docs"],
        checks: false,
        by: Who::Chatgpt,
        other: Who::Claude,
    },
];
/// Ready teams, by the trades in them. The first leads.
pub const TEAMS: [((&str, &str), &[&str]); 4] = [
    (("A whole product", "منتج كامل"), &["lead", "engineer", "designer", "coder", "tester"]),
    (("Interface", "الواجهة"), &["designer", "coder", "tester"]),
    (("Safety review", "مراجعة الأمان"), &["engineer", "security", "tester"]),
    (("Handing over", "التسليم والإصدار"), &["lead", "tester", "release"]),
];
impl Ready {
    pub fn of(trade: &str) -> Option<&'static Ready> {
        READY.iter().find(|r| r.trade == trade)
    }
    pub fn staff(&self, arabic: bool) -> Staff {
        let t = |x: (&str, &str)| if arabic { x.1 } else { x.0 }.to_string();
        let duties = if arabic { self.duties.1 } else { self.duties.0 };
        let mut rules = IndexMap::new();
        if self.kinds.is_empty() {
            rules.insert(Op::Write, Rule::Never);
            rules.insert(Op::Commands, Rule::Never);
        }
        Staff {
            name: t(self.name),
            trade: self.trade.into(),
            icon: self.icon.into(),
            hue: match self.trade {
                "analyst" | "tester" => "teal",
                "designer" | "release" => "rose",
                "coder" => "violet",
                "engineer" | "security" => "graphite",
                _ => "",
            }
            .into(),
            about: t(self.about),
            manner: t(self.manner),
            duties: duties.iter().map(|x| x.to_string()).collect(),
            kinds: self.kinds.iter().map(|x| x.to_string()).collect(),
            checks: self.checks,
            by: Some(self.by),
            other: Some(self.other),
            rules,
            ..Default::default()
        }
    }
}

impl Minutes {
    /// Reads what the writer put under each heading.
    pub fn read(text: &str) -> Minutes {
        let mut m = Minutes::default();
        let mut at = "";
        for line in text.lines() {
            let line = trim(line);
            let bare = line.trim_matches(|c: char| "*_#-• ".contains(c));
            let (key, rest) = bare.split_once([':', '：']).unwrap_or((bare, ""));
            let key = key.trim_matches(|c: char| "*_ ".contains(c));
            let head = ["القرار", "الأدلة", "الخلاف", "المخاطر"].into_iter().find(|h| *h == key);
            let said = match head {
                Some(h) => {
                    at = h;
                    rest.trim_matches(|c: char| "*_ ".contains(c))
                }
                None => bare,
            };
            if said.is_empty() || ["لا شيء", "لا يوجد", "لا يوجد."].contains(&said) {
                continue;
            }
            let said = head_of(said);
            match at {
                "القرار" if m.decided.is_empty() => m.decided = said,
                "القرار" => m.decided = format!("{} {said}", m.decided),
                "الأدلة" => m.proofs.push(said),
                "الخلاف" => m.apart.push(said),
                "المخاطر" => m.risks.push(said),
                _ => {}
            }
        }
        for l in [&mut m.proofs, &mut m.apart, &mut m.risks] {
            l.truncate(8);
        }
        m
    }
}
fn head_of(s: &str) -> String {
    head(s, 400).to_string()
}
impl Meet {
    pub fn said(&self, round: u32) -> impl Iterator<Item = &Line> {
        self.lines.iter().filter(move |l| l.round == round)
    }
    pub fn name(&self, seat: usize) -> &str {
        self.seats.get(seat).map_or("", |s| s.name.as_str())
    }
    /// The last word of each who said anything.
    pub fn last(&self) -> Vec<&Line> {
        let of = |i: usize| self.lines.iter().rev().find(|l| l.seat == i && !l.lost);
        (0..self.seats.len()).filter_map(of).collect()
    }
    /// The answers as they are laid before him.
    pub fn answers(&self) -> Vec<&Line> {
        let of = |i: &usize| self.lines.iter().find(|l| l.seat == *i && !l.lost);
        self.order.iter().filter_map(of).collect()
    }
    /// How many agree and how many object, by the last word of each.
    pub fn votes(&self) -> (u32, u32) {
        let l = self.last();
        let n = |ok| l.iter().filter(|x| x.ok == Some(ok)).count() as u32;
        (n(true), n(false))
    }
    pub fn hidden(&self) -> bool {
        self.rival && self.blind && !self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_ready_ones_are_whole() {
        for r in &READY {
            let (a, e) = (r.staff(true).tidy(), r.staff(false).tidy());
            assert!(!a.name.is_empty() && !e.name.is_empty() && a.duties.len() == e.duties.len());
            assert!(a.other.is_some() && a.by != a.other, "{}", r.trade);
            assert!(!a.kinds.is_empty() || a.checks || r.trade == "lead", "{} has something to do", r.trade);
            // who makes nothing may write nothing
            assert_eq!(a.never(Op::Write), a.kinds.is_empty());
            assert!(a.role().contains(&a.name) && a.role().len() < 1500);
        }
        for (_, l) in TEAMS {
            assert!(l.iter().all(|t| Ready::of(t).is_some()));
        }
    }
    #[test]
    fn the_minutes_are_read_and_what_is_missing_stays_empty() {
        let m = Minutes::read(
            "**القرار:** نؤجل الإطلاق\n\nالأدلة:\n- اختبار السعر فشل\n- الضريبة ناقصة\nالخلاف: لا شيء\nالمخاطر:\n- تأخير يومين",
        );
        assert_eq!(m.decided, "نؤجل الإطلاق");
        assert_eq!((m.proofs.len(), m.apart.len(), m.risks.clone()), (2, 0, vec!["تأخير يومين".to_string()]));
        assert_eq!(Minutes::read("كلام بلا عناوين"), Minutes::default());
    }
    #[test]
    fn a_piece_goes_to_who_makes_its_kind() {
        let g = |f: &str| Goal { file: Some(f.into()), ..Default::default() };
        let of = |t: &str| Ready::of(t).unwrap().staff(true);
        assert!(
            of("coder").makes(&g("index.html")) && of("coder").makes(&g("a.js")) && !of("coder").makes(&g("a.css"))
        );
        assert!(of("designer").makes(&g("a.css")) && of("release").makes(&g("README.md")));
        assert!(!of("tester").makes(&g("index.html")));
        let long = Staff {
            name: "س".repeat(90),
            duties: vec![" ".into(), "أ\nب".into()],
            by: Some(Who::Claude),
            other: Some(Who::Claude),
            ..Default::default()
        }
        .tidy();
        assert_eq!((long.name.chars().count(), long.duties.clone(), long.other), (40, vec!["أ ب".to_string()], None));
    }
}
