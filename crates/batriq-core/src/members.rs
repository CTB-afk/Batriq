//! The three members and how each one is reached with the owner's own account.
use crate::model::Who;

pub struct Member {
    pub name: &'static str,
    pub program: &'static str,
    pub site: &'static str,
    pub login: &'static str,
    pub role: &'static str,
    pub sees_images: bool,
    pub makes_images: bool,
    pub site_images: bool,
    pub usage_page: &'static str,
}
const CLAUDE: Member = Member {
    name: "Claude",
    program: "Claude Code",
    site: "https://claude.ai/new",
    login: "claude auth login",
    role: "التخطيط والكتابة ومراجعة التصميم",
    sees_images: true,
    makes_images: false,
    site_images: false,
    usage_page: "https://claude.ai/settings/usage",
};
const CHATGPT: Member = Member {
    name: "ChatGPT",
    program: "Codex",
    site: "https://chatgpt.com/",
    login: "codex login",
    role: "البرمجة والصور والرأي الثاني",
    sees_images: true,
    makes_images: true,
    site_images: true,
    usage_page: "https://chatgpt.com/codex/settings/usage",
};
const GEMINI: Member = Member {
    name: "Gemini",
    program: "Antigravity",
    site: "https://gemini.google.com/app",
    login: "agy login",
    role: "البحث وإنشاء الصور",
    sees_images: true,
    makes_images: true,
    site_images: true,
    usage_page: "https://gemini.google.com/usage",
};
impl Who {
    pub fn card(self) -> Option<&'static Member> {
        match self {
            Who::Claude => Some(&CLAUDE),
            Who::Chatgpt => Some(&CHATGPT),
            Who::Gemini => Some(&GEMINI),
            Who::User | Who::App | Who::Team => None,
        }
    }
    /// How he is called in the talk and in every record.
    pub fn name(self) -> &'static str {
        match self {
            Who::User => "صاحب المشروع",
            Who::App => "التطبيق",
            Who::Team => "الفريق",
            m => m.card().map_or("", |c| c.name),
        }
    }
}
