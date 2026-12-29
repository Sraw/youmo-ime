//! 清除 and 恢复 through a document proxy, by youmo-board's [edit_plan] and [ClearedText]: the text the proxy shows before the
//! cursor, and no more, is what a clear takes and what is put back; at the field's start all after it, found by a walk
//! ([crate::field_walk]).

use crate::field_door::Around;
use crate::field_walk::{HALF, OBJECT};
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
    /// The move that leaves the cursor before [text], as a clear at the field's start had it; 0: after it.
    pub back: i32,
}

/// 清除 of what was typed, and whether [Keyboard::retype] can type it again.
#[derive(uniffi::Record)]
pub struct TypedCleared {
    pub reply: KeyReply,
    pub again: bool,
}

/// Units of a selection the proxy surely shows whole. Of a longer one (900 characters, not 540 units, on the simulator) it
/// shows the first and last 250 or so joined, some 490 in all, and says nothing of what it left out; one ⌫ takes all.
const SHOWN: usize = 400;

/// Whether [selected] is surely all that is selected.
#[uniffi::export]
pub fn selection_known(selected: String) -> bool {
    crate::panics::calm(|| false, || selected.encode_utf16().count() < SHOWN)
}

/// How many of the last characters of [before], as the proxy shows it, 清除 and ⌫'s swipe may take, for 撤销 to give back:
/// those after a picture, which no text can, nor half a character the proxy cut its text in.
#[uniffi::export]
pub fn clears_reach(before: String) -> u32 {
    crate::panics::calm(|| 0, || reach(&before).graphemes(true).count() as u32)
}

fn reach(before: &str) -> &str {
    let text = before.rfind(OBJECT).map_or(before, |i| &before[i + OBJECT.len_utf8()..]);
    text.strip_prefix(HALF).filter(|rest| !rest.is_empty()).unwrap_or(text)
}

/// [text] as it can be put in again: its pictures are gone (a selection's, or a held ⌫'s).
fn puts_back(text: &str) -> String {
    text.strip_prefix(HALF).unwrap_or(text).replace(OBJECT, "")
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

impl Clears {
    fn deleting(&mut self, seen: Context) {
        if seen.selected.len() >= SHOWN {
            return self.kept.remember(self.field, None);
        }
        let selection = !seen.selected.is_empty();
        // the proxy's text is cut where it likes: never taken for the whole field's
        self.kept.deleting(self.field, selection, |_, _| Some(Read { field: seen, at: Some(PROXY) }));
    }

    /// How many Backspaces clear what [seen] shows, none where nothing of it could be put back; none of a [password]'s
    /// text is kept.
    fn clear(&mut self, mut seen: Context, password: bool) -> ClearsCleared {
        if !password {
            seen.before = units(reach(&String::from_utf16_lossy(&seen.before)));
        }
        let selected = seen.selected.len() as i32;
        let presses = match selected {
            0 => String::from_utf16_lossy(&seen.before).graphemes(true).count() as u32,
            _ if !password && selected >= SHOWN as i32 => 0,
            _ => 1,
        };
        // what is after the cursor is walked to first
        if presses == 0 {
            return ClearsCleared { presses, kept: false };
        }
        let read = edit_plan::Read { field: seen, before_given: false, after_given: true };
        let taken = if selected > 0 { &read.field.selected } else { &read.field.before };
        let keep = !password && !puts_back(&String::from_utf16_lossy(taken)).is_empty();
        let cleared = edit_plan::clear(read, 0, selected, i32::MAX, !keep).cleared;
        let kept = cleared.is_some();
        self.kept.remember(self.field, cleared);
        ClearsCleared { presses, kept }
    }

    /// All the field's text, [text], went from a cursor at its start.
    fn after(&mut self, text: &str, password: bool) -> bool {
        let field = Context { after: units(text), ..Context::default() };
        let read = edit_plan::Read { field, before_given: true, after_given: true };
        let cleared = edit_plan::clear(read, 0, 0, i32::MAX, password).cleared;
        let kept = cleared.is_some();
        self.kept.remember(self.field, cleared);
        kept
    }

    /// ⌫'s swipe took the selection, else the last [count] characters [seen] shows: what it took is known, not told by
    /// what is left.
    fn swiped(&mut self, seen: Context, count: usize, password: bool) -> bool {
        let Context { before, selected, after } = seen;
        let selected_len = selected.len();
        let (left, took) = if !selected.is_empty() {
            (before, selected)
        } else {
            let text = String::from_utf16_lossy(&before);
            let cut = text.grapheme_indices(true).rev().nth(count.max(1) - 1).map_or(0, |(i, _)| i);
            (units(&text[..cut]), units(&text[cut..]))
        };
        let known = selected_len < SHOWN && !puts_back(&String::from_utf16_lossy(&took)).is_empty();
        let kept = (!password && known && !took.is_empty()).then(|| Cleared {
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
            return ClearsBack { retype: true, ..ClearsBack::default() };
        }
        let text = back.restore.into_iter().find_map(|s| if let Step::Replace(text) = s { Some(text) } else { None });
        let text = text.map(|t| puts_back(&String::from_utf16_lossy(&t))).filter(|t| !t.is_empty());
        let back = text.as_deref().filter(|_| back.cursor_before).map_or(0, |t| -crate::field_walk::stride_of(t));
        ClearsBack { text, retype: false, back }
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
        crate::field_walk::forget_stride();
    });
}

/// Before each Backspace of the user's in the field.
#[uniffi::export]
pub fn clears_deleting(seen: Around) {
    calm((), |c| c.deleting(seen.context()));
}

/// Whether there is anything for 撤销 to put back still.
#[uniffi::export]
pub fn clears_kept() -> bool {
    calm(false, |c| c.kept.holds())
}

/// The field changed by other than a Backspace.
#[uniffi::export]
pub fn clears_edited() {
    calm((), |c| c.kept.edited());
}

/// The cursor went elsewhere, not by the keyboard: maybe to another field of a page, which has the same document and may
/// read just like the one before.
pub(crate) fn left() {
    calm((), |c| c.kept.forget());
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

/// 清除 at the field's start took all its text, [text]; whether it is kept for 恢复.
#[uniffi::export]
pub fn clears_after(text: String, password: bool) -> bool {
    calm(false, |c| c.after(&text, password))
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

    // @Uat("TB-07")
    #[test]
    fn all_after_a_cursor_at_the_start_is_put_back_after_it() {
        let mut c = Clears::default();
        assert!(c.after("一句。\n😀", false));
        let back = c.restore(&seen("", "", ""), false);
        assert_eq!((back.text.as_deref(), back.back), (Some("一句。\n😀"), -6));
        assert!(c.after("一句", false));
        assert_eq!(c.restore(&seen("字", "", ""), false), ClearsBack::default());
        assert!(!c.after("secret", true));
        assert_eq!(c.restore(&seen("", "", ""), false), ClearsBack::default());
        // before the cursor it is after what is put back
        c.clear(seen("你好", "", "后"), false);
        assert_eq!(c.restore(&seen("", "", "后"), false).back, 0);
    }

    #[test]
    fn a_selections_text_is_put_back_and_a_passwords_is_not() {
        let mut c = Clears::default();
        assert_eq!(presses(c.clear(seen("前", "中间", "后"), false)), 1);
        assert_eq!(text(c.restore(&seen("前", "", "后"), false)).as_deref(), Some("中间"));
        assert_eq!(c.clear(seen("secret", "", ""), true), ClearsCleared { presses: 6, kept: false });
        assert_eq!(text(c.restore(&seen("", "", ""), false)), None);
    }

    // @Uat("KB-520")
    #[test]
    fn a_selection_shown_in_part_is_not_kept() {
        let mut c = Clears::default();
        for (n, kept) in [(399, true), (400, false)] {
            let long = "字".repeat(n);
            assert_eq!(selection_known(long.clone()), kept);
            assert_eq!(c.clear(seen("", &long, ""), false), ClearsCleared { presses: kept.into(), kept });
            assert_eq!(text(c.restore(&seen("", "", ""), false)).is_some(), kept);
            assert_eq!(c.swiped(seen("", &long, ""), 1, false), kept);
            c.kept.forget();
            c.deleting(seen("前", &long, ""));
            assert_eq!(text(c.restore(&seen("前", "", ""), false)).is_some(), kept);
        }
    }

    // @Uat("TB-07")
    #[test]
    fn what_goes_with_a_picture_near_is_put_back() {
        let mut c = Clears::default();
        // only what is after the last picture, or after half a character, goes
        for (before, takes) in [("一\u{fffc}二\u{fffc}三四", "三四"), ("\u{fffd}二", "二"), ("一二", "一二")]
        {
            let n = takes.chars().count() as u32;
            assert_eq!(clears_reach(before.into()), n);
            assert_eq!(c.clear(seen(before, "", ""), false), ClearsCleared { presses: n, kept: true });
            assert_eq!(text_of(&mut c).as_deref(), Some(takes));
        }
        assert_eq!(c.clear(seen("一\u{fffc}", "", ""), false), ClearsCleared { presses: 0, kept: false });
        assert_eq!(c.clear(seen("一\u{fffc}二", "", ""), true), ClearsCleared { presses: 3, kept: false });
        // a selection and a held ⌫ take the picture along: the text comes back
        assert!(c.clear(seen("", "一\u{fffc}二", ""), false).kept);
        assert_eq!(text_of(&mut c).as_deref(), Some("一二"));
        assert!(!c.clear(seen("", "\u{fffc}", ""), false).kept);
        run(&mut c, &["一\u{fffc}二", "一\u{fffc}", "一"]);
        assert_eq!(text_of(&mut c).as_deref(), Some("一二"));
    }

    // @Uat("TB-07")
    #[test]
    fn nothing_is_put_back_once_the_cursor_went_elsewhere() {
        let _clock = crate::clock_door::tests_on_the_clock();
        let empty = || Around { before: String::new(), selected: String::new(), after: String::new() };
        let told = |ms, news| {
            clears_start();
            crate::field_door::field_start(empty());
            assert!(clears_after("甲框".into(), false));
            std::thread::sleep(std::time::Duration::from_millis(ms));
            crate::field_door::field_told(empty(), news);
            clears_restore(empty(), false).text
        };
        // the app's own answer, then a tap into a field that reads just the same
        assert_eq!(told(20, crate::field_door::FieldNews::Text).as_deref(), Some("甲框"));
        assert_eq!(told(600, crate::field_door::FieldNews::Again).as_deref(), Some("甲框"));
        assert_eq!(told(600, crate::field_door::FieldNews::Text), None);
        assert_eq!(told(600, crate::field_door::FieldNews::Selection), None);
        assert!(!clears_kept());
        // a long run, which the app is slow to take
        clears_start();
        crate::field_door::field_start(empty());
        assert!(clears_after("甲框".into(), false));
        crate::field_door::field_ran(100);
        std::thread::sleep(std::time::Duration::from_millis(700));
        crate::field_door::field_told(empty(), crate::field_door::FieldNews::Text);
        assert!(clears_kept());
    }

    fn text_of(c: &mut Clears) -> Option<String> {
        text(c.restore(&seen("", "", ""), false))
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
        assert_eq!(c.restore(&seen("前", "", ""), false), ClearsBack { retype: true, ..ClearsBack::default() });
        assert!(c.typed(seen("前", "", ""), true));
        assert_eq!(c.restore(&seen("前", "", "别的"), false), ClearsBack::default());
        // not to be typed again: what was kept before is not put back for it
        c.clear(seen("你好", "", ""), false);
        assert!(!c.typed(seen("", "", ""), false));
        assert_eq!(c.restore(&seen("", "", ""), false), ClearsBack::default());
    }
}
