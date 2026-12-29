//! 改错后问要不要记住 for the keyboards past Android: the board crate's [VoiceAsk] over the engine, which follows a talk's
//! text and says what to ask (Android's `VoiceAsking`), worded as Android's.
//!
//! A keyboard tells of its talks ([Typist::voice_talk_began], [Typist::voice_talk_ended]), of voice's text on its way
//! and in the field ([Typist::voice_posting], [Typist::voice_landed]; [Typist::voice_wrote] for text put in at once) and
//! of everything else it puts in ([Typist::voice_ask_put]), the engine's own commits too, each as the field took it. The
//! code written into the field is no text of it: `before` and `after` come without it.

use crate::typist::{Reply, Typist, describe};
use youmo_board::voice_ask::{Now, Put, Said, VoiceAsk};
use youmo_engine::text::Text;
use youmo_engine_ffi::{RsAsk, Utf16};

/// The app's wording (values-zh-rCN) by its resource's name.
const WORDS: [(&str, &str); 8] = [
    ("voice_ask_hint", "把整个词删掉重打，语音才能记住"),
    ("voice_ask_remember", "让语音记住『%1$s』？"),
    ("voice_ask_remember_action", "记住"),
    ("voice_ask_remembered", "语音记住了『%1$s』"),
    ("voice_ask_always", "以后总是把『%1$s』写成『%2$s』？"),
    ("voice_ask_always_action", "总是换"),
    ("voice_ask_always_done", "语音以后总是写『%1$s』"),
    ("voice_ask_failed", "没能加入用户词库"),
];

fn worded(name: &str, args: &[&Utf16]) -> String {
    let text = WORDS.iter().find(|w| w.0 == name).map_or(name, |w| w.1).to_string();
    args.iter().enumerate().fold(text, |t, (i, arg)| t.replacen(&format!("%{}$s", i + 1), &arg.lossy(), 1))
}

/// A notice above the keyboard: [action] its button, a tap on it [Typist::voice_remember] by [id]; the once-only hint has
/// none, and the caller keeps that it was said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceAsked {
    pub id: i32,
    pub hint: bool,
    pub said: String,
    pub action: String,
}

/// What the tap did: [said] shown as a notice, with 撤销 where [undo] ([Typist::voice_forget] by the ask's id); [reply]
/// shown too, the 联想 of before gone.
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceRemembered {
    pub reply: Reply,
    pub said: String,
    pub undo: bool,
}

/// [VoiceAsk], and the ask last shown by its id.
#[derive(Default)]
pub(crate) struct Asking {
    rule: VoiceAsk,
    asked: Option<RsAsk>,
    id: i32,
}

impl Typist {
    pub fn voice_talk_began(&mut self) {
        self.voice_ask.rule.began();
    }

    /// The talk's text where all of it is in, for [Typist::voice_told].
    pub fn voice_talk_ended(&mut self) -> Option<Text> {
        self.voice_ask.rule.ended()
    }

    /// Text of the talk's is on its way to the field, which takes it later: the talk to name in [Typist::voice_landed].
    pub fn voice_posting(&mut self) -> i32 {
        self.voice_ask.rule.posting()
    }

    /// What was posted is in the field as [text], or was dropped (none); the talk's text as [Typist::voice_talk_ended].
    pub fn voice_landed(&mut self, talk: i32, text: Option<&[u16]>) -> Option<Text> {
        if let Some(text) = text {
            self.gather(talk, text);
        }
        self.voice_ask.rule.landed(talk, text.is_some())
    }

    /// Text of the talk's put in at once.
    pub fn voice_wrote(&mut self, text: &[u16]) {
        self.gather(self.voice_ask.rule.talk(), text);
    }

    fn gather(&mut self, talk: i32, text: &[u16]) {
        let rule = &mut self.voice_ask.rule;
        rule.voicing(true, talk);
        rule.put_in(text);
        rule.voicing(false, talk);
    }

    /// A talk's [text] is all in, [before] the field's text before the cursor read then (none: not read): the engine
    /// follows it from here; where [now] does not ask it never sees it. [hinted]: the hint was said before.
    pub fn voice_told(&mut self, text: &[u16], before: Option<&[u16]>, hinted: bool, now: Now) -> Result<(), String> {
        if !self.voice_ask.rule.told(now) {
            return self.engine.voice_edits_end().map_err(|e| describe(&e));
        }
        let (text, before) = (Utf16(text.to_vec()), before.map(|b| Utf16(b.to_vec())));
        self.engine.voice_said(self.time(), text, before, hinted).map_err(|e| describe(&e))
    }

    /// [text] went into the field, not voice's: where the engine has something to ask, the window to name in
    /// [Typist::voice_asks], the field read for it.
    pub fn voice_ask_put(&mut self, text: &[u16], now: Now) -> Result<Option<i32>, String> {
        match self.voice_ask.rule.put_in(text) {
            Put::Nothing => Ok(None),
            // a field that became a password's: the engine never sees what goes in there
            Put::Report if !now.asks() => self.voice_ask_reset().map(|()| None),
            Put::End => self.engine.voice_edits_end().map(|()| None).map_err(|e| describe(&e)),
            Put::Report => {
                let window = self.voice_ask.rule.window();
                let told = self.engine.voice_put_in(self.time(), Utf16(text.to_vec())).map_err(|e| describe(&e))?;
                let reads = self.voice_ask.rule.replied(window, told.open, told.ask.is_some(), now);
                Ok(reads.then_some(window))
            }
        }
    }

    /// What to ask, the field around the cursor being [before] and [after] (none: not read) as the engine has it; none
    /// where it is not, or [now] is another field or the switch off.
    pub fn voice_asks(
        &mut self,
        window: i32,
        before: Option<&[u16]>,
        after: Option<&[u16]>,
        hinted: bool,
        now: Now,
    ) -> Result<Option<VoiceAsked>, String> {
        if !self.voice_ask.rule.replied(window, true, true, now) {
            return Ok(None);
        }
        let [before, after] = [before, after].map(|t| t.map(|t| Utf16(t.to_vec())));
        let confirmed = self.engine.voice_confirm(self.time(), before, after).map_err(|e| describe(&e))?;
        let Some(ask) = confirmed else { return Ok(None) };
        let (said, action) = match self.voice_ask.rule.says(window, ask.hint, ask.always, hinted, now) {
            None => return Ok(None),
            Some(Said::Hint) => (worded("voice_ask_hint", &[]), String::new()),
            Some(Said::Always) => {
                (worded("voice_ask_always", &[&ask.heard, &ask.word]), worded("voice_ask_always_action", &[]))
            }
            Some(_) => (worded("voice_ask_remember", &[&ask.word]), worded("voice_ask_remember_action", &[])),
        };
        let asking = &mut self.voice_ask;
        asking.id = asking.id.wrapping_add(1);
        let hint = ask.hint;
        asking.asked = (!hint).then_some(ask);
        Ok(Some(VoiceAsked { id: asking.id, hint, said, action }))
    }

    fn asked(&self, id: i32) -> Option<RsAsk> {
        self.voice_ask.asked.clone().filter(|_| id == self.voice_ask.id)
    }

    /// The button of the notice [id]: its word added to the user's; none where another ask took its place.
    pub fn voice_remember(&mut self, id: i32) -> Result<Option<VoiceRemembered>, String> {
        let Some(ask) = self.asked(id) else { return Ok(None) };
        let (always, word) = (ask.always, ask.word.clone());
        let added = self.engine.voice_remember(self.time(), ask).map_err(|e| describe(&e))?;
        // the word added drops the engine's sessions: what is shown of the old one is not left to tap
        let reply = if added { self.reset()? } else { self.shown_now() };
        let said = match Said::after(added, always) {
            Said::Failed => worded("voice_ask_failed", &[]),
            Said::AlwaysDone => worded("voice_ask_always_done", &[&word]),
            _ => worded("voice_ask_remembered", &[&word]),
        };
        Ok(Some(VoiceRemembered { reply, said, undo: added }))
    }

    /// 撤销 of [Typist::voice_remember]: the word is off the user's again.
    pub fn voice_forget(&mut self, id: i32) -> Result<(), String> {
        let Some(ask) = self.asked(id) else { return Ok(()) };
        self.engine.voice_forget(self.time(), ask).map_err(|e| describe(&e))
    }

    /// Input finished in the field, or it became one that does not ask: nothing more is asked of what went into it, and
    /// nothing of what was said is kept.
    pub fn voice_ask_reset(&mut self) -> Result<(), String> {
        self.voice_ask.rule.reset();
        self.voice_ask.asked = None;
        self.engine.voice_edits_end().map_err(|e| describe(&e))
    }
}

#[cfg(test)]
mod tests {
    use super::WORDS;

    #[test]
    fn the_texts_are_the_apps() {
        let xml = include_str!("../../../../app/src/main/res/values-zh-rCN/strings.xml");
        for (name, text) in WORDS {
            let app = xml.split(&format!("name=\"{name}\">")).nth(1).and_then(|r| r.split('<').next());
            assert_eq!(Some(text), app, "{name}");
        }
    }
}
