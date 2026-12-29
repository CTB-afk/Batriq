//! Three small questions whose answers are known, before a model is given anybody's place. They are made up, and hold nothing of his.
use crate::api::{Question, Served, ask};
use crate::programs::MemberError;
use batriq_core::link::Quiz;
use batriq_core::re;
use std::time::Instant;
use tokio_util::sync::CancellationToken;

const ARABIC: &str =
    "في مقهى: سعر القهوة 12 ريالاً، وسعر الشاي 7 ريالات. طلب خالد قهوتين وشاياً واحداً. كم يدفع؟ اكتب الرقم فقط.";
const ENGLISH: &str = "A shop opens at 9:00 and closes at 17:30, with a break of 45 minutes. For how many minutes is it open? Reply with the number only.";
const TABLE: &str = "row | city | year | visitors\n1 | Riyadh | 2023 | 418\n2 | Riyadh | 2024 | 455\n3 | Jeddah | 2023 | 391\n4 | Abha | 2024 | 127\n5 | Jeddah | 2024 | 365\n\nHow many visitors did Jeddah have in 2024, and in which row is it? Reply as: visitors=N, row=N";

/// The numbers in what it said, however it writes them.
fn numbers(s: &str) -> Vec<u64> {
    let digit = |c: char| match c {
        '\u{660}'..='\u{669}' => char::from(b'0' + (c as u32 - 0x660) as u8),
        '\u{6f0}'..='\u{6f9}' => char::from(b'0' + (c as u32 - 0x6f0) as u8),
        c => c,
    };
    let s: String = s.chars().map(digit).collect();
    re!(r"\d+").find_iter(&s).filter_map(|m| s[m.range()].parse().ok()).collect()
}
/// It said this number last, and did not hide it among many.
fn only(s: &str, want: u64) -> bool {
    let l = numbers(s);
    l.last() == Some(&want) && s.chars().count() < 400
}
fn cell(s: &str) -> bool {
    let l = numbers(s);
    l.ends_with(&[365, 5]) || l.ends_with(&[5, 365])
}
pub async fn run(s: &Served, stop: CancellationToken) -> Result<Quiz, MemberError> {
    let began = Instant::now();
    let one = |p: &str| ask(s, Question { prompt: p.into(), images: vec![], stop: stop.clone(), ear: None });
    let arabic = one(ARABIC).await?.text;
    let ms = began.elapsed().as_millis() as i64;
    // one after the other: a computer of his may have room for one only
    let english = one(ENGLISH).await?.text;
    let table = one(TABLE).await?.text;
    Ok(Quiz {
        arabic: Some(only(&arabic, 31)),
        english: Some(only(&english, 465)),
        table: Some(cell(&table)),
        model: s.link.model.clone(),
        ms,
        at: batriq_core::when::now_ms(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_right_answer_is_known_in_either_digits_and_a_guess_is_not() {
        assert!(only("٣١", 31) && only("يدفع 12×2+7 = 31 ريالاً", 31) && only("31.", 31));
        assert!(!only("310", 31) && !only("31 أو 32", 31) && !only("ما أعرف", 31));
        assert!(cell("visitors=365, row=5") && cell("الصف ٥: ٣٦٥"));
        assert!(!cell("visitors=365, row=4") && !cell("365"));
    }
}
