//! The way somebody who buys goes: something into the cart, then the cart, then on to paying. What the cart says is held against what
//! stands where he pays. It is found by what such pages have in common, never by the names of one site. The order itself is not sent.
use super::lab::item;
use super::*;
use batriq_core::project::list_files;

const SCRIPT: &str = include_str!("shop.js");
/// The name of its item among those of the lab.
pub const SHOP: &str = "shop";
const TITLE: &str = "من السلة إلى الدفع";
const PAGE: &str = "السلة والدفع";
const WALK: Duration = Duration::from_secs(35);
const POLLS: u32 = 12;
const MOST_CODES: usize = 5;
/// Two sums that differ by less are the same sum.
const CENT: f64 = 0.02;

pub(super) fn ask(act: &str, arg: &str) -> String {
    SCRIPT.replace("ARGS", &json!([act, arg]).to_string())
}
/// What stands on a cart, or where it is paid.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
struct Bill {
    total: Option<f64>,
    discounts: Vec<f64>,
    /// Whether it is for bringing it, and how much.
    fees: Vec<(String, f64)>,
    kinds: Vec<String>,
    /// The way of getting it that is chosen, and what it is called there.
    now: String,
    named: String,
    coupon: bool,
    /// Fields that ask who he is.
    about: u32,
    empty: bool,
    login: bool,
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < CENT
}
fn money(n: f64) -> String {
    format!("{}", (n * 100.0).round() / 100.0)
}
/// What was done in the cart.
#[derive(Debug, Clone, Default)]
struct Done {
    /// The code that worked, and what it took off.
    coupon: Option<(String, f64)>,
    /// There is a place for a code, and none was found that works.
    unknown: bool,
    picked: bool,
}
/// Is the difference between the two sums written on the second page?
fn told(cart: &Bill, pay: &Bill, more: f64) -> bool {
    let known: Vec<f64> = cart.fees.iter().map(|f| f.1).collect();
    let mut new: Vec<f64> = pay.fees.iter().map(|f| f.1).filter(|n| !known.iter().any(|k| near(*k, *n))).collect();
    // the same line is often written twice, in the list and beside the button
    new.sort_by(f64::total_cmp);
    new.dedup_by(|a, b| near(*a, *b));
    let off = pay.discounts.iter().filter(|n| !cart.discounts.iter().any(|k| near(*k, **n))).sum::<f64>();
    let sum: f64 = new.iter().sum();
    near(more, 0.0)
        || new.iter().any(|n| near(*n, more))
        || near(sum, more)
        || near(-off, more)
        || near(sum - off, more)
}
/// What is clearly not the same on the two pages, in words.
fn differs(cart: &Bill, pay: &Bill, done: &Done) -> Vec<String> {
    let mut out = vec![];
    if done.picked && !pay.now.is_empty() && pay.now != cart.now {
        out.push(format!("اخترنا «{}» في السلة، وصفحة الدفع صارت على «{}».", cart.named, pay.named));
    } else if done.picked
        && cart.now == "pickup"
        && pay.kinds.is_empty()
        && let Some(f) = pay.fees.iter().find(|f| f.0 == "delivery" && f.1 > 0.0)
    {
        out.push(format!("اخترنا «{}» في السلة، وصفحة الدفع تحسب توصيلاً بـ {}.", cart.named, money(f.1)));
    }
    let (Some(a), Some(b)) = (cart.total, pay.total) else { return out };
    // the code may be gone together with a fee, and the sum is then lower than it was
    if let Some((code, off)) = done.coupon.as_ref().filter(|c| b <= a && !pay.discounts.iter().any(|n| near(*n, c.1))) {
        // the fee may still stand there beside the way that is not chosen
        if cart.fees.iter().any(|f| f.1 > 0.0 && near(b, a + off - f.1)) {
            out.push(format!("الكوبون «{code}» خصم {} في السلة، وما وصل صفحة الدفع.", money(*off)));
            return out;
        }
    }
    if told(cart, pay, b - a) {
        return out;
    }
    if let Some((code, off)) = done.coupon.as_ref().filter(|c| b > a && !pay.discounts.iter().any(|n| near(*n, c.1))) {
        let off = money(*off);
        out.push(format!(
            "الكوبون «{code}» خصم {off} في السلة، واختفى في صفحة الدفع: صار الإجمالي {} بدل {}.",
            money(b),
            money(a)
        ));
    } else if out.is_empty() {
        out.push(format!("الإجمالي في السلة {} وفي صفحة الدفع {}، وما فيه سطر يوضح الفرق.", money(a), money(b)));
    }
    out
}
/// Codes that stand near the word for them in the project's own files, the likeliest first.
fn codes(root: &Path) -> Vec<String> {
    let word = re!("coupon|promo|voucher|discount|كوبون|قسيمة|كود الخصم", "i");
    let code = re!(r#"["'`]([A-Za-z][A-Za-z0-9_-]{2,15})["'`]|\b([A-Z]{3,}[0-9]{1,3})\b"#);
    let fits = |c: &str| {
        let (big, digit) = (!re!("[a-z]").is(c), re!("[0-9]").is(c));
        c.len() > 3
            && (digit || big)
            && !re!(
                "coupon|promo|discount|voucher|utf|sha|http|^(GET|POST|PUT|PATCH|DELETE|JSON|NULL|TRUE|FALSE)$",
                "i"
            )
            .is(c)
    };
    let mut out: Vec<String> = vec![];
    let source = |f: &String| re!(r"\.(m?js|cjs|tsx?|jsx|json|html?|vue|svelte|sql)$", "i").is(f);
    for f in list_files(root, 600).into_iter().filter(source).filter(|f| !f.ends_with("package-lock.json")) {
        let Some(text) = read_text(root, &f, 1 << 18) else { continue };
        let mut parts: Vec<String> = vec![];
        if word.is(&f) {
            parts.push(text.chars().take(3000).collect());
        }
        for m in word.find_iter(&text).take(40) {
            let before: Vec<char> = text[..m.start()].chars().rev().take(80).collect();
            parts.push(before.iter().rev().chain(&text[m.end()..].chars().take(240).collect::<Vec<_>>()).collect());
        }
        for p in &parts {
            for m in code.find_iter(p) {
                let c = m.group(1).or(m.group(2)).map_or("", |r| &p[r]);
                if fits(c) && !out.iter().any(|x| x == c) {
                    out.push(c.into());
                }
            }
        }
    }
    out.sort_by_key(|c| !(re!("^[A-Z]+[0-9]+$").is(c)));
    out
}
/// Why the way ended early, as it is told.
type Way<T> = Answer<Result<T, &'static str>>;

impl Work<'_> {
    /// A server that hands what it is sent on to another one is not ours alone, so nothing is sent to it.
    fn alone(&self) -> bool {
        let config = ["vite.config.js", "vite.config.mjs", "vite.config.ts", "vite.config.mts"];
        self.place.site.is_none()
            || !config.iter().any(|f| read_text(&self.place.root, f, 1 << 20).is_some_and(|t| t.contains("proxy")))
    }
    pub(super) async fn shop(&mut self, of: &str) -> Answer<()> {
        if !self.alone() {
            let why = "ما انفحص: الموقع يمرّر ما يُرسل إليه إلى خادم آخر، فما أرسلنا له شيئاً.";
            self.map.shop = Some(item(SHOP, None, TITLE, why, vec![]));
            return Ok(());
        }
        let first = self.map.shelves[0].clone();
        let v = self.visit(PAGE, Screen::Desktop, first, Some(of)).await?;
        let pages::Visit { mut hand, watch, ear } = v;
        {
            let mut s = self.seen();
            (s.agree, s.when) = (true, " أثناء تجربة الشراء".into());
        }
        let done = tokio::time::timeout(WALK, self.buy(&mut hand)).await;
        pages::Visit { hand, watch, ear }.shut().await;
        let (mut ok, mut list) = (None, vec![]);
        let note = match done {
            Ok(Err(BrowserError::Gone)) => return Err(BrowserError::Gone),
            Ok(Err(BrowserError::Frozen(_))) => {
                let text = "الصفحة تتجمد أثناء تجربة الشراء.".to_string();
                note(&mut self.seen().faults, PAGE, Screen::Desktop, text);
                "ما اكتمل: تجمدت الصفحة.".to_string()
            }
            Ok(Err(_)) => "ما اكتمل: ما قدرنا نقرأ الصفحة.".into(),
            Err(_) => "ما اكتمل: انتهى وقته.".into(),
            Ok(Ok(Err(why))) => why.into(),
            Ok(Ok(Ok((cart, pay, done)))) => {
                list = differs(&cart, &pay, &done);
                match (cart.total, pay.total) {
                    (Some(_), Some(_)) => ok = list.is_empty().then_some(true),
                    (None, _) => list.push("ما لقينا الإجمالي في السلة، فما قارنّاه.".into()),
                    _ => list.push("ما لقينا الإجمالي في صفحة الدفع، فما قارنّاه.".into()),
                }
                let code = match &done.coupon {
                    Some((c, _)) => format!(" بالكوبون «{c}»"),
                    None if done.unknown => " بلا كوبون، لأننا ما عرفنا رمزاً صالحاً".into(),
                    None => String::new(),
                };
                let way = if done.picked { format!("، واخترنا «{}»", cart.named) } else { String::new() };
                format!("أضفنا منتجاً ووصلنا صفحة الدفع{code}{way}. ما أرسلنا الطلب.")
            }
        };
        let mut s = self.seen();
        (s.agree, s.when) = (false, String::new());
        // codes that were only tried make a server refuse and a page complain
        s.doubts.retain(|d| d.page != PAGE);
        // and an error that a page threw when it was opened is told once
        let what = |f: &Fault| f.text.split_once(": ").map(|x| x.1.to_string());
        let known: Vec<_> = s.faults.iter().filter(|f| f.page != PAGE).filter_map(what).collect();
        s.faults.retain(|f| f.page != PAGE || !what(f).is_some_and(|w| known.contains(&w)));
        if s.faults.iter().any(|f| f.page == PAGE) {
            ok = Some(false);
        }
        for text in &list {
            self::note(&mut s.doubts, PAGE, Screen::Desktop, text.clone());
        }
        drop(s);
        self.map.shop = Some(item(SHOP, ok, TITLE, note, list));
        Ok(())
    }
    async fn press_on(&self, h: &mut Hand, at: &Value) -> Answer<()> {
        tap(&h.page, at).await?;
        wait(400).await;
        if h.site {
            h.settle(POLLS).await;
        }
        Ok(())
    }
    async fn bill(&self, h: &mut Hand) -> Answer<Bill> {
        Ok(serde_json::from_value(h.again(&ask("read", ""), ms(6000)).await?).unwrap_or_default())
    }
    /// The same, once what is counted by the server has come.
    async fn full(&self, h: &mut Hand) -> Answer<Bill> {
        let mut b = self.bill(h).await?;
        for _ in 0..5 {
            if b.total.is_some_and(|t| t > 0.0) {
                break;
            }
            wait(300).await;
            b = self.bill(h).await?;
        }
        Ok(b)
    }
    /// Pressed as a visitor would, so that what the page keeps in mind stays; by its address when pressing leads nowhere.
    async fn follow(&self, h: &mut Hand, at: &Value) -> Answer<bool> {
        let was = h.enter().await?;
        if at["covered"] != true {
            self.press_on(h, at).await?;
        }
        if h.enter().await? != was {
            return Ok(true);
        }
        let to = at["href"].as_str().filter(|u| self.place.name(u).is_some() && **u != was).map(String::from);
        let Some(to) = to else { return Ok(false) };
        h.first = to;
        h.go(POLLS).await?;
        Ok(true)
    }
    async fn buy(&self, h: &mut Hand) -> Way<(Bill, Bill, Done)> {
        dress(&h.page, Screen::Desktop).await?;
        h.page.send("Network.enable", json!({})).await?;
        h.go(POLLS).await?;
        let mut at = h.again(&ask("add", ""), ms(6000)).await?;
        if at.is_null() || at["covered"] == true {
            return Ok(Err("ما انفحص: زر الإضافة إلى السلة ما ينضغط."));
        }
        for _ in 0..2 {
            self.press_on(h, &at).await?;
            // one that asks for a size or the like first has its own button there
            at = h.again(&ask("add", "box"), ms(6000)).await?;
            if at.is_null() {
                break;
            }
        }
        let at = h.again(&ask("cart", ""), ms(6000)).await?;
        if at.is_null() {
            return Ok(Err("ما انفحص: أضفنا منتجاً وما لقينا طريقاً إلى السلة."));
        }
        self.follow(h, &at).await?;
        let mut cart = self.full(h).await?;
        if cart.empty {
            return Ok(Err("ما انفحص: ضغطنا زر الإضافة وبقيت السلة فارغة."));
        }
        let mut done = Done::default();
        if cart.kinds.len() > 1 {
            let was = cart.now.clone();
            let at = h.again(&ask("choose", ""), ms(6000)).await?;
            if !at.is_null() && at["done"] != true {
                self.press_on(h, &at).await?;
            }
            wait(300).await;
            cart = self.full(h).await?;
            done.picked = !cart.now.is_empty() && cart.now != was;
        }
        self.redeem(h, &mut cart, &mut done).await?;
        let from = h.enter().await?;
        let at = h.again(&ask("next", ""), ms(6000)).await?;
        if at.is_null() {
            return Ok(Err("ما انفحص: ما لقينا في السلة طريقاً إلى الدفع."));
        }
        if at["own"] == true {
            return Ok(Err("ما انفحص: السلة والدفع في صفحة واحدة، فما فيه ما نقارنه."));
        }
        let gone = self.follow(h, &at).await?;
        let pay = self.full(h).await?;
        let now = h.enter().await?;
        if pay.login {
            return Ok(Err("ما انفحص: صفحة الدفع تطلب تسجيل الدخول."));
        }
        if (!gone || now == from) && pay.about <= cart.about {
            return Ok(Err("ما انفحص: ضغطنا زر الدفع وما انفتحت صفحته."));
        }
        Ok(Ok((cart, pay, done)))
    }
    /// Tries the codes that the site itself knows, until one of them takes something off.
    async fn redeem(&self, h: &mut Hand, cart: &mut Bill, done: &mut Done) -> Answer<()> {
        let mut at = h.again(&ask("coupon", ""), ms(6000)).await?;
        if at["opens"] == true {
            self.press_on(h, &at).await?;
            at = h.again(&ask("coupon", ""), ms(6000)).await?;
        }
        if at["type"] != true {
            return Ok(());
        }
        done.unknown = true;
        let mut all = self.map.codes.clone();
        all.extend(codes(&self.place.root));
        let mut known = BTreeSet::new();
        all.retain(|c| known.insert(c.clone()));
        for code in all.into_iter().take(MOST_CODES) {
            if h.again(&ask("coupon", ""), ms(6000)).await?["type"] != true {
                break;
            }
            h.page.send("Input.insertText", json!({ "text": code })).await?;
            let at = h.again(&ask("apply", ""), ms(6000)).await?;
            if at.is_null() || at["covered"] == true {
                let k = |kind: &str| json!({ "type": kind, "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, "text": if kind == "keyDown" { "\r" } else { "" } });
                for kind in ["keyDown", "keyUp"] {
                    h.page.send("Input.dispatchKeyEvent", k(kind)).await?;
                }
            } else {
                tap(&h.page, &at).await?;
            }
            for _ in 0..4 {
                wait(300).await;
                let now = self.bill(h).await?;
                let less = cart.total.zip(now.total).map_or(0.0, |(a, b)| a - b);
                let new = now.discounts.iter().find(|n| !cart.discounts.iter().any(|k| near(*k, **n))).copied();
                if less > CENT {
                    done.coupon = Some((code, new.unwrap_or(less)));
                    done.unknown = false;
                    *cart = now;
                    return Ok(());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bill(total: f64, discounts: &[f64], fees: &[(&str, f64)]) -> Bill {
        let fees = fees.iter().map(|f| (f.0.to_string(), f.1)).collect();
        Bill { total: Some(total), discounts: discounts.to_vec(), fees, ..Default::default() }
    }
    #[test]
    fn a_difference_that_is_written_down_is_no_doubt() {
        let used = Done { coupon: Some(("TEN10".into(), 4.5)), ..Default::default() };
        let cart = bill(40.5, &[4.5], &[]);
        assert!(differs(&cart, &bill(40.5, &[4.5], &[]), &used).is_empty());
        // counted in the sum already, and not written a second time
        assert!(differs(&cart, &bill(40.5, &[], &[]), &used).is_empty());
        assert!(differs(&cart, &bill(55.5, &[4.5], &[("delivery", 15.0)]), &used).is_empty());
        assert!(differs(&cart, &bill(61.5, &[4.5], &[("delivery", 15.0), ("", 6.0)]), &used).is_empty());
        let lost = differs(&cart, &bill(60.0, &[], &[("delivery", 15.0)]), &used);
        assert!(lost.len() == 1 && lost[0].contains("TEN10") && lost[0].contains("60 بدل 40.5"), "{lost:?}");
        let bare = differs(&cart, &bill(47.0, &[], &[]), &Done::default());
        assert!(bare.len() == 1 && bare[0].contains("ما فيه سطر"), "{bare:?}");
    }
    #[test]
    fn a_code_lost_together_with_a_fee_is_told_too() {
        let used = Done { coupon: Some(("TEN10".into(), 4.5)), ..Default::default() };
        let cart = bill(55.5, &[4.5], &[("delivery", 15.0)]);
        for shown in [&[][..], &[("delivery", 15.0)]] {
            let lost = differs(&cart, &bill(45.0, &[], shown), &used);
            assert!(lost.len() == 1 && lost[0].contains("TEN10"), "{lost:?}");
        }
        assert!(!differs(&cart, &bill(40.5, &[4.5], &[]), &used).iter().any(|x| x.contains("TEN10")));
    }
    #[test]
    fn a_choice_that_did_not_come_along_is_told() {
        let picked = Done { picked: true, ..Default::default() };
        let of = |now: &str, named: &str| Bill { now: now.into(), named: named.into(), ..bill(45.0, &[], &[]) };
        let cart = of("pickup", "استلام");
        assert!(differs(&cart, &of("pickup", "استلام من الفرع"), &picked).is_empty());
        assert_eq!(differs(&cart, &of("delivery", "توصيل"), &picked).len(), 1);
        assert_eq!(differs(&cart, &bill(60.0, &[], &[("delivery", 15.0)]), &picked).len(), 1);
    }
}
