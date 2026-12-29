//! What is looked at beyond opening the page and pressing its buttons: a tablet, the dark look, the second language, forms with wrong input,
//! words that cannot be read, speed, memory, and coming back after its saved data was cut in half.
//! An item is true when it passed and false when it failed for certain (then it is a fault too). None with a list: somebody has to look.
//! None without one: it was not checked, and the note says why.
use super::*;
use batriq_core::model::GateItem;

const LAB: &str = include_str!("../page/lab.js");
const TOUCHES: Duration = Duration::from_millis(9000);

pub fn item(key: &str, ok: Option<bool>, text: &str, note: impl Into<String>, list: Vec<String>) -> GateItem {
    GateItem { key: key.into(), ok, text: text.into(), note: note.into(), list, ..Default::default() }
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect()
}
impl Hand {
    /// Opened anew, with the tools of the lab beside it.
    async fn fresh(&mut self) -> Answer<()> {
        self.open().await?;
        self.run(LAB, TOUCHES).await?;
        Ok(())
    }
    async fn ask(&self, what: &str) -> Answer {
        self.run(&format!("lab.{what}"), TOUCHES).await
    }
    async fn screen(&self, on: Screen) -> Answer<()> {
        let (width, height) = on.size();
        let m = json!({ "width": width, "height": height, "deviceScaleFactor": 1, "mobile": on != Screen::Desktop });
        self.page.send("Emulation.setDeviceMetricsOverride", m).await?;
        Ok(())
    }
    async fn dark(&self, on: bool) -> Answer<()> {
        let l = json!([{ "name": "prefers-color-scheme", "value": if on { "dark" } else { "light" } }]);
        self.page.send("Emulation.setEmulatedMedia", json!({ "features": l })).await?;
        Ok(())
    }
    /// What the page's own code holds, in megabytes, after what it let go of was cleared.
    async fn holds(&self) -> Answer<f64> {
        self.page.send("HeapProfiler.collectGarbage", json!({})).await?;
        Ok(self.page.send("Runtime.getHeapUsage", json!({})).await?["usedSize"].as_f64().unwrap_or(0.0) / 1_048_576.0)
    }
}
fn unread(v: &Value) -> Vec<String> {
    let one = |x: &Value| format!("«{}» تباينها {}", x[0].as_str().unwrap_or(""), x[1]);
    v["list"].as_array().into_iter().flatten().map(one).collect()
}
impl Work<'_> {
    pub(super) async fn lab(&mut self, h: &mut Hand, w: &Watch) -> Answer<()> {
        type Part = (&'static str, &'static str);
        const PARTS: [Part; 12] = [
            ("sizes", "كل المقاسات"),
            ("words", "وضوح النص"),
            ("dark", "المظهر الداكن"),
            ("language", "اللغة الثانية"),
            ("forms", "النماذج والمدخلات الخاطئة"),
            ("zoom", "التكبير"),
            ("touch", "اللمس بالإصبع"),
            ("keys", "لوحة المفاتيح وحدها"),
            ("reader", "ما يقرؤه قارئ الشاشة"),
            ("motion", "تقليل الحركة"),
            ("speed", "السرعة والذاكرة"),
            ("back", "الرجوع بعد انقطاع"),
        ];
        // the computer's own look is not the page's
        h.dark(false).await?;
        for (key, name) in PARTS {
            if self.over() {
                self.lab.push(item(key, None, name, "ما انفحصت: انتهى وقت التجربة.", vec![]));
                continue;
            }
            let n = w.seen().faults.len();
            let r = match key {
                "sizes" => self.sizes(h, w).await,
                "words" => self.read(h, w).await,
                "dark" => self.night(h, w).await,
                "language" => self.tongue(h, w).await,
                "forms" => self.fill(h, w).await,
                "zoom" => self.zoom(h, w).await,
                "touch" => self.touch(h, w).await,
                "keys" => self.keys(h, w).await,
                "reader" => self.reader(h, w).await,
                "motion" => self.still(h, w).await,
                "speed" => self.speed(h).await,
                _ => self.back(h, w).await,
            };
            {
                let mut s = w.seen();
                s.pressing.clear();
                s.when.clear();
                s.soft = false;
            }
            let (mut ok, note, list) = match r {
                Err(BrowserError::Frozen(_)) => {
                    w.fault(format!("الصفحة تتجمد عند فحص «{name}»."));
                    (Some(false), String::new(), vec![])
                }
                r => r?,
            };
            // an error the page itself threw meanwhile counts here
            if w.seen().faults.len() > n {
                ok = Some(false);
            }
            self.lab.push(item(key, ok, name, note, list));
        }
        Ok(())
    }
    async fn sizes(&mut self, h: &mut Hand, w: &Watch) -> Answer<Found> {
        let t = Watch {
            on: Screen::Tablet,
            page: w.page.clone(),
            place: w.place.clone(),
            seen: w.seen.clone(),
            name: w.name.clone(),
            loaded: w.loaded.clone(),
            coming: w.coming.clone(),
        };
        h.screen(Screen::Tablet).await?;
        h.fresh().await?;
        let look = h.run(LOOK, ms(6000)).await?;
        self.judge(&look, h, &t);
        self.shoot(&look, h, Screen::Tablet, "tablet").await?;
        h.screen(Screen::Desktop).await?;
        // what the phone and the computer showed is in the faults already
        let wide: Vec<String> =
            t.seen().faults.iter().filter(|f| f.text.contains("أعرض من شاشة")).map(|f| f.text.clone()).collect();
        Ok((Some(wide.is_empty()), "كمبيوتر وتابلت وجوال.".into(), wide))
    }
    async fn read(&mut self, h: &mut Hand, w: &Watch) -> Answer<Found> {
        h.fresh().await?;
        let v = h.ask("faint()").await?;
        let (l, n) = (unread(&v), v["faint"].as_u64().unwrap_or(0));
        if v["n"] == 0 {
            return Ok((None, "ما انفحص: ما فيه نص على خلفية بلون واحد.".into(), vec![]));
        }
        if l.is_empty() {
            return Ok((Some(true), format!("انفحص {} من نصوصها، وكلها تُقرأ.", v["n"]), l));
        }
        w.doubt(format!("نصوص لونها قريب من خلفيتها ({n}): {}", l.join("، ")));
        Ok((None, format!("نصوص يصعب قراءتها: {n}. المطلوب تباين 4.5 على الأقل."), l))
    }
    async fn night(&mut self, h: &mut Hand, w: &Watch) -> Answer<Found> {
        h.fresh().await?;
        let day = h.ask("paint()").await?;
        h.dark(true).await?;
        wait(200).await;
        let mut by = String::new();
        if h.ask("paint()").await? == day {
            by = h.ask(r#"press("^(🌙|🌓|☾|☽|dark( mode)?|الوضع (الداكن|الليلي)|داكن|ليلي|(toggle[- ]?)?(theme|dark)([- ]?(toggle|btn|button|switch))?)$")"#).await?["name"].as_str().unwrap_or("").into();
            wait(400).await;
            if h.ask("paint()").await? == day {
                h.dark(false).await?;
                return Ok((None, "ما انفحص: الصفحة لها مظهر واحد.".into(), vec![]));
            }
        }
        let v = h.ask("faint()").await?;
        let look = h.run(LOOK, ms(6000)).await?;
        self.shoot(&look, h, Screen::Desktop, "dark").await?;
        h.dark(false).await?;
        let l = unread(&v);
        let how = if by.is_empty() { "يتبع مظهر الجهاز.".into() } else { format!("من زر «{by}».") };
        if l.is_empty() {
            return Ok((Some(true), format!("{how} والنصوص تُقرأ فيه."), l));
        }
        w.doubt(format!("في المظهر الداكن نصوص لونها قريب من خلفيتها: {}", l.join("، ")));
        Ok((None, format!("{how} وفيه نصوص يصعب قراءتها."), l))
    }
    async fn tongue(&mut self, h: &mut Hand, w: &Watch) -> Answer<Found> {
        h.screen(Screen::Phone).await?;
        h.fresh().await?;
        let was = h.ask("words()").await?;
        let hit = h.ask(r#"press("^(en|eng|english|الإنجليزية|انجليزي|ar|عربي|العربية|arabic|(toggle[- ]?)?lang(uage)?([- ]?(toggle|btn|button|switch))?|ع|ar ?[/|] ?en|en ?[/|] ?ar)$")"#).await?;
        wait(400).await;
        let name = hit["name"].as_str().unwrap_or("").to_string();
        let r = async {
            if hit.is_null() {
                return Ok((None, "ما انفحصت: ما لقينا زر لغة في الصفحة.".into(), vec![]));
            }
            if let Some(to) = hit["away"].as_str() {
                return Ok((None, format!("ما انفحصت: «{name}» يفتح صفحة ثانية ({}).", short(to, 60)), vec![]));
            }
            if h.ask("words()").await? == was {
                w.doubt(format!("زر اللغة «{name}» ما غيّر نص الصفحة."));
                return Ok((None, format!("ضغطنا «{name}» وما تغيّر النص."), vec!["زر اللغة لا يعمل".into()]));
            }
            let v = h.ask("script()").await?;
            let (ar, la) = (strs(&v["ar"]), strs(&v["la"]));
            // what the button says is where it goes; a sign says nothing, and then it is the language there is more of
            let english = match (
                re!("^(en|eng|english|الإنجليزية|انجليزي)$", "i").is(&name),
                re!("^(ar|عربي|العربية|arabic|ع)$", "i").is(&name),
            ) {
                (true, _) => true,
                (_, true) => false,
                _ => la.len() > ar.len(),
            };
            let left: Vec<String> = if english { ar.into_iter().take(5).collect() } else { vec![] };
            let look = h.run(LOOK, ms(6000)).await?;
            let wide = look["wide"].as_i64().unwrap_or(0);
            if wide > 0 {
                w.fault(format!("بعد تغيير اللغة تصير الصفحة أعرض من شاشة الجوال بـ {wide} بكسل."));
                return Ok((Some(false), format!("ضغطنا «{name}»."), vec![format!("أعرض من الشاشة بـ {wide} بكسل")]));
            }
            // one is the button that brings the first language back
            if left.len() > 1 {
                w.doubt(format!("بعد التحويل للإنجليزية بقيت نصوص عربية: {}", left.join("، ")));
                return Ok((None, "بقيت نصوص بلا ترجمة.".into(), left));
            }
            let side = h.ask("side()").await?;
            if side == if english { "rtl" } else { "ltr" } {
                w.doubt("بعد تغيير اللغة بقي اتجاه الصفحة كما كان.".into());
                return Ok((None, format!("ضغطنا «{name}»."), vec!["اتجاه الصفحة ما تغيّر مع اللغة".into()]));
            }
            Ok((Some(true), format!("ضغطنا «{name}»، وتغيّر النص والاتجاه."), vec![]))
        }
        .await;
        h.screen(Screen::Desktop).await?;
        r
    }
    /// The same form three times: empty, with input no one would accept, and as it should be. One that answers all three alike checks nothing.
    async fn fill(&mut self, h: &mut Hand, w: &Watch) -> Answer<Found> {
        h.fresh().await?;
        let l = h.ask("forms()").await?;
        let forms: Vec<Value> = l.as_array().cloned().unwrap_or_default();
        if forms.is_empty() {
            return Ok((None, "ما انفحصت: ما فيه نموذج في الصفحة.".into(), vec![]));
        }
        let mut bad = vec![];
        for (i, f) in forms.iter().enumerate() {
            let name = f["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("النموذج").to_string();
            let mut came = vec![];
            for (how, said) in [("empty", "فاضياً"), ("wrong", "بقيم خاطئة"), ("right", "كما يجب")]
            {
                if how == "wrong" && f["checked"] != true {
                    came.push(None);
                    continue;
                }
                h.fresh().await?;
                w.seen().when = format!(" بعد إرسال «{name}» {said}");
                let sent = h.run(&format!("lab.send({i}, {how:?})"), TOUCHES).await;
                let now = h.enter().await.unwrap_or_default();
                let left = now.split('#').next() != Some(&h.first) || sent.is_err();
                came.push(if left {
                    Some("\u{1}left".to_string())
                } else {
                    // the page that stayed keeps its tools; a page that loaded itself again has none
                    match h.run("globalThis.lab ? lab.came() : { again: true }", TOUCHES).await? {
                        v if v["again"] == true => Some("\u{1}left".into()),
                        v if sent.is_ok_and(|s| s["shut"] == true) => Some(format!("\u{1}shut{}", v["text"])),
                        v => Some(v["text"].as_str().unwrap_or("").to_string()),
                    }
                });
            }
            let [empty, wrong, right] = &came[..] else { continue };
            let right = right.clone().unwrap_or_default();
            if right.is_empty() || right.starts_with("\u{1}shut") {
                bad.push(format!("«{name}» انملى كما يجب وما رد بشيء"));
            } else if empty.as_deref() == Some(&right) {
                bad.push(format!("«{name}» انرسل وهو فاضي"));
            } else if wrong.as_deref() == Some(&right) {
                bad.push(format!("«{name}» قبل قيماً خاطئة، مثل بريد abc@"));
            }
        }
        for b in &bad {
            w.doubt(format!("{b}."));
        }
        let n = forms.len();
        let done =
            if n == 1 { "أرسلناه".to_string() } else { format!("{n} نماذج، أرسلنا كل واحد") };
        Ok((bad.is_empty().then_some(true), format!("{done} فاضياً وبقيم خاطئة وكما يجب."), bad))
    }
    /// The window at 200 and at 400 percent, and then its letters twice as large.
    async fn zoom(&mut self, h: &mut Hand, w: &Watch) -> Answer<Found> {
        let mut l = vec![];
        for (name, width, height) in [("200%", 640, 450), ("400%", 320, 256)] {
            let m = json!({ "width": width, "height": height, "deviceScaleFactor": 1, "mobile": false });
            h.page.send("Emulation.setDeviceMetricsOverride", m).await?;
            h.fresh().await?;
            let wide = h.run(LOOK, ms(6000)).await?["wide"].as_i64().unwrap_or(0);
            if wide > 0 {
                l.push(format!("عند تكبير {name} تصير أعرض من الشاشة بـ {wide} بكسل"));
            }
        }
        h.screen(Screen::Desktop).await?;
        h.fresh().await?;
        let cut = strs(&h.ask("grow()").await?);
        if !cut.is_empty() {
            l.push(format!("نص ينقص إذا كبر الخط: {}", cut.join("، ")));
        }
        for x in &l {
            w.doubt(format!("{x}."));
        }
        Ok((l.is_empty().then_some(true), "كبّرناها 200% و400%، وضاعفنا حجم الخط.".into(), l))
    }
    /// A finger, not a mouse: is what it presses large enough, and does the page answer it?
    async fn touch(&mut self, h: &mut Hand, w: &Watch) -> Answer<Found> {
        const TOUCH: &str = "Emulation.setTouchEmulationEnabled";
        h.page.send(TOUCH, json!({ "enabled": true })).await?;
        h.screen(Screen::Phone).await?;
        h.fresh().await?;
        let v = h.ask("small()").await?;
        let n = v["n"].as_u64().unwrap_or(0);
        let mut l: Vec<String> = v["list"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| format!("«{}» صغير على الإصبع: {}×{}", x[0].as_str().unwrap_or(""), x[1], x[2]))
            .collect();
        let mut answered = None;
        if h.run(LIST, ms(6000)).await?.as_array().is_some_and(|l| !l.is_empty()) {
            let at = h.run(&AIM.replace("INDEX", "0"), ms(6000)).await?;
            if at["covered"] == false {
                h.ask("ears()").await?;
                let p = json!([{ "x": at["x"], "y": at["y"] }]);
                h.page.send("Input.dispatchTouchEvent", json!({ "type": "touchStart", "touchPoints": p })).await?;
                h.page.send("Input.dispatchTouchEvent", json!({ "type": "touchEnd", "touchPoints": [] })).await?;
                wait(350).await;
                let stayed = h.enter().await.unwrap_or_default().split('#').next() == Some(&h.first);
                // a page that went elsewhere has answered
                answered = Some(!stayed || h.ask("taps()").await.map_or(true, |n| n.as_u64().unwrap_or(0) > 0));
            }
        }
        h.page.send(TOUCH, json!({ "enabled": false })).await?;
        h.screen(Screen::Desktop).await?;
        if answered == Some(false) {
            l.push("اللمس ما يضغط الزر".into());
        }
        for x in &l {
            w.doubt(format!("{x}."));
        }
        if n == 0 {
            return Ok((None, "ما انفحص: ما فيه شيء ينضغط في الصفحة.".into(), l));
        }
        Ok((l.is_empty().then_some(true), format!("انفحص حجم {n} مما ينضغط، ولمسنا أول زر."), l))
    }
    /// The Tab key alone, from the top of the page until it leaves it.
    async fn keys(&mut self, h: &mut Hand, w: &Watch) -> Answer<Found> {
        h.fresh().await?;
        let v = h.ask("stops()").await?;
        let n = v["n"].as_u64().unwrap_or(0).min(60);
        if n == 0 {
            return Ok((None, "ما انفحص: ما فيه شيء ينضغط في الصفحة.".into(), vec![]));
        }
        let (mut stuck, mut again) = (false, 0);
        for i in 0..n + 6 {
            for kind in ["keyDown", "keyUp"] {
                let k = json!({ "type": kind, "key": "Tab", "code": "Tab", "windowsVirtualKeyCode": 9 });
                h.page.send("Input.dispatchKeyEvent", k).await?;
            }
            let at = h.ask("here()").await?;
            if at["out"] == true && i > 0 {
                break;
            }
            again = if at["again"] == true { again + 1 } else { 0 };
            if again > 2 {
                stuck = at["met"].as_u64().unwrap_or(0) < n;
                break;
            }
        }
        let r = h.ask("keys()").await?;
        let (missed, plain, dead) = (strs(&r["missed"]), strs(&r["plain"]), strs(&v["dead"]));
        let q = |l: &[String]| l.iter().map(|x| format!("«{x}»")).collect::<Vec<_>>().join("، ");
        let mut l = vec![];
        if stuck {
            l.push("مفتاح Tab يعلق وما يكمل لبقية الصفحة".into());
        }
        if !missed.is_empty() {
            l.push(format!("ما يوصل لها مفتاح Tab: {}", q(&missed)));
        }
        if !dead.is_empty() {
            l.push(format!("تنضغط بالفأرة فقط: {}", q(&dead)));
        }
        if !plain.is_empty() {
            l.push(format!("ما يبان عليها أنها المختارة: {}", q(&plain)));
        }
        for x in &l {
            w.doubt(format!("{x}."));
        }
        Ok((l.is_empty().then_some(true), format!("مشينا بمفتاح Tab على {} من {n}.", r["met"]), l))
    }
    /// The page as the browser hands it to a screen reader. What it says aloud is for an ear.
    async fn reader(&mut self, h: &mut Hand, w: &Watch) -> Answer<Found> {
        h.fresh().await?;
        let t = h.page.send_for("Accessibility.getFullAXTree", json!({}), ms(9000)).await?;
        let _ = h.page.send("Accessibility.disable", json!({})).await;
        const NAMED: [&str; 13] = [
            "button",
            "link",
            "textbox",
            "searchbox",
            "combobox",
            "checkbox",
            "radio",
            "switch",
            "slider",
            "spinbutton",
            "tab",
            "menuitem",
            "image",
        ];
        let (mut n, mut bare, mut main, mut level, mut jump) = (0, BTreeMap::<String, u32>::new(), 0, 0, vec![]);
        for x in t["nodes"].as_array().into_iter().flatten().filter(|x| x["ignored"] != true) {
            let role = x["role"]["value"].as_str().unwrap_or("");
            let name = x["name"]["value"].as_str().unwrap_or("").trim();
            if role == "heading" {
                let is = |p: &&Value| p["name"] == "level";
                let now = x["properties"].as_array().into_iter().flatten().find(is);
                let now = now.and_then(|p| p["value"]["value"].as_u64()).unwrap_or(2);
                main += u32::from(now == 1);
                if level > 0 && now > level + 1 {
                    jump.push(short(name, 40));
                }
                level = now;
            }
            if NAMED.contains(&role) {
                n += 1;
                if name.is_empty() {
                    *bare.entry(role.into()).or_default() += 1;
                }
            }
        }
        let mut l: Vec<String> = bare.iter().map(|(r, n)| format!("{n} بلا اسم يُقرأ: {r}")).collect();
        if main == 0 {
            l.push("ما فيها عنوان رئيسي h1".into());
        }
        if !jump.is_empty() {
            l.push(format!("قفزة في مستوى العناوين عند: {}", jump.join("، ")));
        }
        if h.ask("lang()").await?.as_str().unwrap_or("").is_empty() {
            l.push("لغة الصفحة غير مكتوبة، فيقرؤها بنطق غلط".into());
        }
        for x in &l {
            w.doubt(format!("قارئ الشاشة: {x}."));
        }
        Ok((l.is_empty().then_some(true), format!("قرأنا ما يعطيه المتصفح لقارئ الشاشة: {n} مما يُستخدم."), l))
    }
    async fn still(&mut self, h: &mut Hand, w: &Watch) -> Answer<Found> {
        let ask = |v: &str| json!({ "features": [{ "name": "prefers-color-scheme", "value": "light" }, { "name": "prefers-reduced-motion", "value": v }] });
        h.fresh().await?;
        let was = strs(&h.ask("moving()").await?);
        h.page.send("Emulation.setEmulatedMedia", ask("reduce")).await?;
        h.fresh().await?;
        let l = strs(&h.ask("moving()").await?);
        h.page.send("Emulation.setEmulatedMedia", ask("no-preference")).await?;
        if was.is_empty() && l.is_empty() {
            return Ok((Some(true), "ما فيها حركة مستمرة.".into(), l));
        }
        if l.is_empty() {
            return Ok((Some(true), "تهدأ إذا طلب صاحب الجهاز تقليل الحركة.".into(), l));
        }
        w.doubt(format!("حركة تستمر رغم طلب تقليل الحركة: {}.", l.join("، ")));
        Ok((None, "تستمر رغم طلب تقليل الحركة.".into(), l))
    }
    async fn speed(&mut self, h: &mut Hand) -> Answer<Found> {
        h.fresh().await?;
        let v = h.ask("speed()").await?;
        let (took, was) = (v["ms"].as_f64().unwrap_or(0.0) / 1000.0, h.holds().await?);
        let n = h.ask("wear()").await.ok().and_then(|n| n.as_u64()).unwrap_or(0);
        // pressing may have led to another page
        let stayed = h.enter().await.unwrap_or_default().split('#').next() == Some(&h.first);
        let now = if stayed { h.holds().await? } else { was };
        let mut l = vec![];
        if took > 3.0 {
            l.push(format!("فتحت في {took:.1} ثانية"));
        }
        if now - was > 20.0 {
            l.push(format!("زادت الذاكرة من {was:.1} إلى {now:.1} م.ب بعد {n} ضغطة"));
        }
        let note = format!("فتحت في {took:.2} ث، والذاكرة {was:.1} م.ب، وبعد {n} ضغطة {now:.1}.");
        Ok((l.is_empty().then_some(true), note, l))
    }
    async fn back(&mut self, h: &mut Hand, w: &Watch) -> Answer<Found> {
        h.fresh().await?;
        let _ = h.ask("wear()").await;
        w.seen().when = " بعد إعادة فتح الصفحة".into();
        h.fresh().await?;
        let look = h.run(LOOK, ms(6000)).await?;
        if look["blank"] == true {
            w.fault("الصفحة تفتح فارغة بعد استخدامها وإعادة فتحها.".into());
            return Ok((Some(false), String::new(), vec!["انفتحت فارغة".into()]));
        }
        let n = h.ask("cut()").await?.as_u64().unwrap_or(0);
        if n == 0 {
            return Ok((Some(true), "انفتحت من جديد كما كانت. وما تحفظ بيانات على الجهاز.".into(), vec![]));
        }
        let was = {
            let mut s = w.seen();
            (s.soft, s.when) = (true, " وبياناتها المحفوظة مقطوعة من النصف".into());
            s.doubts.len()
        };
        h.fresh().await?;
        let look = h.run(LOOK, ms(6000)).await?;
        let broke = w.seen().doubts.len() > was || look["blank"] == true;
        let list = if broke {
            vec!["لا تفتح إذا انقطع حفظ بياناتها في نصفه".into()]
        } else {
            vec![]
        };
        if look["blank"] == true {
            w.doubt("الصفحة تفتح فارغة إذا كانت بياناتها المحفوظة مقطوعة.".into());
        }
        Ok(((!broke).then_some(true), "قطعنا بياناتها المحفوظة من النصف وفتحناها من جديد.".into(), list))
    }
}
type Found = (Option<bool>, String, Vec<String>);
