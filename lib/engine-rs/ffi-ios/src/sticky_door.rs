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
    left: bool,
    seen: HashSet<String>,
    last: Option<String>,
}

#[uniffi::export]
impl StickyPad {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn locked(&self) -> bool {
        self.of(false, |k| k.rule.locked())
    }

    /// At each field's start: whether the number pad shows though the field ([document], nil where it does not say) has
    /// none of its own ([own_pad]). [plain]: text of no kind of its own.
    pub fn field_started(&self, plain: bool, own_pad: bool, document: Option<String>) -> bool {
        self.of(false, |k| {
            if std::mem::take(&mut k.left) && !document.as_ref().is_some_and(|d| k.seen.contains(d)) {
                k.app = k.app.wrapping_add(1);
                k.seen.clear();
            }
            k.seen.extend(document.clone());
            let same = document.is_some() && document == k.last;
            k.last = document;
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

    /// The host app left: another one may be next.
    pub fn host_left(&self) {
        self.of((), |k| k.left = true);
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
        p.field_started(true, false, Some(document.into()))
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
    fn locked_it_stays_through_hiding_and_an_email_till_back() {
        let p = StickyPad::new();
        start(&p, "a");
        p.shown(true, true);
        p.toggle_lock();
        assert!(p.locked());
        p.hidden();
        assert!(start(&p, "b"));
        assert!(!p.field_started(false, false, Some("mail".into())));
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
        assert!(!p.field_started(true, false, None));
    }
}
