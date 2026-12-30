//! A shell's part of a talk: when to ask again, which words are in the field already, and what becomes of the underlined
//! ones where no answer comes. The engine's part is `youmo-desk`'s `voice`.

use youmo_wire::message::{Field, Piece, Shown, VoiceAsk};

/// After an answer that did not come.
const MISSED_MS: u32 = 100;
/// The underlined words wait this long for an engine that does not answer, then they stay in the field as text.
const GIVE_UP_MS: u64 = 5_000;

#[derive(Debug, Default)]
pub struct Talk {
    again_ms: Option<u32>,
    // the composition in the field is a talk's
    spoken: bool,
    put: Option<(u32, u32)>,
    // since when there is no answer
    missed: Option<u64>,
    clicked: bool,
    tail_left: bool,
}

impl Talk {
    /// An answer came. What goes into the field ahead of all else in it; [Talk::put] once it is there.
    pub fn heard<'a>(&mut self, shown: &'a Shown) -> Option<&'a Piece> {
        self.missed = None;
        let voice = shown.voice.as_deref();
        self.again_ms = voice.map(|v| v.again_ms);
        self.spoken = voice.is_some() && !shown.preedit.is_empty();
        voice?.piece.as_ref().filter(|p| Some((p.talk, p.number)) != self.put)
    }

    /// The program took the piece. One it refused is not told of, and comes again.
    pub fn put(&mut self, piece: &Piece) {
        self.put = Some((piece.talk, piece.number));
    }

    /// An answer did not come: whether the composition stays as it is, to be asked after again. Else it is not a talk's, or
    /// waited long enough, and is left in the field as text.
    pub fn missed(&mut self, now_ms: u64) -> bool {
        if self.again_ms.is_none() {
            return false;
        }
        let since = *self.missed.get_or_insert(now_ms);
        if now_ms.saturating_sub(since) < GIVE_UP_MS {
            self.again_ms = Some(MISSED_MS);
            return true;
        }
        self.over();
        false
    }

    /// The next [Talk::ask] is due after this; None: there is no talk.
    pub fn again_ms(&self) -> Option<u32> {
        self.again_ms
    }

    /// Whether the composition is a talk's, whose spaces are its own and stay when it is left in the field.
    pub fn spoken(&self) -> bool {
        self.spoken
    }

    pub fn clicked(&mut self) {
        self.clicked = self.again_ms.is_some();
    }

    /// The composition was left in the field as text, by the program or by the shell, and the field is still typed in.
    pub fn tail_left(&mut self) {
        self.tail_left |= std::mem::take(&mut self.spoken);
    }

    /// The field is typed in no more.
    pub fn over(&mut self) {
        *self = Talk { put: self.put, ..Talk::default() };
    }

    /// `down`: whether the voice key is, where the system says.
    pub fn ask(&mut self, context: u32, field: Field, down: Option<bool>) -> VoiceAsk {
        let (clicked, tail_left) = (std::mem::take(&mut self.clicked), std::mem::take(&mut self.tail_left));
        VoiceAsk { context, field, put: self.put, down, clicked, tail_left }
    }
}
