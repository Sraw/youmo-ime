//! 数字键盘 kept from one field to the next, and its lock, for Swift: the board crate's `sticky_numbers`. iOS names no
//! app to a keyboard: once the host was left ([StickyPad::host_left]) only a field seen there before tells it is back.

use crate::panics::calm;
use std::collections::HashSet;
use std::sync::Mutex;
use youmo_board::field_track::Field;
use youmo_board::sticky_numbers::StickyNumbers;

#[derive(uniffi::Object, Default)]
pub struct StickyPad {
    kept: Mutex<Kept>,
}

#[derive(Default)]
struct Kept {
    rule: StickyNumbers,
    // the app's stand-in, another once another may be up
    app: u32,
    // which leaving of a host's no field started after
    left: Option<u32>,
    lefts: u32,
    seen: HashSet<String>,
    // the document and the kind of the field started last
    last: Option<(String, String)>,
    same: bool,
}

#[uniffi::export]
impl StickyPad {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    /// The field started last is the one before it again, the keyboard hidden between or not: its scroll columns stay
    /// where they were.
    pub fn same_field(&self) -> bool {
        self.of(false, |k| k.same)
    }

    pub fn locked(&self) -> bool {
        self.of(false, |k| k.rule.locked())
    }

    /// At each field's start: whether the number pad shows though the field ([document], nil where it does not say) has
    /// none of its own ([own_pad]). [plain]: text of no kind of its own. [kind]: its keyboard and content, which tell a
    /// page's fields of one document apart.
    pub fn field_started(&self, plain: bool, own_pad: bool, document: Option<String>, kind: String) -> bool {
        self.of(false, |k| {
            if k.left.take().is_some() && !document.as_ref().is_some_and(|d| k.seen.contains(d)) {
                k.app = k.app.wrapping_add(1);
                k.seen.clear();
            }
            k.seen.extend(document.clone());
            let now = document.map(|d| (d, kind));
            let same = now.is_some() && now == k.last;
            k.same = same;
            k.last = now;
            let field = Field { package: Some(k.app.to_string()), ..Field::default() };
            k.rule.field_started(plain, own_pad, field, same, false)
        })
    }

    /// A board shown; [by_user]: a key's or a command's, not a field's.
    pub fn shown(&self, number_pad: bool, by_user: bool) {
        self.of((), |k| k.rule.shown(number_pad, by_user));
    }

    /// The keyboard hidden.
    pub fn hidden(&self) {
        self.of((), |k| k.rule.hidden());
    }

    pub fn toggle_lock(&self) {
        self.of((), |k| k.rule.toggle_lock());
    }

    /// The host app left: another one may be next. Which leaving, for [Self::host_back].
    pub fn host_left(&self) -> u32 {
        self.of(0, |k| {
            k.lefts = k.lefts.wrapping_add(1);
            k.left = Some(k.lefts);
            k.lefts
        })
    }

    /// The host of that leaving is back: where no field started since, none of another app did.
    pub fn host_back(&self, leaving: u32) {
        self.of((), |k| k.left = k.left.filter(|l| *l != leaving));
    }
}

impl StickyPad {
    fn of<T>(&self, none: T, f: impl FnOnce(&mut Kept) -> T) -> T {
        calm(|| none, || f(&mut self.kept.lock().unwrap_or_else(|p| p.into_inner())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(p: &StickyPad, document: &str) -> bool {
        p.field_started(true, false, Some(document.into()), String::new())
    }

    #[test]
    fn opened_by_the_user_it_stays_for_plain_fields_till_hidden() {
        let p = StickyPad::new();
        assert!(!start(&p, "a"));
        p.shown(true, true);
        assert!(start(&p, "b"));
        assert!(!p.locked());
        p.hidden();
        assert!(!start(&p, "c"));
    }

    #[test]
    fn the_same_field_is_told_past_hiding_and_not_past_another() {
        let p = StickyPad::new();
        let same = |document: Option<&str>, kind: &str| {
            p.field_started(true, false, document.map(Into::into), kind.into());
            p.same_field()
        };
        assert!(!same(Some("a"), "text"), "a new process's first");
        p.hidden();
        assert!(same(Some("a"), "text"));
        assert!(!same(Some("a"), "email"), "a page's other field");
        assert!(!same(Some("b"), "text"));
        assert!(!same(Some("a"), "text"), "come back to past another");
        assert!(!same(None, "text") && !same(None, "text"), "a field that does not say");
    }

    #[test]
    fn locked_it_stays_through_hiding_and_an_email_till_back() {
        let p = StickyPad::new();
        start(&p, "a");
        p.shown(true, true);
        p.toggle_lock();
        assert!(p.locked());
        p.hidden();
        assert!(start(&p, "b"));
        assert!(!p.field_started(false, false, Some("mail".into()), String::new()));
        assert!(start(&p, "c"));
        p.shown(false, true);
        assert!(!p.locked());
        assert!(!start(&p, "d"));
    }

    #[test]
    fn the_host_left_only_a_field_of_it_keeps_the_lock() {
        let p = StickyPad::new();
        start(&p, "a");
        start(&p, "b");
        p.shown(true, true);
        p.toggle_lock();
        p.hidden();
        p.host_left();
        assert!(start(&p, "a"), "home and back");
        p.hidden();
        p.host_left();
        assert!(!start(&p, "another app's"));
        assert!(!p.locked());
        // a field that names no document is not known again
        p.shown(true, true);
        p.toggle_lock();
        p.host_left();
        assert!(!p.field_started(true, false, None, String::new()));
    }

    #[test]
    fn the_host_back_before_any_field_never_left() {
        let p = StickyPad::new();
        start(&p, "a");
        p.shown(true, true);
        p.toggle_lock();
        p.hidden();
        let one = p.host_left();
        p.host_back(one);
        assert!(start(&p, "b"), "a new field of it");
        p.hidden();
        let two = p.host_left();
        p.host_back(one);
        assert!(!start(&p, "another app's"), "an earlier leaving's");
        p.host_back(two);
        assert!(!p.locked());
    }

    #[test]
    fn fields_of_one_document_are_told_apart_by_their_kind() {
        let p = StickyPad::new();
        let field = |plain: bool, kind: &str| p.field_started(plain, false, Some("page".into()), kind.into());
        field(true, "0");
        p.shown(true, true);
        p.toggle_lock();
        assert!(field(true, "0"));
        assert!(!field(false, "7"), "an email");
        assert!(field(true, "0"));
    }
}
