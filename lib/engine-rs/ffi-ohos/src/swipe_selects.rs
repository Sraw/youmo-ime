//! 滑选 (board's [SwipeSelection](youmo_board::swipe_selection::SwipeSelection)) in a field of IME Kit's: it answers at
//! once, so a touch begins where it is reached, and a line is the cursor moved alone and read.

use youmo_board::context::Context;
use youmo_board::cursor::CursorRange;
use youmo_board::pieces::cluster_bounds;
use youmo_board::swipe_selection::{READ, SwipeSelection};

use crate::clears::Sides;
use crate::editing::{Editing, FieldEdit, Read};

/// Android's `whenSelectionSettled`: how long a finger lifted waits for its selection to begin.
const BEGIN_WAIT_MS: i64 = 200;

#[derive(Default)]
pub(crate) struct Selecting {
    selection: SwipeSelection,
    on: bool,
    /// Reached, its touch's number, the cursor not sure yet; till when, once the finger lifted.
    waits: Option<(i32, i64)>,
    /// The field's length, where what was read reached it.
    ends: Option<i32>,
    /// Lifted, the field not having told its selection: till when it may yet, and whether ⌫'s, to delete it then.
    unchecked: Option<(i64, bool)>,
    /// Lines down (up negative) the finger went while it waited.
    lines: i32,
}

/// The field as a swipe over it began.
pub(crate) struct Began {
    range: CursorRange,
    /// The text up to `to`: the selection's end, or its start where what is selected was not read.
    text: Option<Vec<u16>>,
    to: i32,
    after: Option<String>,
    /// The field had told `range`: not a selection of the keyboard's it may have ignored.
    told: bool,
}

impl Began {
    // IME Kit gives the text up to a selection's start
    fn new(range: CursorRange, sides: Sides, told: bool) -> Self {
        let mut text = sides.before.map(units).filter(|t| t.len() as i32 <= range.start);
        let selected = units(sides.selected);
        let mut to = range.start;
        if selected.len() as i32 == range.end - range.start {
            to = range.end;
            text.iter_mut().for_each(|t| t.extend(&selected));
        }
        Began { range, text, to, after: sides.after.map(str::to_string), told }
    }

    fn up_to(&self, at: i32) -> Option<&[u16]> {
        let text = self.text.as_ref()?;
        let over = usize::try_from(self.to - at).ok()?;
        Some(&text[..text.len().checked_sub(over)?])
    }

    /// `start..` the range's end, and either side: what 恢复 puts back.
    pub(crate) fn parts(&self, start: i32) -> Option<(String, String, &str)> {
        let left = self.up_to(start).filter(|_| self.to == self.range.end)?;
        let selected = &self.text.as_ref()?[left.len()..];
        Some((String::from_utf16(left).ok()?, String::from_utf16(selected).ok()?, self.after.as_deref()?))
    }

    /// Where ⌫'s swipe, `steps` characters on from `start`, has its selection start. A character is taken whole, so is a
    /// selection not read; past the end it stops there.
    fn stepped(&self, start: i32, steps: i32) -> i32 {
        let (end, to) = (self.range.end, self.to);
        let text = self.text.as_deref().unwrap_or_default();
        let base = to - text.len() as i32;
        let mut bounds: Vec<i32> = cluster_bounds(text).into_iter().map(|b| base + b as i32).collect();
        // a read cut inside a pair begins with its second half, made U+FFFD
        if base > 0 && text.first().is_some_and(|&u| u == 0xFFFD || (0xDC00..0xE000).contains(&u)) {
            bounds.remove(0);
        }
        bounds.push(end);
        let mut at = start;
        for _ in 0..steps.abs() {
            let edge = match (text.is_empty(), steps > 0) {
                // nothing read: by units, but for what is selected
                (true, true) => Some(if at < to { at + 1 } else { end }).filter(|&b| b > at),
                (true, false) => Some(if at > to { to } else { at - 1 }).filter(|&b| b >= 0 && b < at),
                (false, true) => bounds.iter().copied().find(|&b| b > at),
                (false, false) => bounds.iter().copied().rfind(|&b| b < at),
            };
            at = edge.unwrap_or(at);
        }
        at.clamp(0, end)
    }
}

// both the text before one place, each as far back as it was read; a read may begin with half a pair
fn same_before(a: &[u16], b: &[u16]) -> bool {
    let n = a.len().min(b.len());
    let (a, b) = (&a[a.len() - n..], &b[b.len() - n..]);
    a == b || n > 1 && a[1..] == b[1..]
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn ends_of(at: i32, after: &[u16]) -> Option<i32> {
    ((after.len() as i32) < READ).then_some(at + after.len() as i32)
}

impl Editing {
    /// A swipe over the field begins, the cursor and the field as read: whether where it is, is sure.
    fn begin_swipe(&mut self, at: Option<i32>, sides: Sides) -> bool {
        let sure = self.cursor_sure(at);
        let range = self.session.selection.latest();
        let told = self.swipe_told();
        // reading what is selected moved the cursor to its end and selected it again
        if sides.before.is_some() && !range.is_empty() && at.is_some_and(|at| at == range.start || at == range.end) {
            self.session.selection.predict(range.end, range.end);
            self.session.selection.predict(range.start, range.end);
        }
        self.began = sure.then(|| Began::new(range, sides, told));
        sure
    }

    /// ⌫'s swipe begins, the cursor read as [at]: it goes by absolute places, so where the cursor is not sure (a write
    /// not told or refused, a field that gives none) the swipe does nothing.
    pub fn begin_select(&mut self, at: Option<i32>, sides: Sides) {
        self.stop_swipes();
        self.selects = self.begin_swipe(at, sides);
    }

    /// ⌫ swiped across: the selection's start [steps] on, left negative.
    pub fn select(&mut self, steps: i32) -> Vec<FieldEdit> {
        let Some(began) = self.began.as_ref().filter(|_| self.selects) else { return Vec::new() };
        let CursorRange { start, end } = self.session.selection.latest();
        let start = began.stepped(start, steps);
        self.go_on();
        self.own.clear();
        self.session.select(start, end);
        self.made()
    }

    /// The swipe lifted: what it selected goes, nothing where it came back to where it began. `read`: the field now.
    pub fn delete_selected(&mut self, read: Read) -> Vec<FieldEdit> {
        self.refused = false;
        if !std::mem::take(&mut self.selects) || self.session.selection.latest().is_empty() {
            return Vec::new();
        }
        self.unchecked(true);
        self.checked(read)
    }

    /// A swipe lifted before the field told its selection: ms till it is decided without, 0 now; -1 for none.
    pub fn swipe_unchecked(&mut self) -> i32 {
        let now = (self.session.clock)();
        self.selecting.unchecked.map_or(-1, |(till, _)| (till - now).clamp(0, BEGIN_WAIT_MS) as i32)
    }

    /// The field told that swipe's selection, or its wait is over: then what it selected goes, where it was ⌫'s.
    /// `read`: the field now.
    pub fn check_swipe(&mut self, read: Read) -> Vec<FieldEdit> {
        if self.selecting.unchecked.is_none() {
            return Vec::new();
        }
        self.refused = false;
        self.checked(read)
    }

    fn unchecked(&mut self, deletes: bool) {
        self.selecting.unchecked = Some(((self.session.clock)() + BEGIN_WAIT_MS, deletes));
    }

    fn checked(&mut self, read: Read) -> Vec<FieldEdit> {
        let Some((till, deletes)) = self.selecting.unchecked else { return Vec::new() };
        let late = (self.session.clock)() >= till;
        let Some(took) = self.took(read, late) else { return Vec::new() };
        self.selecting.unchecked = None;
        let began = self.began.take();
        let at = self.session.selection.latest();
        if !took || !deletes || at.is_empty() {
            return Vec::new();
        }
        let parts = began.as_ref().and_then(|b| b.parts(at.start));
        let parts =
            parts.as_ref().map(|(left, selected, after)| Sides { before: Some(left), selected, after: Some(after) });
        self.deleting(parts.unwrap_or_default());
        self.backspace(None)
    }

    /// Whether the field has the selection a swipe made, before anything goes by it: told, or else as `read`; None
    /// where nothing tells yet (a password field gives no text) and it is not `late`. A web page may ignore selections;
    /// one only late tells it yet, and it is then the field's own.
    fn took(&mut self, read: Read, late: bool) -> Option<bool> {
        let at = self.session.selection.latest();
        let Some(began) = &self.began else { return Some(true) };
        if self.swipe_told() {
            return Some(true);
        }
        // no selection of the swipe's, and one from before it not told is none to act on
        if at == began.range {
            return Some(began.told);
        }
        let there = read.cursor.map(|c| c == at.end);
        let now = read.before.map(units);
        // the text up to a selection's start, the cursor its end
        let grew = || {
            let now = now.as_deref()?;
            Some(began.up_to(began.range.start)? != now && same_before(began.up_to(at.start)?, now))
        };
        if there == Some(true) && at.end != began.range.end || there != Some(false) && grew() == Some(true) {
            return Some(true);
        }
        if !late && there != Some(false) && grew().is_none() {
            return None;
        }
        let back = match read.cursor {
            Some(c) if c >= 0 && c != began.range.end => CursorRange::new(c, c),
            _ => began.range,
        };
        self.session.selection.reset_to(back.start, back.end);
        self.own.clear();
        self.refused = true;
        Some(false)
    }

    /// The field told its selection: no need to read whether it took it.
    pub fn swipe_told(&self) -> bool {
        self.settled() && !self.unheard
    }

    /// The last swipe lifted had selected nothing in the field.
    pub fn refused(&self) -> bool {
        self.refused
    }

    /// Something else acts on the field or moved its cursor: neither swipe goes on.
    pub fn stop_swipes(&mut self) {
        let swiped = self.stop_swipe_select() | std::mem::take(&mut self.selects);
        if self.selecting.unchecked.take().is_some() || swiped {
            self.untold();
        }
        self.began = None;
    }

    // what a swipe selected and the field did not tell is not there: as the field told since, or as it was before
    fn untold(&mut self) {
        let Some(began) = &self.began else { return };
        if self.swipe_told() {
            return;
        }
        let back = if began.told { self.session.selection.current } else { began.range };
        if back.start >= 0 && self.session.selection.latest() != back {
            self.session.selection.reset_to(back.start, back.end);
            self.own.clear();
        }
    }

    /// 滑选 reached: it begins with [begin_swipe_select](Self::begin_swipe_select), its steps kept till then.
    pub fn reach_swipe_select(&mut self) {
        self.stop_swipes();
        self.selecting.waits = Some((self.selecting.selection.reached(), i64::MAX));
        self.selecting.lines = 0;
    }

    /// The finger `lines` down (up negative) while 滑选 waits, its finger down: kept till it begins. False where it does
    /// not wait.
    pub fn wait_lines(&mut self, lines: i32) -> bool {
        let waits = self.selecting.waits.is_some_and(|(_, till)| till == i64::MAX);
        if waits {
            self.selecting.lines += lines;
        }
        waits
    }

    /// Once it began, the lines kept while it waited, for the cursor to go now; none where it began lifted.
    pub fn waited_lines(&mut self) -> i32 {
        let s = &mut self.selecting;
        if s.waits.is_some() {
            return 0;
        }
        let lines = std::mem::take(&mut s.lines);
        if s.on { lines } else { 0 }
    }

    /// It has not begun: the app has not made what was typed just before it yet.
    pub fn swipe_waits(&mut self) -> bool {
        let now = (self.session.clock)();
        self.selecting.waits.is_some_and(|(_, till)| now <= till)
    }

    /// The cursor and the field as read; the selection the steps so far make.
    pub fn begin_swipe_select(&mut self, at: Option<i32>, sides: Sides) -> Vec<FieldEdit> {
        if !self.swipe_waits() || !self.begin_swipe(at, sides) {
            return Vec::new();
        }
        let Some((touch, till)) = self.selecting.waits.take() else { return Vec::new() };
        self.go_on();
        let range = self.session.selection.latest();
        let read = sides.before.zip(sides.after).map(|(before, after)| Context {
            before: units(before),
            selected: units(sides.selected),
            after: units(after),
        });
        let s = &mut self.selecting;
        // a selection whose text was not read: what follows it may be no more sure
        s.ends = read.as_ref().filter(|_| range.is_empty()).and_then(|r| ends_of(range.end, &r.after));
        let moved = s.selection.begin(touch, range, read.as_ref(), None);
        s.on = till == i64::MAX;
        if let Some(range) = moved {
            self.set(range);
        }
        // lifted: nothing more will end it
        if till != i64::MAX && !self.swipe_told() {
            self.unchecked(false);
        }
        self.made()
    }

    /// The finger `steps` characters right (left negative).
    pub fn swipe_select(&mut self, steps: i32) -> Vec<FieldEdit> {
        if self.selecting.waits.is_some() {
            self.selecting.selection.move_by(steps, None, false);
        }
        if !self.selecting.on {
            return Vec::new();
        }
        self.go_on();
        let (reported, settled) = (self.session.selection.current, self.settled());
        let range = self.selecting.selection.move_by(steps, Some(reported), settled);
        if let Some(untaken) = self.selecting.selection.untaken() {
            self.forget(untaken);
        }
        if let Some(range) = range {
            self.set(range);
        }
        self.made()
    }

    /// Before the cursor moves a line `down` or up: it alone, at the selection's free end (⌫'s swipe's start, which goes
    /// no lower than its end). None where no line can be moved now.
    pub fn line_from(&mut self, down: bool) -> Option<Vec<FieldEdit>> {
        if self.selects {
            let CursorRange { start, end } = self.session.selection.latest();
            if self.began.is_none() || down && start >= end {
                return None;
            }
            self.go_on();
            self.own.clear();
            self.session.select(start, start);
            return Some(self.made());
        }
        if !self.selecting.on || !self.selecting.selection.lineable(down) {
            return None;
        }
        self.go_on();
        let head = self.selecting.selection.head_at();
        self.set(CursorRange::new(head, head));
        Some(self.made())
    }

    /// The cursor moved from there to `at`, the field read around it: selected up to it.
    pub fn line_to(&mut self, at: Option<i32>, sides: Sides) -> Vec<FieldEdit> {
        if self.selects {
            return self.back_line_to(at);
        }
        if !self.selecting.on {
            return Vec::new();
        }
        self.go_on();
        let s = &mut self.selecting;
        let anchor = s.selection.anchor_at();
        if let Some(at) = at.filter(|&at| at >= 0 && at != s.selection.head_at()) {
            self.session.selection.predict(at, at);
            self.began = Some(Began::new(CursorRange::new(at, at), sides, true));
            let range = CursorRange::new(anchor.min(at), anchor.max(at));
            let read = sides.before.zip(sides.after).and_then(|(before, after)| {
                let (mut before, mut after) = (units(before), units(after));
                s.ends = s.ends.or_else(|| ends_of(at, &after));
                let over = (range.end - range.start) as usize;
                let selected = if at < anchor {
                    let rest = after.split_off(over.min(after.len()));
                    std::mem::replace(&mut after, rest)
                } else {
                    before.split_off(before.len().checked_sub(over)?)
                };
                Some(Context { before, selected, after })
            });
            s.selection.line_sent();
            s.selection.line_landed(range, || Some((read, None)));
        }
        let head = self.selecting.selection.head_at();
        self.set(CursorRange::new(anchor.min(head), anchor.max(head)));
        self.made()
    }

    // ⌫'s selection from `at` to where it began, never past that, nor past what was read as it began (it deletes by that)
    fn back_line_to(&mut self, at: Option<i32>) -> Vec<FieldEdit> {
        let Some(began) = &self.began else { return Vec::new() };
        let end = began.range.end;
        let start = self.session.selection.latest().start;
        let read_from = began.text.as_ref().map_or(began.to, |t| {
            let base = began.to - t.len() as i32;
            // a read cut inside a pair begins with its second half, as in stepped
            let half = base > 0 && t.first().is_some_and(|&u| u == 0xFFFD || (0xDC00..0xE000).contains(&u));
            base + i32::from(half)
        });
        let moved = at.filter(|&at| at >= 0);
        let at = moved.map_or(start, |at| at.clamp(read_from.min(start), end));
        self.go_on();
        if let Some(moved) = moved {
            self.session.selection.predict(moved, moved);
        }
        self.own.clear();
        self.session.select(at, end);
        self.made()
    }

    /// The finger lifted, the field `read` then.
    pub fn end_swipe_select(&mut self, read: Read) {
        self.refused = false;
        let now = (self.session.clock)();
        if let Some((_, till)) = &mut self.selecting.waits {
            *till = now + BEGIN_WAIT_MS;
            self.selecting.selection.end(None, false);
        } else if self.over(SwipeSelection::end) {
            self.unchecked(false);
            self.checked(read);
        }
    }

    /// Another key acted, or the field or its cursor is another: whether a selection was being made.
    fn stop_swipe_select(&mut self) -> bool {
        if self.selecting.waits.take().is_some() {
            self.selecting.selection.cancel(None, false);
        }
        self.over(SwipeSelection::cancel)
    }

    fn over(&mut self, how: fn(&mut SwipeSelection, Option<CursorRange>, bool) -> Option<CursorRange>) -> bool {
        let on = std::mem::take(&mut self.selecting.on);
        if on {
            let (reported, settled) = (self.session.selection.current, self.settled());
            if let Some(untaken) = how(&mut self.selecting.selection, Some(reported), settled) {
                self.forget(untaken);
            }
        }
        on
    }

    // Android's forgetSelection: past the field's end it told nothing
    fn forget(&mut self, range: CursorRange) {
        let s = &mut self.session.selection;
        let reported = s.current;
        if s.latest() == range && reported != range {
            s.reset_to(reported.start, reported.end);
        }
    }

    // not past the end where that is known: a field cuts such a range short and tells nothing of it
    fn set(&mut self, range: CursorRange) {
        let end = self.selecting.ends.map_or(range.end, |ends| range.end.min(ends));
        let range = CursorRange::new(range.start.min(end), end);
        if self.session.selection.latest() != range {
            self.own.clear();
            self.session.select(range.start, range.end);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "a😀b\ncd";

    // a field of [TEXT] that tells every edit: (its selection, the edits made)
    struct Field {
        e: Editing,
        at: (i32, i32),
    }

    fn sides(at: i32) -> (String, String) {
        let t = units(TEXT);
        let (before, after) = t.split_at(at as usize);
        (String::from_utf16_lossy(before), String::from_utf16_lossy(after))
    }

    impl Field {
        fn new(at: i32) -> Self {
            let mut e = Editing::default();
            e.place(at);
            let (before, after) = sides(at);
            e.reach_swipe_select();
            e.begin_swipe_select(Some(at), Sides { before: Some(&before), selected: "", after: Some(&after) });
            Field { e, at: (at, at) }
        }

        fn make(&mut self, edits: Vec<FieldEdit>) -> (i32, i32) {
            for edit in edits {
                assert_eq!(edit.kind, "select");
                assert!(edit.to <= 7, "past the end: {edit:?}");
                self.at = (edit.count, edit.to);
                assert!(!self.e.moved(edit.count, edit.to));
            }
            self.at
        }

        fn step(&mut self, steps: i32) -> (i32, i32) {
            let edits = self.e.swipe_select(steps);
            self.make(edits)
        }

        fn line(&mut self, to: i32) -> (i32, i32) {
            let edits = self.e.line_from(false).unwrap();
            let from = self.make(edits);
            assert_eq!(from.0, from.1);
            let (before, after) = sides(to);
            let edits = self.e.line_to(Some(to), Sides { before: Some(&before), selected: "", after: Some(&after) });
            if to != from.0 {
                assert!(!self.e.moved(to, to), "the line is the keyboard's own");
            }
            self.make(edits)
        }
    }

    // @Uat("KB-395")
    #[test]
    fn backspaces_swipe_goes_up_and_down_lines_never_past_where_it_began() {
        let mut e = Editing::default();
        e.place(5);
        let (before, after) = sides(5);
        e.begin_select(Some(5), Sides { before: Some(&before), selected: "", after: Some(&after) });
        let mut f = Field { e, at: (5, 5) };
        let line = |f: &mut Field, down: bool, to: i32| {
            let edits = f.e.line_from(down)?;
            let from = f.make(edits);
            assert_eq!(from.0, from.1);
            let (before, after) = sides(to);
            let edits = f.e.line_to(Some(to), Sides { before: Some(&before), selected: "", after: Some(&after) });
            assert!(!f.e.moved(to, to), "the line is the keyboard's own");
            Some(f.make(edits))
        };
        assert_eq!(line(&mut f, true, 7), None, "nothing selected: no lower than the cursor");
        let edits = f.e.select(-1);
        assert_eq!(f.make(edits), (4, 5));
        assert_eq!(line(&mut f, false, 1), Some((1, 5)));
        let edits = f.e.select(-1);
        assert_eq!(f.make(edits), (0, 5));
        // down lands past the cursor: what follows it is never selected
        assert_eq!(line(&mut f, true, 6), Some((5, 5)));
        assert_eq!(line(&mut f, true, 7), None);
        let edits = f.e.select(-2);
        assert_eq!(f.make(edits), (3, 5));
        let edits = f.e.delete_selected(Read { before: Some("a😀"), cursor: Some(5) });
        assert_eq!(edits.iter().map(|e| &e.kind[..]).collect::<Vec<_>>(), ["delete"]);
    }

    #[test]
    fn backspaces_line_stops_where_the_read_began_not_inside_a_pair() {
        let mut e = Editing::default();
        e.place(10);
        // the read of a long text cut inside a pair: its second half read as U+FFFD
        e.begin_select(Some(10), Sides { before: Some("\u{FFFD}b\nc"), selected: "", after: Some("") });
        e.select(-1);
        e.line_from(false).unwrap();
        e.line_to(Some(3), Sides::default());
        assert_eq!(e.selected(), Some((7, 10)));
    }

    #[test]
    fn an_emoji_is_selected_whole_and_the_anchor_stays() {
        let mut f = Field::new(3);
        assert_eq!(f.step(-1), (1, 3));
        assert_eq!(f.step(-5), (0, 3));
        assert_eq!(f.step(3), (3, 4));
    }

    #[test]
    fn it_stops_at_the_fields_end_and_comes_back_at_once() {
        let mut f = Field::new(5);
        assert_eq!(f.step(4), (5, 7));
        assert_eq!(f.step(2), (5, 7));
        f.e.end_swipe_select(Read::default());
        assert_eq!(f.step(-1), (5, 7), "lifted");
        let deleted = f.e.backspace(None);
        assert_eq!((&deleted[0].kind[..], deleted.len()), ("delete", 1));
    }

    #[test]
    fn a_line_moves_the_free_end() {
        let mut f = Field::new(6);
        assert_eq!(f.line(1), (1, 6));
        assert_eq!(f.step(1), (3, 6));
        assert_eq!(f.line(3), (3, 6), "no line to go to");
        assert_eq!(f.line(7), (6, 7));
    }

    #[test]
    fn it_goes_on_from_a_selection_read_by_moving_the_cursor() {
        let mut e = Editing::default();
        e.place(1);
        e.moved(1, 4);
        e.reach_swipe_select();
        e.begin_swipe_select(Some(4), Sides { before: Some("a"), selected: "😀b", after: Some("\ncd") });
        assert!(!e.moved(4, 4) && !e.moved(1, 4));
        let mut f = Field { e, at: (1, 4) };
        assert_eq!(f.step(1), (3, 4));
    }

    #[test]
    fn another_key_or_a_tap_ends_it() {
        let mut f = Field::new(3);
        f.step(-1);
        f.e.write("x");
        assert!(f.e.swipe_select(-1).is_empty() && f.e.line_from(false).is_none());
        let mut f = Field::new(3);
        assert!(f.e.moved(6, 6));
        assert!(f.e.swipe_select(-1).is_empty());
    }

    // a page of `text` that makes selections or not, and tells none
    struct Quiet {
        e: Editing,
        text: String,
        at: (i32, i32),
        takes: bool,
    }

    impl Quiet {
        fn new(text: &str, (start, end): (i32, i32), takes: bool) -> Self {
            let mut e = Editing::default();
            e.moved(start, end);
            e.place(end);
            Quiet { e, text: text.into(), at: (start, end), takes }
        }

        fn cut(&self, from: i32, to: i32) -> String {
            String::from_utf16(&units(&self.text)[from as usize..to as usize]).unwrap()
        }

        fn sides(&self) -> (String, String, String) {
            let (start, end) = self.at;
            (self.cut(0, start), self.cut(start, end), self.cut(end, units(&self.text).len() as i32))
        }

        fn backspace_swipe(&mut self) {
            let (before, selected, after) = self.sides();
            self.e.begin_select(
                Some(self.at.1),
                Sides { before: Some(&before), selected: &selected, after: Some(&after) },
            );
        }

        fn swipe_select(&mut self) {
            let (before, selected, after) = self.sides();
            self.e.reach_swipe_select();
            let sides = Sides { before: Some(&before), selected: &selected, after: Some(&after) };
            assert!(self.e.begin_swipe_select(Some(self.at.1), sides).is_empty());
        }

        fn make(&mut self, edits: Vec<FieldEdit>) {
            for edit in edits {
                match &edit.kind[..] {
                    "select" if self.takes => self.at = (edit.count, edit.to),
                    "select" => {}
                    "delete" => {
                        let (mut start, end) = self.at;
                        if start == end {
                            start -= edit.count;
                        }
                        self.text = self.cut(0, start) + &self.cut(end, units(&self.text).len() as i32);
                        self.at = (start, start);
                    }
                    _ => panic!("{edit:?}"),
                }
            }
        }

        fn lift(&mut self, backspace: bool) {
            let before = self.cut(0, self.at.0);
            let read = Read { before: Some(&before), cursor: Some(self.at.1) };
            if backspace {
                let edits = self.e.delete_selected(read);
                self.make(edits);
            } else {
                self.e.end_swipe_select(read);
            }
        }
    }

    #[test]
    fn backspaces_swipe_goes_on_from_a_selection_by_whole_characters() {
        let mut f = Quiet::new("a😀b", (3, 4), true);
        f.backspace_swipe();
        assert!(!f.e.moved(4, 4) && !f.e.moved(3, 4), "reading it moved the cursor");
        let edits = f.e.select(-1);
        f.make(edits);
        assert_eq!(f.at, (1, 4));
        f.lift(true);
        assert_eq!(f.text, "a");
        f.e.moved(1, 1);
        let back = f.e.restore(Sides { before: Some("a"), selected: "", after: Some("") }, false);
        assert_eq!(back.edits[0].text, "😀b");
    }

    #[test]
    fn a_selection_not_read_is_one_character_and_not_kept() {
        let mut f = Quiet::new("a😀b😀", (3, 6), true);
        f.e.begin_select(Some(6), Sides { before: Some("a😀"), selected: "", after: Some("") });
        let mut at = |steps| (f.e.select(steps).last().map(|e| e.count), f.e.selected());
        assert_eq!(at(-1), (Some(1), Some((1, 6))));
        assert_eq!(at(1), (Some(3), Some((3, 6))));
        assert_eq!(at(1), (Some(6), None));
        assert_eq!(at(-2), (Some(1), Some((1, 6))));
        f.at = (1, 6);
        f.lift(true);
        assert_eq!(f.text, "a");
        f.e.moved(1, 1);
        assert!(f.e.restore(Sides { before: Some("a"), selected: "", after: Some("") }, false).nothing);
    }

    #[test]
    fn a_page_that_takes_no_selection_loses_nothing() {
        for text in ["今天你好", "哈哈哈哈"] {
            let mut f = Quiet::new(text, (4, 4), false);
            f.backspace_swipe();
            let edits = f.e.select(-1);
            f.make(edits);
            f.lift(true);
            assert_eq!((&f.text[..], f.e.refused(), f.e.selected()), (text, true, None));
            // one that does and has not told yet
            let mut f = Quiet::new(text, (4, 4), true);
            f.backspace_swipe();
            let edits = f.e.select(-1);
            f.make(edits);
            f.lift(true);
            assert_eq!((f.text.chars().count(), f.e.refused()), (3, false));
        }
    }

    #[test]
    fn swipe_selection_not_taken_is_not_thought_there() {
        for (steps, takes) in [(-2, true), (1, true), (-2, false), (1, false)] {
            let mut f = Quiet::new("今天你好", (2, 2), takes);
            f.swipe_select();
            let edits = f.e.swipe_select(steps);
            f.make(edits);
            f.lift(false);
            assert_eq!((f.e.selected().is_some(), f.e.refused()), (takes, !takes), "{steps}");
        }
        // an app only slow: its selection, told after
        let mut f = Quiet::new("今天你好", (2, 2), false);
        f.swipe_select();
        f.e.swipe_select(-1);
        f.lift(false);
        assert!(f.e.moved(1, 2));
        assert_eq!(f.e.selected(), Some((1, 2)));
    }

    #[test]
    fn swipe_selection_waits_for_what_was_typed_before_it() {
        let begin = |e: &mut Editing, at, before| {
            e.begin_swipe_select(Some(at), Sides { before: Some(before), selected: "", after: Some("") })
        };
        for lifted in [false, true] {
            let now = std::rc::Rc::new(std::cell::Cell::new(10_000));
            let mut e = Editing::with_clock(now.clone());
            e.moved(2, 2);
            e.place(2);
            e.write("你好");
            e.reach_swipe_select();
            assert!(begin(&mut e, 2, "今天").is_empty());
            assert!(e.swipe_select(-1).is_empty() && e.swipe_waits());
            if lifted {
                e.end_swipe_select(Read::default());
            }
            now.set(now.get() + 150);
            assert!(!e.moved(4, 4) && e.swipe_waits());
            let edits = begin(&mut e, 4, "今天你好");
            assert_eq!((edits[0].count, edits[0].to), (3, 4));
            assert_eq!(e.swipe_select(-1).is_empty(), lifted);
        }
        // not for good, nor past another key
        let now = std::rc::Rc::new(std::cell::Cell::new(10_000));
        let mut e = Editing::with_clock(now.clone());
        e.reach_swipe_select();
        e.end_swipe_select(Read::default());
        now.set(now.get() + 201);
        assert!(!e.swipe_waits());
        e.reach_swipe_select();
        e.write("x");
        assert!(!e.swipe_waits());
    }

    #[test]
    fn lines_gone_while_it_waits_go_once_it_begins() {
        for lifted in [false, true] {
            let now = std::rc::Rc::new(std::cell::Cell::new(10_000));
            let mut e = Editing::with_clock(now.clone());
            e.moved(2, 2);
            e.place(2);
            e.write("你好");
            e.reach_swipe_select();
            let sides = |before| Sides { before: Some(before), selected: "", after: Some("") };
            assert!(e.begin_swipe_select(Some(2), sides("今天")).is_empty());
            assert!(e.wait_lines(-1) && e.wait_lines(-1) && e.waited_lines() == 0);
            if lifted {
                e.end_swipe_select(Read::default());
                assert!(!e.wait_lines(-1));
            }
            assert!(!e.moved(4, 4));
            e.begin_swipe_select(Some(4), sides("今天你好"));
            assert_eq!(e.waited_lines(), if lifted { 0 } else { -2 });
            assert_eq!((e.waited_lines(), e.wait_lines(1)), (0, false));
        }
    }

    #[test]
    fn backspaces_swipe_ends_as_anything_else_changes_the_field() {
        let others: [fn(&mut Editing); 4] =
            [|e| _ = e.write("，"), |e| _ = e.moved(1, 1), |e| e.sliding(-1), |e| _ = e.enter(Some(4))];
        for other in others {
            let mut f = Quiet::new("今天我们", (4, 4), true);
            f.backspace_swipe();
            f.e.select(-2);
            f.e.moved(2, 4);
            other(&mut f.e);
            assert!(f.e.select(-1).is_empty() && f.e.delete_selected(Read::default()).is_empty());
            assert!(!f.e.refused());
        }
    }

    #[test]
    fn backspaces_swipe_takes_characters_whole() {
        let starts = |before: Option<&str>, end: i32, steps: &[i32]| -> Vec<i32> {
            let began = Began::new(CursorRange::new(end, end), Sides { before, ..<_>::default() }, true);
            let next = |at: &mut i32, &n: &i32| {
                *at = began.stepped(*at, n);
                Some(*at)
            };
            steps.iter().scan(end, next).collect()
        };
        assert_eq!(starts(Some("a😀b"), 4, &[-1, -1, -1, -1]), [3, 1, 0, 0]);
        assert_eq!(
            starts(Some("a😀b"), 4, &[-2, 1, 5]),
            [1, 3, 4],
            "flicked back past where it began: nothing selected"
        );
        // of a long text only its end is read: no further, which might be half a character
        assert_eq!(starts(Some("b"), 10, &[-3]), [9]);
        assert_eq!(starts(None, 10, &[-3, 2]), [7, 9]);
        assert_eq!(starts(Some("\u{FFFD}b"), 10, &[-3]), [9], "a pair's second half");
    }

    // the next three: a page that takes no selection; whatever ended the swipe, ⌫ then deletes the one character there
    fn one_deleted(f: &mut Quiet) {
        let edits = f.e.backspace(None);
        f.make(edits);
        assert_eq!((&f.text[..], f.e.reckoned(), f.e.selected()), ("今天你", 3, None));
    }

    #[test]
    fn a_selection_begun_after_the_lift_is_not_thought_there_till_told() {
        for takes in [false, true] {
            let now = std::rc::Rc::new(std::cell::Cell::new(10_000));
            let mut e = Editing::with_clock(now.clone());
            e.moved(2, 2);
            e.place(2);
            e.write("你好");
            e.reach_swipe_select();
            let begin = |e: &mut Editing, at, before| {
                e.begin_swipe_select(Some(at), Sides { before: Some(before), selected: "", after: Some("") })
            };
            assert!(begin(&mut e, 2, "今天").is_empty());
            e.swipe_select(-1);
            e.end_swipe_select(Read::default());
            now.set(now.get() + 150);
            assert!(!e.moved(4, 4));
            let edits = begin(&mut e, 4, "今天你好");
            assert_eq!((edits[0].count, edits[0].to), (3, 4));
            assert_eq!(e.swipe_unchecked(), BEGIN_WAIT_MS as i32);
            let mut f = Quiet { e, text: "今天你好".into(), at: (if takes { 3 } else { 4 }, 4), takes };
            if takes {
                assert!(!f.e.moved(3, 4));
                assert!(f.e.check_swipe(Read::default()).is_empty());
                assert_eq!((f.e.selected(), f.e.refused(), f.e.swipe_unchecked()), (Some((3, 4)), false, -1));
                continue;
            }
            now.set(now.get() + BEGIN_WAIT_MS);
            assert!(f.e.check_swipe(Read { before: Some("今天你好"), cursor: Some(4) }).is_empty());
            assert_eq!((f.e.selected(), f.e.refused(), f.e.swipe_unchecked()), (None, true, -1));
            one_deleted(&mut f);
        }
    }

    #[test]
    fn swipe_selection_not_told_is_not_there_once_another_key_acts() {
        let mut f = Quiet::new("今天你好", (4, 4), false);
        f.swipe_select();
        let edits = f.e.swipe_select(-2);
        f.make(edits);
        assert_eq!(f.e.selected(), Some((2, 4)));
        one_deleted(&mut f);
    }

    #[test]
    fn backspaces_swipe_cancelled_leaves_no_selection() {
        let mut f = Quiet::new("今天你好", (4, 4), false);
        f.backspace_swipe();
        let edits = f.e.select(-2);
        f.make(edits);
        // the system took the touch: no lift
        one_deleted(&mut f);
    }

    #[test]
    fn backspaces_swipe_back_where_it_began_deletes_no_selection_not_told() {
        let mut f = Quiet::new("今天你好", (4, 4), false);
        // the keyboard's own, the page ignoring it
        f.e.session.select(2, 4);
        f.e.made();
        f.backspace_swipe();
        for steps in [-1, 1] {
            let edits = f.e.select(steps);
            f.make(edits);
        }
        f.lift(true);
        assert_eq!(f.text, "今天你好");
    }

    #[test]
    fn a_password_fields_swipe_waits_for_its_selection_told() {
        // ⌫'s: told in time, it deletes
        let now = std::rc::Rc::new(std::cell::Cell::new(10_000));
        let field = |takes| {
            let mut e = Editing::with_clock(now.clone());
            e.moved(8, 8);
            e.place(8);
            Quiet { e, text: "abcd1234".into(), at: (8, 8), takes }
        };
        let password = Read { before: None, cursor: Some(8) };
        let mut f = field(true);
        f.e.begin_select(Some(8), Sides::default());
        let edits = f.e.select(-3);
        f.make(edits);
        assert!(f.e.delete_selected(password).is_empty());
        assert_eq!((f.e.refused(), f.e.swipe_unchecked()), (false, BEGIN_WAIT_MS as i32));
        now.set(now.get() + 50);
        assert!(!f.e.moved(5, 8));
        let edits = f.e.check_swipe(Read::default());
        f.make(edits);
        assert_eq!((&f.text[..], f.e.refused()), ("abcd1", false));
        // not told: nothing goes
        let mut f = field(false);
        f.e.begin_select(Some(8), Sides::default());
        let edits = f.e.select(-3);
        f.make(edits);
        assert!(f.e.delete_selected(password).is_empty());
        assert!(f.e.check_swipe(password).is_empty() && !f.e.refused(), "not yet");
        now.set(now.get() + BEGIN_WAIT_MS);
        assert!(f.e.check_swipe(password).is_empty());
        assert_eq!((&f.text[..], f.e.refused(), f.e.selected()), ("abcd1234", true, None));
        // 滑选 left
        let mut f = field(true);
        f.e.reach_swipe_select();
        assert!(f.e.begin_swipe_select(Some(8), Sides::default()).is_empty());
        let edits = f.e.swipe_select(-2);
        f.make(edits);
        f.e.end_swipe_select(password);
        assert_eq!((f.e.refused(), f.e.swipe_unchecked()), (false, BEGIN_WAIT_MS as i32));
        assert!(!f.e.moved(6, 8));
        assert!(f.e.check_swipe(Read::default()).is_empty());
        assert_eq!((f.e.selected(), f.e.refused(), f.e.swipe_unchecked()), (Some((6, 8)), false, -1));
    }
}
