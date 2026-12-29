//! The presses of getting a project ready. The engine allows and does it; this passes on what he chose, and keeps to this computer.
use crate::desk::{Desk, Done};
use crate::pages::ship::{BUMPS, Shipping, WORDS};
use crate::{say, told};
use batriq_code::git;
use batriq_core::ship::{Step, Wants, commit_words};
use batriq_system::shell;
use batriq_system::ship::{keys_in, may_go};

impl Desk {
    fn shipping<T>(&self, f: impl FnOnce(&mut Shipping) -> T) -> T {
        let room = self.room();
        let mut ui = self.ui();
        if ui.ship.room != room {
            ui.ship = Shipping { room, bump: 1, ..Default::default() };
        }
        f(&mut ui.ship)
    }
    fn begin_ship(&self, mark: String) -> Done {
        let id = self.room();
        let x = self.shipping(|x| x.clone());
        let wants = Wants {
            bump: BUMPS[x.bump.min(2)].into(),
            untested: x.untested,
            out: x.out,
            fine: x.fine,
            mark,
            ..Default::default()
        };
        self.told(self.engine().act(|r| r.ship(&id, wants)))?;
        self.shipping(|x| (x.plan, x.commit) = (false, None));
        Ok(None)
    }
    /// `p` are the parts of the press. None: it is none of these.
    pub(crate) async fn on_ship(&self, p: &[String]) -> Option<Done> {
        if !p.first()?.starts_with("ship-") {
            return None;
        }
        Some(self.do_ship(p).await)
    }
    async fn do_ship(&self, p: &[String]) -> Done {
        let (e, l, id) = (self.engine(), self.lang(), self.room());
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let last = e.see(|r| r.get(&id).and_then(|r| r.ships.last().cloned()));
        match at(0) {
            "ship-open" => {
                self.shipping(|x| x.plan = false);
                self.goto("ship");
            }
            "ship-bump" => self.shipping(|x| x.bump = at(1).parse().unwrap_or(1)),
            "ship-tests" => self.shipping(|x| x.untested = at(1) != "on"),
            "ship-plan" => self.shipping(|x| (x.plan, x.commit) = (true, None)),
            "ship-last" => self.shipping(|x| x.plan = false),
            "ship-go" => return self.begin_ship(at(1).into()),
            "ship-stop" => self.told(e.act(|r| r.stop_ship(&id)))?,
            // he saw the same plan before. What decides it changed since: he sees it again
            "ship-again" => {
                let mark = last.map(|x| x.wants.mark).unwrap_or_default();
                let now = self.told(e.see(|r| r.before_ship(&id)))?.plan.mark;
                if mark != now {
                    self.shipping(|x| x.plan = true);
                    return told!(
                        self,
                        "What decides the build changed. Look at the plan, then begin.",
                        "تغيّرت ملفات البناء. شوف الخطة ثم ابدأ."
                    );
                }
                return self.begin_ship(mark);
            }
            "ship-out" | "ship-fine" => {
                let v = at(2).to_string();
                let v = if v.is_empty() { at(1).to_string() } else { v };
                let out = at(0) == "ship-out";
                self.shipping(|x| {
                    let l = if out { &mut x.out } else { &mut x.fine };
                    if !l.contains(&v) {
                        l.push(v);
                    }
                    x.plan = true;
                });
                return if out {
                    told!(
                        self,
                        "It stays out of the package. Begin when you like.",
                        "بيبقى برّا الحزمة. ابدأ متى ما تبي."
                    )
                } else {
                    told!(
                        self,
                        "It is not taken for a secret this time. Begin when you like.",
                        "ما راح نعتبره سراً هالمرة. ابدأ متى ما تبي."
                    )
                };
            }
            "ship-mend" => {
                let bad = last.as_ref().and_then(|x| x.checks.iter().find(|c| c.step == Step::Bad));
                let what = bad.map_or(String::new(), |c| {
                    format!("{}\n{}", c.note, c.list.iter().take(8).cloned().collect::<Vec<_>>().join("\n"))
                });
                let text = say!(
                    l,
                    "Getting the project ready stopped at this. Mend it:\n{}",
                    "تجهيز المشروع للتسليم وقف عند هذا، أصلحوه:\n{}",
                    what.trim()
                );
                self.goto("room");
                self.write_box(Some(text));
                return told!(self, "Look at the request, then press “Do it”.", "راجع الطلب، ثم اضغط «نفّذوا».");
            }
            "ship-docs" => {
                self.goto("room");
                self.write_box(Some(self.t(
                    "Write docs/guide.md for whoever uses this project, in simple steps, and docs/technical.md for a developer: how it is built, its files and how it is tested. Only what is really in the project.",
                    "اكتبوا docs/guide.md دليل استخدام بخطوات بسيطة لمن يستخدم المشروع، وdocs/technical.md للمطور: كيف يتبنى وملفاته وكيف يُختبر. اكتبوا الموجود فعلاً في المشروع فقط.",
                )));
                return told!(self, "Look at the request, then press “Do it”.", "راجع الطلب، ثم اضغط «نفّذوا».");
            }
            "ship-folder" | "ship-save" => {
                let gone = || self.t("The package is not in its place any more.", "الحزمة ما عادت في مكانها.");
                let d = e.see(|r| r.delivery(&id, at(1))).ok_or_else(gone)?;
                if at(0) == "ship-folder" {
                    shell::open(&d).map_err(|x| x.to_string())?;
                    return Ok(None);
                }
                let name = e
                    .see(|r| r.get(&id)?.ships.iter().find(|x| x.id == at(1))?.parcel.as_ref().map(|p| p.file.clone()))
                    .ok_or_else(gone)?;
                let b = tokio::fs::read(d.join(&name)).await.map_err(|_| gone())?;
                if self.save_as(&name, b).await? {
                    return told!(self, "Saved.", "انحفظت.");
                }
            }
            "ship-pull" => {
                let k = self.kept();
                let on = k.opened("ship-pull").unwrap_or(false);
                k.open("ship-pull", !on);
            }
            "ship-commit" => {
                let root = self.told(e.see(|r| r.folder_of(&id)))?;
                let blind = e.see(|r| r.kept_out(&id));
                let none = || self.t("Git could not be read here.", "ما قدرنا نقرأ Git هنا.");
                let s = git::state(&root).await.ok_or_else(none)?;
                if s.merging || s.files.iter().any(|f| f.ready == 'U') {
                    return Err(self.t(
                        "There are two versions to settle in Git first. Open the editor's Git.",
                        "فيه نسختين في Git لازم تنحل أول. افتح Git من المحرر.",
                    ));
                }
                let files: Vec<String> = s.files.into_iter().map(|f| f.rel).filter(|f| may_go(f, &blind)).collect();
                if let Some(x) = &last {
                    let done = e.see(|r| {
                        r.get(&id).map_or(vec![], |r| {
                            r.tasks
                                .iter()
                                .filter(|t| x.tasks.contains(&t.id))
                                .map(|t| t.text.clone())
                                .collect::<Vec<_>>()
                        })
                    });
                    self.kept().write(WORDS, &commit_words(&x.version, &done));
                }
                self.shipping(|x| x.commit = Some(files));
            }
            "ship-commit-no" => self.shipping(|x| x.commit = None),
            "ship-commit-yes" => {
                let root = self.told(e.see(|r| r.folder_of(&id)))?;
                let files = self.shipping(|x| x.commit.clone()).unwrap_or_default();
                let text = self.kept().text(WORDS).trim().to_string();
                if text.is_empty() {
                    return Err(self.t("Write what you did first.", "اكتب وش سويت أولاً."));
                }
                let (r, f) = (root.clone(), files.clone());
                let found = tokio::task::spawn_blocking(move || keys_in(&r, &f)).await.map_err(|x| x.to_string())?;
                if let Some(k) = found.first() {
                    return Err(say!(
                        l,
                        "{}, line {}, looks like a secret. Nothing was kept in Git.",
                        "{}، السطر {}، فيه ما يشبه سراً. ما انحفظ شيء في Git.",
                        k.file,
                        k.line
                    ));
                }
                let bad = |x: String| say!(l, "Git did not take it: {x}", "Git ما قبله: {x}");
                git::ready(&root, &files).await.map_err(bad)?;
                let n = git::commit(&root, &text).await.map_err(bad)?;
                self.shipping(|x| x.commit = None);
                self.kept().clean(&[WORDS]);
                return Ok(Some(say!(
                    l,
                    "Kept in Git as {n}, on this computer only.",
                    "انحفظ في Git برقم {n}، على هذا الجهاز فقط."
                )));
            }
            _ => {}
        }
        Ok(None)
    }
}
