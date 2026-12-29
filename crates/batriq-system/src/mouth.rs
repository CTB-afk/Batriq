//! A reply read aloud by Windows' own voices. Nothing of it leaves the computer.
use windows::Media::Core::MediaSource;
use windows::Media::Playback::MediaPlayer;
use windows::Media::SpeechSynthesis::{SpeechSynthesisStream, SpeechSynthesizer, VoiceInformation};
use windows::core::HSTRING;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mute {
    /// Windows has no voice of this language.
    NoVoice,
    Failed,
}
impl From<windows::core::Error> for Mute {
    fn from(e: windows::core::Error) -> Mute {
        tracing::warn!("reading aloud: {e}");
        Mute::Failed
    }
}
/// Longer than this is minutes of speech; what is left is not read.
pub const MOST: usize = 8000;

fn voice(lang: &str) -> Result<VoiceInformation, Mute> {
    let all = SpeechSynthesizer::AllVoices()?;
    all.into_iter()
        .find(|v| v.Language().is_ok_and(|l| l.to_string_lossy().to_lowercase().starts_with(lang)))
        .ok_or(Mute::NoVoice)
}
/// The voice of a language, by its name. `lang` as in `ar`.
pub fn who(lang: &str) -> Option<String> {
    voice(lang).ok()?.DisplayName().ok().map(|n| n.to_string_lossy())
}
fn made(text: &str, lang: &str) -> Result<SpeechSynthesisStream, Mute> {
    let s = SpeechSynthesizer::new()?;
    s.SetVoice(&voice(lang)?)?;
    let text: String = text.chars().take(MOST).collect();
    Ok(s.SynthesizeTextToStreamAsync(&HSTRING::from(text))?.join()?)
}
/// It is being read. Dropping it ends it.
pub struct Reading(MediaPlayer);
impl Drop for Reading {
    fn drop(&mut self) {
        let _ = self.0.Close();
    }
}
/// Begins to read. `quiet`: all of it but the sound, for trying it. `over`: when it came to its end by itself.
pub fn read(text: &str, lang: &str, quiet: bool, over: impl Fn() + Send + Sync + 'static) -> Result<Reading, Mute> {
    let sound = made(text, lang)?;
    let p = MediaPlayer::new()?;
    let over = std::sync::Arc::new(over);
    let failed = over.clone();
    p.MediaEnded(&windows::Foundation::TypedEventHandler::new(move |_, _| {
        over();
        Ok(())
    }))?;
    p.MediaFailed(&windows::Foundation::TypedEventHandler::new(move |_, _| {
        failed();
        Ok(())
    }))?;
    p.SetIsMuted(quiet)?;
    let kind = sound.ContentType()?;
    p.SetSource(&MediaSource::CreateFromStream(&sound, &kind)?)?;
    p.Play()?;
    Ok(Reading(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_reads_without_a_sound() {
        // whatever Windows this runs on: a voice that is there makes sound, and one that is not is said to be missing
        for (lang, text) in [("ar", "الصفحة جاهزة"), ("en", "The page is ready"), ("xx", "x")] {
            match who(lang) {
                Some(_) => assert!(made(text, lang).unwrap().Size().unwrap() > 4000, "{lang}"),
                None => assert_eq!(made(text, lang).err(), Some(Mute::NoVoice)),
            }
        }
    }
}
