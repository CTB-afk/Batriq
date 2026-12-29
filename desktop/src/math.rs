//! An equation as one line of signs that every font has: a fraction with a stroke, powers and roots with their own
//! signs. What cannot be said that way stays as it was written, so nothing is shown wrong.

const SIGNS: &[(&str, &str)] = &[
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ε"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("iota", "ι"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("pi", "π"),
    ("rho", "ρ"),
    ("sigma", "σ"),
    ("tau", "τ"),
    ("phi", "φ"),
    ("varphi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Xi", "Ξ"),
    ("Pi", "Π"),
    ("Sigma", "Σ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("Omega", "Ω"),
    ("times", " × "),
    ("cdot", " · "),
    ("div", " ÷ "),
    ("pm", " ± "),
    ("mp", " ∓ "),
    ("leq", " ≤ "),
    ("le", " ≤ "),
    ("geq", " ≥ "),
    ("ge", " ≥ "),
    ("neq", " ≠ "),
    ("ne", " ≠ "),
    ("approx", " ≈ "),
    ("equiv", " ≡ "),
    ("sim", " ∼ "),
    ("propto", " ∝ "),
    ("to", " → "),
    ("rightarrow", " → "),
    ("leftarrow", " ← "),
    ("Rightarrow", " ⇒ "),
    ("Leftrightarrow", " ⇔ "),
    ("iff", " ⇔ "),
    ("implies", " ⇒ "),
    ("in", " ∈ "),
    ("notin", " ∉ "),
    ("subset", " ⊂ "),
    ("subseteq", " ⊆ "),
    ("cup", " ∪ "),
    ("cap", " ∩ "),
    ("forall", "∀"),
    ("exists", "∃"),
    ("emptyset", "∅"),
    ("infty", "∞"),
    ("partial", "∂"),
    ("nabla", "∇"),
    ("sum", "∑"),
    ("prod", "∏"),
    ("int", "∫"),
    ("oint", "∮"),
    ("ldots", "…"),
    ("cdots", "⋯"),
    ("dots", "…"),
    ("angle", "∠"),
    ("circ", "°"),
    ("prime", "′"),
    ("land", " ∧ "),
    ("lor", " ∨ "),
    ("neg", "¬"),
    ("lfloor", "⌊"),
    ("rfloor", "⌋"),
    ("lceil", "⌈"),
    ("rceil", "⌉"),
    ("langle", "⟨"),
    ("rangle", "⟩"),
    ("mid", " | "),
    ("quad", "  "),
    ("qquad", "   "),
    (",", " "),
    (";", " "),
    (":", " "),
    (" ", " "),
    ("!", ""),
    ("{", "{"),
    ("}", "}"),
    ("%", "%"),
    ("$", "$"),
    ("&", "&"),
    ("#", "#"),
    ("_", "_"),
    ("left", ""),
    ("right", ""),
    ("displaystyle", ""),
    ("limits", ""),
];
const NAMES: [&str; 16] =
    ["sin", "cos", "tan", "cot", "sec", "csc", "log", "ln", "exp", "lim", "max", "min", "det", "gcd", "mod", "arg"];
const UP: &str = "0⁰1¹2²3³4⁴5⁵6⁶7⁷8⁸9⁹+⁺-⁻=⁼(⁽)⁾nⁿiⁱaᵃbᵇcᶜdᵈeᵉfᶠgᵍhʰjʲkᵏlˡmᵐoᵒpᵖrʳsˢtᵗuᵘvᵛwʷxˣyʸzᶻTᵀ";
const DOWN: &str = "0₀1₁2₂3₃4₄5₅6₆7₇8₈9₉+₊-₋=₌(₍)₎aₐeₑhₕiᵢjⱼkₖlₗmₘnₙoₒpₚrᵣsₛtₜuᵤvᵥxₓ";

fn small(s: &str, table: &str) -> Option<String> {
    let l: Vec<char> = table.chars().collect();
    s.chars().filter(|c| *c != ' ').map(|c| l.chunks(2).find(|p| p[0] == c).map(|p| p[1])).collect()
}
/// It has more than one part, so it needs brackets where it stands beside something else.
fn many(s: &str) -> bool {
    let s = s.trim();
    let whole = s.starts_with('(') && s.ends_with(')') && s[1..].find(')') == Some(s.len() - 2);
    s.chars().count() > 1 && !whole && !s.chars().all(|c| c.is_alphanumeric() || c == '.')
}
fn held(s: &str) -> String {
    let s = s.trim();
    if many(s) { format!("({s})") } else { s.into() }
}
struct Reading<'a> {
    l: std::iter::Peekable<std::str::Chars<'a>>,
    deep: usize,
}
impl Reading<'_> {
    /// Up to a closing bracket, or to the end.
    fn all(&mut self, inside: bool) -> Option<String> {
        self.deep += 1;
        if self.deep > 40 {
            return None;
        }
        let mut out = String::new();
        loop {
            let Some(c) = self.l.next() else {
                if inside {
                    return None;
                }
                break;
            };
            match c {
                '}' if inside => break,
                '}' => return None,
                '{' => out += &self.all(true)?,
                '^' | '_' => {
                    let x = self.one()?;
                    let (table, sign) = if c == '^' { (UP, '^') } else { (DOWN, '_') };
                    if c == '^' && x == "°" {
                        out += "°";
                    } else {
                        out += &small(&x, table).unwrap_or_else(|| {
                            if x.trim().chars().count() > 1 {
                                format!("{sign}({})", x.trim())
                            } else {
                                format!("{sign}{x}")
                            }
                        });
                    }
                }
                '\\' => out += &self.word()?,
                '&' | '~' => out.push(' '),
                '\n' => out.push(' '),
                '=' | '<' | '>' => out += &format!(" {c} "),
                '-' if out.ends_with(' ') || out.is_empty() => out.push('−'),
                '+' | '-' => out += if c == '+' { " + " } else { " − " },
                c => out.push(c),
            }
        }
        self.deep -= 1;
        Some(out)
    }
    /// The next thing: a letter, a word or what is between brackets.
    fn one(&mut self) -> Option<String> {
        while self.l.peek() == Some(&' ') {
            self.l.next();
        }
        match self.l.next()? {
            '{' => self.all(true),
            '\\' => self.word().map(|s| s.trim().into()),
            c => Some(c.into()),
        }
    }
    fn word(&mut self) -> Option<String> {
        let mut w = String::new();
        while let Some(c) = self.l.peek().filter(|c| c.is_ascii_alphabetic()) {
            w.push(*c);
            self.l.next();
        }
        if w.is_empty() {
            let c = self.l.next()?;
            if c == '\\' {
                return Some("  ;  ".into()); // another line
            }
            w.push(c);
        }
        Some(match &*w {
            "frac" | "dfrac" | "tfrac" => {
                let (a, b) = (self.one()?, self.one()?);
                format!("{}⁄{}", held(&a), held(&b))
            }
            "sqrt" => {
                let n = if self.l.peek() == Some(&'[') {
                    self.l.next();
                    let mut n = String::new();
                    loop {
                        match self.l.next()? {
                            ']' => break n,
                            c => n.push(c),
                        }
                    }
                } else {
                    String::new()
                };
                let sign = if n.is_empty() || n == "2" { String::new() } else { small(&n, UP)? };
                format!("{sign}√{}", held(&self.one()?))
            }
            "text" | "mathrm" | "mathbf" | "mathit" | "mathbb" | "operatorname" | "boxed" => {
                // the words in it are words, spaces and all
                if self.l.next()? != '{' {
                    return None;
                }
                self.all(true)?
            }
            "vec" => format!("{}\u{20d7}", self.one()?),
            "hat" => format!("{}\u{302}", self.one()?),
            "bar" | "overline" => format!("{}\u{304}", self.one()?),
            w if NAMES.contains(&w) => format!("{w} "),
            w => SIGNS.iter().find(|x| x.0 == w)?.1.into(),
        })
    }
}
/// None when it holds something that has no such form, a matrix for example.
pub fn line(tex: &str) -> Option<String> {
    let mut r = Reading { l: tex.trim().chars().peekable(), deep: 0 };
    let s = r.all(false)?;
    let s = s.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::line;
    #[test]
    fn equations_are_read() {
        for (tex, said) in [
            ("E = mc^2", "E = mc²"),
            (r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}", "x = (−b ± √(b² − 4ac))⁄2a"),
            (r"\sum_{i=1}^{n} x_i", "∑ᵢ₌₁ⁿ xᵢ"),
            (r"\frac{1}{2}", "1⁄2"),
            (r"\sqrt[3]{x+1} \leq \pi", "³√(x + 1) ≤ π"),
            (r"90^\circ", "90°"),
            (r"e^{i\pi} + 1 = 0", "e^(iπ) + 1 = 0"),
            (r"\text{السعر} \times 1.15", "السعر × 1.15"),
            (r"\sin(x)", "sin (x)"),
        ] {
            assert_eq!(line(tex).as_deref(), Some(said), "{tex}");
        }
    }
    #[test]
    fn what_has_no_line_stays_as_it_was() {
        for tex in [r"\begin{matrix}1&2\end{matrix}", "{x", "x}", r"\unknown{x}", "", r"\frac{1}"] {
            assert_eq!(line(tex), None, "{tex}");
        }
        assert_eq!(line(&"{".repeat(500)), None);
    }
}
