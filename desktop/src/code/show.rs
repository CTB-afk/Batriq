//! All of it as the page shows it now.
use super::side::{of, press};
use super::*;
use batriq_code::dap::Stage;
use batriq_code::find::Hit;
use batriq_code::paint::{Inks, Marks};
use batriq_code::term::Palette;
use batriq_ui::{Act as Press_, Pane, Tab, Theme};
use slint::{Color, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer};

fn ink(c: Color, full: u8) -> [u8; 4] {
    [c.red(), c.green(), c.blue(), full]
}
fn inks(a: &App) -> Inks {
    let t = a.global::<Theme>();
    let k = |c: Color| ink(c, c.alpha());
    let dark = t.get_dark();
    Inks {
        paper: k(t.get_page()),
        text: k(t.get_ink()),
        dim: k(t.get_faint()),
        line: ink(t.get_ink(), if dark { 13 } else { 10 }),
        chosen: ink(t.get_accent(), if dark { 88 } else { 62 }),
        hit: ink(t.get_warn(), if dark { 90 } else { 58 }),
        now: ink(t.get_warn(), if dark { 60 } else { 44 }),
        accent: k(t.get_accent()),
        bad: k(t.get_bad()),
        warn: k(t.get_warn()),
        good: k(t.get_good()),
    }
}
/// The sixteen colours of a terminal, all of them readable on the page.
pub fn palette(dark: bool, i: &Inks) -> Palette {
    let c = |n: u32| [(n >> 16) as u8, (n >> 8) as u8, n as u8, 255];
    let all = if dark {
        [
            0x5c5c62, 0xff9087, 0x6fd19a, 0xf0b35c, 0x7db8ff, 0xd6a2f5, 0x6fd0dc, 0xd4d4d8, 0x8e8e95, 0xffb0a9,
            0x97e3b8, 0xf7cb8d, 0xa8d0ff, 0xe5c3fa, 0x9be3ec, 0xffffff,
        ]
    } else {
        [
            0x1d1d1f, 0xb92a20, 0x1a7043, 0x8a5000, 0x0a5cc2, 0x8a3ab0, 0x0b6b78, 0x5a5a60, 0x66666c, 0x9c1c14,
            0x0f5c34, 0x6f4000, 0x0848a0, 0x702a94, 0x075561, 0x3c3c40,
        ]
    };
    Palette { all: all.map(c), paper: i.paper, ink: i.text }
}
fn picture((data, w, h, _): &(Vec<u8>, u32, u32, bool)) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(data, *w, *h))
}
/// The old list changes only where it is not the same, so nothing in sight blinks or loses its place.
fn put<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    crate::frame::same(old, new, set);
}

impl Bench {
    pub(super) fn show(&mut self) {
        // what comes while he is on another page waits until he is back
        if !self.seen()
            && self.app.upgrade().is_some_and(|a| a.global::<batriq_ui::Nav>().get_page() != "code")
            && self.ticks > 0
        {
            return;
        }
        let Some(a) = self.app.upgrade() else { return };
        let again = std::mem::take(&mut self.again);
        if again == 0 {
            return;
        }
        let i = inks(&a);
        let c = a.global::<Code>();
        if again & TEXT != 0 {
            self.show_text(&c, &i);
            // what is chosen goes with the question
            if self.w().beside.part == 4 && again & LIST == 0 && c.get_side() {
                put(c.get_aide_with(), self.chips(), |m| c.set_aide_with(m));
            }
        }
        if again & LIST != 0 {
            self.show_list(&c);
        }
        if again & LOW != 0 {
            self.show_low(&c, &i);
        }
        if again & FOOT != 0 {
            self.show_foot(&c);
        }
    }
    fn show_text(&mut self, c: &Code, i: &Inks) {
        let finding = c.get_finding();
        if finding {
            self.seek();
        }
        let mut late = false;
        let n = self.w().places.len();
        let mut panes = vec![];
        for k in 0..n {
            panes.push(self.pane(k, i, finding, &mut late));
        }
        c.set_now(self.w().now as i32);
        c.set_down(self.w().down);
        put(c.get_panes(), panes, |m| c.set_panes(m));
        let f = &self.finding;
        let found = if !finding || f.text.is_empty() {
            String::new()
        } else if !f.bad.is_empty() {
            f.bad.clone()
        } else if f.hits.is_empty() {
            self.t("Nothing found", "ما لقيت شيئاً")
        } else {
            let n = f.hits.len();
            f.now.map_or(self.t(&format!("{n} found"), &format!("{n} نتيجة")), |i| {
                self.t(&format!("{} of {n}", i + 1), &format!("{} من {n}", i + 1))
            })
        };
        c.set_found(found.into());
        c.set_case(f.ask.case);
        c.set_word(f.ask.word);
        c.set_pattern(f.ask.pattern);
        let t = &self.w().tongues;
        let offers = t
            .offers
            .iter()
            .map(|o| batriq_ui::Leaf {
                icon: o.kind.into(),
                note: o.detail.as_str().into(),
                ..super::side::leaf(o.label.as_str(), "")
            })
            .collect();
        c.set_offer(t.offer as i32);
        put(c.get_offers(), offers, |m| c.set_offers(m));
        if late {
            // the colours of the rest come in the next moment
            slint::Timer::single_shot(Duration::from_millis(8), || with(|b| b.again |= TEXT));
        }
    }
    fn pane(&mut self, k: usize, i: &Inks, finding: bool, late: &mut bool) -> Pane {
        let w = self.w();
        let tabs = w.places[k].tabs.iter().map(|r| {
            let f = w.files.get(r);
            let twice = w.places[k]
                .tabs
                .iter()
                .filter(|o| last(o) == last(r) && w.files.get(*o).is_none_or(|f| f.only.is_none()))
                .count()
                > 1;
            let name = match f.and_then(|f| f.only.as_ref()) {
                Some((n, _)) => n.clone(),
                None if twice => {
                    r.rsplitn(3, '/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/")
                }
                None => last(r).to_string(),
            };
            let tone = match f.map(|f| (f.stand, f.err.is_some())) {
                Some((Stand::Good, false)) => "",
                Some((Stand::Changed, _)) => "you",
                _ => "bad",
            };
            Tab {
                id: r.as_str().into(),
                name: name.into(),
                full: r.as_str().into(),
                dirty: f.is_some_and(|f| f.writes() && f.doc.dirty()),
                tone: tone.into(),
            }
        });
        let mut p = Pane { tabs: of(tabs.collect()), now: w.places[k].now as i32, ..Pane::default() };
        let Some(rel) = w.places[k].file().cloned() else {
            p.title = self.t("Open a file to begin", "افتح ملفاً وابدأ").into();
            p.text = self
                .t(
                    "Choose one from the list, or write its name with Ctrl P.",
                    "اختر من القائمة، أو اكتب اسمه مع Ctrl P.",
                )
                .into();
            p.acts = of(vec![
                press(self.t("Open a file", "افتح ملفاً"), "file", "open-file"),
                press(self.t("A new file", "ملف جديد"), "plus", "new-file"),
            ]);
            return p;
        };
        let Some(f) = w.files.get(&rel) else { return p };
        if f.wait {
            p.title = self.t("It is a large file, one moment…", "الملف كبير، لحظة…").into();
            return p;
        }
        if let Some(e) = &f.err {
            p.title = self.t(&format!("“{}” does not open", last(&rel)), &format!("«{}» ما ينفتح", last(&rel))).into();
            p.text = self.why(e).into();
            let mut l = vec![];
            if there(&w.root, &rel) {
                l.push(press(self.t("Show it in its folder", "أظهره في مجلده"), "folder", cmd(&["reveal", &rel])));
            }
            l.push(press(self.t("Close it", "اقفله"), "x", cmd(&["close-lost", &k.to_string(), &rel])));
            p.acts = of(l);
            return p;
        }
        match f.stand {
            Stand::Good => {}
            Stand::Changed => {
                p.bar = self
                    .t(
                        "This file was changed outside while you have unsaved changes.",
                        "الملف تغيّر برا بطريق، وعندك تعديلات ما انحفظت.",
                    )
                    .into();
                p.bar_acts = of(vec![
                    press(self.t("Compare", "قارن"), "", "compare-outside"),
                    press(self.t("Keep mine", "خلّ حقي"), "", "mine"),
                    press(self.t("Take the new one", "خذ الجديد"), "", "theirs"),
                ]);
            }
            Stand::Gone => {
                p.bar = self
                    .t(
                        "This file is no longer in the project. What is written here is still with you.",
                        "الملف ما عاد موجود في المشروع. المكتوب هنا لسه عندك.",
                    )
                    .into();
                p.bar_acts = of(vec![
                    press(self.t("Save it again", "احفظه من جديد"), "", "save"),
                    press(self.t("Close it", "اقفله"), "", cmd(&["close-lost", &k.to_string(), &rel])),
                ]);
            }
        }
        if rel == super::aide::SEE
            && let Some((s, a)) = self.see_bar()
        {
            (p.bar, p.bar_acts, p.calm) = (s.into(), of(a), true);
        }
        let mut v = self.view(k);
        let faults = self.faults_of(&rel);
        let stands = self.stands(&rel);
        let took = self.w().beside.run.as_ref().map(|r| r.now().stops).unwrap_or_default();
        let own = self.w().stops.get(&rel).cloned().unwrap_or_default();
        let known = |n: usize| took.get(&rel).and_then(|t| t.iter().find(|x| x.0 == n)).is_none_or(|x| x.1);
        let stops: Vec<(usize, bool)> = own.into_iter().map(|n| (n, known(n))).collect();
        let here = k == self.w().now;
        // the cursors of the place he is not in are its own
        let other = if here {
            None
        } else {
            self.w().places[k].seen.get(&rel).map(|s| s.sels.clone()).filter(|s| !s.is_empty())
        };
        // the words that may come, as long as he did not move from them and nothing else is offered
        let ghost = self
            .next
            .ghost
            .as_ref()
            .filter(|g| {
                here && g.0 == rel
                    && g.1 == f.doc.text_mark()
                    && self.w().tongues.offers.is_empty()
                    && f.doc.main() == Sel::at(g.2)
            })
            .map(|g| (g.2, g.3.clone()));
        let hits: &[Hit] = if finding && here { &self.finding.hits } else { &[] };
        let work = &mut self.works[self.now];
        let Some(f) = work.files.get_mut(&rel) else { return p };
        let kept = other.map(|o| {
            let o = o.iter().map(|s| Sel::span(f.doc.sound(s.anchor), f.doc.sound(s.head))).collect();
            let was = f.doc.sels.clone();
            f.doc.select(o);
            was
        });
        let marks = Marks {
            hits,
            now: self.finding.now,
            faults: &faults,
            stops: &stops,
            stands,
            changed: &f.changed,
            bare: false,
            sides: f.only.as_ref().map(|o| o.1.as_slice()),
            ghost: ghost.as_ref().map(|g| (g.0, g.1.as_str())),
        };
        let all = self.painter.tall(&f.doc, &v, false);
        let most = lowest(all, v.height);
        if v.height > 1.0 && v.top > most {
            v.top = most;
            if let Some(s) = work.places[k].seen.get_mut(&rel) {
                s.top = v.top;
            }
        }
        self.painter.widest = 0.0;
        let pic = self.painter.paint(&f.doc, &mut f.colours, &v, &marks, i);
        *late |= !pic.3;
        let side = Painter::gutter(&f.doc, &v, false);
        let head = f.doc.main().head;
        let s = self.painter.spot(&f.doc, head, &v, false);
        (p.cx, p.cy, p.ch) = (side + s.x - v.left, s.y - v.top, s.h);
        if !here || !f.writes() || s.x < v.left - 1.0 || p.cy + s.h < 0.0 || p.cy > v.height {
            p.ch = 0.0;
        }
        if here && !work.tongues.offers.is_empty() {
            let w = f.doc.word(head);
            let from = self.painter.spot(&f.doc, pos(head.line, w.start), &v, false);
            let c = self.app.upgrade();
            if let Some(c) = c.as_ref().map(|a| a.global::<Code>()) {
                c.set_offer_x(side + from.x.min(s.x) - v.left);
                c.set_offer_y(p.cy + s.h);
            }
        }
        p.page = picture(&pic);
        p.kind = "text".into();
        p.whole = if all <= v.height { all } else { all + v.height * 0.6 };
        p.wide = if v.wrap { 0.0 } else { self.painter.widest.max(v.left + v.width - side) + side };
        (p.top, p.left) = (v.top, v.left);
        p.line = f.doc.line(head.line).chars().take(2000).collect::<String>().into();
        p.name = f.only.as_ref().map_or(rel.as_str(), |o| o.0.as_str()).into();
        if let Some(w) = kept {
            f.doc.select(w);
        }
        p
    }
    fn show_list(&mut self, c: &Code) {
        let b = &self.w().beside;
        c.set_part(b.part as i32);
        let (head, acts) = self.heads();
        c.set_head(head.into());
        put(c.get_head_acts(), acts, |m| c.set_head_acts(m));
        put(c.get_rows(), self.rows(), |m| c.set_rows(m));
        let (said, yes) = self.looked();
        c.set_looked(said.into());
        c.set_look_yes(yes.into());
        let n = b.git.as_ref().map_or(0, |g| g.files.len());
        let ready = b.git.as_ref().map_or(0, |g| g.files.iter().filter(|f| f.ready != '.').count());
        let commit = if n == 0 {
            String::new()
        } else {
            let k = if ready > 0 { ready } else { n };
            self.t(&format!("Keep {k} in Git"), &format!("احفظ {k} في Git"))
        };
        c.set_commit(commit.into());
        put(c.get_steps(), self.steps(), |m| c.set_steps(m));
        let on = self.w().beside.part == 4 && c.get_side();
        let was = std::mem::replace(&mut self.desk.ui().aide, on);
        if on != was {
            self.desk.paint();
        }
        if self.w().beside.part == 4 {
            let m = super::aide::mode_name(self.desk.lang(), self.w().aide.mode);
            c.set_aide_mode(m.0.into());
            c.set_aide_says(m.1.into());
            c.set_aide_writes(self.w().aide.mode == batriq_core::aide::Mode::Agent);
            c.set_aide_by(self.by_name().into());
            put(c.get_aide_with(), self.chips(), |m| c.set_aide_with(m));
        }
    }
    fn show_low(&mut self, c: &Code, i: &Inks) {
        let part = self.w().low.part;
        c.set_low_part(part as i32);
        put(c.get_faults(), self.fault_rows(), |m| c.set_faults(m));
        let stopped = self.w().beside.run.as_ref().is_some_and(|r| matches!(r.now().stage, Stage::Stopped { .. }));
        c.set_asks(stopped);
        if !c.get_low() {
            return;
        }
        let p = palette(self.dark, i);
        self.fit();
        self.paint_low(&p);
        let (tabs, now, acts, says) = self.low_heads();
        put(c.get_screens(), tabs, |m| c.set_screens(m));
        c.set_screen_now(now as i32);
        put(c.get_low_acts(), acts, |m| c.set_low_acts(m));
        c.set_screen_says(says.into());
        if part == 1 {
            return;
        }
        let v = self.low_view();
        if v.width < 50.0 || v.height < 10.0 {
            return;
        }
        let Some(s) = &mut self.works[self.now].low.screen else { return };
        let m = Marks { bare: true, sides: Some(&s.sides), ..Marks::default() };
        let pic = self.painter.paint(&s.doc, &mut s.colours, &v, &m, i);
        c.set_screen(picture(&pic));
        let at = s.cursor.filter(|_| v.live).map(|p| self.painter.spot(&s.doc, s.doc.sound(p), &v, true));
        let side = Painter::gutter(&s.doc, &v, true);
        c.set_sx(at.map_or(0.0, |a| a.x + side));
        c.set_sy(at.map_or(0.0, |a| a.y));
        c.set_sh(at.map_or(0.0, |a| a.h));
        // what a reader of the screen says: the last lines
        let l = s.doc.lines();
        let end = l.iter().rposition(|x| !x.trim().is_empty()).map_or(0, |n| n + 1);
        c.set_screen_text(l[end.saturating_sub(12)..end].join("\n").as_str().into());
    }
    fn show_foot(&mut self, c: &Code) {
        c.set_deep(self.held == 8 && self.w().low.part == 0);
        let title = self.desk.name_of(&self.w().room);
        c.set_title(title.into());
        // ---- the bottom line ----
        let mut l: Vec<Press_> = vec![];
        let w = self.w();
        if let Some(g) = &w.beside.git {
            let mut s = g.branch.clone();
            if g.ahead > 0 {
                s += &format!(" ↑{}", g.ahead);
            }
            if g.behind > 0 {
                s += &format!(" ↓{}", g.behind);
            }
            l.push(press(s, "branch", "branch"));
        }
        let rows = c.get_faults();
        let (bad, warn) =
            rows.iter().fold((0, 0), |(a, b), r| (a + i32::from(r.tone == "bad"), b + i32::from(r.tone == "you")));
        if bad + warn > 0 {
            let s = self.t(&format!("{bad} errors, {warn} warnings"), &format!("{bad} خطأ، {warn} تنبيه"));
            l.push(Press_ { tone: if bad > 0 { "bad" } else { "you" }.into(), ..press(s, "warn", "faults") });
        }
        if w.beside.begins || w.beside.run.as_ref().is_some_and(|r| !r.ended()) {
            l.push(Press_ {
                tone: "on".into(), ..press(self.t("A run goes on", "فيه تشغيل قائم"), "play", "bug")
            });
        }
        let n = w.low.outs.iter().filter(|o| o.stop.is_some()).count();
        if n > 0 {
            l.push(Press_ {
                tone: "on".into(), ..press(self.t("Something runs", "فيه شيء يشتغل"), "on", "output")
            });
        }
        let dirty = w.files.values().filter(|f| f.writes() && f.doc.dirty()).count();
        if dirty > 0 {
            l.push(Press_ {
                tone: "you".into(),
                ..press(self.t(&format!("{dirty} not saved"), &format!("{dirty} ما انحفظ")), "", "save-all")
            });
        }
        let mut e: Vec<Press_> = vec![];
        if let Some(rel) = self.rel()
            && let Some(f) = w.files.get(&rel).filter(|f| f.reads())
        {
            let s = f.doc.main();
            let col = f.doc.line(s.head.line)[..s.head.at].chars().count() + 1;
            let many = f.doc.sels.len();
            let chosen: usize = f
                .doc
                .sels
                .iter()
                .filter(|s| !s.empty())
                .map(|s| f.doc.slice(s.from(), s.to()).chars().count())
                .take(50)
                .sum();
            let mut t = self.t(&format!("Line {}, {col}", s.head.line + 1), &format!("سطر {}، {col}", s.head.line + 1));
            if many > 1 {
                t += &self.t(&format!(" · {many} cursors"), &format!(" · {many} مؤشرات"));
            } else if chosen > 0 {
                t += &self.t(&format!(" · {chosen} chosen"), &format!(" · {chosen} محدد"));
            }
            e.push(press(t, "", "line"));
            if f.writes() {
                let tab = f.doc.indent == "\t";
                e.push(press(
                    if tab {
                        self.t("Tabs", "Tab")
                    } else {
                        self.t(&format!("{} spaces", f.doc.indent.len()), &format!("{} مسافات", f.doc.indent.len()))
                    },
                    "",
                    "",
                ));
                e.extend(self.next_state());
                e.push(self.tongue_state(&rel));
            }
        }
        put(c.get_state(), l, |m| c.set_state(m));
        put(c.get_state_end(), e, |m| c.set_state_end(m));
        // ---- the menu ----
        let his = self.desk.prefs.get(crate::desk::KEYS);
        let saves = self.desk.prefs.on("code-saves", false);
        let key = |id: &str| {
            let k = keys::key_at(&his, &keys::code(id));
            if k.is_empty() { k } else { format!(" ({k})") }
        };
        let one = |name: String, icon: &str, id: &str| press(format!("{name}{}", key(id)), icon, id);
        let mut m = vec![
            one(self.t("Open a file by its name", "افتح ملفاً باسمه"), "file", "open-file"),
            one(self.t("Save the file", "احفظ الملف"), "save", "save"),
            press(
                if saves {
                    self.t("Do not save by yourself", "لا تحفظ تلقائياً")
                } else {
                    self.t("Save by yourself while I write", "احفظ تلقائياً وأنا أكتب")
                },
                if saves { "ok" } else { "save" },
                "saves",
            ),
            one(self.t("Wrap long lines, or not", "لف الأسطر الطويلة أو لا"), "list", "wrap"),
            one(self.t("Compare with the last commit", "قارنه بآخر حفظ في Git"), "eye", "compare"),
        ];
        if self.w().places.len() > 1 {
            m.push(press(
                self.t("Beside each other, or one over the other", "جنب بعض، أو واحد فوق الثاني"),
                "list",
                "turn",
            ));
        }
        m.push(one(self.t("Nothing but the code", "الكود وحده"), "eye", "quiet"));
        m.push(one(self.t("Open it in another editor", "افتحه في محرر ثاني"), "out", "outside"));
        // that menu is the window's own, and says its words to the desk
        m.iter_mut().for_each(|a| a.id = cmd(&["code", &a.id]).into());
        put(c.get_menu(), m, |x| c.set_menu(x));
        // ---- the chooser ----
        c.set_choosing(self.chooser.is_some());
        if let Some(h) = &self.chooser {
            c.set_choose_hint(h.hint.as_str().into());
            if c.get_choose_text() != h.text {
                c.set_choose_text(h.text.as_str().into());
            }
            let l = h.shown.iter().filter_map(|i| h.all.get(*i).cloned()).collect::<Vec<_>>();
            let none = l.is_empty() && !h.all.is_empty();
            put(c.get_choices(), l, |m| c.set_choices(m));
            c.set_choice(h.now as i32);
            c.set_choose_note(
                if none {
                    self.t("Nothing of this name", "ما فيه شيء بهذا الاسم")
                } else {
                    h.note.clone()
                }
                .into(),
            );
        }
    }
}
