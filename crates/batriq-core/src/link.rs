//! Models beside the members' own subscriptions: on this computer, or a service the owner has a key for. A key is never in here.
use crate::errors::{Told, UserError};
use crate::model::saved;
use serde::{Deserialize, Serialize};
use url::{Host, Url};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Maker {
    Ollama,
    #[serde(rename = "lmstudio")]
    LmStudio,
    LlamaCpp,
    /// LM Studio by its command line, when its server is not wanted.
    LmsCli,
    /// A program that is itself signed in to many services. Which of them answers is in the name of the model.
    OpenCode,
    OpenRouter,
    Anthropic,
    OpenAi,
    Gemini,
    /// Anything that speaks the way OpenAI's service does.
    #[default]
    Custom,
}
impl Maker {
    pub const ALL: [Maker; 10] = [
        Maker::Ollama,
        Maker::LmStudio,
        Maker::LlamaCpp,
        Maker::LmsCli,
        Maker::OpenCode,
        Maker::OpenRouter,
        Maker::Anthropic,
        Maker::OpenAi,
        Maker::Gemini,
        Maker::Custom,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Maker::Ollama => "Ollama",
            Maker::LmStudio => "LM Studio",
            Maker::LlamaCpp => "llama.cpp",
            Maker::LmsCli => "LM Studio CLI",
            Maker::OpenCode => "OpenCode",
            Maker::OpenRouter => "OpenRouter",
            Maker::Anthropic => "Anthropic",
            Maker::OpenAi => "OpenAI",
            Maker::Gemini => "Gemini",
            Maker::Custom => "OpenAI-compatible",
        }
    }
    /// Where it is, unless he says otherwise.
    pub fn url(self) -> &'static str {
        match self {
            Maker::Ollama => "http://127.0.0.1:11434",
            Maker::LmStudio => "http://127.0.0.1:1234/v1",
            Maker::LlamaCpp => "http://127.0.0.1:8080/v1",
            Maker::OpenRouter => "https://openrouter.ai/api/v1",
            Maker::Anthropic => "https://api.anthropic.com/v1",
            Maker::OpenAi => "https://api.openai.com/v1",
            Maker::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            Maker::Custom | Maker::LmsCli | Maker::OpenCode => "",
        }
    }
    /// It is asked by its command line, and has no address.
    pub fn cli(self) -> bool {
        matches!(self, Maker::LmsCli | Maker::OpenCode)
    }
    /// It is a program on somebody's computer, not a service of a company.
    pub fn own(self) -> bool {
        matches!(self, Maker::Ollama | Maker::LmStudio | Maker::LlamaCpp | Maker::LmsCli)
    }
}
/// How far what is sent there goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// This computer.
    Here,
    /// Another one in the same house or office. It leaves this computer all the same.
    Near,
    Far,
}
/// Which models a project's words may be given to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reach {
    /// His accounts as they are, and models on this computer. Added services are shut out until he lets them in.
    #[default]
    Usual,
    /// Only models on this computer.
    Here,
    /// The added services too.
    Wide,
}
saved!(
    /// What a model can do, as its own service says. What it does not say stays unknown.
    Caps {
        ok: Option<bool>,
        /// Why it did not answer.
        why: String,
        at: Option<i64>,
        context: Option<f64>,
        out: Option<f64>,
        images: Option<bool>,
        /// It is in memory now, when its program says so.
        loaded: Option<bool>,
        /// Dollars for a million tokens, read and written.
        price_in: Option<f64>,
        price_out: Option<f64>,
    }
);
saved!(
    /// How it did with three small questions whose answers are known: enough to see a model that cannot read his language, and no more than that.
    Quiz {
        arabic: Option<bool>,
        english: Option<bool>,
        /// It found a number in a table, and named the row it is in.
        table: Option<bool>,
        /// The model that was asked: another one since then has not been.
        model: String,
        /// How long the first answer took, with reading the model from the disk.
        ms: i64,
        at: i64,
    }
);
saved!(Link {
    id: String,
    maker: Maker,
    /// What he calls it: two accounts of one service are two of these.
    name: String,
    url: String,
    /// Where its program is, when he chose it himself.
    tool: String,
    model: String,
    /// There is a key for it, kept in its own place.
    key: bool,
    caps: Caps,
    quiz: Quiz,
});
impl Link {
    /// OpenCode may ask anybody, so what goes to it is taken as gone, whatever it says.
    pub fn place(&self) -> Place {
        match self.maker {
            Maker::LmsCli => Place::Here,
            Maker::OpenCode => Place::Far,
            _ => place(&self.url),
        }
    }
    pub fn here(&self) -> bool {
        self.place() == Place::Here
    }
    /// What he is shown for it.
    pub fn label(&self) -> &str {
        match (self.name.as_str(), self.model.as_str()) {
            ("", "") => self.maker.name(),
            ("", m) => m,
            (n, _) => n,
        }
    }
    pub fn host(&self) -> String {
        if self.maker == Maker::OpenCode {
            return format!("OpenCode ({})", self.model.split('/').next().unwrap_or(""));
        }
        Url::parse(&self.url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default()
    }
}
/// Decided from the address alone: a name that only looks like this computer is not this computer.
pub fn place(url: &str) -> Place {
    match Url::parse(url).ok().as_ref().and_then(Url::host) {
        Some(Host::Domain("localhost")) => Place::Here,
        Some(Host::Ipv4(a)) if a.is_loopback() => Place::Here,
        Some(Host::Ipv6(a)) if a.is_loopback() => Place::Here,
        Some(Host::Ipv4(a)) if a.is_private() || a.is_link_local() => Place::Near,
        Some(Host::Ipv6(a)) if a.is_unique_local() || a.is_unicast_link_local() => Place::Near,
        _ => Place::Far,
    }
}
/// The address as it is kept. Without a lock on the way (`https`) only a computer of his own may be reached.
pub fn clean_url(s: &str) -> Told<String> {
    let bad = || UserError::new("اكتب العنوان كاملاً، مثل http://127.0.0.1:1234/v1");
    let s = s.trim();
    let s = if s.contains("://") { s.to_string() } else { format!("https://{s}") };
    let u = Url::parse(&s).map_err(|_| bad())?;
    if !matches!(u.scheme(), "http" | "https") || u.host().is_none() {
        return Err(bad());
    }
    if !u.username().is_empty() || u.password().is_some() || u.query().is_some() || u.fragment().is_some() {
        return Err(UserError::new("العنوان وحده، بلا كلمة سر ولا مفتاح داخله."));
    }
    if u.scheme() == "http" && place(&s) == Place::Far {
        return Err(UserError::new("هذا العنوان بلا تشفير، فيقدر غيرك يقرأ ما يُرسل. استخدم عنواناً يبدأ بـhttps."));
    }
    Ok(u.as_str().trim_end_matches('/').to_string())
}
/// Tokens in a text, at the least: enough to say that it surely does not fit.
pub fn at_least(text: &str) -> usize {
    text.len() / 6
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_this_computer_is_here() {
        for (u, p) in [
            ("http://127.0.0.1:11434", Place::Here),
            ("http://localhost:1234/v1", Place::Here),
            ("http://[::1]:8080", Place::Here),
            ("http://192.168.1.9:11434", Place::Near),
            ("http://localhost.example.com", Place::Far),
            ("http://127.0.0.1.example.com", Place::Far),
            ("https://openrouter.ai/api/v1", Place::Far),
            ("http://127.0.0.1@example.com", Place::Far),
            ("nonsense", Place::Far),
        ] {
            assert_eq!(place(u), p, "{u}");
        }
        assert!(Maker::ALL.iter().filter(|m| m.own() && !m.cli()).all(|m| place(m.url()) == Place::Here));
        let of = |maker| Link { maker, url: "http://127.0.0.1:1".into(), ..Default::default() }.place();
        assert_eq!((of(Maker::LmsCli), of(Maker::OpenCode)), (Place::Here, Place::Far));
    }
    #[test]
    fn an_address_is_taken_only_when_it_is_safe() {
        assert_eq!(clean_url(" http://127.0.0.1:1234/v1/ ").unwrap(), "http://127.0.0.1:1234/v1");
        assert_eq!(clean_url("api.example.com/v1").unwrap(), "https://api.example.com/v1");
        for s in ["", "http://example.com/v1", "https://a:b@example.com", "file:///c:/x", "https://example.com/?key=1"]
        {
            assert!(clean_url(s).is_err(), "{s}");
        }
    }
}
