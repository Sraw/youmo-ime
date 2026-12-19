// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 滑选 (ime-core's `SwipeSelection`): a swipe that reached the shortcut then moved sideways, the free end (the head) a
//! character a step, the anchor where the cursor was. Steps moved before [SwipeSelection::begin] (the host commits what
//! is typed first) are kept. A character is a grapheme of the text read around the selection, else a UTF-16 unit. To the
//! right, where the field may end unseen, a step past what is known is a probe tried alone until the editor reports it
//! taken (an editor ignores a selection past its end); one given up is handed back ([SwipeSelection::untaken]). Up and
//! down the editor moves the free end a line itself ([SwipeSelection::line_sent], [SwipeSelection::line_landed]).
//! Backspace's swipe is one too ([SwipeSelection::reached_back]): its free end never past the anchor, the cursor it began
//! at, as it deletes only what lies before.

use crate::context::Context;
use crate::cursor::CursorRange;
use crate::pieces::cluster_bounds;
use crate::posted::NEVER;

// at most, for the editor to report the free end: one that ignores the lines never does
pub const LINES_WAIT_MS: i64 = 300;

/// Units each side of the selection.
pub const READ: i32 = 500;

// the selection a touch left: one beginning on it goes on from there
#[derive(Clone, Copy, Debug)]
struct Left {
    range: CursorRange,
    anchor: i32,
    // a probe the touch gave up unconfirmed: the editor may yet report it taken
    probe: Option<i32>,
}

#[derive(Clone, Debug)]
struct Text {
    base: i32,
    len: i32,
    /// Where its characters start, and its end.
    bounds: Vec<usize>,
}

impl Text {
    /// `at` a place in the field.
    fn index(&self, at: i32) -> Option<usize> {
        let i = at - self.base;
        (0..=self.len).contains(&i).then_some(i as usize)
    }
}

#[derive(Clone, Debug)]
pub struct SwipeSelection {
    touch: i32,
    live: bool,
    begun: bool,
    pending: i32,
    lines_out: i32,
    lining_steps: i32,
    // lines given up on unreported that the editor may yet report, late
    lines_late: i32,
    anchor: i32,
    head: i32,
    text: Option<Text>,
    // the field known to reach this far: the selection as it began, what was read, a probe the editor took
    sure: i32,
    // a head past `sure` not yet reported
    probe: Option<i32>,
    queued: i32,
    untaken: Option<CursorRange>,
    left: Left,
    lines_wake_at: i64,
    lines_touch_ended: bool,
    back: bool,
    // a line landed past a back swipe's anchor, the editor's selection running the other way till set again
    over: bool,
}

impl Default for SwipeSelection {
    fn default() -> Self {
        Self {
            touch: 0,
            live: false,
            begun: false,
            pending: 0,
            lines_out: 0,
            lining_steps: 0,
            lines_late: 0,
            anchor: 0,
            head: 0,
            text: None,
            sure: 0,
            probe: None,
            queued: 0,
            untaken: None,
            // an unknown selection (-1) goes on from it, as any other a touch left
            left: Left { range: CursorRange { start: -1, end: -1 }, anchor: 0, probe: None },
            lines_wake_at: NEVER,
            lines_touch_ended: false,
            back: false,
            over: false,
        }
    }
}

impl SwipeSelection {
    /// Set, never reported: no longer to be predicted.
    pub fn untaken(&self) -> Option<CursorRange> {
        self.untaken
    }

    /// Its number, for [SwipeSelection::begin]; steps from here on wait for it.
    pub fn reached(&mut self) -> i32 {
        self.touch += 1;
        self.live = true;
        self.begun = false;
        self.pending = 0;
        self.lines_out = 0;
        self.lining_steps = 0;
        self.lines_late = 0;
        self.back = false;
        self.over = false;
        self.touch
    }

    /// [SwipeSelection::reached] by backspace's swipe: anchored at the selection's end whatever the last touch left.
    pub fn reached_back(&mut self) -> i32 {
        let touch = self.reached();
        self.back = true;
        touch
    }

    /// Steps before [SwipeSelection::begin] still count; a probe the editor has not reported taken is given back, so the
    /// caller stops predicting it.
    pub fn end(&mut self, reported: Option<CursorRange>, settled: bool) -> Option<CursorRange> {
        self.live = false;
        self.give_back(reported, settled)
    }

    /// Another key acted (a second finger) or the field changed.
    pub fn cancel(&mut self, reported: Option<CursorRange>, settled: bool) -> Option<CursorRange> {
        self.live = false;
        self.pending = 0;
        if !self.begun {
            self.touch += 1;
        }
        self.give_back(reported, settled)
    }

    fn give_back(&mut self, reported: Option<CursorRange>, settled: bool) -> Option<CursorRange> {
        self.queued = 0;
        self.untaken = None;
        let probe = self.probe.filter(|_| self.begun)?;
        if settled && ends_at(reported, probe) {
            self.sure = probe;
            self.probe = None;
            self.leave();
            return None;
        }
        let range = self.give_up(probe);
        self.leave().probe = Some(probe);
        Some(range)
    }

    fn leave(&mut self) -> &mut Left {
        self.left = Left { range: between(self.anchor, self.head), anchor: self.anchor, probe: None };
        &mut self.left
    }

    fn give_up(&mut self, probe: i32) -> CursorRange {
        self.head = self.sure;
        self.probe = None;
        between(self.anchor, probe)
    }

    /// The anchor at the selection's end, the start the free end, unless it is the one the last touch left. None when no
    /// steps moved meanwhile, or `touch` is no longer the one going on. `at`: the editor's cursor as `read`, where told.
    pub fn begin(
        &mut self,
        touch: i32,
        selection: CursorRange,
        read: Option<&Context>,
        at: Option<i32>,
    ) -> Option<CursorRange> {
        if touch != self.touch || self.begun {
            return None;
        }
        self.begun = true;
        let range = between(selection.start, selection.end);
        let CursorRange { start, end } = range;
        (self.anchor, self.head) = match self.left {
            _ if self.back => (end, start),
            left if left.range == range => (left.anchor, if left.anchor == start { end } else { start }),
            // the probe given up taken after all, its report late
            Left { anchor, probe: Some(probe), .. } if between(anchor, probe) == range => (anchor, probe),
            _ => (end, start),
        };
        // a touch that moves nothing leaves the selection as it found it, for the next to go on from
        self.left = Left { range, anchor: self.anchor, probe: None };
        self.probe = None;
        self.queued = 0;
        self.sure = end;
        self.read_at(range, read, at);
        let steps = std::mem::take(&mut self.pending);
        if steps != 0 { self.step(steps, self.live) } else { None }
    }

    // the editor's selection must be where the read says, or a lagging cursor would split a character
    fn read_at(&mut self, CursorRange { start, end }: CursorRange, read: Option<&Context>, at: Option<i32>) {
        let read = read.filter(|r| {
            r.selected.len() as i32 == end - start && r.before.len() as i32 <= start && at.is_none_or(|at| at == start)
        });
        self.text = read.map(|r| {
            let text = [&r.before[..], &r.selected, &r.after].concat();
            Text { base: start - r.before.len() as i32, len: text.len() as i32, bounds: cluster_bounds(&text) }
        });
        self.sure = self.sure.max(self.text.as_ref().map_or(end, |t| t.base + t.len));
    }

    pub fn anchor_at(&self) -> i32 {
        self.anchor
    }

    pub fn head_at(&self) -> i32 {
        self.head
    }

    /// A line may be sent now, `down` or up: a back swipe's free end at its anchor goes no lower.
    pub fn lineable(&self, down: bool) -> bool {
        self.live && self.begun && self.probe.is_none() && !(self.back && down && self.head >= self.anchor)
    }

    /// What the editor reports now is a line landing.
    pub fn lining(&self) -> bool {
        self.lines_out > 0
    }

    pub fn awaiting_lines(&self) -> bool {
        self.lines_out > 0 || self.lines_late > 0
    }

    pub fn line_sent(&mut self) {
        self.lines_out += 1;
    }

    // the free end as `reported` has it; None where the anchor moved
    fn moved_to(&self, reported: CursorRange) -> Option<i32> {
        match self.anchor {
            a if a == reported.start => Some(reported.end),
            a if a == reported.end => Some(reported.start),
            _ => None,
        }
    }

    fn past_read(&self, at: i32) -> bool {
        self.text.as_ref().and_then(|t| t.index(at)).is_none()
    }

    /// Whether [SwipeSelection::line_landed] is to read the field.
    pub fn line_reads(&self, reported: CursorRange) -> bool {
        self.awaiting_lines() && self.moved_to(reported).is_some_and(|at| at != self.head && self.past_read(at))
    }

    /// One line landed: the free end where the report has it. Once all landed, the steps moved meanwhile are applied. A
    /// report not moving the free end is no line (an editor echoing in its own order). Late reports of given-up lines are
    /// taken until [SwipeSelection::lines_forgotten]. Past what was read, the field is `read` anew, with
    /// [SwipeSelection::begin]'s `at`.
    pub fn line_landed(
        &mut self,
        reported: CursorRange,
        read: impl FnOnce() -> Option<(Option<Context>, Option<i32>)>,
    ) -> Option<CursorRange> {
        if !self.awaiting_lines() {
            return None;
        }
        let Some(moved) = self.moved_to(reported) else {
            self.lines_out = 0;
            self.lining_steps = 0;
            self.lines_late = 0;
            return None;
        };
        // the editor's down from just above it goes past: none of what follows the cursor is deleted
        let past = self.back && moved > self.anchor;
        let moved = if past { self.anchor } else { moved };
        self.over |= past;
        if moved == self.head && !past {
            return None;
        }
        let late = self.lines_out == 0;
        *(if late { &mut self.lines_late } else { &mut self.lines_out }) -= 1;
        self.head = moved;
        self.sure = self.sure.max(moved);
        if self.past_read(moved)
            && let Some((field, at)) = read()
        {
            self.read_at(between(self.anchor, moved), field.as_ref(), at);
        }
        let left = self.leave().range;
        match self.lines_out {
            _ if late => (!self.live || std::mem::take(&mut self.over)).then_some(left),
            0 => self.after_lines(),
            _ => None,
        }
    }

    /// For an editor that ignores lines: the waiting steps taken from where the end is.
    pub fn lines_unreported(&mut self) -> Option<CursorRange> {
        if self.lines_out == 0 {
            return None;
        }
        self.lines_late += std::mem::take(&mut self.lines_out);
        self.after_lines()
    }

    pub fn lines_forgotten(&mut self) {
        self.lines_late = 0;
    }

    /// Uptime ms the platform is to call [SwipeSelection::lines_timed_out] at; [NEVER] for none.
    pub fn lines_wake_at(&self) -> i64 {
        self.lines_wake_at
    }

    /// Lines out, or the touch over and late ones taken: given up [LINES_WAIT_MS] after `now_ms` with no report.
    pub fn lines_wait(&mut self, now_ms: i64, touch_ended: bool) {
        self.lines_wake_at = now_ms + LINES_WAIT_MS;
        self.lines_touch_ended = touch_ended;
    }

    pub fn lines_wait_done(&mut self) {
        self.lines_wake_at = NEVER;
    }

    /// None before [SwipeSelection::lines_wake_at]; at it, whether the touch had ended, when late reports are forgotten
    /// too and the wait is over.
    pub fn lines_timed_out(&mut self, now_ms: i64) -> Option<bool> {
        if now_ms < self.lines_wake_at {
            return None;
        }
        self.lines_wake_at = NEVER;
        Some(self.lines_touch_ended)
    }

    // a line that landed past a back swipe's anchor left the editor selecting what follows it: set again
    fn after_lines(&mut self) -> Option<CursorRange> {
        let over = std::mem::take(&mut self.over);
        let n = std::mem::take(&mut self.lining_steps);
        let moved = if n != 0 { self.step(n, self.live) } else { None };
        if self.live { moved.or(over.then_some(self.left.range)) } else { Some(self.left.range) }
    }

    /// `settled`: the editor has reported every prediction; a probe is taken only when both say so.
    pub fn move_by(&mut self, steps: i32, reported: Option<CursorRange>, settled: bool) -> Option<CursorRange> {
        self.untaken = None;
        if !self.live {
            return None;
        }
        if !self.begun {
            self.pending += steps;
            return None;
        }
        if self.lines_out > 0 {
            self.lining_steps += steps;
            return None;
        }
        let mut n = steps;
        if let Some(probe) = self.probe {
            n += std::mem::take(&mut self.queued);
            if settled && ends_at(reported, probe) {
                self.sure = probe;
                self.probe = None;
            } else if n >= 0 {
                self.queued = n;
                return None;
            } else {
                // not taken: the editor's end is where it was, the probe's step, the finger's, counted
                self.untaken = Some(self.give_up(probe));
                n += 1;
            }
        }
        self.step(n, true)
    }

    fn step(&mut self, n: i32, probing: bool) -> Option<CursorRange> {
        let mut head = self.head;
        let mut left = n.abs();
        while left > 0 && self.probe.is_none() {
            let Some(next) = self
                .next(head, n > 0)
                .filter(|&next| (probing || next <= self.sure) && !(self.back && next > self.anchor))
            else {
                break;
            };
            head = next;
            left -= 1;
            if head > self.sure {
                self.probe = Some(head);
            }
        }
        if self.probe.is_some() {
            self.queued = left;
        }
        if head == self.head {
            return None;
        }
        self.head = head;
        Some(self.leave().range)
    }

    fn next(&self, at: i32, right: bool) -> Option<i32> {
        if let Some(text) = &self.text
            && let Some(i) = text.index(at)
        {
            let mut bounds = text.bounds.iter();
            let edge = if right { bounds.find(|&&b| b > i) } else { bounds.rfind(|&&b| b < i) };
            if let Some(&edge) = edge {
                return Some(text.base + edge as i32);
            }
            // an app may give less than asked; to the right nothing says where the field ends, so a step past it is a probe
            if !right && text.base == 0 {
                return None;
            }
        }
        if right { Some(at + 1) } else { (at > 0).then(|| at - 1) }
    }
}

fn between(a: i32, b: i32) -> CursorRange {
    CursorRange::new(a.min(b), a.max(b))
}

// a probe moves the right end alone: a start there is the cursor put there by something else
fn ends_at(reported: Option<CursorRange>, at: i32) -> bool {
    reported.is_some_and(|r| r.end == at)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "ab\ncd";

    // the cursor at `at` of TEXT, nothing selected
    fn begun(back: bool, at: i32) -> SwipeSelection {
        let mut s = SwipeSelection::default();
        let touch = if back { s.reached_back() } else { s.reached() };
        let units: Vec<u16> = TEXT.encode_utf16().collect();
        let (before, after) = units.split_at(at as usize);
        let read = Context { before: before.to_vec(), selected: Vec::new(), after: after.to_vec() };
        assert_eq!(s.begin(touch, CursorRange::new(at, at), Some(&read), Some(at)), None);
        s
    }

    #[test]
    fn a_back_swipe_goes_no_further_right_than_where_it_began() {
        let mut s = begun(true, 5);
        assert_eq!(s.move_by(-2, None, true), Some(CursorRange::new(3, 5)));
        assert_eq!(s.move_by(5, None, true), Some(CursorRange::new(5, 5)));
        assert_eq!((s.move_by(1, None, true), s.untaken()), (None, None));
        // 滑选 goes on past it
        let mut s = begun(false, 3);
        assert_eq!(s.move_by(1, None, true), Some(CursorRange::new(3, 4)));
    }

    #[test]
    fn a_back_swipe_is_anchored_at_the_end_whatever_the_last_touch_left() {
        let mut s = begun(false, 1);
        assert_eq!(s.move_by(2, None, true), Some(CursorRange::new(1, 3)));
        s.end(Some(CursorRange::new(1, 3)), true);
        let touch = s.reached_back();
        assert_eq!(s.begin(touch, CursorRange::new(1, 3), None, None), None);
        assert_eq!((s.anchor_at(), s.head_at()), (3, 1));
        assert_eq!(s.move_by(1, None, true), Some(CursorRange::new(2, 3)));
    }

    #[test]
    fn a_back_swipes_lines_stay_before_the_cursor() {
        let mut s = begun(true, 5);
        assert!(s.lineable(false) && !s.lineable(true), "down from the cursor would select what follows it");
        s.line_sent();
        assert_eq!(s.line_landed(CursorRange::new(2, 5), || None), None, "the editor selected it");
        assert_eq!(s.head_at(), 2);
        assert!(s.lineable(true));
        s.line_sent();
        // down from above lands past the cursor, the editor selecting what follows it
        assert_eq!(s.line_landed(CursorRange::new(5, 6), || None), Some(CursorRange::new(5, 5)));
        assert_eq!((s.anchor_at(), s.head_at(), s.awaiting_lines()), (5, 5, false));
        // two down at once: the first past it, the second never reported (the field's end)
        let mut s = begun(true, 4);
        assert_eq!(s.move_by(-1, None, true), Some(CursorRange::new(3, 4)));
        s.line_sent();
        s.line_sent();
        assert_eq!(s.line_landed(CursorRange::new(4, 5), || None), None, "one still out");
        assert_eq!(s.lines_unreported(), Some(CursorRange::new(4, 4)));
        // 滑选's goes on past it
        let mut s = begun(false, 2);
        assert!(s.lineable(true));
        s.line_sent();
        assert_eq!(s.line_landed(CursorRange::new(2, 5), || None), None);
        assert_eq!(s.head_at(), 5);
    }
}
