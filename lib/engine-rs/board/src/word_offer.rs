// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! When a table's offered words go up on the notice strip (ime-core's `WordOfferGate`): [PAUSE_MS] after the last finger
//! left the keys, never over another notice. The caller times it: [WordOfferGate::due] after the pause each `true` asks
//! for. And when the one up counts as seen: [WordOfferGate::seen] once it has stayed [SEEN_MS].

use youmo_engine::session::{OfferedWord, WordOffer};
use youmo_engine::text::Text;

/// Longer than between characters typed on, shorter than stopping to look.
pub const PAUSE_MS: i64 = 800;

/// Up this long, an offer was read and left: not offered again in the field.
pub const SEEN_MS: i64 = 1000;

/// Offer `id`'s words to show, each with its index there, which a tap names.
#[derive(Clone, Debug, PartialEq)]
pub struct Due {
    pub id: i32,
    pub words: Vec<(usize, OfferedWord)>,
}

#[derive(Clone, Debug, Default)]
pub struct WordOfferGate {
    offer: Option<WordOffer>,
    fingers: u32,
    // the offer up on the strip and when it went up; None once it went or was told seen
    up: Option<(i32, i64)>,
}

impl WordOfferGate {
    /// The session's offer, or None as it withdrew it. Whether to time the pause from now.
    pub fn offered(&mut self, offer: Option<WordOffer>) -> bool {
        self.offer = offer;
        // the session changes its offer only by withdrawing the one up, which takes it off the strip
        self.up = None;
        self.time_from()
    }

    /// A finger down anywhere on the keyboard: no pause while one is held.
    pub fn down(&mut self) {
        self.fingers += 1;
    }

    /// Whether to time the pause from now: the last finger left.
    pub fn up(&mut self) -> bool {
        self.fingers = self.fingers.saturating_sub(1);
        self.time_from()
    }

    /// Every finger gone at once (a cancel, the keyboard hidden). Whether to time the pause from now.
    pub fn released(&mut self) -> bool {
        self.fingers = 0;
        self.time_from()
    }

    /// Another notice came: this offer is not shown, nor the one up seen.
    pub fn noticed(&mut self) {
        self.offer = None;
        self.hidden();
    }

    /// The one up was put away: not seen unless told so already.
    pub fn hidden(&mut self) {
        self.up = None;
    }

    /// Offer `id` went up at `now`.
    pub fn shown(&mut self, id: i32, now: i64) {
        self.up = Some((id, now));
    }

    /// The offer to tell seen at `now`, once: up [SEEN_MS] and still there. None for one gone sooner, a flash the next key
    /// took, so that it may be offered again in the field.
    pub fn seen(&mut self, now: i64) -> Option<i32> {
        self.up.take_if(|(_, at)| now - *at >= SEEN_MS).map(|(id, _)| id)
    }

    fn time_from(&self) -> bool {
        self.offer.is_some() && self.fingers == 0
    }

    /// The pause ended: the offer to show, or None where it would cover another notice, a screen reader would read it after
    /// every character, or the letters are not shown. Each offer at most once; its words then [readable].
    pub fn ready(&mut self, notice_shown: bool, touch_exploring: bool, letters: bool) -> Option<WordOffer> {
        if self.fingers > 0 {
            return None;
        }
        self.offer.take().filter(|_| !notice_shown && !touch_exploring && letters)
    }

    /// [Self::ready]'s words the field, read only for one, has `before` the cursor.
    pub fn due(
        &mut self,
        notice_shown: bool,
        touch_exploring: bool,
        letters: bool,
        before: impl FnOnce() -> Option<Text>,
    ) -> Option<Due> {
        let offer = self.ready(notice_shown, touch_exploring, letters)?;
        readable(offer, &before()?)
    }
}

/// The words `read` back before the cursor: a tap checks it, so another would do nothing.
pub fn readable(offer: WordOffer, read: &[u16]) -> Option<Due> {
    let words: Vec<_> = offer.words.into_iter().enumerate().filter(|(_, w)| read.ends_with(&w.text)).collect();
    (!words.is_empty()).then_some(Due { id: offer.id, words })
}
