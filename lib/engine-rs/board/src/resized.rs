// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
//! A window's change of size (folded, unfolded, turned, a tablet's split view): one rule for every platform's callback.

/// What a size change does to each piece of the keyboard's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// As it was: the size is not the user's doing.
    Kept,
    /// As the system's touch cancel: nothing typed, nothing deleted.
    Cancelled,
    /// Laid out for the old size, its places mean nothing now.
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Code,
    CandidatePage,
    Learning,
    HeldKey,
    LongPressPopup,
    Glide,
    Stroke,
    SpaceCursor,
    CandidateMenu,
    ExpandedCandidates,
    EmojiTones,
}

impl Part {
    pub const ALL: [Part; 11] = [
        Part::Code,
        Part::CandidatePage,
        Part::Learning,
        Part::HeldKey,
        Part::LongPressPopup,
        Part::Glide,
        Part::Stroke,
        Part::SpaceCursor,
        Part::CandidateMenu,
        Part::ExpandedCandidates,
        Part::EmojiTones,
    ];

    pub fn fate(self) -> Fate {
        match self {
            Part::Code | Part::CandidatePage | Part::Learning => Fate::Kept,
            Part::HeldKey | Part::LongPressPopup | Part::Glide | Part::Stroke | Part::SpaceCursor => Fate::Cancelled,
            Part::CandidateMenu | Part::ExpandedCandidates | Part::EmojiTones => Fate::Closed,
        }
    }
}

/// Android's service and HarmonyOS's keyboard keep the code by this: an app that remakes its screen for the new size finishes the input and starts its same field
/// anew; another restarts the field in place. The engine's code is kept through it for `within_ms` after the resize, and
/// taken away where another field starts.
#[derive(Clone, Debug)]
pub struct Kept {
    within_ms: i64,
    field: Option<String>,
    until: i64,
    held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    None,
    Keep,
    Drop,
}

impl Kept {
    pub fn new(within_ms: i64) -> Self {
        Kept { within_ms, field: None, until: 0, held: false }
    }

    /// The window resized in [field] (`memory::ContextMemory::field`'s key); [composing]: the engine holds code for it.
    /// Another while a finish holds the code (a fold told twice, the field gone meanwhile, another field's told first)
    /// waits on for the same field.
    pub fn resized(&mut self, field: Option<String>, composing: bool, now: i64) {
        if !self.held || (field.is_some() && field == self.field) {
            self.field = field.filter(|_| composing);
        }
        self.until = now + self.within_ms;
    }

    fn armed(&self, now: i64) -> bool {
        self.field.is_some() && now <= self.until
    }

    /// At a finish: true where the engine keeps its code (its focus out left out).
    pub fn finishing(&mut self, now: i64) -> bool {
        self.held = self.armed(now);
        self.held
    }

    /// At a start: the kept code stays for the same field, or goes now where a finish kept it.
    pub fn started(&mut self, field: Option<&str>, now: i64) -> Start {
        if self.armed(now) && field.is_some() && field == self.field.as_deref() {
            self.held = false;
            return Start::Keep;
        }
        let drop = self.held;
        self.field = None;
        self.held = false;
        if drop { Start::Drop } else { Start::None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_and_its_page_stay_touches_go_overlays_close() {
        for (p, f) in [
            (Part::Code, Fate::Kept),
            (Part::CandidatePage, Fate::Kept),
            (Part::Learning, Fate::Kept),
            (Part::HeldKey, Fate::Cancelled),
            (Part::LongPressPopup, Fate::Cancelled),
            (Part::Glide, Fate::Cancelled),
            (Part::Stroke, Fate::Cancelled),
            (Part::SpaceCursor, Fate::Cancelled),
            (Part::CandidateMenu, Fate::Closed),
            (Part::ExpandedCandidates, Fate::Closed),
            (Part::EmojiTones, Fate::Closed),
        ] {
            assert_eq!(f, p.fate(), "{p:?}");
        }
        assert_eq!(11, Part::ALL.len());
    }

    // engine-binding RustResizedTest's theSameFieldStartedSoonAfterKeepsItsCodeAnotherDropsIt, step for step
    #[test]
    fn the_same_field_started_soon_after_keeps_its_code_another_drops_it() {
        let a = Some("a".to_string());
        let mut kept = Kept::new(1000);
        kept.resized(a.clone(), true, 0);
        assert!(kept.finishing(300), "the view's finish");
        assert!(kept.finishing(310), "the input's finish");
        assert_eq!(Start::Keep, kept.started(Some("a"), 320));
        assert!(kept.finishing(400), "the keyboard hidden and shown again as the screen settles");
        assert_eq!(Start::Keep, kept.started(Some("a"), 410));
        assert_eq!(Start::None, kept.started(Some("a"), 1001), "past the time");
        kept.resized(a.clone(), true, 0);
        assert!(kept.finishing(300));
        assert_eq!(Start::Drop, kept.started(Some("b"), 320), "another field: the focus out left out done now");
        assert_eq!(Start::None, kept.started(Some("a"), 330));
        kept.resized(a.clone(), true, 0);
        assert!(!kept.finishing(1001), "too late: an ordinary finish");
        assert_eq!(Start::None, kept.started(Some("a"), 1002));
        kept.resized(a.clone(), true, 0);
        assert_eq!(Start::Keep, kept.started(Some("a"), 200), "restarted in place, no finish");
        assert_eq!(Start::None, kept.started(Some("b"), 300), "another field restarted: nothing was left out");
        kept.resized(a.clone(), true, 0);
        assert!(kept.finishing(300));
        assert_eq!(Start::Drop, kept.started(Some("b"), 5000), "kept past the time, then another field: still dropped");
        kept.resized(a, false, 0);
        assert!(!kept.finishing(10), "nothing typed: nothing kept");
    }

    // a fold's second event after the app finished its field: told with no field, it still waits for that field
    #[test]
    fn a_resize_with_no_field_while_held_keeps_the_code_for_the_field() {
        let mut kept = Kept::new(2000);
        kept.resized(Some("a".into()), true, 0);
        assert!(kept.finishing(300));
        kept.resized(None, true, 400);
        assert_eq!(Start::Keep, kept.started(Some("a"), 2300), "the same field, within the time from the second");
        kept.resized(Some("a".into()), true, 5000);
        assert!(kept.finishing(5300));
        kept.resized(None, false, 5400);
        assert_eq!(Start::Drop, kept.started(Some("b"), 5500), "another field: still dropped");
        kept.resized(None, true, 9000);
        assert!(!kept.finishing(9100), "no field, nothing held: nothing kept");
        // the next field's told before it starts: the code is still the first one's
        kept.resized(Some("a".into()), true, 10000);
        assert!(kept.finishing(10300));
        kept.resized(Some("b".into()), true, 10400);
        assert_eq!(Start::Drop, kept.started(Some("b"), 10500), "not carried over to b");
    }

    // RustResizedTest's aFieldOfTheSamePageIsAnotherField: a page's fields told apart by name and hint
    #[test]
    fn a_field_of_the_same_page_is_another_field() {
        use crate::memory::ContextMemory;
        let search = ContextMemory::field(Some("com.android.chrome"), 7, 1, None, Some("搜索"));
        let name = ContextMemory::field(Some("com.android.chrome"), 7, 1, None, Some("姓名"));
        let named = ContextMemory::field(Some("com.android.chrome"), 7, 1, Some("q"), Some("搜索"));
        let mut kept = Kept::new(2000);
        for other in [&name, &named] {
            kept.resized(Some(search.clone()), true, 0);
            assert!(kept.finishing(300));
            assert_eq!(Start::Drop, kept.started(Some(other), 320), "not carried over to {other}");
        }
        kept.resized(Some(search), true, 0);
        let same = ContextMemory::field(Some("com.android.chrome"), 7, 1, None, Some("搜索"));
        assert_eq!(Start::Keep, kept.started(Some(&same), 320));
    }
}
