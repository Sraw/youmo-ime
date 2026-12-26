//! 编码行「输入框里」: the code shown in the field as IME Kit's preview text, where board's [CodeInField] routes it,
//! else on the strip. Measured in ArkUI's text field: the preview sits in the text at the cursor, which the field then
//! tells, and its reads give, after it; insertText takes its place, a deletion would take its characters. So every
//! write here ends it first, and what the field tells or gives of it is taken back to the cursor before it.

use youmo_board::code_route::{CodeInField, Route};
use youmo_board::code_row::{beside_field, field_tap_lists};
use youmo_board::field::EditorTraits;

use crate::editing::{Editing, FieldEdit};

/// Once the field tells where the writes left the cursor, it tells the places they passed no longer than this.
const TOLD_WITHIN_MS: i64 = 1000;

/// Till then an app held up may tell them all: HarmonyOS ends one held up for 6 s.
const HELD_UP_MS: i64 = 6000;

#[derive(Default)]
pub(crate) struct FieldCode {
    route: CodeInField,
    /// The code in the field, empty for none.
    text: String,
    /// The cursor before it.
    at: i32,
    /// Places the writes passed, its own: (where, the cursor before the code there, when written).
    passed: Vec<(i32, i32, i64)>,
    /// Till when the field may tell one of them.
    until: i64,
    /// A tap left the field's cursor amid the code: the next [`Editing::place_code`] writes it anew, which puts the
    /// cursor back at its end, where a read before the cursor and the next tap are told from.
    tapped: bool,
    /// The place last tapped, and when: a field may tell it twice, till it tells the code written anew.
    tap: Option<(i32, i64)>,
}

fn units(text: &str) -> i32 {
    text.encode_utf16().count() as i32
}

fn preview(kind: &str, text: &str) -> FieldEdit {
    FieldEdit { kind: kind.into(), text: text.into(), count: 0, to: 0 }
}

impl FieldCode {
    /// The field's place without a preview in it: `None` where it is a place of none.
    fn base(&self, at: i32, now: i64) -> Option<i32> {
        let end = at == self.at + units(&self.text);
        if !self.text.is_empty()
            && (end || self.tap.is_some_and(|(place, when)| place == at && now - when <= TOLD_WITHIN_MS))
        {
            return Some(self.at);
        }
        let live = now <= self.until;
        self.passed.iter().find(|&&(place, _, _)| live && place == at).map(|&(_, base, _)| base)
    }

    /// A write passes the end of the code there, and its start.
    fn pass(&mut self, now: i64) {
        let live = now <= self.until;
        self.passed.retain(|&(_, _, when)| live && now - when <= HELD_UP_MS);
        for place in [self.at + units(&self.text), self.at] {
            self.passed.push((place, self.at, now));
        }
    }

    fn gone(&mut self, now: i64) {
        if !self.text.is_empty() {
            self.pass(now);
            self.until = self.until.max(now + TOLD_WITHIN_MS);
            self.text.clear();
            self.tap = None;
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
        let route = self.code.route.decide(in_field, (!code.is_empty()).then_some(&typed[..]), selection, false);
        let now = (self.session.clock)();
        if route == Some(Route::Field) {
            let tapped = std::mem::take(&mut self.code.tapped);
            if code == self.code.text && !tapped {
                return vec![];
            }
            if self.code.text.is_empty() {
                self.code.at = selection.start;
            }
            self.code.pass(now);
            self.code.until = now + HELD_UP_MS;
            self.code.text = code.to_string();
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
        let ours = self.code.base(at, (self.session.clock)()).is_some() || self.session.selection.predicts(at, at);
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
        self.code.tap = Some((at, (self.session.clock)()));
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
        self.code.base(at, (self.session.clock)()).unwrap_or(at)
    }

    /// The field told [at], collapsed: `Some(the cursor before a preview)` where a preview of its own left it there,
    /// and `None` where that is not a place the writes made here pass (the field told it out of order).
    pub(crate) fn code_told(&mut self, at: i32) -> Option<Option<i32>> {
        let now = (self.session.clock)();
        let base = self.code.base(at, now);
        let rests = if self.code.text.is_empty() {
            self.session.selection.latest().start
        } else {
            self.code.at + units(&self.code.text)
        };
        if at == rests {
            self.code.until = self.code.until.min(now + TOLD_WITHIN_MS);
            self.code.tap = None;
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
        self.code.tap = None;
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
        e.place(5);
        e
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
        // told again out of order
        assert_eq!(e.code_tap(6), -1);
        assert!(!e.moved(6, 6));
        // an app held up tells later than that
        e.write("六");
        e.place_code(true, "gg");
        now.set(9000);
        assert_eq!(e.code_tap(7), -1);
        assert!(!e.moved(7, 7) && !e.moved(9, 9));
        now.set(10100);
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
        now.set(4100);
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
        now.set(3500);
        assert_eq!(e.code_tap(7), -1);
        now.set(4100);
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
        now.set(1400);
        assert_eq!(e.code_tap(9), -1);
        now.set(1600);
        assert_eq!(taps(&mut e, 9, "ni gao"), 4);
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
