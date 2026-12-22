//! What was typed and did not go into the field, kept for the user to put in with a tap (Android's 没写进去, board's
//! `CommitCheck`): a write the field took in silence and never made, or one IME Kit threw at. ArkTS reads the field
//! and asks again once [Editing::wait_left] is up; a field only held up tells its cursor late, and what it then has is
//! no longer kept, so a tap does not type it twice.
use super::{Editing, FieldEdit, HELD_UP_MS, Read};
use youmo_board::commit_check::CommitCheck;

/// On the notice's one line.
const SHOWN: usize = 24;

#[derive(Default)]
pub(crate) struct Unwritten {
    /// The field told its cursor since it started: one that tells nothing and reads empty says nothing of a write.
    heard: bool,
    broken: Option<Broken>,
    late: Option<Late>,
}

/// What IME Kit threw at: the app may make it all the same, once it answers.
struct Broken {
    before: Option<Vec<u16>>,
    text: Vec<u16>,
    since: i64,
}

/// How far on what is kept would put the cursor, were it told yet.
struct Late {
    len: i32,
    since: i64,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn ends(before: &[u16], text: &[u16]) -> bool {
    before.ends_with(&text[text.len().saturating_sub(CommitCheck::READ as usize)..])
}

impl Unwritten {
    pub(super) fn started(&mut self) {
        self.heard = false;
        self.late = None;
    }

    pub(super) fn told(&mut self) {
        self.heard = true;
    }

    pub(super) fn moved(&mut self) {
        self.late = None;
    }
}

impl Editing {
    /// A field started, [on] whether it is checked (not a password's); another one, not the [same], has nothing kept.
    pub fn check_field(&mut self, on: bool, same: bool) {
        if same && on {
            self.session.commits.moved();
        } else {
            self.forget_unwritten();
        }
        self.session.commits.set_on(on);
    }

    pub fn forget_unwritten(&mut self) {
        self.session.commits.forget();
        self.unwritten.broken = None;
        self.unwritten.late = None;
    }

    /// Whether the text before the cursor is to be read before the next write ([check_read](Self::check_read)).
    pub fn check_asks(&self) -> bool {
        self.session.commits.asks(self.session.selection.latest().start)
    }

    pub fn check_read(&mut self, before: Option<&str>) {
        self.session.editor.read = before.map(units);
    }

    /// IME Kit threw at a write, [rest] of its text not in: the [whole] of it, or a part was made.
    pub fn broke_off(&mut self, rest: &str, whole: bool) {
        let waited = self.session.commits.take_waiting();
        if !self.session.commits.on() || rest.is_empty() {
            return;
        }
        let rest = units(rest);
        let now = (self.session.clock)();
        // what waited went the same way
        let (before, text) = match waited {
            Some((before, text)) if whole => (Some(before), text),
            _ => (None, rest),
        };
        match &mut self.unwritten.broken {
            Some(b) => b.text.extend(text),
            broken => *broken = Some(Broken { before, text, since: now }),
        }
    }

    /// What was broken off is another's to offer (a talk's).
    pub fn drop_broken(&mut self) {
        self.unwritten.broken = None;
    }

    /// Till the field is to be read for what waits, -1 where nothing does.
    pub fn wait_left(&mut self) -> i32 {
        let now = (self.session.clock)();
        let broken = self.unwritten.broken.as_ref().map(|b| (b.since + CommitCheck::WAIT_MS - now).max(0));
        let commits = &self.session.commits;
        let waits = commits.is_waiting().then(|| commits.wait_left(now));
        broken.into_iter().chain(waits).min().map_or(-1, |ms| ms as i32)
    }

    /// The wait is up: [read] is the field now.
    pub fn judge(&mut self, read: Read) {
        let now = (self.session.clock)();
        let before = read.before.map(units);
        if let Some(b) = self.unwritten.broken.take_if(|b| now - b.since >= CommitCheck::WAIT_MS) {
            let there = before.as_ref().is_some_and(|t| b.before.as_ref() != Some(t) && ends(t, &b.text));
            if !there {
                self.session.commits.keep(&b.text);
            }
        }
        if !self.session.commits.is_waiting() || self.session.commits.wait_left(now) > 0 {
            return;
        }
        let latest = self.session.selection.latest().start;
        let silent = before.as_ref().is_some_and(|t| t.is_empty()) && !self.unwritten.heard;
        let moved = latest != self.session.selection.current.start;
        if silent || moved && read.cursor == Some(latest) {
            self.session.commits.moved();
            return;
        }
        self.session.editor.read = before;
        if self.session.commits.judge(&mut self.session.editor) {
            let c = self.session.selection.current;
            let len = latest - c.start + self.unwritten.late.as_ref().map_or(0, |l| l.len);
            self.unwritten.late = Some(Late { len, since: now });
            self.session.selection.reset_to(c.start, c.end);
            self.own.clear();
            self.forget_pairs();
        }
    }

    /// The cursor told is where what is kept would have left it: the field is to be read for [landed](Self::landed).
    pub fn may_land(&mut self, begin: i32, end: i32) -> bool {
        let now = (self.session.clock)();
        let at = self.session.selection.current;
        begin == end
            && !self.session.commits.kept().is_empty()
            && self.unwritten.late.as_ref().is_some_and(|l| begin == at.start + l.len && now - l.since <= HELD_UP_MS)
    }

    /// Kept no longer where the field has it after all, the cursor told at [at] its own.
    pub fn landed(&mut self, at: i32, before: Option<&str>) {
        if !before.is_some_and(|t| ends(&units(t), self.session.commits.kept())) {
            return;
        }
        let ahead = self.session.selection.latest().start - self.session.selection.current.start;
        self.session.selection.reset_to(at, at);
        if ahead > 0 {
            self.session.selection.predict(at + ahead, at + ahead);
        }
        self.unwritten.late = None;
        self.session.commits.take();
    }

    /// What is kept, its end where it is long.
    pub fn kept(&self) -> Option<String> {
        let kept = self.session.commits.kept();
        if kept.len() <= SHOWN {
            return (!kept.is_empty()).then(|| String::from_utf16_lossy(kept));
        }
        let mut from = kept.len() - SHOWN;
        if (0xDC00..0xE000).contains(&kept[from]) {
            from += 1;
        }
        Some(format!("…{}", String::from_utf16_lossy(&kept[from..])))
    }

    /// Asked for while a write was waited for, whose wait is over: [write_kept](Self::write_kept) again.
    pub fn kept_due(&self) -> bool {
        let commits = &self.session.commits;
        commits.to_write && !commits.is_waiting() && self.unwritten.broken.is_none() && !commits.kept().is_empty()
    }

    /// The user's tap on what is kept, [before] the field's text now. After what is waited for, in the order typed.
    pub fn write_kept(&mut self, before: Option<&str>) -> Vec<FieldEdit> {
        if self.session.commits.kept().is_empty() {
            return Vec::new();
        }
        if self.session.commits.is_waiting() || self.unwritten.broken.is_some() {
            self.session.commits.to_write = true;
            return Vec::new();
        }
        let kept = self.session.commits.take();
        self.unwritten.late = None;
        // made late, by a field that tells nothing of it
        if before.is_some_and(|t| ends(&units(t), &kept)) {
            return Vec::new();
        }
        self.begin();
        self.cleared.edited();
        self.session.editor.read = before.map(units);
        self.insert(&String::from_utf16_lossy(&kept));
        self.made()
    }

    /// [text] written past the session (an address's, around the cursor) waits as any other.
    pub fn wrote_past(&mut self, text: &str) {
        let text = units(text);
        let at = self.session.selection.latest().start;
        let now = (self.session.clock)();
        let s = &mut self.session;
        let before = s.commits.before(&mut s.editor, &text, at, false);
        s.commits.committed(&mut s.editor, &text, before.as_deref(), -1, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// A field of [text], its cursor at the end, told at the start.
    struct Box_ {
        e: Editing,
        t: Rc<Cell<i64>>,
        text: String,
    }

    impl Box_ {
        fn new(text: &str) -> Self {
            let t = Rc::new(Cell::new(0));
            let mut e = Editing::with_clock(t.clone());
            e.check_field(true, false);
            let at = text.encode_utf16().count() as i32;
            e.moved(at, at);
            e.place(at);
            Box_ { e, t, text: text.into() }
        }

        fn at(&self) -> i32 {
            self.text.encode_utf16().count() as i32
        }

        /// Typed into a field that takes it and does nothing.
        fn deaf(&mut self, text: &str) {
            if self.e.check_asks() {
                self.e.check_read(Some(&self.text));
            }
            assert_eq!(self.e.write(text).len(), 1);
        }

        fn tells(&mut self) -> bool {
            self.e.moved(self.at(), self.at())
        }

        fn judge(&mut self) {
            self.t.set(self.t.get() + i64::from(self.e.wait_left().max(0)));
            let (text, cursor) = (self.text.clone(), Some(self.at()));
            self.e.judge(Read { before: Some(&text), cursor });
        }

        fn made(&mut self) -> String {
            let text = self.text.clone();
            self.e.write_kept(Some(&text)).iter().map(|w| w.text.as_str()).collect()
        }
    }

    // @Uat("LC-36")
    #[test]
    fn what_a_field_did_not_take_is_kept_in_order_and_put_in_once() {
        let mut b = Box_::new("ab");
        b.deaf("你");
        b.t.set(300);
        b.deaf("好");
        assert_eq!((b.e.kept(), b.e.wait_left()), (None, 500));
        b.judge();
        assert_eq!((b.e.kept().as_deref(), b.e.wait_left()), (Some("你好"), -1));
        // tapped while another waits: after it
        b.deaf("吗");
        assert_eq!(b.made(), "");
        b.judge();
        assert!(b.e.kept_due());
        assert_eq!(b.made(), "你好吗");
        assert_eq!(b.e.kept(), None);
        b.text += "你好吗";
        assert!(!b.tells());
        assert_eq!((b.e.wait_left(), b.made().as_str()), (-1, ""));
    }

    #[test]
    fn a_field_that_takes_it_keeps_nothing_however_it_says_so() {
        // told; not told but read; not told, its text not given but its cursor
        let mut b = Box_::new("ab");
        b.deaf("你");
        b.text.push('你');
        assert!(!b.tells());
        assert_eq!(b.e.wait_left(), -1);
        b.deaf("好");
        b.text.push('好');
        b.judge();
        assert_eq!(b.e.kept(), None);
        for (before, cursor) in [(Some(""), Some(1)), (None, Some(0)), (None, None)] {
            let mut b = Box_::new("");
            b.deaf("你");
            b.t.set(800);
            b.e.judge(Read { before, cursor });
            assert_eq!(b.e.kept(), None);
        }
        // one that has told nothing and reads empty
        let mut b = Box_::new("");
        b.e.start();
        b.e.place(0);
        b.deaf("你");
        b.judge();
        assert_eq!(b.e.kept(), None);
    }

    #[test]
    fn a_later_one_taken_lets_go_of_what_was_kept() {
        let mut b = Box_::new("ab");
        b.deaf("你");
        b.judge();
        b.deaf("好");
        b.text.push('好');
        assert!(!b.tells());
        assert_eq!(b.e.kept(), None);
    }

    #[test]
    fn a_field_held_up_that_makes_it_late_is_not_given_it_twice() {
        // it tells: its own move, what is typed meanwhile stays
        let mut b = Box_::new("ab");
        b.deaf("你");
        b.judge();
        assert!(b.e.kept().is_some());
        b.t.set(3000);
        b.text.push('你');
        assert!(b.e.may_land(3, 3) && !b.e.may_land(1, 1));
        b.e.landed(3, Some("ab你"));
        assert_eq!(b.e.kept(), None);
        assert!(!b.tells());
        // the user's tap at that place, the text not there
        let mut b = Box_::new("ab");
        b.deaf("你");
        b.judge();
        b.e.landed(3, Some("abc"));
        assert!(b.e.kept().is_some() && b.e.moved(3, 3) && !b.e.may_land(4, 4));
        // it tells nothing: read at the tap
        let mut b = Box_::new("ab");
        b.deaf("你");
        b.judge();
        b.text.push('你');
        assert_eq!((b.made().as_str(), b.e.kept()), ("", None));
    }

    #[test]
    fn a_write_that_threw_waits_for_the_field_too() {
        let broke = |text: &str| {
            let mut b = Box_::new("ab");
            b.deaf(text);
            b.e.broke_off(text, true);
            b.e.start();
            assert_eq!((b.e.kept(), b.e.wait_left()), (None, 800));
            b.t.set(800);
            b
        };
        let mut b = broke("你好");
        b.e.judge(Read::default());
        assert_eq!(b.e.kept().as_deref(), Some("你好"));
        let mut b = broke("你好");
        b.e.judge(Read { before: Some("ab你好"), cursor: None });
        assert_eq!(b.e.kept(), None);
        // a part made, the rest not
        let mut b = Box_::new("ab");
        b.deaf("你好");
        b.e.broke_off("好", false);
        b.t.set(800);
        b.e.judge(Read { before: Some("ab你"), cursor: Some(3) });
        assert_eq!(b.e.kept().as_deref(), Some("好"));
        // the same text there before it
        let mut b = Box_::new("哈哈");
        b.deaf("哈");
        b.e.broke_off("哈", true);
        b.t.set(800);
        b.e.judge(Read { before: Some("哈哈"), cursor: Some(2) });
        assert_eq!(b.e.kept().as_deref(), Some("哈"));
        // offered elsewhere
        let mut b = broke("你");
        b.e.drop_broken();
        assert_eq!(b.e.wait_left(), -1);
    }

    #[test]
    fn another_field_or_a_passwords_keeps_nothing_and_the_same_one_does() {
        for (on, same, stays) in [(true, true, true), (true, false, false), (false, true, false)] {
            let mut b = Box_::new("ab");
            b.deaf("你");
            b.judge();
            b.e.start();
            b.e.check_field(on, same);
            assert_eq!(b.e.kept().is_some(), stays, "{on} {same}");
        }
        let mut b = Box_::new("ab");
        b.e.check_field(false, false);
        assert!(!b.e.check_asks());
        b.deaf("你");
        b.e.broke_off("你", true);
        assert_eq!(b.e.wait_left(), -1);
    }

    #[test]
    fn a_word_corrected_in_a_field_that_does_not_take_it_is_not_kept_beside_the_one_there() {
        let mut b = Box_::new("a ");
        b.e.check_read(Some("a "));
        b.e.reply("", 0, "teh", "", Read::default());
        b.text += "teh";
        assert!(!b.tells());
        b.e.check_read(Some("a teh"));
        b.e.reply("the ", 0, "", " ", Read { before: Some("a teh"), cursor: Some(5) });
        assert_eq!(b.e.wait_left(), -1);
    }

    #[test]
    fn a_long_text_shows_its_end_no_pair_cut() {
        let mut b = Box_::new("");
        b.deaf(&format!("x{}", "😀".repeat(20)));
        b.judge();
        assert_eq!(b.e.kept(), Some(format!("…{}", "😀".repeat(12))));
        let mut b = Box_::new("");
        b.deaf(&format!("{}x", "😀".repeat(20)));
        b.judge();
        assert_eq!(b.e.kept(), Some(format!("…{}x", "😀".repeat(11))));
    }

    #[test]
    fn an_address_put_in_past_the_session_is_kept_too() {
        let mut b = Box_::new("a@");
        b.e.check_read(Some("a@"));
        b.e.wrote_past("a@b.com");
        b.judge();
        assert_eq!(b.e.kept().as_deref(), Some("a@b.com"));
    }
}
