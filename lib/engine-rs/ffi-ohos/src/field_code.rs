//! 编码行「输入框里」: the code shown in the field as IME Kit's preview text, where board's [CodeInField] routes it,
//! else on the strip. Measured in ArkUI's text field: the preview sits in the text at the cursor, which the field then
//! tells, and its reads give, after it; insertText takes its place, a deletion would take its characters. So every
//! write here ends it first, and what the field tells or gives of it is taken back to the cursor before it.

use youmo_board::code_route::{CodeInField, Route};
use youmo_board::code_row::{beside_field, field_tap_lists};
use youmo_board::field::EditorTraits;

use crate::editing::{Editing, FieldEdit};

/// A field may tell a preview's place late, after the next one or after a write.
const TOLD_WITHIN_MS: i64 = 1000;

#[derive(Default)]
pub(crate) struct FieldCode {
    route: CodeInField,
    /// The code in the field, empty for none.
    text: String,
    /// The cursor before it.
    at: i32,
    /// Places a preview left the cursor at, its own: (where, the cursor before it, when it was gone).
    left: Vec<(i32, i32, i64)>,
    /// A tap left the field's cursor amid the code: the next [`Editing::place_code`] writes it anew, which puts the
    /// cursor back at its end, where a read before the cursor and the next tap are told from.
    tapped: bool,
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
        if !self.text.is_empty() && at == self.at + units(&self.text) {
            return Some(self.at);
        }
        self.left
            .iter()
            .find(|&&(place, _, gone)| place == at && now - gone <= TOLD_WITHIN_MS)
            .map(|&(_, base, _)| base)
    }

    fn gone(&mut self, now: i64) {
        if !self.text.is_empty() {
            self.left.retain(|&(_, _, gone)| now - gone <= TOLD_WITHIN_MS);
            self.left.push((self.at + units(&self.text), self.at, now));
            self.left.push((self.at, self.at, now));
            self.text.clear();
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
            if code == self.code.text && !std::mem::take(&mut self.code.tapped) {
                return vec![];
            }
            if self.code.text.is_empty() {
                self.code.at = selection.start;
            } else {
                // the place of the one replaced may yet be told
                self.code.left.push((self.code.at + units(&self.code.text), self.code.at, now));
            }
            self.code.tapped = false;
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

    /// The field told `at`, collapsed: the code point of the code the user tapped before, or -1 where that is no tap in it.
    pub fn code_tapped(&mut self, at: i32) -> i32 {
        let place = at - self.code.at;
        if !field_tap_lists(place, units(&self.code.text))
            || place < 0
            || self.code.base(at, (self.session.clock)()).is_some()
        {
            return -1;
        }
        self.code.tapped = true;
        let before: Vec<u16> = self.code.text.encode_utf16().take(place as usize).collect();
        String::from_utf16_lossy(&before).chars().count() as i32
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
        let base = self.code.base(at, (self.session.clock)())?;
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
        self.code.left.clear();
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

    // @Uat("PY-430")
    #[test]
    fn a_tap_in_the_code_tells_its_place_and_the_code_is_written_anew_after_it() {
        let now = Rc::new(Cell::new(0));
        let mut e = opened(&now);
        assert_eq!(e.code_tapped(5), -1);
        e.place_code(true, "ni h");
        e.place_code(true, "ni ha");
        // its own places, the one before told late among them
        assert_eq!((e.code_tapped(10), e.code_tapped(9)), (-1, -1));
        now.set(2000);
        assert_eq!((e.code_tapped(4), e.code_tapped(11)), (-1, -1));
        assert_eq!((e.code_tapped(5), e.code_tapped(9)), (0, 4));
        assert_eq!(kinds(&e.place_code(true, "ni ha")), ["preview ni ha"]);
        assert!(e.place_code(true, "ni ha").is_empty());
        assert!(!e.moved(10, 10));
        assert_eq!(kinds(&e.write("你")), ["preview-end", "insert 你"]);
        assert_eq!(e.reckoned(), 6);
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
