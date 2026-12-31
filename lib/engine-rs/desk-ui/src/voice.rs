//! A shell's part of a talk: when to ask again, which words are in the field already, and what becomes of the underlined
//! ones where no answer comes. The engine's part is `youmo-desk`'s `voice`.

use std::collections::HashMap;
use youmo_wire::message::{Field, Piece, Shown, VoiceAsk};

/// After an answer that did not come.
const MISSED_MS: u32 = 100;
/// The underlined words wait this long for an engine that does not answer, then they stay in the field as text.
const GIVE_UP_MS: u64 = 5_000;
/// A key waits this long for the last words of the talk it ends, asking every [END_AGAIN_MS]: 0.3 s are listened to, and
/// a slow computer takes another 0.7 s for them.
pub const LAST_MS: u64 = 1_500;
pub const END_AGAIN_MS: u64 = 30;

#[derive(Debug, Default)]
pub struct Talk {
    again_ms: Option<u32>,
    key: i32,
    // characters of the composition where it is a talk's, else 0
    spoken: u32,
    put: Option<(u32, u32)>,
    // the underlined words after a piece not known to be in the field, and the cursor in them
    after: Option<(String, u32)>,
    // the field typed in, and of each what was left there as text, all since the start, and what of it was answered to
    context: u32,
    left: HashMap<u32, (u32, u32)>,
    // since when there is no answer
    missed: Option<u64>,
    // what an ask with no answer yet told of the characters left
    asked: Option<u32>,
    // the voice key went down and no ask was answered since
    fresh: bool,
    clicked: bool,
    // by the last answer, the talk is not over; and it is, but may have more to give
    lasts: bool,
    owes: bool,
    // a key waits for the last words
    ends: bool,
}

impl Talk {
    /// An answer came, to [Talk::ask] or anything else. What goes into the field ahead of all else in it: [Talk::put] once
    /// it is there, and only then `shown` has the words after it. A piece the program refused comes again. Nothing said goes in, or is underlined, by an answer from before the engine heard of [Talk::tail_left].
    pub fn heard(&mut self, shown: &mut Shown) -> Option<Piece> {
        self.missed = None;
        self.after = None;
        let Some(voice) = &shown.voice else {
            self.enter(self.context);
            return None;
        };
        (self.lasts, self.owes) = (voice.lasts, voice.lasts || voice.piece.is_some());
        let (left, told) = self.left.entry(self.context).or_default();
        let asked = self.asked.take();
        // a key had its answer: what comes now may be another talk's
        self.ends &= self.lasts && asked.is_some();
        if let Some(asked) = asked {
            (*told, self.clicked) = (asked, false);
        }
        let early = *told != *left;
        self.fresh = asked.is_none() && (self.fresh || self.again_ms.is_none());
        (self.again_ms, self.key) = (Some(voice.again_ms), voice.key);
        if early {
            self.spoken = 0;
            if voice.spoken {
                shown.preedit.clear();
                shown.preedit_cursor = 0;
            }
            return None;
        }
        let piece = voice.piece.clone().filter(|p| Some((p.talk, p.number)) != self.put);
        self.spoken = 0;
        if voice.spoken {
            if piece.is_some() {
                self.after = Some((std::mem::take(&mut shown.preedit), std::mem::take(&mut shown.preedit_cursor)));
            } else {
                self.spoken = shown.preedit.chars().count() as u32;
            }
        }
        piece
    }

    /// The program took the piece [Talk::heard] gave with `shown`, which has the words after it again. Underlined without
    /// the piece and then left in the field as text, they would be counted off it.
    pub fn put(&mut self, piece: &Piece, shown: &mut Shown) {
        self.put = Some((piece.talk, piece.number));
        if let Some((text, cursor)) = self.after.take() {
            self.spoken = text.chars().count() as u32;
            (shown.preedit, shown.preedit_cursor) = (text, cursor);
        }
    }

    /// An answer to [Talk::ask] did not come: whether the composition stays as it is, to be asked after again. Else it is
    /// left in the field as text.
    pub fn missed(&mut self, now_ms: u64) -> bool {
        (self.asked, self.ends) = (None, false);
        if self.again_ms.is_none() {
            return false;
        }
        let since = *self.missed.get_or_insert(now_ms);
        if now_ms.saturating_sub(since) < GIVE_UP_MS {
            self.again_ms = Some(MISSED_MS);
            return true;
        }
        self.tail_left();
        self.enter(self.context);
        false
    }

    /// The next [Talk::ask] is due after this; None: there is no talk.
    pub fn again_ms(&self) -> Option<u32> {
        self.again_ms
    }

    /// The voice key's keysym, while there is a talk or it is down.
    pub fn key(&self) -> i32 {
        self.key
    }

    /// A key that is not up, a repeat, the voice key or Esc is to have the last words go in first: [Talk::end] and
    /// [Talk::ask] until [Talk::owes] says no, [LAST_MS] at most, and only then it goes to the engine.
    pub fn lasts(&self) -> bool {
        self.lasts
    }

    /// Whether words of the talk may still come, or one that went in is not told of yet.
    pub fn owes(&self) -> bool {
        self.owes
    }

    /// Every [Talk::ask] says from now on that a key waits, until the key is given or an answer does not come.
    pub fn end(&mut self) {
        self.ends = self.lasts;
    }

    /// Whether the composition is a talk's, whose spaces are its own and stay when it is left in the field.
    pub fn spoken(&self) -> bool {
        self.spoken > 0
    }

    /// The mouse was clicked, to be told by an [Talk::ask] at once: the voice key let go before it is a tap.
    pub fn clicked(&mut self) {
        self.clicked = self.again_ms.is_some();
    }

    /// The wheel was turned: with the key it is a zoom, but a talk goes on. To be told as [Talk::clicked] is.
    pub fn wheeled(&mut self) {
        self.clicked |= self.fresh;
    }

    /// The composition was left in the field as text, by the program or by the shell.
    pub fn tail_left(&mut self) {
        if self.spoken == 0 {
            return;
        }
        let left = &mut self.left.entry(self.context).or_default().0;
        *left = left.wrapping_add(std::mem::take(&mut self.spoken));
    }

    /// The field has none of the talk's words underlined, and none are to be: they were refused, or [Talk::tail_left].
    pub fn unsaid(&mut self) {
        (self.spoken, self.after) = (0, None);
    }

    /// The field `context` is typed in now, before its answer is [Talk::heard]. What was underlined
    /// in the one before and stays there is told of ahead, by [Talk::tail_left].
    pub fn enter(&mut self, context: u32) {
        *self = Talk { put: self.put, context, left: std::mem::take(&mut self.left), ..Talk::default() };
    }

    /// `down`: whether the voice key is, where the system says.
    pub fn ask(&mut self, field: Field, down: Option<bool>) -> VoiceAsk {
        let left = self.left.get(&self.context).map_or(0, |l| l.0);
        self.asked = Some(left);
        VoiceAsk { context: self.context, field, put: self.put, down, clicked: self.clicked, end: self.ends, left }
    }
}
