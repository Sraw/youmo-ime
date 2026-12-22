//! 清除 and 恢复 through a document proxy, by youmo-board's [edit_plan] and [ClearedText]: the text the proxy shows before the
//! cursor, and no more, is what a clear takes and what is put back.

use crate::field_door::Around;
use crate::{KeyReply, Keyboard, TypingError, failed};
use std::cell::RefCell;
use unicode_segmentation::UnicodeSegmentation;
use youmo_board::cleared_text::{ClearedText, PROXY, Read};
use youmo_board::context::Context;
use youmo_board::edit_plan::{self, Cleared, Step};

#[derive(Default)]
struct Clears {
    field: u64,
    kept: ClearedText<()>,
}

/// 清除's Backspaces, and whether what they take is kept for 恢复.
#[derive(uniffi::Record, Debug, PartialEq, Eq)]
pub struct ClearsCleared {
    pub presses: u32,
    pub kept: bool,
}

/// 恢复: the text to put in, or what was typed to type again ([Keyboard::retype]); neither where nothing is kept.
#[derive(uniffi::Record, Debug, Default, PartialEq, Eq)]
pub struct ClearsBack {
    pub text: Option<String>,
    pub retype: bool,
}

/// 清除 of what was typed, and whether [Keyboard::retype] can type it again.
#[derive(uniffi::Record)]
pub struct TypedCleared {
    pub reply: KeyReply,
    pub again: bool,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

impl Clears {
    fn deleting(&mut self, seen: Context) {
        let selection = !seen.selected.is_empty();
        // the proxy's text is cut where it likes: never taken for the whole field's
        self.kept.deleting(self.field, selection, |_, _| Some(Read { field: seen, at: Some(PROXY) }));
    }

    /// How many Backspaces clear what [seen] shows; none of a [password]'s text is kept.
    fn clear(&mut self, seen: Context, password: bool) -> ClearsCleared {
        let selected = seen.selected.len() as i32;
        let presses = match selected {
            0 => String::from_utf16_lossy(&seen.before).graphemes(true).count() as u32,
            _ => 1,
        };
        // a proxy deletes nothing after the cursor
        if presses == 0 {
            return ClearsCleared { presses, kept: false };
        }
        let read = edit_plan::Read { field: seen, before_given: false, after_given: true };
        let cleared = edit_plan::clear(read, 0, selected, i32::MAX, password).cleared;
        let kept = cleared.is_some();
        self.kept.remember(self.field, cleared);
        ClearsCleared { presses, kept }
    }

    /// ⌫'s swipe took the selection, else the last [count] characters [seen] shows: what it took is known, not told by
    /// what is left.
    fn swiped(&mut self, seen: Context, count: usize, password: bool) -> bool {
        let Context { before, selected, after } = seen;
        let (left, took) = if !selected.is_empty() {
            (before, selected)
        } else {
            let text = String::from_utf16_lossy(&before);
            let cut = text.grapheme_indices(true).rev().nth(count.max(1) - 1).map_or(0, |(i, _)| i);
            (units(&text[..cut]), units(&text[cut..]))
        };
        let kept = (!password && !took.is_empty()).then(|| Cleared {
            whole: false,
            ..Cleared::new(Context { before: left, selected: Vec::new(), after }, vec![Step::Replace(took)])
        });
        let undo = kept.is_some();
        self.kept.remember(self.field, kept);
        undo
    }

    /// 清除 dropped what was being typed, the field now [seen]; [again]: it can be typed again.
    fn typed(&mut self, seen: Context, again: bool) -> bool {
        let kept = again.then(|| Cleared { typed: Some(()), whole: false, ..Cleared::new(seen, Vec::new()) });
        let undo = kept.is_some();
        self.kept.remember(self.field, kept);
        undo
    }

    fn restore(&mut self, seen: &Context, typing: bool) -> ClearsBack {
        let Some(back) = self.kept.take(self.field, seen, typing) else { return ClearsBack::default() };
        if back.typed.is_some() {
            return ClearsBack { text: None, retype: true };
        }
        let text = back.restore.into_iter().find_map(|s| if let Step::Replace(text) = s { Some(text) } else { None });
        ClearsBack { text: text.map(|t| String::from_utf16_lossy(&t)), retype: false }
    }
}

thread_local! {
    static CLEARS: RefCell<Clears> = RefCell::default();
}

/// [f] of what is kept, or [none], nothing kept any more, where it panicked.
fn calm<T>(none: T, f: impl FnOnce(&mut Clears) -> T) -> T {
    crate::panics::calm(
        || {
            CLEARS.take();
            none
        },
        || CLEARS.with_borrow_mut(f),
    )
}

/// Another field, or none: nothing of the last is kept.
#[uniffi::export]
pub fn clears_start() {
    calm((), |c| {
        c.field += 1;
        c.kept.forget();
    });
}

/// Before each Backspace of the user's in the field.
#[uniffi::export]
pub fn clears_deleting(seen: Around) {
    calm((), |c| c.deleting(seen.context()));
}

/// The field changed by other than a Backspace.
#[uniffi::export]
pub fn clears_edited() {
    calm((), |c| c.kept.edited());
}

#[uniffi::export]
pub fn clears_moved() {
    calm((), |c| c.kept.moved());
}

/// 清除 with nothing typed: how many Backspaces it is.
#[uniffi::export]
pub fn clears_clear(seen: Around, password: bool) -> ClearsCleared {
    calm(ClearsCleared { presses: 0, kept: false }, |c| c.clear(seen.context(), password))
}

/// ⌫'s swipe is to delete [count] characters before the cursor, or the selection; whether they are kept for 恢复.
#[uniffi::export]
pub fn clears_swiped(seen: Around, count: u32, password: bool) -> bool {
    calm(false, |c| c.swiped(seen.context(), count as usize, password))
}

/// 清除 dropped what was typed, the field now [seen] ([Keyboard::clear_typed]'s `again`): whether 恢复 can type it.
#[uniffi::export]
pub fn clears_typed(seen: Around, again: bool) -> bool {
    calm(false, |c| c.typed(seen.context(), again))
}

/// 恢复, none where the field changed since or nothing is kept.
#[uniffi::export]
pub fn clears_restore(seen: Around, typing: bool) -> ClearsBack {
    calm(ClearsBack::default(), |c| c.restore(&seen.context(), typing))
}

#[uniffi::export]
impl Keyboard {
    /// 清除 of what is typed.
    pub fn clear_typed(&self, learning: bool) -> Result<TypedCleared, TypingError> {
        let (reply, again) = self.typist().clear_typed(learning).map_err(failed)?;
        Ok(TypedCleared { reply: reply.into(), again })
    }

    /// What [Keyboard::clear_typed] dropped, typed again; none where the input method changed since.
    pub fn retype(&self, learning: bool) -> Result<Option<KeyReply>, TypingError> {
        Ok(self.typist().retype(learning).map_err(failed)?.map(Into::into))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(before: &str, selected: &str, after: &str) -> Context {
        Context { before: units(before), selected: units(selected), after: units(after) }
    }

    fn text(back: ClearsBack) -> Option<String> {
        assert!(!back.retype);
        back.text
    }

    fn presses(c: ClearsCleared) -> u32 {
        c.presses
    }

    #[test]
    fn a_clear_is_put_back_where_the_field_is_as_it_left_it() {
        let mut c = Clears::default();
        assert_eq!(c.clear(seen("你好👨‍👩‍👧", "", "后"), false), ClearsCleared { presses: 3, kept: true });
        // the proxy shows what was before that only now
        assert_eq!(text(c.restore(&seen("更早的", "", "后"), false)).as_deref(), Some("你好👨‍👩‍👧"));
        assert_eq!(text(c.restore(&seen("", "", "后"), false)), None);
        for (now, typing) in [(seen("", "", "别的"), false), (seen("", "", "后"), true)] {
            c.clear(seen("你好", "", "后"), false);
            assert_eq!(text(c.restore(&now, typing)), None);
        }
        c.clear(seen("你好", "", ""), false);
        c.kept.edited();
        assert_eq!(text(c.restore(&seen("", "", ""), false)), None);
        assert_eq!(presses(c.clear(seen("", "", "后"), false)), 0);
    }

    #[test]
    fn a_selections_text_is_put_back_and_a_passwords_is_not() {
        let mut c = Clears::default();
        assert_eq!(presses(c.clear(seen("前", "中间", "后"), false)), 1);
        assert_eq!(text(c.restore(&seen("前", "", "后"), false)).as_deref(), Some("中间"));
        assert_eq!(c.clear(seen("secret", "", ""), true), ClearsCleared { presses: 6, kept: false });
        assert_eq!(text(c.restore(&seen("", "", ""), false)), None);
    }

    fn run(c: &mut Clears, shown: &[&str]) {
        for before in shown {
            c.deleting(seen(before, "", ""));
        }
    }

    #[test]
    fn a_run_of_backspaces_is_put_back() {
        let mut c = Clears::default();
        run(&mut c, &["今天你好吗", "今天你好", "今天你"]);
        assert_eq!(text(c.restore(&seen("今天", "", ""), false)).as_deref(), Some("你好吗"));
        c.deleting(seen("今天你好", "", ""));
        // not what one Backspace leaves
        assert_eq!(text(c.restore(&seen("别的", "", ""), false)), None);
    }

    #[test]
    fn a_run_that_took_all_the_proxy_showed_is_put_back() {
        let mut c = Clears::default();
        // to the start, and past it: the presses there took nothing
        for shown in [&["你好", "你"][..], &["你好", "你", "", ""]] {
            run(&mut c, shown);
            assert_eq!(text(c.restore(&seen("", "", ""), false)).as_deref(), Some("你好"), "{shown:?}");
        }
        // the proxy shows the paragraph before once this one is gone
        run(&mut c, &["你好", "你"]);
        assert_eq!(text(c.restore(&seen("上一段\n", "", ""), false)).as_deref(), Some("你好"));
        // more presses than shown with text still before: what else went is not known
        run(&mut c, &["你好", "你", "上一段\n"]);
        assert_eq!(text(c.restore(&seen("上一段", "", ""), false)), None);
        // too few to take it all, or a start of it is what is left
        run(&mut c, &["你好", "你"]);
        assert_eq!(text(c.restore(&seen("", "", ""), false)).as_deref(), Some("你好"));
        run(&mut c, &["你好"]);
        assert_eq!(text(c.restore(&seen("", "", ""), false)), None);
        // ⌫ takes a whole emoji of code points: presses past it took text the proxy did not show
        run(&mut c, &["👨‍👩‍👧", "", ""]);
        assert_eq!(text(c.restore(&seen("上一", "", ""), false)), None);
    }

    #[test]
    fn a_swipe_keeps_what_it_takes() {
        let mut c = Clears::default();
        assert!(c.swiped(seen("你好👨‍👩‍👧", "", "后"), 2, false));
        assert_eq!(text(c.restore(&seen("你", "", "后"), false)).as_deref(), Some("好👨‍👩‍👧"));
        // all it shows: the proxy may show the paragraph before now
        assert!(c.swiped(seen("你好", "", ""), 9, false));
        assert_eq!(text(c.restore(&seen("上一段\n", "", ""), false)).as_deref(), Some("你好"));
        assert!(c.swiped(seen("前", "中间", "后"), 1, false));
        assert_eq!(text(c.restore(&seen("前", "", "后"), false)).as_deref(), Some("中间"));
        assert!(!c.swiped(seen("secret", "", ""), 2, true));
        assert_eq!(text(c.restore(&seen("secr", "", ""), false)), None);
    }

    #[test]
    fn what_was_typed_is_typed_again_while_the_field_is_as_it_was() {
        let mut c = Clears::default();
        assert!(c.typed(seen("前", "", ""), true));
        assert_eq!(c.restore(&seen("前", "", ""), false), ClearsBack { text: None, retype: true });
        assert!(c.typed(seen("前", "", ""), true));
        assert_eq!(c.restore(&seen("前", "", "别的"), false), ClearsBack::default());
        // not to be typed again: what was kept before is not put back for it
        c.clear(seen("你好", "", ""), false);
        assert!(!c.typed(seen("", "", ""), false));
        assert_eq!(c.restore(&seen("", "", ""), false), ClearsBack::default());
    }
}
