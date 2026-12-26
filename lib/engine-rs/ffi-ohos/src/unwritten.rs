//! What was typed and did not go into the field, kept for the user to put in with a tap (Android's 没写进去, board's
//! `CommitCheck`): a write the field took in silence and never made, or one IME Kit threw at. ArkTS reads the field
//! and asks again once [Editing::wait_left] is up; a field only held up tells its cursor late, and what it then has is
//! no longer kept, so a tap does not type it twice.
use super::{Editing, FieldEdit, HELD_UP_MS, Read};
use youmo_board::commit_check::CommitCheck;
use youmo_settings::search::norm;

/// On the notice's one line.
const SHOWN: usize = 24;

/// Reads of a field that gives nothing, after a throw, before what was thrown at is let go.
const READS: i32 = 3;

/// So much text left before the cursor tells whether anything was written after it.
const ENOUGH: usize = 12;

#[derive(Default)]
pub(crate) struct Unwritten {
    /// The field told its cursor since it started: one that tells nothing and reads empty says nothing of a write.
    heard: bool,
    threw: Option<Threw>,
    late: Option<Late>,
    /// How much of the text judged by a deletion before the write left, where more stood before that.
    left: Option<usize>,
    /// The read [Editing::check_asks] asked for is to come; when it gave nothing, the field having told nothing since.
    asked: bool,
    unread: Option<i64>,
}

/// A write that waits was thrown at: a field that then cannot be read is held up, rather than one not to judge.
struct Threw {
    reads: i32,
    next: i64,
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

/// Whether a text thrown at is to be offered elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Away {
    No,
    /// Not to be told yet: asked again ([aside_now]) once its field can be read or is gone.
    Aside,
    /// In or not cannot be told: its words are said, with nothing to put them in by.
    Unsure,
    Yes,
}

/// As much of each side is read; past it the text may be, once the cursor moved.
pub const ASIDE_READ: usize = 1000;

/// What was done in its field since a text was thrown at.
#[derive(Clone, Debug, Default)]
pub struct Since {
    /// Typed and still there, so far as the keyboard took it back itself.
    pub typed: String,
    /// Characters deleted past those.
    pub deleted: usize,
    /// Return, a command, the cursor moved.
    pub other: bool,
    /// The field had some text, then or since.
    pub stood: bool,
    /// A preview or a word half typed stands in it.
    pub pending: bool,
    /// Thrown at after it, one after another: each may be in too, or not.
    pub thrown: Vec<String>,
    /// The last read found the field without it.
    pub lacked: bool,
    /// The field was emptied, or told a Return, since: it may have been sent.
    pub sent: bool,
    /// What of it is to be offered, a preview having left its start there; empty: all of it.
    pub rest: String,
}

/// [text] put aside: [same] the field it was thrown at, [field] its text on each side of the cursor. Yes only where it is
/// sure not to be in: offered then, it would else go in twice. What an app may change, marks and spaces, case and width,
/// counts for nothing.
pub fn aside_now(text: &str, field: Option<(&str, &str)>, same: bool, since: &Since) -> Away {
    let done = since.other || since.sent || since.deleted > 0 || !since.typed.is_empty();
    let unread = if since.lacked && !since.sent { Away::Yes } else { Away::Unsure };
    if !same {
        return if done { unread } else { Away::Yes };
    }
    let Some((before, after)) = field else { return Away::Aside };
    if before.is_empty() && after.is_empty() && (done || since.stood) {
        return Away::No;
    }
    let marks = !text.chars().any(char::is_alphanumeric);
    let words = |t: &str| norm(t).chars().filter(|c| marks || c.is_alphanumeric()).collect::<Vec<char>>();
    let left = text.chars().count().saturating_sub(since.deleted);
    let whole = words(&text.chars().take(left).collect::<String>());
    if whole.is_empty() {
        return unread;
    }
    // of its start there, more than the preview left tells of a text cut
    let kept = if since.rest.is_empty() { 0 } else { words(text).len().saturating_sub(words(&since.rest).len()) };
    let half = whole.len().div_ceil(2).max(2).max(kept + 1);
    let far = units(before).len().max(units(after).len()) >= ASIDE_READ;
    let (before, after) = (words(before), words(after));
    let all = [&before[..], &after[..]].concat();
    let thrown = since.thrown.iter().map(|t| words(t)).filter(|t| !t.is_empty()).collect::<Vec<_>>();
    let times = |t: &[char]| all.windows(last(t).len()).filter(|w| *w == last(t)).count();
    // the same words said again after it are not it
    let again = thrown.iter().filter(|t| within(t, last(&whole)) && times(t) > 0).count();
    let anywhere = times(&whole) > again;
    let typed_alone = !since.other && !since.pending && since.deleted == 0;
    let (has, maybe) = match before.strip_suffix(&words(&since.typed)[..]).filter(|_| typed_alone) {
        // words after it that were not typed since are older than it, as it is then
        Some(b) => {
            let b = thrown.iter().rev().fold(b, |b, t| b.strip_suffix(&t[..]).unwrap_or(b));
            let cut = ((kept + 1).max(2)..whole.len()).any(|n| b.ends_with(&whole[..n]));
            (b.ends_with(last(&whole)) || within(&after, last(&whole)), cut || !thrown.is_empty() && anywhere)
        }
        // half of it, as fewer characters are in many a text
        None => (anywhere, far || half < whole.len() && within(&all, &whole[..half])),
    };
    match (has, maybe) {
        (true, _) => Away::No,
        (false, maybe) if maybe || since.sent => Away::Unsure,
        (false, _) => Away::Yes,
    }
}

fn within(text: &[char], part: &[char]) -> bool {
    text.windows(part.len()).any(|w| w == part)
}

fn last<T>(text: &[T]) -> &[T] {
    &text[text.len().saturating_sub(CommitCheck::READ as usize)..]
}

impl Unwritten {
    pub(super) fn started(&mut self) {
        self.heard = false;
        self.threw = None;
        self.late = None;
        self.left = None;
        self.unread = None;
    }

    pub(super) fn told(&mut self) {
        self.heard = true;
        self.unread = None;
    }

    pub(super) fn moved(&mut self) {
        self.late = None;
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
        self.unwritten.late = None;
    }

    /// Return, a command or the app may have changed the field: what waits is not judged.
    pub fn changed_past(&mut self) {
        self.session.commits.moved();
    }

    /// Whether the text before the cursor is to be read before the next write ([check_read](Self::check_read)).
    /// Not again for a while where that gave nothing and the field tells no cursor: each may block till a busy page's
    /// timeout, but one that drops what it is given never tells.
    pub fn check_asks(&mut self) -> bool {
        let now = (self.session.clock)();
        let unread = self.unwritten.unread.is_some_and(|at| now - at <= HELD_UP_MS);
        self.unwritten.asked = !unread && self.session.commits.asks(self.session.selection.latest().start);
        self.unwritten.asked
    }

    pub fn check_read(&mut self, before: Option<&str>) {
        if !self.session.commits.is_waiting() {
            self.unwritten.left = None;
        }
        if std::mem::take(&mut self.unwritten.asked) {
            self.unwritten.unread = before.is_none().then(|| (self.session.clock)());
        }
        self.session.editor.read = before.map(units);
    }

    /// [gone] units before the cursor about to be deleted: what takes their place is judged by the text left.
    pub(super) fn check_shorter(&mut self, gone: usize) {
        let s = &mut self.session;
        let at = s.selection.latest();
        let known = s.commits.before(&mut s.editor, &[0], at.start, true);
        let read = s.editor.read.take().or(known);
        let more = read.as_ref().is_some_and(|t| t.len() >= CommitCheck::READ as usize);
        s.editor.read = read.map(|mut t| {
            t.truncate(t.len() - gone.min(t.len()));
            t
        });
        if !s.commits.is_waiting() {
            let left = s.editor.read.as_ref().map(Vec::len);
            self.unwritten.left = left.filter(|&n| more && n < CommitCheck::READ as usize);
        }
    }

    // [now] as far back as what waits is judged by; None where that is too little to tell by
    fn as_far<'a>(&self, now: &'a [u16]) -> Option<&'a [u16]> {
        let Some(left) = self.unwritten.left else { return Some(now) };
        let commits = &self.session.commits;
        let tells = left >= commits.waiting_len() || left >= ENOUGH && !commits.ends_as_before();
        tells.then(|| &now[now.len().saturating_sub(left)..])
    }

    /// IME Kit threw at a write, which the field may have made all the same: it waits as one the field told nothing of.
    /// Where that left the cursor is read again.
    pub fn threw(&mut self) {
        self.stop_swipes();
        self.lost_place();
        if self.session.commits.is_waiting() {
            let now = (self.session.clock)();
            self.unwritten.threw = Some(Threw { reads: 0, next: now });
        }
    }

    /// Whether [text], the last thrown at, is to be offered elsewhere (handwriting's, a talk's), [read] the field right
    /// after: not where it has it, or something else than before. One that cannot be read may be a busy app's, which takes it
    /// later: only told to have ended, [gone], it is without it for certain.
    pub fn turned_away(&mut self, text: &str, read: Read, gone: bool) -> Away {
        let text = units(text);
        let commits = &self.session.commits;
        let lacks = |now: Vec<u16>| match self.as_far(&now) {
            Some(now) => commits.unchanged(now).unwrap_or(!now.ends_with(last(&text))),
            None => false,
        };
        let offered = match read.before.map(units) {
            Some(now) => lacks(now) && read.cursor != Some(self.session.selection.latest().start),
            None if gone => true,
            None => {
                self.session.commits.drop_last(text.len());
                return Away::Aside;
            }
        };
        if offered {
            self.session.commits.drop_last(text.len());
        }
        if offered { Away::Yes } else { Away::No }
    }

    /// Till the field is to be read for what waits, -1 where nothing does.
    pub fn wait_left(&mut self) -> i32 {
        let now = (self.session.clock)();
        if !self.session.commits.is_waiting() {
            self.unwritten.threw = None;
            return -1;
        }
        let commits = &self.session.commits;
        let next = self.unwritten.threw.as_ref().map_or(0, |t| t.next - now);
        commits.wait_left(now).max(next) as i32
    }

    /// The wait is up: [read] is the field now.
    pub fn judge(&mut self, read: Read) {
        let now = (self.session.clock)();
        if !self.session.commits.is_waiting() || self.session.commits.wait_left(now) > 0 {
            return;
        }
        if let Some(t) = self.unwritten.threw.as_mut().filter(|_| read.before.is_none()) {
            t.reads += 1;
            t.next = now + CommitCheck::WAIT_MS;
            if t.reads >= READS {
                self.session.commits.moved();
            }
            return;
        }
        self.unwritten.threw = None;
        let before = read.before.map(units);
        let latest = self.session.selection.latest().start;
        let silent = before.as_ref().is_some_and(|t| t.is_empty()) && !self.unwritten.heard;
        let moved = latest != self.session.selection.current.start;
        if silent || moved && read.cursor == Some(latest) {
            self.session.commits.moved();
            return;
        }
        let Some(before) = before.map_or(Some(None), |t| self.as_far(&t).map(|t| Some(t.to_vec()))) else {
            self.session.commits.moved();
            return;
        };
        self.session.editor.read = before;
        let more = !self.session.commits.kept().is_empty();
        let len = self.session.commits.waiting_len() as i32;
        if self.session.commits.judge(&mut self.session.editor) {
            let c = self.session.selection.current;
            let was = self.unwritten.late.as_ref().filter(|l| more && l.at == c.start).map_or(0, |l| l.len);
            self.unwritten.late = Some(Late { at: c.start, len: was + len, since: now });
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
        commits.to_write && !commits.is_waiting() && !commits.kept().is_empty()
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
        if self.session.commits.is_waiting() {
            self.session.commits.to_write = true;
            return Vec::new();
        }
        let kept = self.session.commits.take();
        self.unwritten.late = None;
        // made late, by a field that tells nothing of it
        if now.ends_with(last(&kept)) {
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
            self.e.threw();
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

    #[test]
    fn a_field_that_gives_no_text_is_read_again_only_once_it_tells_its_cursor_or_after_a_while() {
        let mut b = Box_::new("ab");
        let mut reads = 0;
        let mut writes = |b: &mut Box_| {
            for _ in 0..4 {
                if b.e.check_asks() {
                    reads += 1;
                }
                b.e.check_read(None);
                assert_eq!(b.e.write("你").len(), 1);
            }
            reads
        };
        assert_eq!(writes(&mut b), 1);
        b.text.push('你');
        b.tells();
        assert_eq!(writes(&mut b), 2);
        b.e.start();
        b.e.place(3);
        assert_eq!(writes(&mut b), 3);
        assert_eq!((b.e.kept(), b.e.wait_left()), (None, -1));
        // busy for a moment, then dropping what it is given without a word
        b.t.set(HELD_UP_MS + 1);
        b.deaf("好");
        b.judge();
        assert_eq!(b.e.kept().as_deref(), Some("好"));
        // a write that is not asked about says nothing of the field
        let mut b = Box_::new("ab");
        b.e.check_read(None);
        assert!(b.e.check_asks());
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
        // the field's text and what it has after 你好 threw; what is kept
        for (text, has, kept) in
            [("ab", "", Some("你好")), ("ab", "你好", None), ("ab", "你", None), ("ab你好", "", None)]
        {
            let mut b = Box_::new(text);
            b.throws("你好");
            assert_eq!((b.e.kept(), b.e.wait_left()), (None, 800));
            b.text += has;
            b.judge();
            assert_eq!((b.e.kept().as_deref(), b.e.wait_left()), (kept, -1), "{has}");
        }
        // kept, the next one landing lets go of it
        let mut b = Box_::new("ab");
        b.throws("你");
        b.judge();
        b.e.place(b.at());
        b.deaf("好");
        b.text.push('好');
        assert!(!b.tells());
        assert_eq!(b.e.kept(), None);
    }

    #[test]
    fn what_is_typed_behind_a_throw_waits_with_it() {
        // kept only where the field has none of it: which of it is there, and whose, is not known else
        for (has, kept) in [("你好", None), ("好", None), ("", Some("你好")), ("你", None), ("x", None)] {
            for threw in [false, true] {
                let mut b = Box_::new(&"长文".repeat(40));
                b.throws("你");
                b.t.set(300);
                b.e.place(b.at());
                if threw {
                    b.throws("好");
                } else {
                    b.deaf("好");
                }
                b.text += has;
                b.judge();
                assert_eq!((b.e.kept().as_deref(), b.e.wait_left()), (kept, -1), "{has} {threw}");
            }
        }
    }

    #[test]
    fn a_box_the_app_itself_sent_and_cleared_keeps_nothing_of_a_throw_that_went_in() {
        for told in [&[1, 3, 0][..], &[3, 0], &[0]] {
            let mut b = Box_::new("");
            b.throws("你");
            b.text.push('你');
            b.e.place(1);
            b.deaf("好吗");
            for &at in told {
                b.e.moved(at, at);
            }
            b.text.clear();
            b.judge();
            assert_eq!((b.e.kept(), b.made().as_str()), (None, ""), "{told:?}");
        }
    }

    #[test]
    fn a_field_that_reads_empty_but_takes_text_keeps_nothing_of_a_throw() {
        // one that never told its cursor, and one that has it where the text leaves it
        for heard in [false, true] {
            let mut b = Box_::new("");
            b.e.start();
            if heard {
                b.e.moved(0, 0);
            }
            b.throws("你");
            b.e.place(1);
            b.deaf("好");
            b.t.set(800);
            b.e.judge(Read { before: Some(""), cursor: Some(2) });
            assert_eq!((b.e.kept(), b.e.wait_left()), (None, -1), "{heard}");
        }
    }

    #[test]
    fn what_was_put_aside_is_offered_once_its_field_is_seen_without_it_or_another_starts() {
        for (now, same, away) in [
            (Some("今天"), false, Away::Yes),
            (None, false, Away::Yes),
            (None, true, Away::Aside),
            (Some("说：今天"), true, Away::No),
            (Some("说："), true, Away::Yes),
        ] {
            assert_eq!(aside_now("今天", now.map(|n| (n, "")), same, &Since::default()), away, "{now:?} {same}");
        }
    }

    // @Uat("VO-170")
    #[test]
    fn what_was_typed_after_it_does_not_hide_whether_the_field_has_it() {
        for (now, typed, away) in [
            ("说：今天很好", "很好", Away::No),
            ("说：很好", "很好", Away::Yes),
            // said before too: not the one put aside
            ("今天，很好", "，很好", Away::No),
            ("今天说：很好", "很好", Away::Yes),
            // a letter of it deleted since, or the cursor moved
            ("说：今天很", "很好", Away::No),
            ("说：很", "很好", Away::Yes),
        ] {
            let since = Since { typed: typed.into(), ..Since::default() };
            assert_eq!(aside_now("今天", Some((now, "")), true, &since), away, "{now} {typed}");
        }
    }

    // @Uat("VO-170")
    #[test]
    fn what_may_be_in_is_not_offered_whatever_was_done_after_it() {
        let since = |typed: &str, deleted, other| Since {
            typed: typed.into(),
            deleted,
            other,
            stood: true,
            ..Since::default()
        };
        let word = Since { pending: true, ..since("", 0, false) };
        let mut wrong = Vec::new();
        for (why, before, after, since, away) in [
            ("Return", "今天很好\n", "", since("", 0, true), Away::No),
            ("sent", "", "", since("", 0, true), Away::No),
            ("sent by the app's own button", "", "", since("", 0, false), Away::No),
            ("a word half typed after it", "今天很好hel", "", word.clone(), Away::No),
            ("half typed, and lacking it", "说：hel", "", word, Away::Yes),
            ("a space the app added", "今天很好 ", "", since("", 0, false), Away::No),
            ("the same under what was typed", "今天很好 嗯", "", since("嗯", 0, false), Away::No),
            ("its end deleted", "今天很", "", since("", 1, false), Away::No),
            ("all of it deleted, or as much else", "说：", "", since("", 4, false), Away::Unsure),
            ("its mark dropped", "说今天很好", "", since("", 0, false), Away::No),
            ("spaces put in it", "今天 很好 ", "", since("", 0, false), Away::No),
            ("cut", "说：今天很", "", since("", 0, false), Away::Unsure),
            ("cut, and the cursor moved", "今天", "", since("", 0, true), Away::Unsure),
            ("its first character there before", "说：今", "", since("", 0, false), Away::Yes),
            ("the cursor before it", "", "今天很好", since("", 0, true), Away::No),
            ("the cursor before it, not told", "", "今天很好", since("", 0, false), Away::No),
            ("the cursor in it", "今天", "很好", since("", 0, true), Away::No),
            ("the cursor moved, and lacking it", "说", "：", since("", 0, true), Away::Yes),
            ("said before too, and lacking it", "今天很好，他说", "", since("", 0, false), Away::Yes),
        ] {
            let got = aside_now("今天很好", Some((before, after)), true, &since);
            if got != away {
                wrong.push((why, got));
            }
        }
        assert_eq!(wrong, []);
        let far = "说".repeat(ASIDE_READ);
        assert_eq!(
            aside_now("今天，很好", Some(("今天很好", "")), true, &since("", 0, false)),
            Away::No,
            "its own mark"
        );
        let moved = since("", 0, true);
        assert_eq!(aside_now("今天很好", Some((&far, "")), true, &moved), Away::Unsure, "past what is read");
        for (now, away) in [("说今天", Away::Yes), ("说今天很", Away::Unsure), ("说今天很好", Away::No)] {
            let previewed = Since { rest: "很好。".into(), ..since("", 0, false) };
            assert_eq!(aside_now("今天很好。", Some((now, "")), true, &previewed), away, "a preview had 今天: {now}");
        }
        assert_eq!(aside_now("？", Some(("说？", "")), true, &since("", 0, false)), Away::No, "marks alone");
        assert_eq!(aside_now("？", Some(("说", "")), true, &since("", 0, false)), Away::Yes, "marks alone, not in");
    }

    // @Uat("VO-170")
    #[test]
    fn words_that_may_be_in_a_field_never_read_are_said_and_offered_where_a_read_lacked_them() {
        let since = |typed: &str, other, lacked| Since { typed: typed.into(), other, lacked, ..Since::default() };
        for (why, since, away) in [
            ("nothing done", since("", false, false), Away::Yes),
            ("a letter typed", since("a", false, false), Away::Unsure),
            ("the cursor moved", since("", true, false), Away::Unsure),
            ("a letter typed, read without it", since("a", false, true), Away::Yes),
            ("the cursor moved, read without it", since("", true, true), Away::Yes),
            ("emptied, read without it before", Since { sent: true, ..since("", true, true) }, Away::Unsure),
        ] {
            assert_eq!(aside_now("今天很好", None, false, &since), away, "{why}");
        }
        for (now, away) in [("嗯", Away::Unsure), ("今天很好", Away::No), ("", Away::No)] {
            let sent = Since { sent: true, stood: true, ..since("", true, true) };
            assert_eq!(aside_now("今天很好", Some((now, "")), true, &sent), away, "emptied, then {now}");
        }
        for (text, now) in [("hello", "Hello"), ("三点15分", "三点１５分"), ("？", "?")] {
            assert_eq!(aside_now(text, Some((now, "")), true, &Since::default()), Away::No, "{text} as {now}");
        }
    }

    // @Uat("VO-170")
    #[test]
    fn of_two_thrown_at_each_is_looked_for_alone() {
        for (now, typed, other, first, second, away) in [
            ("说：今天", "", false, "今天", "很好", (Away::No, Away::Yes)),
            ("说：很好", "", false, "今天", "很好", (Away::Yes, Away::No)),
            ("说：今天很好", "", false, "今天", "很好", (Away::No, Away::No)),
            ("说：", "", false, "今天", "很好", (Away::Yes, Away::Yes)),
            ("说：今天，很好。嗯", "嗯", false, "今天", "很好", (Away::No, Away::No)),
            ("说：今天嗯", "嗯", false, "今天", "很好", (Away::No, Away::Yes)),
            ("说：今天", "", true, "今天", "很好", (Away::No, Away::Yes)),
            // the same twice: one of them is offered
            ("说：今天", "", false, "今天", "今天", (Away::Yes, Away::No)),
            ("说：今天今天", "", false, "今天", "今天", (Away::No, Away::No)),
            ("说：今天", "", true, "今天", "今天", (Away::Yes, Away::No)),
            // the second cut
            ("说：今天很好", "", false, "今天", "很好呀", (Away::Unsure, Away::Unsure)),
        ] {
            let last = Since { typed: typed.into(), other, stood: true, ..Since::default() };
            let before = Since { thrown: vec![second.into()], ..last.clone() };
            let of = |text, since: &Since| aside_now(text, Some((now, "")), true, since);
            assert_eq!((of(first, &before), of(second, &last)), away, "{now} {typed} {other}");
        }
    }

    #[test]
    fn handwriting_or_a_talk_thrown_at_is_offered_elsewhere_only_where_the_field_lacks_it() {
        for (before, cursor, gone, offered) in [
            (Some("ab"), Some(2), false, Away::Yes),
            (None, None, false, Away::Aside),
            (None, None, true, Away::Yes),
            (Some("ab你"), Some(3), true, Away::No),
            (Some("x"), Some(1), false, Away::No),
            (Some("ab"), Some(3), false, Away::No),
        ] {
            let mut b = Box_::new("ab");
            b.throws("你");
            assert_eq!(b.e.turned_away("你", Read { before, cursor }, gone), offered, "{before:?} {gone}");
            assert_eq!(b.e.wait_left() < 0, offered != Away::No);
        }
        // what waited before it goes on waiting
        let mut b = Box_::new("ab");
        b.deaf("你");
        b.throws("好");
        assert_eq!(b.e.turned_away("好", Read { before: Some("ab"), cursor: Some(2) }, false), Away::Yes);
        b.judge();
        assert_eq!(b.e.kept().as_deref(), Some("你"));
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
    }

    #[test]
    fn nothing_is_kept_or_put_in_while_the_field_cannot_be_read() {
        // let go after some reads, said nowhere, whatever is typed next
        let mut b = Box_::new("ab");
        b.throws("你");
        for _ in 0..READS {
            assert_eq!(b.e.wait_left(), 800);
            b.t.set(b.t.get() + 800);
            b.e.judge(Read::default());
            assert_eq!(b.e.kept(), None);
        }
        assert_eq!(b.e.wait_left(), -1);
        b.throws("好");
        b.judge();
        assert_eq!((b.e.kept().as_deref(), b.made().as_str()), (Some("好"), "好"));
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
        b.e.threw();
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
        b.e.threw();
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
        b.e.threw();
        b.text = "a ".into();
        b.judge();
        assert_eq!(b.e.kept().as_deref(), Some("the "));
    }

    #[test]
    fn a_word_replaced_far_into_a_text_is_judged_by_the_text_left_before_it() {
        let long = "一二三四五六七八九十".repeat(4);
        for (left, kept) in [("", Some("the ")), ("teh", None), ("the ", None), ("the", None)] {
            let word = || {
                let mut b = Box_::new(&long);
                b.e.check_read(Some(&long[long.len() - 48 * 2..]));
                b.e.reply("", 0, "teh", "", Read::default());
                b.text += "teh";
                assert!(!b.tells());
                // where the text is known it is not read
                assert!(!b.e.check_asks());
                b.e.check_read(None);
                let read = b.text.clone();
                b.e.reply("the ", 0, "", " ", Read { before: Some(&read), cursor: Some(43) });
                b.e.threw();
                b.text = format!("{long}{left}");
                b
            };
            let mut b = word();
            b.judge();
            assert_eq!(b.e.kept().as_deref(), kept, "{left}");
            let (mut b, now) = (word(), format!("{long}{left}"));
            let cursor = Some(now.encode_utf16().count() as i32);
            assert_eq!(
                b.e.turned_away("the ", Read { before: Some(&now), cursor }, false) == Away::Yes,
                kept.is_some(),
                "{left}"
            );
        }
        // however long the new one is; put in, it may end as the text before it does
        for units in [28, 31, 33, 40] {
            let new = "甲乙丙丁戊己庚辛壬癸".repeat(4).chars().take(units).collect::<String>();
            for (new, left, kept) in
                [(new.clone(), "", true), (new.clone(), new.as_str(), false), (format!("{new}{long}"), "", false)]
            {
                let mut b = Box_::new(&long);
                b.e.check_read(Some(&long));
                b.e.wrote_past(&new, 20);
                b.e.threw();
                b.text = format!("{}{left}", &long[..20 * 3]);
                b.judge();
                assert_eq!(b.e.kept().is_some(), kept, "{units} {left}");
            }
        }
        // too little left to tell the new one by
        let mut b = Box_::new(&long);
        b.e.check_read(Some(&long));
        b.e.wrote_past("a@b.com", 36);
        b.e.threw();
        b.text = long[..4 * 3].into();
        b.judge();
        assert_eq!(b.e.kept(), None);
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
        for (threw, left, kept) in [(false, "a@", None), (true, "a@", None), (true, "", Some("a@b.com"))] {
            let mut b = Box_::new("a@");
            b.e.check_read(Some("a@"));
            b.e.wrote_past("a@b.com", 2);
            if threw {
                b.e.threw();
            }
            b.text = left.into();
            b.judge();
            assert_eq!(b.e.kept().as_deref(), kept, "{threw} {left}");
        }
    }
}
