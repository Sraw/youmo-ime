//! 编码行「输入框里」: the code shown in the field as IME Kit's preview text, where board's [CodeInField] routes it,
//! else on the strip. Measured in ArkUI's text field: the preview sits in the text at the cursor, which the field then
//! tells, and its reads give, after it; insertText takes its place, a deletion would take its characters. So every
//! write here ends it first, and what the field tells or gives of it is taken back to the cursor before it.

use youmo_board::code_route::{CodeInField, Route};
use youmo_board::code_row::{beside_field, field_tap_lists};
use youmo_board::field::EditorTraits;

use crate::editing::{Editing, FieldEdit};

/// A place told may be told again this long.
const TOLD_WITHIN_MS: i64 = 1000;

/// One not told yet may be so long: HarmonyOS ends an app held up for 6 s.
const HELD_UP_MS: i64 = 6000;

/// Where a write left the cursor, and the cursor before the code there.
struct Passed {
    place: i32,
    base: i32,
    told: bool,
    till: i64,
}

#[derive(Default)]
pub(crate) struct FieldCode {
    route: CodeInField,
    /// The code in the field, empty for none.
    text: String,
    /// The cursor before it.
    at: i32,
    /// The places the writes passed, in order: the field tells each once in that order, or skips it for a later one.
    passed: Vec<Passed>,
    /// A tap left the field's cursor amid the code: the next [`Editing::place_code`] writes it anew, which puts the
    /// cursor back at its end, where a read before the cursor and the next tap are told from.
    tapped: bool,
    /// The place told last, a tap's too, and when: it may be told twice.
    heard: Option<(i32, i64)>,
}

fn units(text: &str) -> i32 {
    text.encode_utf16().count() as i32
}

fn preview(kind: &str, text: &str) -> FieldEdit {
    FieldEdit { kind: kind.into(), text: text.into(), count: 0, to: 0 }
}

impl FieldCode {
    fn end(&self) -> i32 {
        self.at + units(&self.text)
    }

    /// Whether the field telling `at` tells of a write, not of a tap: of one it has not told yet, or the last told again.
    fn owed(&self, at: i32, now: i64) -> bool {
        self.passed.iter().any(|p| !p.told && p.place == at && now <= p.till)
            || self.heard.is_some_and(|(place, when)| place == at && now - when <= TOLD_WITHIN_MS)
    }

    /// The field's place without a preview in it: `None` where it is a place of none.
    fn base(&self, at: i32, now: i64) -> Option<i32> {
        if !self.text.is_empty() && at == self.end() {
            return Some(self.at);
        }
        let there = |p: &&Passed| p.place == at && now <= p.till;
        let next = self.passed.iter().filter(there).find(|p| !p.told);
        next.or_else(|| self.passed.iter().rev().find(there))
            .map(|p| p.base)
            .or_else(|| (!self.text.is_empty() && self.owed(at, now)).then_some(self.at))
    }

    fn pass(&mut self, place: i32, now: i64) {
        self.passed.retain(|p| now <= p.till);
        self.passed.push(Passed { place, base: self.at, told: false, till: now + HELD_UP_MS });
    }

    /// The field told `at`, which tells of all up to there; `last`: where the writes left the cursor.
    fn told(&mut self, at: i32, last: bool, now: i64) {
        let next = self.passed.iter().position(|p| !p.told && p.place == at);
        let through = next.map_or(if last { self.passed.len() } else { 0 }, |i| i + 1);
        for p in self.passed[..through].iter_mut().filter(|p| !p.told) {
            (p.told, p.till) = (true, now + TOLD_WITHIN_MS);
        }
        self.heard = Some((at, now));
    }

    fn gone(&mut self, now: i64) {
        if !self.text.is_empty() {
            self.pass(self.at, now);
            self.text.clear();
            self.heard = None;
        }
    }
}

impl Editing {
    /// A field opened: [previews] its EditorAttribute's isTextPreviewSupported.
    pub fn start_code(&mut self, password: bool, plain: bool, previews: bool) {
        let traits = EditorTraits { is_password: password, is_number: plain || !previews, ..Default::default() };
        self.code.route.start_input(&traits, false);
    }

    /// The code (empty for none) in the field or out of it: the preview writes. [in_field]: the setting.
    pub fn place_code(&mut self, in_field: bool, code: &str) -> Vec<FieldEdit> {
        let typed = code.encode_utf16().collect::<Vec<_>>();
        let selection = self.session.selection.latest();
        // over a selection the code is on the strip: in the field it would take the selection's place
        let route = self.code.route.decide(
            in_field && !self.blind(),
            (!code.is_empty()).then_some(&typed[..]),
            selection,
            false,
        );
        let now = (self.session.clock)();
        if route == Some(Route::Field) {
            let tapped = std::mem::take(&mut self.code.tapped);
            if code == self.code.text && !tapped {
                return vec![];
            }
            if self.code.text.is_empty() {
                self.code.at = selection.start;
                // a commit just before may be told after it
                self.code.pass(selection.start, now);
            }
            self.code.text = code.to_string();
            self.code.pass(self.code.end(), now);
            return vec![preview("preview", code)];
        }
        if self.code.text.is_empty() {
            return vec![];
        }
        self.code.gone(now);
        vec![preview("preview-end", "")]
    }

    /// Whether the code is in the field.
    pub fn code_in_field(&self) -> bool {
        !self.code.text.is_empty()
    }

    /// Whether the strip shows the code: `listed` and `cursor` as [`beside_field`].
    pub fn code_on_strip(&self, listed: i32, cursor: i32) -> bool {
        !self.code_in_field() || beside_field(listed, cursor)
    }

    /// The field told `at`, collapsed: the code point of the code there where only a tap puts the cursor, or -1. An app
    /// that emptied or rewrote its field tells such a place too: [`Editing::code_tapped`] once the code is still read there.
    pub fn code_tap(&mut self, at: i32) -> i32 {
        let place = at - self.code.at;
        let ours = self.code.owed(at, (self.session.clock)()) || self.session.selection.predicts(at, at);
        if place < 0 || !field_tap_lists(place, units(&self.code.text)) || ours {
            return -1;
        }
        let before: Vec<u16> = self.code.text.encode_utf16().take(place as usize).collect();
        String::from_utf16_lossy(&before).chars().count() as i32
    }

    /// The tap at `at` is taken: `around`, what the field has on both sides of it, still has the code.
    pub fn code_tapped(&mut self, at: i32, around: &str) -> bool {
        if self.code.text.is_empty() || !around.contains(&self.code.text) {
            return false;
        }
        self.code.tapped = true;
        self.code.heard = Some((at, (self.session.clock)()));
        true
    }

    /// The field would not take a preview: the code floats till the next field.
    pub fn code_fell_back(&mut self) {
        self.code.route.fall_back();
        self.code.text.clear();
    }

    /// What the field gives before its cursor, without the code shown at its end.
    pub fn without_code(&self, before: String) -> String {
        match before.strip_suffix(&self.code.text) {
            Some(rest) if !self.code.text.is_empty() => rest.to_string(),
            _ => before,
        }
    }

    /// The cursor the field gives or tells, before the code: one a preview left it at is the cursor before that.
    pub fn place_without_code(&mut self, at: i32) -> i32 {
        if self.commit_ends(at) { at } else { self.code.base(at, (self.session.clock)()).unwrap_or(at) }
    }

    /// No code is there and the writes left the cursor at `at`, where an older code may have ended too.
    fn commit_ends(&self, at: i32) -> bool {
        self.code.text.is_empty() && self.session.selection.latest().range_equals(at, at)
    }

    /// The field told [at], collapsed: `Some(the cursor before a preview)` where a preview of its own left it there,
    /// and `None` where that is not a place the writes made here pass (the field told it out of order).
    pub(crate) fn code_told(&mut self, at: i32) -> Option<Option<i32>> {
        let now = (self.session.clock)();
        let base = self.code.base(at, now);
        let commit = self.commit_ends(at);
        self.code.told(at, commit || self.code_in_field() && at == self.code.end(), now);
        if commit {
            return None;
        }
        let base = base?;
        let s = &self.session.selection;
        Some((s.current.range_equals(base, base) || s.predicts(base, base)).then_some(base))
    }

    /// Before any other write: the code taken out first.
    pub(crate) fn code_ends(&mut self, made: &mut Vec<FieldEdit>) {
        if !made.is_empty() && !self.code.text.is_empty() {
            let now = (self.session.clock)();
            self.code.gone(now);
            made.insert(0, preview("preview-end", ""));
        }
    }

    pub(crate) fn forget_code(&mut self) {
        self.code.text.clear();
        self.code.passed.clear();
        self.code.heard = None;
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    fn kinds(made: &[FieldEdit]) -> Vec<String> {
        made.iter().map(|e| if e.text.is_empty() { e.kind.clone() } else { format!("{} {}", e.kind, e.text) }).collect()
    }

    fn opened(now: &Rc<Cell<i64>>) -> Editing {
        let mut e = Editing::with_clock(now.clone());
        e.start_code(false, false, true);
        e.moved(5, 5);
        e.place(5);
        e
    }

    // @Uat("PR-149")
    #[test]
    fn a_code_begun_before_the_field_tells_what_it_has_selected_is_on_the_strip() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        e.start();
        e.start_code(false, false, true);
        e.place(4);
        assert!(e.place_code(true, "d").is_empty());
        assert!(!e.moved(0, 4) && e.place_code(true, "dz").is_empty());
        assert_eq!(kinds(&e.write("的")), ["insert 的"]);
        assert_eq!(e.reckoned(), 1);
        assert!(!e.moved(1, 1) && e.place_code(true, "").is_empty());
        // told, the next is in the field
        assert_eq!(kinds(&e.place_code(true, "d")), ["preview d"]);
    }

    #[test]
    fn the_code_goes_in_as_a_preview_and_a_commit_takes_it_out_first() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        assert_eq!(kinds(&e.place_code(true, "ni")), ["preview ni"]);
        assert!(e.code_in_field());
        assert_eq!(kinds(&e.place_code(true, "ni")), Vec::<String>::new());
        assert_eq!(kinds(&e.place_code(true, "nih")), ["preview nih"]);
        assert_eq!(kinds(&e.write("你")), ["preview-end", "insert 你"]);
        assert!(!e.code_in_field());
        assert_eq!(e.reckoned(), 6);
        // the next code where that left the cursor
        assert_eq!(kinds(&e.place_code(true, "h")), ["preview h"]);
        assert_eq!(e.place_without_code(7), 6);
    }

    fn taps(e: &mut Editing, at: i32, around: &str) -> i32 {
        match e.code_tap(at) {
            place if place >= 0 && e.code_tapped(at, around) => place,
            _ => -1,
        }
    }

    // @Uat("PY-430")
    #[test]
    fn a_tap_in_the_code_tells_its_place_and_the_code_is_written_anew_after_it() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        assert_eq!(e.code_tap(5), -1);
        e.place_code(true, "ni h");
        e.place_code(true, "ni ha");
        // its own places, the one before told late among them
        assert_eq!((e.code_tap(10), e.code_tap(9)), (-1, -1));
        assert!(!e.moved(10, 10));
        now.set(2000);
        assert_eq!((e.code_tap(4), e.code_tap(11)), (-1, -1));
        assert_eq!((taps(&mut e, 5, "abcdeni ha"), taps(&mut e, 9, "abcdeni ha")), (0, 4));
        assert_eq!(kinds(&e.place_code(true, "ni ha")), ["preview ni ha"]);
        assert!(e.place_code(true, "ni ha").is_empty());
        assert!(!e.moved(10, 10));
        assert_eq!(kinds(&e.write("你")), ["preview-end", "insert 你"]);
        assert_eq!(e.reckoned(), 6);
    }

    // @Uat("PY-430")
    #[test]
    fn a_commit_told_after_the_next_code_went_in_is_no_tap() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        e.place_code(true, "ggll");
        now.set(5000);
        // 顶字: the word, then the next code, before the field tells of either
        e.write("五");
        e.place_code(true, "g");
        for at in [9, 5, 6, 6, 7] {
            assert_eq!(e.code_tap(at), -1, "{at}");
            assert!(!e.moved(at, at), "{at}");
        }
        // told all: the user's from here on
        assert_eq!(e.code_tap(6), 0);
        // an app held up tells later than that
        e.write("六");
        e.place_code(true, "gg");
        now.set(9000);
        assert_eq!(e.code_tap(7), -1);
        assert!(!e.moved(7, 7) && !e.moved(9, 9));
        assert_eq!(taps(&mut e, 7, "gg"), 0);
    }

    // @Uat("PY-430")
    #[test]
    fn what_an_app_held_up_tells_of_the_letters_typed_meanwhile_is_no_tap() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        for code in ["n", "ni", "ni h"] {
            e.place_code(true, code);
        }
        now.set(3000);
        for at in [6, 7, 9] {
            assert_eq!(e.code_tap(at), -1, "{at}");
            assert!(!e.moved(at, at), "{at}");
        }
        assert_eq!(taps(&mut e, 7, "ni h"), 2);
    }

    // @Uat("PY-430")
    #[test]
    fn an_older_place_where_the_writes_end_too_is_not_the_last_told() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        // a letter taken back and typed again
        for code in ["n", "ni", "nih", "ni", "nih"] {
            e.place_code(true, code);
        }
        now.set(3000);
        for at in [6, 7, 8, 7, 8] {
            assert_eq!(e.code_tap(at), -1, "{at}");
            assert!(!e.moved(at, at), "{at}");
        }
        assert_eq!(taps(&mut e, 7, "nih"), 2);
    }

    // @Uat("PY-430")
    #[test]
    fn an_older_place_where_the_next_code_ends_leaves_that_code() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        for code in ["n", "ni", "nih", "niha", "nihao"] {
            e.place_code(true, code);
        }
        e.write("你好");
        e.place_code(true, "m");
        e.place_code(true, "ma");
        now.set(3000);
        for at in [6, 7, 8, 9, 10, 7, 8, 9] {
            assert_eq!(e.code_tap(at), -1, "{at}");
            assert!(!e.moved(at, at), "{at}");
        }
        assert!(e.code_in_field());
        assert_eq!(e.reckoned(), 7);
    }

    // @Uat("PY-430")
    #[test]
    fn a_code_as_long_as_the_last_is_told_too() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        e.place_code(true, "ni h");
        e.place_code(true, "ni hao");
        assert!(!e.moved(11, 11));
        now.set(500);
        e.place_code(true, "ni gao");
        // measured in ArkUI's fields and a web page
        assert!(!e.moved(11, 11));
        assert_eq!(taps(&mut e, 9, "ni gao"), 4);
    }

    // @Uat("PY-430")
    #[test]
    fn a_letter_taken_back_told_late_after_the_same_place_leaves_the_code() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        for (when, code) in [(0, "ni"), (100, "nih"), (200, "ni")] {
            now.set(when);
            e.place_code(true, code);
        }
        for (when, at) in [(250, 7), (2000, 8), (2000, 7)] {
            now.set(when);
            assert_eq!(e.code_tap(at), -1, "{at}");
            assert!(!e.moved(at, at), "{at}");
        }
        assert!(e.code_in_field());
    }

    // @Uat("PY-430")
    #[test]
    fn a_syllable_is_tapped_as_soon_as_the_letters_are_told() {
        for wait in [50, 300, 700] {
            let now = Rc::new(Cell::new(0));
            let mut e = opened(&now);
            for code in ["n", "ni", "ni h", "ni ha", "ni hao"] {
                now.set(now.get() + 600);
                e.place_code(true, code);
                let at = 5 + code.len() as i32;
                assert!(!e.moved(at, at));
            }
            now.set(now.get() + wait);
            assert_eq!(taps(&mut e, 9, "ni hao"), 4, "{wait}");
        }
    }

    /// `nihao` typed a letter each `every` ms, each told, then 你好 and `more`.
    fn committed(every: i64, more: &str) -> (Editing, Rc<Cell<i64>>) {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        for n in 1..=5 {
            e.place_code(true, &"nihao"[..n]);
            assert!(!e.moved(5 + n as i32, 5 + n as i32));
            now.set(now.get() + every);
        }
        e.write("你好");
        if !more.is_empty() {
            e.write(more);
        }
        (e, now)
    }

    // @Uat("PY-430")
    #[test]
    fn a_commit_ending_where_the_code_once_did_is_told_and_backspace_takes_it() {
        for every in [100, 300, 600, 900] {
            // ArkUI's fields skip the code's start, a web page tells it
            for (more, late, places) in
                [("", 5, &[5, 7][..]), ("", 5, &[7]), ("", 1500, &[5, 7]), ("们", 5, &[5, 7, 8]), ("们", 900, &[7, 8])]
            {
                let (mut e, now) = committed(every, more);
                now.set(now.get() + late);
                for &at in places {
                    assert!(!e.moved(at, at), "{every} {late} {places:?} {at}");
                }
                assert!(e.settled(), "{every} {late} {places:?}");
                let end = *places.last().unwrap();
                assert_eq!(e.place_without_code(end), end);
                now.set(now.get() + 2000);
                assert_eq!(kinds(&e.backspace(Some("abcde你好"))), ["delete"], "{every} {late} {places:?}");
                assert_eq!(e.reckoned(), end - 1);
            }
        }
    }

    // @Uat("PY-430")
    #[test]
    fn a_commit_ending_where_the_code_once_did_told_with_all_of_it_by_an_app_held_up() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        for n in 1..=5 {
            e.place_code(true, &"nihao"[..n]);
        }
        e.write("你好");
        e.write("们");
        now.set(3000);
        for at in [6, 7, 8, 9, 10, 5, 7, 8] {
            assert!(!e.moved(at, at), "{at}");
        }
        assert!(e.settled());
        assert_eq!(e.reckoned(), 8);
        // the user's own at once after it
        assert!(e.moved(2, 2));
    }

    /// Letters, ⌫ and words at any speed, told in order at any delay, some code starts skipped.
    // @Uat("PY-430")
    #[test]
    fn whatever_is_typed_its_echoes_are_no_taps_and_end_no_code() {
        let mut seed = 7u64;
        let mut roll = |n: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        for round in 0..3000 {
            let now = Rc::new(Cell::new(0));
            let mut e = opened(&now);
            let (mut code, mut at, mut echoes, mut free) = (String::new(), 5, std::collections::VecDeque::new(), 0);
            let (pace, lag) = ([80, 300, 700][roll(3) as usize], [5, 200, 900, 2500][roll(4) as usize]);
            for step in 0..14 {
                now.set(now.get() + 20 + roll(pace) as i64);
                while echoes.front().is_some_and(|&(when, _)| when <= now.get()) {
                    let (_, place) = echoes.pop_front().unwrap();
                    assert_eq!(e.code_tap(place), -1, "round {round} step {step} {place}");
                    assert!(!e.moved(place, place), "round {round} step {step} {place}");
                }
                assert_eq!(e.code_in_field(), !code.is_empty(), "round {round} step {step}");
                let mut told = vec![];
                match roll(6) {
                    0 if code.len() > 1 => {
                        code.pop();
                        e.place_code(true, &code);
                    }
                    1 if !code.is_empty() => {
                        let word = &"你好吗"[..3 * (1 + roll(3) as usize)];
                        e.write(word);
                        if roll(2) == 0 {
                            told.push(at);
                        }
                        at += word.chars().count() as i32;
                        code.clear();
                    }
                    _ => {
                        code.push('a');
                        e.place_code(true, &code);
                    }
                }
                told.push(at + code.len() as i32);
                // held up: what is told waits for the one before
                free = free.max(now.get() + roll(lag) as i64);
                echoes.extend(told.into_iter().map(|place| (free, place)));
            }
            for (when, place) in echoes {
                now.set(when.max(now.get()));
                assert_eq!(e.code_tap(place), -1, "round {round} end {place}");
                assert!(!e.moved(place, place), "round {round} end {place}");
            }
            assert!(e.settled() && !e.unheard, "round {round}");
            assert_eq!(e.reckoned(), at, "round {round}");
            if code.len() > 1 {
                assert_eq!(e.code_tap(at + 1), 1, "round {round}");
            }
        }
    }

    // @Uat("PY-430")
    #[test]
    fn letters_taken_away_before_the_code_and_told_after_it_are_no_taps() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        for _ in 0..3 {
            e.backspace(Some("abcde"));
        }
        e.place_code(true, "nihao");
        for at in [4, 3, 2, 7] {
            assert_eq!(e.code_tap(at), -1, "{at}");
            assert!(!e.moved(at, at), "{at}");
        }
    }

    // @Uat("PY-430")
    #[test]
    fn a_tap_told_twice_is_one_and_the_next_there_another() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        e.place_code(true, "ni ha");
        now.set(2000);
        assert_eq!(taps(&mut e, 8, "ni ha"), 3);
        e.place_code(true, "ni ha");
        assert_eq!(e.code_tap(8), -1);
        assert!(!e.moved(8, 8));
        assert!(!e.moved(10, 10));
        assert_eq!(taps(&mut e, 8, "ni ha"), 3);
        // the end never told: only a while
        assert_eq!(e.code_tap(8), -1);
        now.set(4000);
        assert_eq!(taps(&mut e, 8, "ni ha"), 3);
    }

    // @Uat("PY-430")
    #[test]
    fn a_field_the_app_emptied_was_not_tapped() {
        let now = Rc::new(Cell::new(0));
        let mut e = Editing::with_clock(now.clone());
        e.start_code(false, false, true);
        e.moved(0, 0);
        e.place(0);
        e.place_code(true, "ni");
        assert!(!e.moved(2, 2));
        now.set(2000);
        assert_eq!(e.code_tap(0), 0);
        assert!(!e.code_tapped(0, ""));
        // nothing put back into it
        assert!(e.place_code(true, "ni").is_empty());
    }

    // @Uat("PY-430")
    #[test]
    fn the_strip_shows_the_code_the_field_has_while_a_syllable_is_listed() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        assert!(e.code_on_strip(-1, -1));
        e.place_code(true, "ni hao");
        assert!(!e.code_on_strip(-1, -1));
        assert!(e.code_on_strip(1, 4) && e.code_on_strip(-1, 4));
    }

    #[test]
    fn the_code_taken_away_ends_the_preview_and_without_the_setting_it_floats() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        assert!(e.place_code(false, "ni").is_empty());
        assert!(!e.code_in_field());
        assert!(e.place_code(false, "").is_empty());
        e.place_code(true, "ni");
        assert_eq!(kinds(&e.place_code(true, "")), ["preview-end"]);
        assert!(e.place_code(true, "").is_empty());
    }

    #[test]
    fn a_field_without_previews_a_password_or_a_selection_keeps_the_code_on_the_strip() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        e.start_code(false, false, false);
        assert!(e.place_code(true, "ni").is_empty());
        e.start_code(true, false, true);
        assert!(e.place_code(true, "ni").is_empty());
        e.start_code(false, false, true);
        e.place_code(true, "");
        e.session.selection.reset_to(2, 4);
        assert!(e.place_code(true, "ni").is_empty());
    }

    #[test]
    fn a_preview_the_field_refused_floats_the_code_till_the_next_field() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        e.place_code(true, "n");
        e.code_fell_back();
        assert!(!e.code_in_field());
        assert!(e.place_code(true, "ni").is_empty());
        e.place_code(true, "");
        assert!(e.place_code(true, "ni").is_empty());
        e.start_code(false, false, true);
        e.place_code(true, "");
        assert_eq!(kinds(&e.place_code(true, "ni")), ["preview ni"]);
    }

    #[test]
    fn the_places_the_previews_leave_are_no_moves_and_a_tap_elsewhere_is() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        e.place_code(true, "n");
        assert!(!e.moved(6, 6));
        e.place_code(true, "ni");
        // the first told late, after the second
        assert!(!e.moved(7, 7));
        assert!(!e.moved(6, 6));
        assert!(e.code_in_field());
        assert!(e.moved(1, 1));
    }

    #[test]
    fn the_places_of_a_preview_ended_by_a_write_are_its_own_a_while() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        e.place_code(true, "nihao");
        e.write("你好");
        e.place_code(true, "a");
        // the old preview's end, its end taken out, then the commit, then the new one
        assert!(!e.moved(10, 10));
        assert!(!e.moved(5, 5));
        assert!(!e.moved(7, 7));
        assert!(!e.moved(8, 8));
        assert!(e.settled());
        now.set(2000);
        e.place_code(true, "");
        assert!(e.moved(10, 10));
    }

    #[test]
    fn reads_are_taken_back_to_before_the_code() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        e.place_code(true, "ni");
        assert_eq!(e.without_code("abcdeni".into()), "abcde");
        // not shown yet
        assert_eq!(e.without_code("abcde".into()), "abcde");
        assert_eq!(e.place_without_code(7), 5);
        assert_eq!(e.place_without_code(5), 5);
        assert_eq!(e.place_without_code(3), 3);
    }
}
