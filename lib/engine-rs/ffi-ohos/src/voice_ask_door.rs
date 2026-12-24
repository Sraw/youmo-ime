//! 改错后问要不要记住 ([youmo_typist::voice_ask], which says when each is called) through N-API.

use crate::ohos::{Engine, KeyReply, failed};
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::{Result, Utf16String};
use youmo_board::voice_ask::Now;
use youmo_typist::voice_ask;

/// [Now].
#[napi(object)]
pub struct VoiceAskNow {
    pub on: bool,
    pub sensitive: bool,
    pub started: bool,
}

impl From<VoiceAskNow> for Now {
    fn from(n: VoiceAskNow) -> Self {
        Now { on: n.on, sensitive: n.sensitive, started: n.started }
    }
}

#[napi(object)]
pub struct VoiceAsked {
    pub id: i32,
    pub hint: bool,
    pub said: String,
    pub action: String,
}

#[napi(object)]
pub struct VoiceRemembered {
    pub reply: KeyReply,
    pub said: String,
    pub undo: bool,
}

fn units(text: &Option<Utf16String>) -> Option<&[u16]> {
    text.as_ref().map(|t| &t[..])
}

#[napi]
impl Engine {
    #[napi(catch_unwind)]
    pub fn voice_talk_began(&mut self) {
        self.typist.voice_talk_began();
    }

    #[napi(catch_unwind)]
    pub fn voice_talk_ended(&mut self) -> Option<String> {
        self.typist.voice_talk_ended().map(|t| String::from_utf16_lossy(&t))
    }

    #[napi(catch_unwind)]
    pub fn voice_posting(&mut self) -> i32 {
        self.typist.voice_posting()
    }

    #[napi(catch_unwind)]
    pub fn voice_landed(&mut self, talk: i32, text: Option<Utf16String>) -> Option<String> {
        self.typist.voice_landed(talk, units(&text)).map(|t| String::from_utf16_lossy(&t))
    }

    #[napi(catch_unwind)]
    pub fn voice_wrote(&mut self, text: Utf16String) {
        self.typist.voice_wrote(&text);
    }

    #[napi(catch_unwind)]
    pub fn voice_told(
        &mut self,
        text: Utf16String,
        before: Option<Utf16String>,
        hinted: bool,
        now: VoiceAskNow,
    ) -> Result<()> {
        self.typist.voice_told(&text, units(&before), hinted, now.into()).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn voice_ask_put(&mut self, text: Utf16String, now: VoiceAskNow) -> Result<Option<i32>> {
        self.typist.voice_ask_put(&text, now.into()).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn voice_asks(
        &mut self,
        window: i32,
        before: Option<Utf16String>,
        after: Option<Utf16String>,
        hinted: bool,
        now: VoiceAskNow,
    ) -> Result<Option<VoiceAsked>> {
        let asked =
            self.typist.voice_asks(window, units(&before), units(&after), hinted, now.into()).map_err(failed)?;
        Ok(asked.map(|voice_ask::VoiceAsked { id, hint, said, action }| VoiceAsked { id, hint, said, action }))
    }

    #[napi(catch_unwind)]
    pub fn voice_remember(&mut self, id: i32) -> Result<Option<VoiceRemembered>> {
        let done = self.typist.voice_remember(id).map_err(failed)?;
        Ok(done.map(|d| VoiceRemembered { reply: d.reply.into(), said: d.said, undo: d.undo }))
    }

    #[napi(catch_unwind)]
    pub fn voice_forget(&mut self, id: i32) -> Result<()> {
        self.typist.voice_forget(id).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn voice_ask_reset(&mut self) -> Result<()> {
        self.typist.voice_ask_reset().map_err(failed)
    }
}
