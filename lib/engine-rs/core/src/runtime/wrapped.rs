// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the engine asks of the wrappers `SessionFactory.make` puts round a session (`InkOver` outermost, then
//! `StrokeFilter`, then `GlideSession`), each answered where Kotlin's `Engines` finds it by class, the rest passed in.

use super::EngineSession;
use crate::glide::GlideSession;
use crate::handwriting::InkOver;
use crate::learn::Commit;
use crate::reading::WordReading;
use crate::session::{Action, BlockScope, Choice, GlidePath, HandedBack, Offers, Session, Snapshot, Why};
use crate::stroke::{FilterAct, StrokeFilterSession};
use crate::text::Text;

impl Session for Box<dyn EngineSession + '_> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        (**self).apply(action)
    }

    fn aux_by_key(&mut self, on: bool) -> Option<Snapshot> {
        (**self).aux_by_key(on)
    }

    fn reads(&self, c: u16) -> bool {
        (**self).reads(c)
    }

    fn ends_input(&self, c: u16) -> bool {
        (**self).ends_input(c)
    }

    fn tops(&self, c: u16) -> bool {
        (**self).tops(c)
    }

    fn takes_every_character(&self) -> bool {
        (**self).takes_every_character()
    }

    fn picks_by_digit(&self) -> bool {
        (**self).picks_by_digit()
    }

    fn has_room(&self, keys: usize) -> bool {
        (**self).has_room(keys)
    }

    fn learning(&self) -> bool {
        (**self).learning()
    }

    fn written_after(&mut self, wrote: &[u16]) {
        (**self).written_after(wrote);
    }

    fn set_learning(&mut self, on: bool) {
        (**self).set_learning(on);
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        (**self).candidates(from, count)
    }

    fn offers(&mut self, index: i32) -> Offers {
        (**self).offers(index)
    }

    fn why(&mut self, index: i32) -> Option<Why> {
        (**self).why(index)
    }

    fn typed_reading(&mut self, index: i32) -> Option<Vec<WordReading>> {
        (**self).typed_reading(index)
    }

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        (**self).reading_of(index)
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        (**self).looked_up(index)
    }

    fn template(&mut self, index: i32) -> Option<String> {
        (**self).template(index)
    }

    fn codes_over(&self, text: &[u16], hint: &[u16]) -> Vec<Text> {
        (**self).codes_over(text, hint)
    }

    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        (**self).block_scope(index)
    }

    fn reread(&mut self) -> Option<Snapshot> {
        (**self).reread()
    }

    fn rereads(&self) -> bool {
        (**self).rereads()
    }

    fn passed_on(&mut self) {
        (**self).passed_on();
    }

    fn last_commit(&self) -> Option<Commit> {
        (**self).last_commit()
    }

    fn typed(&mut self, text: &[u16]) {
        (**self).typed(text);
    }

    fn before_cursor(&self) -> Text {
        (**self).before_cursor()
    }

    fn rank_after(&mut self, before: &[u16]) {
        (**self).rank_after(before);
    }

    fn picks_held(&self) -> usize {
        (**self).picks_held()
    }

    fn keys_held(&self) -> usize {
        (**self).keys_held()
    }

    fn piece_held(&self) -> Option<usize> {
        (**self).piece_held()
    }

    fn unfilter_rest(&mut self) -> Option<Snapshot> {
        (**self).unfilter_rest()
    }

    fn unseen(&mut self, on: bool) {
        (**self).unseen(on);
    }

    fn pick_kept(&mut self, i: i32) -> Snapshot {
        (**self).pick_kept(i)
    }

    fn tapped(&mut self, s: Snapshot) -> Snapshot {
        (**self).tapped(s)
    }

    fn hand_back(&mut self) -> HandedBack {
        (**self).hand_back()
    }
}

impl EngineSession for Box<dyn EngineSession + '_> {
    fn end_input(&mut self) -> Option<Snapshot> {
        (**self).end_input()
    }

    fn commit_first(&mut self, index: i32) -> Snapshot {
        (**self).commit_first(index)
    }

    fn inking(&self) -> bool {
        (**self).inking()
    }

    fn is_english(&self) -> bool {
        (**self).is_english()
    }

    fn glide(&mut self, g: GlidePath) -> Option<Action> {
        (**self).glide(g)
    }

    fn held_back(&mut self, word: &[u16], reading: &[u16], first: Text) {
        (**self).held_back(word, reading, first);
    }

    fn ink(&mut self, ink: &Action, shown: bool) {
        (**self).ink(ink, shown);
    }

    fn ink_sent(&mut self, ink: &Action) {
        (**self).ink_sent(ink);
    }

    fn pieces(&self) -> Option<(i32, i32)> {
        (**self).pieces()
    }

    fn filter(&mut self, act: FilterAct) -> Option<Snapshot> {
        (**self).filter(act)
    }
}

/// `innermost` sees through `InkOver`: a glide is its session's.
impl<S: EngineSession> EngineSession for InkOver<'_, S> {
    fn end_input(&mut self) -> Option<Snapshot> {
        Some(InkOver::end_input(self))
    }

    fn commit_first(&mut self, index: i32) -> Snapshot {
        InkOver::commit_first(self, index)
    }

    fn inking(&self) -> bool {
        InkOver::inking(self)
    }

    fn glide(&mut self, g: GlidePath) -> Option<Action> {
        self.session.glide(g)
    }

    fn ink(&mut self, ink: &Action, shown: bool) {
        let h = self.handwriting();
        if !shown && let Action::Ink { piece, reading } = ink {
            h.hold(*piece, reading.as_ref());
        }
    }

    fn ink_sent(&mut self, ink: &Action) {
        if let Some(h) = self.handwriting_made_mut()
            && !h.took(ink)
            && let Action::Ink { piece, reading } = ink
        {
            h.hold(*piece, reading.as_ref());
        }
    }

    fn pieces(&self) -> Option<(i32, i32)> {
        self.handwriting_made().map(|h| (h.ended(), h.latest_piece()))
    }

    fn filter(&mut self, act: FilterAct) -> Option<Snapshot> {
        InkOver::filter(self, act)
    }
}

/// `innermost` sees through `StrokeFilter` too.
impl<S: EngineSession> EngineSession for StrokeFilterSession<'_, '_, S> {
    fn glide(&mut self, g: GlidePath) -> Option<Action> {
        self.session.glide(g)
    }

    fn filter(&mut self, act: FilterAct) -> Option<Snapshot> {
        Some(self.filter_act(act))
    }
}

/// `is GlideSession -> s.read(glide)`.
impl<S: EngineSession> EngineSession for GlideSession<'_, S> {
    fn glide(&mut self, g: GlidePath) -> Option<Action> {
        Some(self.read_glide(g))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::keyboard::idle;

    // two keys typed, held whatever is done
    struct Two;

    impl Session for Two {
        fn apply(&mut self, _action: &Action) -> Snapshot {
            idle()
        }

        fn reads(&self, _c: u16) -> bool {
            true
        }

        fn ends_input(&self, _c: u16) -> bool {
            false
        }

        fn learning(&self) -> bool {
            true
        }

        fn set_learning(&mut self, _on: bool) {}

        fn candidates(&mut self, _from: i32, _count: i32) -> Vec<Choice> {
            Vec::new()
        }

        fn offers(&mut self, _index: i32) -> Offers {
            Offers::NONE
        }

        fn keys_held(&self) -> usize {
            2
        }
    }

    impl EngineSession for Two {}

    #[test]
    fn the_keys_held_are_the_innermosts() {
        let boxed: Box<dyn EngineSession> = Box::new(Two);
        assert_eq!(Session::keys_held(&boxed), 2, "boxed");
        let glide = GlideSession::new(boxed, Action::Reset, Box::new(|_, _| Vec::new()));
        assert_eq!(glide.keys_held(), 2, "a glide's");
        let filter = StrokeFilterSession::new(glide, None, 5);
        assert_eq!(filter.keys_held(), 2, "a stroke filter's");
        assert_eq!(InkOver::new(filter, Box::new(|| unreachable!())).keys_held(), 2, "the handwriting's");
    }
}
