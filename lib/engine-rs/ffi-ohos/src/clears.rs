//! ⌫'s 清除 and 恢复 by youmo-board's rules: ArkTS reads the field's sides first, the writes are the session's as any
//! other's. IME Kit gives no selected text: where one is selected ArkTS gives it, or it goes unkept.

use crate::editing::{Editing, FieldEdit, deletion};
use youmo_board::cleared_text::{self, FieldId};
use youmo_board::context::Context;
use youmo_board::edit_plan::{self, Cleared, Read, Step};

/// What is read of each side at most: a field longer is cleared with nothing kept.
pub const READ: i32 = 10_000;

// kept for one field at a time: [Editing::start] forgets
const FIELD: FieldId = 0;

/// The field's text either side of the cursor or the selection, none where not given.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sides<'a> {
    pub before: Option<&'a str>,
    pub selected: &'a str,
    pub after: Option<&'a str>,
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldCleared {
    pub edits: Vec<FieldEdit>,
    /// It can be put back.
    pub kept: bool,
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldRestored {
    pub edits: Vec<FieldEdit>,
    /// What was being typed is to be typed again (`Engine.retype`).
    pub retype: bool,
    pub nothing: bool,
}

/// What 复制 or 剪切 takes: `kind` "selected" (the app's own action's), "empty", "wait" (what was typed is not told yet:
/// asked again), "unread" (not all of it is known: left alone) or "all", `text` the whole field's.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldTaken {
    pub kind: String,
    pub text: String,
}

/// A picture or the like in a web page's text: no text can hold it. ArkUI's RichEditor gives a space, not to be told.
const OBJECT: char = '\u{fffc}';

pub(crate) fn units16(text: &str) -> i32 {
    text.encode_utf16().count() as i32
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

impl Sides<'_> {
    fn context(&self) -> Context {
        let side = |text: Option<&str>| units(text.unwrap_or_default());
        Context { before: side(self.before), selected: units(self.selected), after: side(self.after) }
    }

    fn given(&self) -> bool {
        self.before.is_some() || self.after.is_some()
    }
}

impl Editing {
    /// The selection's start and end where something is selected.
    pub fn selected(&self) -> Option<(i32, i32)> {
        let at = self.session.selection.latest();
        (at.start >= 0 && !at.is_empty()).then(|| (at.start.min(at.end), at.start.max(at.end)))
    }

    /// What `take_out` would say without the whole field read: "selected", "wait", "unread", or "read" to read it.
    /// `near` is the text's end before the cursor. What was just written is known to be there once it is read there.
    pub fn takes(&mut self, near: Option<&str>, cursor: Option<i32>) -> &'static str {
        self.expire();
        if self.selected().is_some() {
            return "selected";
        }
        let (Some(near), Some(cursor)) = (near, cursor) else { return "unread" };
        let at = self.session.selection.latest().start;
        let told = self.settled() || !self.own.is_empty() && at >= 0;
        let there = at < 0 || at == cursor;
        if told && there && self.ends(near, "", self.own.chars().count() as i32) { "read" } else { "wait" }
    }

    /// What 复制 or 剪切 takes, each side read up to `asked` units. The whole field is copied from what is read, in the
    /// turn it is read in: were it selected for the app to copy, the next key could take it all first.
    pub fn take_out(&mut self, sides: Sides, cursor: Option<i32>, asked: i32) -> FieldTaken {
        let kind = |kind: &str| FieldTaken { kind: kind.into(), text: String::new() };
        let takes = self.takes(sides.before, cursor);
        if takes != "read" {
            return kind(takes);
        }
        let (Some(before), Some(after), Some(cursor)) = (sides.before, sides.after, cursor) else {
            return kind("unread");
        };
        if cursor == 0 && edit_plan::nothing_to_take(0, 0, Some(&sides.context()), false) {
            return kind("empty");
        }
        if units16(before) != cursor || units16(after) >= asked || before.contains(OBJECT) || after.contains(OBJECT) {
            return kind("unread");
        }
        FieldTaken { kind: "all".into(), text: format!("{before}{after}") }
    }

    /// 剪切 of the whole field, once `take_out`'s text is on the pasteboard and in the same turn.
    pub fn cut_all(&mut self, sides: Sides) -> Vec<FieldEdit> {
        self.owe_nothing();
        self.begin();
        let (before, after) = (sides.before.unwrap_or_default(), sides.after.unwrap_or_default());
        if !before.is_empty() {
            self.apply(&[Step::Delete { before: units16(before), after: 0 }], sides);
        }
        if !after.is_empty() {
            self.apply(&[Step::Delete { before: 0, after: units16(after) }], sides);
        }
        self.cleared.forget();
        self.made()
    }

    /// 清除 with nothing typed.
    pub fn clear(&mut self, sides: Sides) -> FieldCleared {
        if !sides.given() {
            return FieldCleared::default();
        }
        self.owe_nothing();
        self.begin();
        let at = self.session.selection.latest();
        let read =
            Read { field: sides.context(), before_given: sides.before.is_some(), after_given: sides.after.is_some() };
        let clearing = edit_plan::clear(read, at.start, at.end, READ, false);
        if clearing.steps.is_empty() {
            return FieldCleared::default();
        }
        self.apply(&clearing.steps, sides);
        let kept = clearing.cleared.is_some();
        self.cleared.remember(FIELD, clearing.cleared);
        FieldCleared { edits: self.made(), kept }
    }

    /// 清除 in a field whose text is not read (a password's): all before the cursor, nothing kept.
    pub fn clear_unread(&mut self) -> FieldCleared {
        self.owe_nothing();
        self.begin();
        let at = self.session.selection.latest();
        if at.is_empty() && at.start > 0 {
            self.delete(at.start, "");
        } else if !at.is_empty() {
            self.going();
            self.session.delete_selection();
        }
        self.own.clear();
        self.cleared.forget();
        FieldCleared { edits: self.made(), kept: false }
    }

    /// 清除 dropped what was being typed, the field now [sides]; `again`: it can be typed again.
    pub fn typed_cleared(&mut self, sides: Sides, again: bool) -> bool {
        let whole = sides.before.is_some() && sides.after.is_some();
        let kept = (again && sides.given()).then(|| Cleared {
            typed: Some(()),
            whole,
            ..Cleared::new(sides.context(), Vec::new())
        });
        let undo = kept.is_some();
        self.cleared.remember(FIELD, kept);
        undo
    }

    /// 恢复; nothing at all while a write is not told yet, as the field read is from before it.
    pub fn restore(&mut self, sides: Sides, typing: bool) -> FieldRestored {
        self.expire();
        if !self.settled() {
            return FieldRestored::default();
        }
        let back = if sides.given() { self.cleared.take(FIELD, &sides.context(), typing) } else { None };
        let Some(back) = back else { return FieldRestored { nothing: true, ..<_>::default() } };
        if back.typed.is_some() {
            return FieldRestored { retype: true, ..<_>::default() };
        }
        self.begin();
        let at = self.session.selection.latest();
        self.apply(&back.restore_at(at.start.min(at.end)), sides);
        FieldRestored { edits: self.made(), ..<_>::default() }
    }

    /// Whether ⌫ about to delete is to be told the field's text ([Editing::deleting]): a run's first press alone.
    pub fn deleting_reads(&self) -> bool {
        self.settled()
            && self.selected().is_none()
            && !self.owed_takes_back()
            && self.cleared.deleting_reads(FIELD, false)
    }

    /// ⌫ is about to delete in the field.
    pub fn deleting(&mut self, sides: Sides) {
        if self.owed_takes_back() {
            return;
        }
        let at = self.session.selection.latest();
        let read = cleared_text::Read { field: sides.context(), at: (at.start >= 0).then_some(at.start) };
        self.cleared.deleting(FIELD, self.selected().is_some(), |_, _| sides.before.is_some().then_some(read));
    }

    /// 删除前一个词: the last `units` before the cursor go at once, for 恢复 as that many ⌫. Not by selecting them: a
    /// field that has not told a selection yet would keep it.
    pub fn delete_word(&mut self, units: usize, sides: Sides) -> Vec<FieldEdit> {
        let before = sides.before.unwrap_or_default();
        let mut left = units;
        let presses = before.chars().rev().take_while(|c| {
            let goes = left > 0;
            left = left.saturating_sub(c.len_utf16());
            goes
        });
        let presses = presses.count();
        for _ in 0..presses {
            self.deleting(sides);
        }
        self.begin();
        if presses > 0 {
            self.delete(presses as i32, before);
        }
        self.made()
    }

    fn apply(&mut self, steps: &[Step], sides: Sides) {
        for step in steps {
            match step {
                Step::Delete { before, after: 0 } => {
                    let text = sides.before.unwrap_or_default();
                    let unread = before - text.encode_utf16().count() as i32;
                    self.delete(text.chars().count() as i32 + unread.max(0), text);
                }
                // no select all here: what was read goes, the rest of a field longer at the next
                Step::Delete { .. } | Step::ContextMenu(_) => {
                    let text = sides.after.unwrap_or_default();
                    let (count, units) = deletion(text, text.chars().count() as i32);
                    self.session.editor.count = count;
                    self.going();
                    self.session.delete_surrounding(0, units, false);
                }
                Step::Select(start, end) => self.session.select(*start, *end),
                Step::Replace(text) if !text.is_empty() => self.insert(&String::from_utf16_lossy(text)),
                Step::Replace(_) if self.session.selection.latest().is_empty() => {}
                Step::Replace(_) => {
                    self.going();
                    self.session.delete_selection();
                }
            }
        }
        self.own.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: i32, end: i32) -> Editing {
        let mut e = Editing::default();
        e.place(start);
        e.moved(start, end);
        e
    }

    fn sides<'a>(before: &'a str, after: &'a str) -> Sides<'a> {
        Sides { before: Some(before), selected: "", after: Some(after) }
    }

    fn told(edits: &[FieldEdit]) -> Vec<String> {
        edits.iter().map(|e| format!("{} {}{}-{}", e.kind, e.text, e.count, e.to)).collect()
    }

    // @Uat("KB-519")
    #[test]
    fn a_whole_field_is_taken_only_as_it_is_known() {
        let take = |e: &mut Editing, s: Sides, cursor| {
            let t = e.take_out(s, cursor, 100);
            (t.kind, t.text)
        };
        let of = |kind: &str, text: &str| (kind.to_string(), text.to_string());
        assert_eq!(take(&mut at(1, 3), sides("甲", "丁"), Some(3)), of("selected", ""));
        assert_eq!(take(&mut at(3, 3), sides("a👍", "丙"), Some(3)), of("all", "a👍丙"));
        assert_eq!(take(&mut at(0, 0), sides("", "丙"), Some(0)), of("all", "丙"));
        assert_eq!(take(&mut at(0, 0), sides("", ""), Some(0)), of("empty", ""));
        // not given, given short, an app saying "" past its start, cut at what was asked, a picture in it
        let long = "字".repeat(100);
        for (s, cursor) in [
            (Sides::default(), Some(2)),
            (sides("乙", "丙"), None),
            (sides("乙", "丙"), Some(2)),
            (sides("", ""), Some(2)),
            (sides("甲乙", &long), Some(2)),
            (sides("甲\u{fffc}", "丙"), Some(2)),
        ] {
            assert_eq!(take(&mut at(2, 2), s, cursor), of("unread", ""));
        }
        // moved, not told yet; then typed, not told, the field read from before it
        assert_eq!(take(&mut at(2, 2), sides("甲", "乙"), Some(1)), of("wait", ""));
        let mut e = at(0, 0);
        e.write("你好");
        assert_eq!(take(&mut e, sides("", ""), Some(0)), of("wait", ""));
        assert_eq!(take(&mut e, sides("旧字", ""), Some(2)), of("wait", ""));
        // not told, but read there: letters just put in by the command itself
        assert_eq!(take(&mut e, sides("你好", ""), Some(2)), of("all", "你好"));
        // a deletion, by the cursor it leaves
        e.backspace(Some("你好"));
        assert_eq!(take(&mut e, sides("你好", ""), Some(2)), of("wait", ""));
        assert_eq!(take(&mut e, sides("你", ""), Some(1)), of("all", "你"));
        let mut e = at(0, 0);
        e.write("你好");
        e.moved(2, 2);
        assert_eq!(take(&mut e, sides("", ""), Some(0)), of("wait", ""));
        assert_eq!(take(&mut e, sides("你好", ""), Some(2)), of("all", "你好"));
        assert_eq!(told(&at(2, 2).cut_all(sides("甲乙", "丙"))), ["delete 2-0", "delete-after 1-0"]);
        assert_eq!(told(&at(0, 0).cut_all(sides("", "丙"))), ["delete-after 1-0"]);
    }

    #[test]
    fn before_the_cursor_goes_then_after_it_and_both_come_back() {
        let mut e = at(4, 4);
        let c = e.clear(sides("ab👍", "后面"));
        assert_eq!((told(&c.edits), c.kept), (vec!["delete 3-0".into()], true));
        // the field has not told it: a read now is from before
        assert_eq!(e.restore(sides("ab👍", "后面"), false), FieldRestored::default());
        e.moved(0, 0);
        assert_eq!(told(&e.clear(sides("", "后面")).edits), ["delete-after 2-0"]);
        e.moved(0, 0);
        assert_eq!(e.clear(sides("", "")), FieldCleared::default());
        assert_eq!(told(&e.restore(sides("", ""), false).edits), ["insert 后面0-0", "select 0-0"]);
        e.moved(2, 2);
        e.moved(0, 0);
        assert_eq!(told(&e.restore(sides("", "后面"), false).edits), ["insert ab👍0-0"]);
        assert_eq!(e.reckoned(), 4);
        e.moved(4, 4);
        assert!(e.restore(sides("ab👍", "后面"), false).nothing);
    }

    #[test]
    fn a_field_changed_since_gets_nothing_back() {
        let mut e = at(2, 2);
        e.clear(sides("你好", ""));
        e.moved(0, 0);
        assert!(e.restore(sides("别的", ""), false).nothing);
        assert!(e.restore(sides("", ""), false).nothing, "forgotten by then");
    }

    #[test]
    fn a_selection_goes_alone() {
        let mut e = at(1, 3);
        assert_eq!(e.selected(), Some((1, 3)));
        let c = e.clear(Sides { selected: "bc", ..sides("a", "d") });
        assert_eq!((told(&c.edits), c.kept), (vec!["delete 1-0".into()], true));
        e.moved(1, 1);
        assert_eq!(told(&e.restore(sides("a", "d"), false).edits), ["select 1-1", "insert bc0-0", "select 1-3"]);
        // its text not read
        let mut e = at(1, 3);
        let c = e.clear(sides("a", "d"));
        assert_eq!((told(&c.edits), c.kept), (vec!["delete 1-0".into()], false));
    }

    #[test]
    fn a_password_is_cleared_unread() {
        let mut e = at(6, 6);
        assert_eq!(told(&e.clear_unread().edits), ["delete 6-0"]);
        e.moved(0, 0);
        assert!(e.clear_unread().edits.is_empty());
        assert!(e.restore(sides("", ""), false).nothing);
    }

    #[test]
    fn what_was_typed_is_typed_again_unless_the_field_changed() {
        for (now, retype) in [("你", true), ("你们", false)] {
            let mut e = at(1, 1);
            assert!(e.typed_cleared(sides("你", ""), true));
            let r = e.restore(sides(now, ""), false);
            assert_eq!((r.retype, r.nothing), (retype, !retype));
        }
        assert!(!at(1, 1).typed_cleared(sides("你", ""), false));
    }

    #[test]
    fn a_run_of_backspaces_comes_back() {
        let mut e = at(4, 4);
        for (n, left) in ["一二三", "一二"].into_iter().enumerate() {
            assert_eq!(e.deleting_reads(), n == 0, "read once");
            e.deleting(if n == 0 { sides("一二三四", "") } else { Sides::default() });
            e.backspace(None);
            let end = left.chars().count() as i32;
            e.moved(end, end);
        }
        assert_eq!(told(&e.restore(sides("一二", ""), false).edits), ["insert 三四0-0"]);
        e.moved(4, 4);
        // typed since: no longer the run's
        e.deleting(sides("一二三四", ""));
        e.backspace(None);
        e.moved(3, 3);
        e.write("五");
        e.moved(4, 4);
        assert!(e.restore(sides("一二三五", ""), false).nothing);
    }

    // as Android's: the app may have put another text there that reads the same
    #[test]
    fn a_run_does_not_come_back_once_the_app_started_the_field_again() {
        let mut e = at(4, 4);
        e.deleting(sides("一二三四", ""));
        e.backspace(Some("一二三四"));
        e.moved(3, 3);
        assert!(e.same_field(crate::editing::Read { before: Some("一二三"), cursor: Some(3) }));
        assert!(e.restore(sides("一二三", ""), false).nothing);
    }

    // @Uat("KB-511")
    #[test]
    fn a_word_goes_before_the_field_tells_anything_and_comes_back() {
        let mut e = at(6, 6);
        assert_eq!(told(&e.delete_word(2, sides("一二三四👍", ""))), ["delete 1-0"]);
        e.moved(4, 4);
        assert_eq!(told(&e.delete_word(2, sides("一二三四", ""))), ["delete 2-0"]);
        e.moved(2, 2);
        assert_eq!(told(&e.restore(sides("一二", ""), false).edits), ["insert 三四👍0-0"]);
        assert!(at(0, 0).delete_word(0, sides("", "后")).is_empty());
    }

    #[test]
    fn what_the_swipe_selected_comes_back() {
        let mut e = at(4, 4);
        e.begin_select(Some(4), sides("一二三四", ""));
        e.select(-2);
        e.moved(2, 4);
        assert_eq!(told(&e.delete_selected(Default::default())), ["delete 1-0"]);
        e.moved(2, 2);
        assert_eq!(told(&e.restore(sides("一二", ""), false).edits), ["insert 三四0-0"]);
    }
}
