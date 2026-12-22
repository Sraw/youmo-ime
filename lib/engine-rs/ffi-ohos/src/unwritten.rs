//! What was typed and did not go into the field, kept for the user to put in with a tap (Android's 没写进去, board's
//! `CommitCheck`): a write the field took in silence and never made, or one IME Kit threw at. ArkTS reads the field
//! and asks again once [Editing::wait_left] is up; a field only held up tells its cursor late, and what it then has is
//! no longer kept, so a tap does not type it twice.
use super::{Editing, FieldEdit, HELD_UP_MS, Read};
use youmo_board::commit_check::CommitCheck;

/// On the notice's one line.
const SHOWN: usize = 24;

/// Reads of a field that gives nothing before what was thrown at is let go of.
const READS: i32 = 3;

#[derive(Default)]
pub(crate) struct Unwritten {
    /// The field told its cursor since it started: one that tells nothing and reads empty says nothing of a write.
    heard: bool,
    broken: Option<Broken>,
    late: Option<Late>,
    /// The text before the cursor as the last of it was kept.
    kept_on: Vec<u16>,
}

/// What IME Kit threw at, the app making it all the same or not, and what was typed after.
struct Broken {
    /// The text before the cursor, where it was, before any of it.
    before: Vec<u16>,
    at: i32,
    /// All of it as typed, what was thrown at, and the rest.
    text: Vec<u16>,
    threw: Vec<u16>,
    went: Vec<u16>,
    since: i64,
    reads: i32,
}

/// What is kept of the field's own place, which it may still make: from where, how much.
struct Late {
    at: i32,
    len: i32,
    since: i64,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn last(text: &[u16]) -> &[u16] {
    &text[text.len().saturating_sub(CommitCheck::READ as usize)..]
}

impl Unwritten {
    pub(super) fn started(&mut self) {
        self.heard = false;
        self.late = None;
    }

    /// The field told its cursor: elsewhere than what was thrown at may leave it, that is the user's or the app's move.
    pub(super) fn told(&mut self, begin: i32, end: i32) {
        self.heard = true;
        self.broken.take_if(|b| begin != end || begin < b.at || begin > b.at + b.text.len() as i32);
    }

    pub(super) fn moved(&mut self) {
        self.late = None;
    }

    pub(super) fn drop_broken(&mut self) {
        self.broken = None;
    }
}

impl Broken {
    // [now] is the field with [more] after what it had
    fn is(&self, now: &[u16], more: &[u16]) -> bool {
        let all = [&self.before, more].concat();
        let whole = self.at as usize <= self.before.len();
        now == all
            || now.len() >= CommitCheck::READ as usize && all.ends_with(last(now))
            || !whole && !self.before.is_empty() && now.ends_with(&all)
    }

    /// How much of it [now] has, and what it lacks; None where it has something else, as after an edit of the app's.
    fn lacks(&self, now: &[u16]) -> Option<(usize, &[u16])> {
        let landed = (0..=self.text.len())
            .rev()
            .filter(|&n| self.text.get(n).is_none_or(|u| !(0xDC00..0xE000).contains(u)))
            .find(|&n| self.is(now, &self.text[..n]));
        match landed {
            Some(n) => Some((n, &self.text[n..])),
            None => self.is(now, &self.went).then_some((self.went.len(), &self.threw[..])),
        }
    }
}

impl Editing {
    /// A field started, [on] whether it is checked (not a password's); another one, not the [same], has nothing kept.
    pub fn check_field(&mut self, on: bool, same: bool) {
        if same && on {
            self.changed_past();
            // two boxes may look the same: put in only where the user taps
            self.session.commits.to_write = false;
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

    /// Return, a command or the app may have changed the field: what waits is not judged.
    pub fn changed_past(&mut self) {
        self.session.commits.moved();
        self.unwritten.broken = None;
    }

    /// Whether the text before the cursor is to be read before the next write ([check_read](Self::check_read)).
    pub fn check_asks(&self) -> bool {
        self.session.commits.asks(self.session.selection.latest().start)
    }

    pub fn check_read(&mut self, before: Option<&str>) {
        self.session.editor.read = before.map(units);
    }

    /// [gone] units before the cursor about to be deleted: what takes their place is judged by the text left.
    pub(super) fn check_shorter(&mut self, gone: usize) {
        self.unwritten.broken = None;
        let s = &mut self.session;
        let at = s.selection.latest();
        let known = s.commits.before(&mut s.editor, &[0], at.start, true);
        let read = s.editor.read.take().or(known);
        s.editor.read = read.map(|mut t| {
            t.truncate(t.len() - gone.min(t.len()));
            t
        });
    }

    /// Typed behind what was thrown at: it waits with it.
    pub(super) fn typed_on(&mut self, text: &[u16]) {
        if let Some(b) = &mut self.unwritten.broken {
            self.session.commits.take_waiting();
            b.text.extend(text);
            b.went.extend(text);
            b.since = (self.session.clock)();
            b.reads = 0;
        }
    }

    /// IME Kit threw at a write, [rest] of its text not said to be in.
    pub fn broke_off(&mut self, rest: &str) {
        let rest = units(rest);
        let since = (self.session.clock)();
        let waited = self.session.commits.take_waiting();
        if rest.is_empty() {
            return;
        }
        if let Some(b) = &mut self.unwritten.broken {
            if let Some(went) = b.went.strip_suffix(&rest[..]) {
                b.went = went.to_vec();
                b.threw.extend(rest);
            }
            return;
        }
        // a field that does not say what it has is none to judge
        let Some((before, text)) = waited else { return };
        let Some(went) = text.strip_suffix(&rest[..]).map(<[_]>::to_vec) else { return };
        let at = self.session.selection.latest().start - text.len() as i32;
        self.unwritten.broken = Some(Broken { before, at, text, threw: rest, went, since, reads: 0 });
    }

    /// [text], the last thrown at, is another's to offer (a talk's).
    pub fn drop_broken(&mut self, text: &str) {
        let text = units(text);
        if let Some(b) = &mut self.unwritten.broken
            && b.text.ends_with(&text)
            && b.threw.ends_with(&text)
        {
            b.text.truncate(b.text.len() - text.len());
            b.threw.truncate(b.threw.len() - text.len());
        }
        self.unwritten.broken.take_if(|b| b.text.is_empty());
    }

    /// Till the field is to be read for what waits, -1 where nothing does.
    pub fn wait_left(&mut self) -> i32 {
        let now = (self.session.clock)();
        let broken = self.unwritten.broken.as_ref().map(|b| (b.since + CommitCheck::WAIT_MS - now).max(0));
        let commits = &self.session.commits;
        let waits = commits.is_waiting().then(|| commits.wait_left(now));
        broken.into_iter().chain(waits).min().map_or(-1, |ms| ms as i32)
    }

    // [len] more units kept, after others or not ([more]): not in the field, whose cursor is at [at] after [before]
    fn kept_more(&mut self, more: bool, len: i32, at: i32, before: &[u16]) {
        let since = (self.session.clock)();
        let was = self.unwritten.late.as_ref().filter(|l| more && l.at == at).map_or(0, |l| l.len);
        self.unwritten.late = Some(Late { at, len: was + len, since });
        self.unwritten.kept_on = last(before).to_vec();
    }

    /// The wait is up: [read] is the field now.
    pub fn judge(&mut self, read: Read) {
        let now = (self.session.clock)();
        let before = read.before.map(units);
        let had = !self.session.commits.kept().is_empty();
        if let Some(mut b) = self.unwritten.broken.take_if(|b| now - b.since >= CommitCheck::WAIT_MS) {
            if let Some(t) = &before {
                if let Some((landed, lacks)) = b.lacks(t).filter(|l| !l.1.is_empty()) {
                    self.session.commits.keep(lacks);
                    self.kept_more(had, lacks.len() as i32, b.at + landed as i32, t);
                }
            } else if b.reads + 1 < READS {
                b.reads += 1;
                b.since = now;
                self.unwritten.broken = Some(b);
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
        self.session.editor.read = before.clone();
        if self.session.commits.judge(&mut self.session.editor) {
            let c = self.session.selection.current;
            self.kept_more(had, latest - c.start, c.start, &before.unwrap_or_default());
            self.session.selection.reset_to(c.start, c.end);
            self.own.clear();
            self.forget_pairs();
        }
    }

    /// The cursor told is where some of what is kept would have left it: the field is to be read for
    /// [landed](Self::landed).
    pub fn may_land(&mut self, begin: i32, end: i32) -> bool {
        let now = (self.session.clock)();
        begin == end
            && !self.session.commits.kept().is_empty()
            && self
                .unwritten
                .late
                .as_ref()
                .is_some_and(|l| l.at < begin && begin <= l.at + l.len && now - l.since <= HELD_UP_MS)
    }

    /// As much kept no longer as the field has after all, the cursor told at [at] its own.
    pub fn landed(&mut self, at: i32, before: Option<&str>) {
        let kept = self.session.commits.kept().to_vec();
        let Some(l) = &mut self.unwritten.late else { return };
        // its start may be cut off, what is kept being too long
        let to = kept.len() as i32 - l.len + at - l.at;
        let from = (kept.len() as i32 - l.len).max(0) as usize;
        let Some(in_it) = usize::try_from(to).ok().and_then(|to| kept.get(from..to)).filter(|t| !t.is_empty()) else {
            return;
        };
        if !before.is_some_and(|t| units(t).ends_with(last(in_it))) {
            return;
        }
        l.len -= at - l.at;
        l.at = at;
        let ahead = self.session.selection.latest().start - self.session.selection.current.start;
        self.session.selection.reset_to(at, at);
        if ahead > 0 {
            self.session.selection.predict(at + ahead, at + ahead);
        }
        let commits = &mut self.session.commits;
        let asked = commits.to_write;
        commits.take();
        let rest = [&kept[..from], &kept[to as usize..]].concat();
        if !rest.is_empty() {
            commits.keep(&rest);
            commits.to_write = asked;
            self.unwritten.kept_on = before.map(|t| last(&units(t)).to_vec()).unwrap_or_default();
        }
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
        // held up still: another copy would queue behind the first
        let Some(now) = before.map(units) else {
            self.session.commits.to_write = false;
            return Vec::new();
        };
        if self.session.commits.is_waiting() || self.unwritten.broken.is_some() {
            self.session.commits.to_write = true;
            return Vec::new();
        }
        let kept = self.session.commits.take();
        self.unwritten.late = None;
        // made late, by a field that tells nothing of it; not 哈 kept after 哈哈
        if last(&now) != self.unwritten.kept_on && now.ends_with(last(&kept)) {
            return Vec::new();
        }
        self.begin();
        self.cleared.edited();
        self.session.editor.read = Some(now);
        self.insert(&String::from_utf16_lossy(&kept));
        self.made()
    }

    /// [text] written past the session (an address's, over the [over] units typed of it) waits as any other.
    pub fn wrote_past(&mut self, text: &str, over: i32) {
        self.check_shorter(over.max(0) as usize);
        let text = units(text);
        let at = self.session.selection.latest().start;
        let now = (self.session.clock)();
        let s = &mut self.session;
        s.commits.moved();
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

        /// IME Kit throws at it: what the field then has is the case's to say.
        fn throws(&mut self, text: &str) {
            self.e.place(self.at());
            self.deaf(text);
            self.e.broke_off(text);
            self.e.start();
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
            b.throws(text);
            assert_eq!((b.e.kept(), b.e.wait_left()), (None, 800));
            b
        };
        let mut b = broke("你好");
        b.judge();
        assert_eq!(b.e.kept().as_deref(), Some("你好"));
        let mut b = broke("你好");
        b.text += "你好";
        b.judge();
        assert_eq!((b.e.kept(), b.e.wait_left()), (None, -1));
        // a part made, the rest not
        let mut b = Box_::new("ab");
        b.deaf("你好");
        b.e.broke_off("好");
        b.e.start();
        b.text.push('你');
        b.judge();
        assert_eq!(b.e.kept().as_deref(), Some("好"));
        // the same text there before it
        let mut b = Box_::new("哈哈");
        b.throws("哈");
        b.judge();
        assert_eq!(b.e.kept().as_deref(), Some("哈"));
        assert_eq!((b.made().as_str(), b.e.kept()), ("哈", None));
        // in a long text, of which a window is read
        for lands in [false, true] {
            let mut b = Box_::new(&"长文".repeat(40));
            b.throws("你");
            b.deaf("好");
            b.text += if lands { "你好" } else { "好" };
            b.judge();
            assert_eq!(b.e.kept().as_deref(), (!lands).then_some("你"));
        }
    }

    #[test]
    fn what_is_typed_behind_a_throw_waits_with_it() {
        // the field's text after 你 threw and 好, 300 ms later, did or did not; what is kept
        for (has, threw, kept) in [
            ("你好", false, None),
            ("好", false, Some("你")),
            ("", false, Some("你好")),
            ("你", false, Some("好")),
            ("你好", true, None),
            ("你", true, Some("好")),
            ("", true, Some("你好")),
            ("x", true, None),
        ] {
            let mut b = Box_::new("ab");
            b.throws("你");
            b.t.set(300);
            if threw {
                b.throws("好");
            } else {
                b.deaf("好");
            }
            assert_eq!(b.e.wait_left(), 800);
            b.text += has;
            b.judge();
            assert_eq!((b.e.kept().as_deref(), b.e.wait_left()), (kept, -1), "{has} {threw}");
        }
    }

    #[test]
    fn a_send_a_move_a_deletion_or_a_new_field_ends_the_wait() {
        type End = fn(&mut Box_);
        let ends: [(&str, End); 7] = [
            ("send", |b| assert_eq!(b.e.enter(Some(4)).len(), 1)),
            ("a line", |b| assert_eq!(b.e.enter(None).len(), 1)),
            ("a slide", |b| b.e.sliding(-1)),
            ("a command", |b| b.e.changed_past()),
            ("a tap", |b| assert!(b.e.moved(0, 0))),
            ("a deletion", |b| assert_eq!(b.e.reply("", 1, "", "backspace", Read::default()).len(), 1)),
            ("a like box", |b| b.e.check_field(true, true)),
        ];
        for (how, end) in ends {
            for threw in [true, false] {
                let mut b = Box_::new("ab");
                if threw {
                    b.throws("你");
                } else {
                    b.deaf("你");
                }
                b.t.set(100);
                end(&mut b);
                b.t.set(5000);
                b.judge();
                assert_eq!((b.e.kept(), b.e.wait_left()), (None, -1), "{how} {threw}");
            }
        }
        // told where it was, or where what was thrown at leaves it: not a move
        for at in [2, 3] {
            let mut b = Box_::new("ab");
            b.throws("你");
            b.e.moved(at, at);
            b.judge();
            assert_eq!(b.e.kept().as_deref(), Some("你"));
        }
    }

    #[test]
    fn nothing_is_kept_or_put_in_while_the_field_cannot_be_read() {
        let mut b = Box_::new("ab");
        b.throws("你");
        for _ in 0..READS {
            assert_eq!(b.e.wait_left(), 800);
            b.t.set(b.t.get() + 800);
            b.e.judge(Read::default());
            assert_eq!(b.e.kept(), None);
        }
        assert_eq!(b.e.wait_left(), -1);
        // read at last
        let mut b = Box_::new("ab");
        b.throws("你");
        b.t.set(800);
        b.e.judge(Read::default());
        b.judge();
        assert_eq!(b.e.kept().as_deref(), Some("你"));
        // tapped meanwhile, however often: no copy queued, nor put in later by itself
        for _ in 0..3 {
            assert_eq!(b.e.write_kept(None), []);
        }
        assert!(!b.e.kept_due());
        assert_eq!((b.e.kept().as_deref(), b.made().as_str()), (Some("你"), "你"));
        // one that never said what it has
        let mut b = Box_::new("ab");
        b.e.write("你");
        b.e.broke_off("你");
        assert_eq!(b.e.wait_left(), -1);
    }

    #[test]
    fn offered_elsewhere_the_last_text_goes_alone() {
        let mut b = Box_::new("ab");
        b.throws("你");
        b.throws("好");
        b.e.drop_broken("好");
        b.judge();
        assert_eq!(b.e.kept().as_deref(), Some("你"));
        let mut b = Box_::new("ab");
        b.deaf("你");
        b.throws("好");
        b.e.drop_broken("好");
        b.judge();
        assert_eq!(b.e.kept().as_deref(), Some("你"));
        let mut b = Box_::new("ab");
        b.throws("你");
        b.e.drop_broken("你");
        assert_eq!(b.e.wait_left(), -1);
    }

    #[test]
    fn pieces_made_late_one_at_a_time_go_one_at_a_time() {
        let mut b = Box_::new("ab");
        for text in ["你", "好"] {
            b.deaf(text);
            b.judge();
        }
        b.text.push('你');
        assert!(b.e.may_land(3, 3));
        b.e.landed(3, Some("ab你"));
        assert!(!b.tells());
        assert_eq!(b.e.kept().as_deref(), Some("好"));
        b.text.push('好');
        assert!(b.e.may_land(4, 4));
        b.e.landed(4, Some("ab你好"));
        assert_eq!((b.e.kept(), b.tells()), (None, false));
        // the user's own move after the first
        let mut b = Box_::new("ab");
        b.throws("你好");
        b.judge();
        b.text.push('你');
        b.e.landed(3, Some("ab你"));
        assert!(!b.tells() && b.e.moved(0, 0) && !b.e.may_land(1, 1));
        assert_eq!(b.e.write_kept(Some("")).iter().map(|w| w.text.as_str()).collect::<String>(), "好");
    }

    #[test]
    fn asked_for_in_one_box_it_is_not_put_into_one_like_it_untapped() {
        let mut b = Box_::new("ab");
        b.deaf("你");
        b.judge();
        b.deaf("好");
        assert_eq!(b.made(), "");
        b.e.start();
        b.e.check_field(true, true);
        assert!(!b.e.kept_due() && b.e.kept().is_some());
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
        b.e.broke_off("你");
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
        b.judge();
        assert_eq!(b.e.kept(), None);
        // thrown at once the old one is gone
        let mut b = Box_::new("a ");
        b.e.check_read(Some("a "));
        b.e.reply("", 0, "teh", "", Read::default());
        b.text += "teh";
        assert!(!b.tells());
        b.e.check_read(None);
        b.e.reply("the ", 0, "", " ", Read { before: Some("a teh"), cursor: Some(5) });
        b.e.broke_off("the ");
        b.e.start();
        b.text = "a ".into();
        b.judge();
        assert_eq!(b.e.kept().as_deref(), Some("the "));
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

    // @Uat("LC-60")
    #[test]
    fn an_address_put_in_past_the_session_is_not_kept_beside_its_typed_head() {
        for (threw, left, kept) in [(false, "a@", None), (true, "a@", Some("b.com")), (true, "", Some("a@b.com"))] {
            let mut b = Box_::new("a@");
            b.e.check_read(Some("a@"));
            b.e.wrote_past("a@b.com", 2);
            if threw {
                b.e.broke_off("a@b.com");
                b.e.start();
            }
            b.text = left.into();
            b.judge();
            assert_eq!(b.e.kept().as_deref(), kept, "{threw} {left}");
        }
    }
}
