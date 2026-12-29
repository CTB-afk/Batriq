//! The presses of the pages of tools and templates. The engine decides; this reads the boxes and files, and says how it went.
use crate::desk::{Desk, Done, member};
use crate::pages::hub::{self, FORM, Review, Serving};
use crate::{say, told};
use batriq_core::Read;
use batriq_core::hub::{Need, Sort, Source, Template, Two};
use batriq_core::words::Lang;
use batriq_engine::hub::Picks;
use batriq_engine::{NewRoom, Rooms};
use batriq_system::mcp;
use std::path::Path;

/// Larger than this is no add-on.
const LARGEST: u64 = 4_000_000;
fn key(k: &str) -> String {
    format!("{FORM}{k}")
}
fn i_of(s: &str) -> usize {
    s.parse().unwrap_or(0)
}

impl Desk {
    fn arabic(&self) -> bool {
        self.lang() == Lang::Ar
    }
    async fn read_pack_file(&self, f: &Path) -> Result<String, String> {
        let bad = || self.t("This file cannot be read as an add-on.", "هذا الملف ما ينقرأ كإضافة.");
        if tokio::fs::metadata(f).await.map_err(|_| bad())?.len() > LARGEST {
            return Err(bad());
        }
        tokio::fs::read_to_string(f).await.map_err(|_| bad())
    }
    /// What somebody made is shown to him first. Nothing of it is taken by this.
    fn look_at_it(&self, text: String, from: String) -> Done {
        let (pack, out, sum) = self.told(Rooms::look_at_pack(&text))?;
        if pack.tools.is_empty() {
            return self.show_what_comes(text);
        }
        // what he gave the version he has is what this one begins with
        let given = self
            .engine()
            .see(|r| r.source(&pack.id).map(|s| pack.needs.iter().copied().filter(|n| s.given(*n)).collect()));
        let given = given.unwrap_or_else(|| pack.needs.iter().copied().filter(|n| *n == Need::Read).collect());
        self.ui().hub.review = Some(Review { text, pack, out, sum, from, given, tries: vec![] });
        self.goto("skills/review");
        Ok(None)
    }
    /// The skills, specialists, teams and templates in a file, by name, before he takes them.
    fn show_what_comes(&self, text: String) -> Done {
        let (p, ..) = self.told(Rooms::look_at_pack(&text))?;
        let (l, ar) = (self.lang(), self.arabic());
        let mut say_all = vec![];
        let mut one = |en: &str, ar_: &str, names: Vec<String>| {
            if !names.is_empty() {
                let more = names.len().saturating_sub(8);
                let tail = if more > 0 { say!(l, " and {more} more", " و{more} غيرها") } else { String::new() };
                say_all.push(format!(
                    "{}: {}{tail}",
                    l.t(en, ar_),
                    names.into_iter().take(8).collect::<Vec<_>>().join(l.t(", ", "، "))
                ));
            }
        };
        one("Skills", "مهارات", p.skills.iter().map(|s| s.s("name").to_string()).collect());
        one("Specialists", "وكلاء", p.staff.iter().map(|s| s.name.clone()).collect());
        one("Teams", "فرق", p.crews.iter().map(|s| s.name.clone()).collect());
        one("Templates", "قوالب", p.templates.iter().map(|t| t.name.get(ar).to_string()).collect());
        say_all.push(self.t(
            "Each can be changed or deleted after. A specialist gets no permission from the file.",
            "تقدر تعدّل أو تحذف كل واحد بعدها. والوكيل ما ياخذ أي صلاحية من الملف.",
        ));
        self.ui().hub.review = Some(Review { text, pack: p, ..Default::default() });
        self.ask_first(
            self.t("Take these in?", "تضيف هذي؟"),
            say_all.join("\n"),
            self.t("Add them", "أضفها"),
            "",
            "hub-bring-yes".into(),
        );
        Ok(None)
    }
    fn begin_server(&self, s: Source) {
        let k = self.kept();
        k.clean(
            &["name", "url", "cmd", "key-0", "key-1", "key-2", "key-3", "val-0", "val-1", "val-2", "val-3"]
                .map(key)
                .each_ref()
                .map(String::as_str),
        );
        self.goto("skills/server");
        k.write(&key("name"), s.name.get(self.arabic()));
        k.write(&key("url"), &s.url);
        k.write(
            &key("cmd"),
            &s.cmd
                .iter()
                .map(|w| if w.contains(' ') { format!("\"{w}\"") } else { w.clone() })
                .collect::<Vec<_>>()
                .join(" "),
        );
        s.keys.iter().enumerate().for_each(|(i, n)| k.write(&key(&format!("key-{i}")), n));
        self.ui().hub.serving =
            Some(Serving { address: !s.url.is_empty(), keys: s.keys.len(), source: s, said: None, signing: false });
        self.ui().hub.busy = false;
    }
    /// What he wrote about a server: it, and its secret values.
    fn written_server(&self, x: &Serving) -> Result<(Source, Vec<(String, String)>), String> {
        let t = |k: &str| self.kept().text(&key(k)).trim().to_string();
        let name = t("name");
        let mut s = x.source.clone();
        if s.name.get(self.arabic()) != name {
            s.name = Two::new(&name, &name);
        }
        (s.cmd, s.url) = (vec![], String::new());
        if x.address {
            s.url = mcp::clean_place(&t("url")).ok_or_else(|| {
                self.t(
                    "The address begins with https, or is on this computer.",
                    "العنوان يبدأ بـ https، أو يكون على جهازك.",
                )
            })?;
        } else {
            s.cmd = mcp::split_command(&t("cmd"));
        }
        let mut l = vec![];
        for i in 0..x.keys {
            let n = t(&format!("key-{i}"));
            let odd = |c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-');
            if n.is_empty() {
                continue;
            }
            if n.contains(odd) || n.len() > 80 {
                return Err(self.t(
                    "The name of a value is letters and numbers only.",
                    "اسم القيمة السرية حروف إنجليزية وأرقام فقط.",
                ));
            }
            l.push((n, t(&format!("val-{i}"))));
        }
        s.keys = l.iter().map(|x| x.0.clone()).collect();
        Ok((s, l))
    }
    /// The words of a template as they stand in the boxes now.
    fn written_steps(&self, t: &Template) -> Vec<String> {
        let own = |i: usize| {
            if t.kind == "flow" { t.steps.get(i) } else { Some(&t.text) }
                .map_or("", |x| x.get(self.arabic()))
                .to_string()
        };
        (0..hub::boxes(t))
            .map(|i| self.kept().draft(&key(&format!("t-{i}"))).unwrap_or_else(|| own(i)).trim().to_string())
            .collect()
    }
    /// The presses of these pages. `None`: it is not one of them.
    pub(crate) async fn on_hub(&self, p: &[String]) -> Option<Done> {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        if !["hub-", "mcp-", "tpl-"].iter().any(|x| at(0).starts_with(x)) {
            return None;
        }
        Some(self.do_hub(p).await)
    }
    async fn do_hub(&self, p: &[String]) -> Done {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let e = self.engine().clone();
        let id = at(1).to_string();
        let last = p.last().map_or("", String::as_str);
        let l = self.lang();
        match at(0) {
            // ---- adding ----
            "hub-look" => {
                let Some((text, _)) = hub::examples().into_iter().find(|x| x.1.id == id) else { return Ok(None) };
                return self.look_at_it(text, self.t("came with the app", "جاهزة مع التطبيق"));
            }
            "hub-file" | "hub-bring" => {
                let Some(f) = self.choose(&["batriq", "json"]).await else { return Ok(None) };
                let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
                return self
                    .look_at_it(self.read_pack_file(&f).await?, say!(l, "from the file {name}", "من الملف {name}"));
            }
            "hub-folder" => {
                let Some(dir) = self.choose_folder().await else { return Ok(None) };
                let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let text = self.told(batriq_runtime::Engine::joined(&dir))?;
                return self.look_at_it(text, say!(l, "from the folder {name}", "من المجلد {name}"));
            }
            "hub-pasted" => {
                let text = self.kept().text(&key("paste"));
                let r = self.look_at_it(text, self.t("pasted by you", "ألصقته أنت"));
                if r.is_ok() {
                    self.kept().clean(&[&key("paste")]);
                }
                return r;
            }
            "hub-give" => {
                if let (Some(n), Some(r)) = (Need::of(at(1)), &mut self.ui().hub.review) {
                    r.given.retain(|x| *x != n);
                    if last == "on" {
                        r.given.push(n);
                    }
                }
            }
            "hub-try" => {
                let Some(r) = self.ui().hub.review.clone() else { return Ok(None) };
                let t = e.try_addon(&r.pack, at(1)).await;
                if let Some(r) = &mut self.ui().hub.review {
                    r.tries.retain(|x| x.tool != t.tool);
                    r.tries.push(t);
                }
            }
            "hub-take" => {
                let Some(r) = self.ui().hub.review.clone() else { return Ok(None) };
                let had = e.see(|x| x.source(&r.pack.id).is_some());
                let id = self.told(e.act(|x| x.add_addon(&r.text, &r.given, &r.from)))?;
                self.ui().hub.review = None;
                self.goto(&format!("skills/tool/{id}"));
                if !(r.pack.skills.is_empty()
                    && r.pack.staff.is_empty()
                    && r.pack.crews.is_empty()
                    && r.pack.templates.is_empty())
                {
                    return self.show_what_comes(r.text);
                }
                return if had {
                    told!(self, "Updated.", "تحدّثت.")
                } else {
                    told!(self, "Installed. It asks you before each use.", "تركّبت. وتسألك قبل كل استخدام.")
                };
            }
            "hub-bring-yes" => {
                let Some(r) = self.ui().hub.review.take() else { return Ok(None) };
                let b = self.told(e.act(|x| x.bring_pack(&r.text)))?;
                self.ui().over = None;
                self.goto("skills/templates");
                let (k, s, c, t) = (b.skills, b.staff, b.crews, b.templates);
                return Ok(Some(say!(
                    l,
                    "Added: {k} skills, {s} specialists, {c} teams, {t} templates.",
                    "انضاف: مهارات {k}، وكلاء {s}، فرق {c}، قوالب {t}."
                )));
            }
            "hub-keyed" => {
                if std::mem::replace(&mut self.ui().hub.busy, true) {
                    return Ok(None); // pressed twice
                }
                self.ui().hub.refused.clear();
                self.paint();
                let k = self.kept();
                let r = e.keep_keyed(&id, &k.text(&key("home")), &k.text(&key("token"))).await;
                self.ui().hub.busy = false;
                if let Err(e) = r {
                    self.ui().hub.refused = e.text;
                    return Ok(None);
                }
                k.clean(&[key("token").as_str(), key("home").as_str()]);
                if self.ui().path.get(1).is_some_and(|p| p == "keyed") {
                    self.goto(&format!("skills/tool/{id}"));
                }
                return told!(self, "Connected. Each of its tools asks you first.", "توصّل. وكل أداة منه تسألك أول.");
            }
            "hub-ready" => {
                self.told(e.act(|r| r.add_ready(&id)))?;
                self.goto(&format!("skills/tool/{id}"));
            }

            // ---- one of them ----
            "hub-on" => self.told(e.act(|r| r.set_source(&id, last == "on")))?,
            "hub-need" => {
                if let Some(n) = Need::of(at(2)) {
                    self.told(e.act(|r| r.set_need(&id, n, last == "on")))?;
                }
            }
            "hub-rule" => self.told(e.act(|r| r.set_tool(&id, at(2), hub::rule_of(i_of(last)))))?,
            "hub-version" => {
                self.told(e.act(|r| r.use_release(&id, at(2))))?;
                let v = at(2);
                return Ok(Some(say!(l, "Version {v} is in use now.", "الإصدار {v} هو المستخدم الآن.")));
            }
            "hub-drop" => {
                e.drop_source(&id);
                self.ui().over = None;
                self.goto("skills/tools");
                return told!(self, "Removed.", "انزالت.");
            }
            "hub-here" => {
                let room = self.room();
                self.told(e.act(|r| r.set_tools_here(&room, &id, last == "on")))?;
            }

            // ---- servers ----
            "mcp-new" => {
                let url = if id == "Figma" { "http://127.0.0.1:3845/mcp" } else { "" };
                self.begin_server(Source {
                    name: Two::new(&id, &id),
                    sort: Sort::Server,
                    url: url.into(),
                    ..Default::default()
                });
            }
            "mcp-edit" => {
                if let Some(s) = e.see(|r| r.source(&id).cloned()) {
                    self.begin_server(s);
                }
            }
            "mcp-where" => {
                if let Some(x) = &mut self.ui().hub.serving {
                    (x.address, x.said) = (i_of(at(1)) == 1, None);
                }
            }
            "mcp-sign" => {
                let Some(mut x) = self.ui().hub.serving.clone() else { return Ok(None) };
                let url = self.kept().text(&key("url"));
                x.source.url = mcp::clean_place(&url).ok_or_else(|| {
                    self.t(
                        "The address begins with https, or is on this computer.",
                        "العنوان يبدأ بـ https، أو يكون على جهازك.",
                    )
                })?;
                let set = |r: Option<String>, on: bool| {
                    if let Some(y) = &mut self.ui().hub.serving {
                        (y.signing, y.said) = (on, r.map(Err));
                        y.source.url = x.source.url.clone();
                    }
                };
                set(None, true);
                self.paint();
                let r = e.take_seat(&x.source).await;
                set(r.as_ref().err().map(|e| e.text.clone()), false);
                if r.is_ok() {
                    return told!(self, "Signed in. Test it now, or keep it.", "تم الدخول. اختبره الآن، أو احفظه.");
                }
            }
            "mcp-sign-stop" => e.stop_signing(),
            "mcp-sign-out" => {
                if let Some(x) = self.ui().hub.serving.clone() {
                    e.leave_seat(&x.source);
                }
            }
            "mcp-key" => {
                if let Some(x) = &mut self.ui().hub.serving {
                    x.keys = (x.keys + 1).min(4);
                }
            }
            "mcp-test" | "mcp-keep" => {
                let Some(x) = self.ui().hub.serving.clone() else { return Ok(None) };
                if std::mem::replace(&mut self.ui().hub.busy, true) {
                    return Ok(None); // pressed twice
                }
                let done = |me: &Desk| me.ui().hub.busy = false;
                let (s, secrets) = match self.written_server(&x) {
                    Ok(x) => x,
                    Err(e) => {
                        done(self);
                        return Err(e);
                    }
                };
                self.paint();
                if at(0) == "mcp-test" {
                    let r = e.try_server(&s, &secrets).await;
                    done(self);
                    if let Some(x) = &mut self.ui().hub.serving {
                        x.said = Some(r.map_err(|e| e.text));
                    }
                    return Ok(None);
                }
                let r = e.keep_server(s, secrets).await;
                done(self);
                match r {
                    Ok(id) => {
                        self.kept().clean(
                            &(0..4)
                                .map(|i| key(&format!("val-{i}")))
                                .collect::<Vec<_>>()
                                .iter()
                                .map(String::as_str)
                                .collect::<Vec<_>>(),
                        );
                        // he may have gone elsewhere while it was reached
                        if self.ui().path.get(1).is_some_and(|p| p == "server") {
                            self.goto(&format!("skills/tool/{id}"));
                        }
                        self.ui().hub.serving = None;
                        return told!(
                            self,
                            "Connected. Each of its tools asks you first.",
                            "توصّل. وكل أداة منه تسألك أول."
                        );
                    }
                    Err(e) => {
                        if let Some(x) = &mut self.ui().hub.serving {
                            x.said = Some(Err(e.text));
                        }
                    }
                }
            }
            "mcp-again" => {
                let n = e.renew_server(&id).await;
                let n = self.told(n)?;
                return Ok(Some(say!(l, "It answered. Its tools: {n}", "رد. عدد أدواته: {n}")));
            }

            // ---- templates ----
            "tpl-kind" => self.kept().typed("tpl-kind", at(1)),
            "tpl-from" => {
                let t = e.see(|r| r.template_of(&id));
                self.goto("skills/template/new");
                self.ui().hub.draft = t;
            }
            "tpl-keep" => {
                let path = self.ui().path.get(2).cloned().unwrap_or_default();
                let old = if path == "new" { self.ui().hub.draft.clone() } else { e.see(|r| r.template(&path)) };
                let Some(mut t) = old else { return Ok(None) };
                let said_ = self.written_steps(&t);
                let word = |k: &str, was: &Two| {
                    self.kept().draft(&key(k)).map_or_else(|| was.clone(), |t| Two::new(t.trim(), t.trim()))
                };
                (t.name, t.about) = (word("t-name", &t.name), word("t-about", &t.about));
                let two = |s: &String| Two::new(s, s);
                if t.kind == "flow" {
                    t.steps = said_.iter().filter(|s| !s.is_empty()).map(two).collect();
                } else {
                    t.text = said_.first().map(two).unwrap_or_default();
                }
                self.told(e.act(|r| r.keep_template(t)))?;
                self.ui().hub.draft = None;
                self.goto("skills/templates");
                return told!(self, "Kept.", "انحفظ.");
            }
            "tpl-drop" => {
                e.act(|r| r.drop_template(&id));
                self.ui().over = None;
                self.goto("skills/templates");
                return told!(self, "Deleted.", "انحذف.");
            }
            "tpl-go" => {
                let Some(t) = e.see(|r| r.template(&id)) else { return Ok(None) };
                let steps = self.written_steps(&t);
                if t.kind != "flow" {
                    let text = steps.into_iter().next().unwrap_or_default();
                    self.goto("start");
                    self.typed(crate::pages::home::IDEA, &text);
                    self.put_idea(&text);
                    return Ok(None);
                }
                if steps.iter().any(|s| s.contains('…')) {
                    return Err(self.t("Fill in where there are dots first.", "عبّ مكان النقاط أول."));
                }
                let room = if at(2).is_empty() {
                    let mut team = vec![];
                    for m in self.ctx(crate::pages::home::starters) {
                        team.push(member(&m)?);
                    }
                    let title = t.name.get(self.arabic()).to_string();
                    self.told(e.act(|r| r.create(NewRoom { title, team, ..Default::default() })))?
                } else {
                    at(2).to_string()
                };
                let n = self.told(e.act(|r| r.use_flow(&room, &steps)))?;
                self.open_room(&room);
                return Ok(Some(say!(
                    l,
                    "Steps in line: {n}. Each waits for the one before.",
                    "الخطوات في الدور: {n}. وكل خطوة تنتظر اللي قبلها."
                )));
            }

            // ---- out in a file ----
            "hub-out" => {
                let k = hub::share_key(at(1), at(2));
                self.kept().typed(&k, if last == "on" { "1" } else { "" });
            }
            "hub-save" => {
                let all = e.see(|r| hub::sharable(r, l));
                let of = |kind: &str| -> Vec<String> {
                    all.iter()
                        .filter(|x| x.0 == kind && self.kept().text(&hub::share_key(kind, &x.1)) == "1")
                        .map(|x| x.1.clone())
                        .collect()
                };
                let picks =
                    Picks { skills: of("skill"), staff: of("staff"), crews: of("crew"), templates: of("template") };
                let text = self.told(e.see(|r| r.pack_of(&picks, &self.t("From Batriq", "من بطريق"))))?;
                if self.save_as("batriq-share.batriq", text.into_bytes()).await? {
                    self.goto("skills/templates");
                    return told!(self, "Saved. It is on your computer only.", "انحفظ. وهو على جهازك فقط.");
                }
            }
            _ => return Ok(None),
        }
        Ok(None)
    }
}
