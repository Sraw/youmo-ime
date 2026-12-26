//! What a document proxy does not show, found by moving the cursor: the whole field for 复制 and 剪切, all after the cursor
//! for 清除, the field's edges, a line up or down.
//!
//! What is known of the proxy, seen on the simulator (ProxySmokeUITests.testWholeField), Apple's documents saying only "the text
//! near the insertion point":
//! - Told of a move, it shows the sentence the cursor is in and a few before it, never saying that there is more.
//! - A move shows at once as a guess made in this process, which shows nothing past the text known before, and takes a
//!   move past the text for one to its end. The app does not make such a move at all. Its answer comes some 10 ms later;
//!   a web page tells the old state once more first.
//! - Moves made before the app's answer are added up to one.
//! - A web page counts characters, the others UTF-16 units.
//!
//! So one move goes at a time, what it did is read only once the app told, and a state is taken only where it is as
//! expected and not as before the move. A field's edge is known by a step past it that did nothing and one back that did:
//! a late answer looks like the first, never like the second. Whatever else comes of a move ends the walk, nothing written.

use crate::field_door::Around;
use std::cell::Cell;
use std::sync::{Arc, Mutex, PoisonError};
use unicode_segmentation::UnicodeSegmentation;

/// No walk keeps the keys pressed meanwhile longer.
const LIMIT_MS: i64 = 2000;
const LINES_LIMIT_MS: i64 = 1000;
/// The most characters 剪切 and 清除 of a walked field delete: their Backspaces go in one turn, and an app takes them one by
/// one, standing still for a millisecond or so each (specs/pitfalls.md).
const PRESSES: usize = 500;
/// Waits in vain (of FieldGestures' `next`) before the app is taken to have told all, and before it is given up.
const QUIET: u32 = 1;
const SILENT: u32 = 5;
/// A picture or the like: no text can hold it.
pub(crate) const OBJECT: char = '\u{fffc}';
/// Half of a character of two units, as Swift reads it.
pub(crate) const HALF: char = '\u{fffd}';

#[derive(uniffi::Enum, Clone, Debug, PartialEq, Eq)]
pub enum WalkStep {
    /// `adjustTextPosition` by so many, then the app's answer.
    Move {
        by: i32,
    },
    /// The app's answer, still to come.
    Wait,
    Done {
        found: WalkFound,
    },
}

/// The end of a walk.
#[derive(uniffi::Record, Clone, Debug, Default, PartialEq, Eq)]
pub struct WalkFound {
    /// What was asked for is known; else nothing is to be done to the field, the cursor back where that is known.
    pub done: bool,
    /// The whole field's text, or all after the cursor. The cursor is at its end for a deletion, else where it was.
    pub text: String,
    /// The Backspaces that take [text].
    pub presses: u32,
    /// The column a line was left at, for the next.
    pub column: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Goal {
    Whole {
        cut: bool,
    },
    After,
    Edge {
        start: bool,
    },
    Lines {
        lines: i32,
        column: Option<usize>,
        /// Past the first or last line to the text's edge, else nowhere.
        edge: bool,
    },
}

/// What a field's moves count.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stride {
    Units,
    Characters,
}

thread_local! {
    // the field's, found at the first character of several units
    static STRIDE: Cell<Option<Stride>> = const { Cell::new(None) };
}

/// Another field: how it counts is not known.
pub(crate) fn forget_stride() {
    STRIDE.set(None);
}

/// [text]'s length in a move of this field's.
pub(crate) fn stride_of(text: &str) -> i32 {
    match STRIDE.get() {
        Some(Stride::Characters) => text.graphemes(true).count() as i32,
        _ => text.encode_utf16().count() as i32,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct Seen {
    before: String,
    after: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sent {
    /// To a place in what is known.
    Cross { to: usize },
    /// One into a character of several units, `to` its other side: how far tells how the field counts.
    Sound { to: usize },
    /// One past what is known.
    Peek { right: bool },
    /// The rest of a character come into sight by half.
    Half { right: bool },
    /// One back from an edge a [Sent::Peek] did not pass.
    Prove { right: bool, to: usize },
    /// Back where the walk began, whatever comes of it.
    Home,
}

struct Walk {
    goal: Goal,
    /// The text known, the cursor's place in it and that at the start, in bytes.
    known: String,
    at: usize,
    home: usize,
    /// What of it the app told since the walk began; the rest is what the proxy showed before.
    told: Option<(usize, usize)>,
    start: bool,
    end: bool,
    sent: Option<Sent>,
    /// What was shown as that went.
    from: Seen,
    began: i64,
    /// The app's news as last counted, whether any came since the move, and the looks in vain since the last.
    news: u32,
    answered: bool,
    waits: u32,
    settled: bool,
    column: Option<usize>,
}

fn overlaps(a: &str, b: &str, ends: bool) -> bool {
    if ends { a.ends_with(b) || b.ends_with(a) } else { a.starts_with(b) || b.starts_with(a) }
}

/// Bytes of [text]'s first [n] characters, fewer where it has fewer.
fn first(text: &str, n: usize) -> usize {
    text.grapheme_indices(true).nth(n).map_or(text.len(), |(i, _)| i)
}

fn wide(character: &str) -> bool {
    character.encode_utf16().count() > 1
}

impl Walk {
    fn new(goal: Goal, seen: &Around, news: u32, now: i64) -> Self {
        Walk {
            goal,
            known: format!("{}{}", seen.before, seen.after),
            at: seen.before.len(),
            home: seen.before.len(),
            told: None,
            start: false,
            end: false,
            sent: None,
            from: Seen::default(),
            began: now,
            news,
            answered: false,
            waits: 0,
            settled: false,
            column: None,
        }
    }

    /// The next step, the proxy showing [seen] and the app having told [news] times; asked after each news and each
    /// wait in vain.
    fn next(&mut self, seen: &Around, news: u32, now: i64) -> WalkStep {
        let quiet = news == self.news;
        self.news = news;
        if quiet {
            self.waits += 1;
        } else {
            self.waits = 0;
            self.answered = true;
        }
        if !seen.selected.is_empty() {
            return self.lost();
        }
        let shown = Seen { before: seen.before.clone(), after: seen.after.clone() };
        if !self.settled {
            // what was typed just before the walk may still be told
            if self.waits < QUIET {
                return WalkStep::Wait;
            }
            *self = Walk { settled: true, ..Walk::new(self.goal, seen, news, self.began) };
            return self.go(&shown);
        }
        let Some(sent) = self.sent else { return self.lost() };
        if sent == Sent::Home {
            return if self.answered || self.waits >= SILENT { self.lost() } else { WalkStep::Wait };
        }
        if self.answered && shown != self.from {
            if let Some(step) = self.arrived(sent, &shown) {
                return if now - self.began > self.limit() { self.leave(&shown) } else { step };
            }
            if self.waits < 3 {
                return WalkStep::Wait;
            }
            // out of a page's own editor: one back is where it was
            if matches!(sent, Sent::Peek { .. }) && shown == Seen::default() {
                self.sent = Some(Sent::Home);
                let Sent::Peek { right } = sent else { return self.lost() };
                return self.move_by(if right { -1 } else { 1 }, &shown);
            }
            return self.lost();
        }
        if !self.answered {
            return if self.waits < SILENT { WalkStep::Wait } else { self.lost() };
        }
        if self.waits < QUIET {
            return WalkStep::Wait;
        }
        // told, and nothing moved
        match sent {
            Sent::Peek { right } => self.stopped(right, &shown),
            _ if self.waits < 3 => WalkStep::Wait,
            _ => self.lost(),
        }
    }

    fn limit(&self) -> i64 {
        if matches!(self.goal, Goal::Lines { .. }) { LINES_LIMIT_MS } else { LIMIT_MS }
    }

    /// [shown] is the field with the cursor at [to] of what is known. The proxy says that there is text before the cursor,
    /// a line break by itself; of what is after, a line break is left out.
    fn fits(&self, to: usize, shown: &Seen) -> bool {
        let (left, right) = self.known.split_at(to);
        (!shown.before.is_empty() || left.is_empty())
            && (!shown.after.is_empty() || right.is_empty() || right.starts_with('\n'))
            && overlaps(left, &shown.before, true)
            && overlaps(right, &shown.after, false)
            && !(self.start && shown.before.len() > left.len())
            && !(self.end && shown.after.len() > right.len())
    }

    /// The cursor is at [to], as [shown] by the app: what that adds is known.
    fn stand(&mut self, to: usize, shown: &Seen) {
        self.at = to;
        let (left, right) = (to, self.known.len() - to);
        if shown.after.len() > right {
            self.known.push_str(&shown.after[right..]);
        }
        let more = shown.before.len().saturating_sub(left);
        if more > 0 {
            self.known.insert_str(0, &shown.before[..more]);
            self.at += more;
            self.home += more;
            self.told = self.told.map(|(a, b)| (a + more, b + more));
        }
        let (a, b) = (self.at - shown.before.len(), self.at + shown.after.len());
        self.told = Some(match self.told {
            Some((c, d)) if a <= d && c <= b => (a.min(c), b.max(d)),
            _ => (a, b),
        });
    }

    /// [sent] did as [shown]: what next; None where this is none of what it may have done.
    fn arrived(&mut self, sent: Sent, shown: &Seen) -> Option<WalkStep> {
        match sent {
            Sent::Cross { to } if self.fits(to, shown) => self.stand(to, shown),
            Sent::Prove { right, to } if self.fits(to, shown) => {
                self.stand(to, shown);
                *(if right { &mut self.end } else { &mut self.start }) = true;
            }
            Sent::Sound { to } => {
                if self.fits(to, shown) {
                    STRIDE.set(Some(Stride::Characters));
                    self.stand(to, shown);
                } else if self.inside(to, shown) {
                    STRIDE.set(Some(Stride::Units));
                    let right = to > self.at;
                    let over = if right { &self.known[self.at..to] } else { &self.known[to..self.at] };
                    let rest = over.encode_utf16().count() as i32 - 1;
                    self.sent = Some(Sent::Cross { to });
                    return Some(self.move_by(if right { rest } else { -rest }, shown));
                } else {
                    return None;
                }
            }
            Sent::Peek { right } | Sent::Half { right } => {
                let new = if right { &shown.before } else { &shown.after };
                let mut each = new.chars();
                let c = if right { each.next_back()? } else { each.next()? };
                if c == HALF {
                    // the proxy cut it: once more shows all of it
                    if !matches!(sent, Sent::Peek { .. }) {
                        return None;
                    }
                    STRIDE.set(Some(Stride::Units));
                    self.sent = Some(Sent::Half { right });
                    return Some(self.move_by(if right { 1 } else { -1 }, shown));
                }
                let (known, at) = (self.known.clone(), self.at);
                // the character passed: whole on a page, else as far as one unit goes
                let passed =
                    if right { new.graphemes(true).next_back()? } else { new.graphemes(true).next()? }.to_string();
                let joined = [passed, c.to_string()].into_iter().find(|p| {
                    let to = if right {
                        self.known.push_str(p);
                        self.known.len()
                    } else {
                        self.known.insert_str(0, p);
                        0
                    };
                    // a character alone may be any other place's
                    let joins = at == 0 && right || !right && at == known.len() || p == "\n" || new.len() > p.len();
                    let fits = joins && self.fits(to, shown);
                    if !fits {
                        self.known.clone_from(&known);
                    }
                    fits
                });
                let p = joined?.len();
                if right {
                    self.stand(at + p, shown);
                } else {
                    self.home += p;
                    self.told = self.told.map(|(a, b)| (a + p, b + p));
                    self.stand(0, shown);
                }
            }
            _ => return None,
        }
        self.sent = None;
        Some(self.go(shown))
    }

    /// One unit into the character between here and [to], as [shown].
    fn inside(&self, to: usize, shown: &Seen) -> bool {
        let units: Vec<u16> = self.known.encode_utf16().collect();
        let at = self.known[..self.at].encode_utf16().count();
        let in_it = if to > self.at { at + 1 } else { at - 1 };
        let (left, right) = (String::from_utf16_lossy(&units[..in_it]), String::from_utf16_lossy(&units[in_it..]));
        !shown.before.is_empty()
            && !shown.after.is_empty()
            && overlaps(&left, &shown.before, true)
            && overlaps(&right, &shown.after, false)
    }

    /// The step past what is known did nothing: an edge, if one the other way does something.
    fn stopped(&mut self, right: bool, shown: &Seen) -> WalkStep {
        if matches!(self.goal, Goal::Edge { .. }) {
            return self.found(String::new());
        }
        let to = if right {
            self.known[..self.at].grapheme_indices(true).next_back().map(|(i, _)| i)
        } else {
            self.known[self.at..].graphemes(true).next().map(|g| self.at + g.len())
        };
        let Some(to) = to else { return self.leave(shown) };
        let over = if right { &self.known[to..self.at] } else { &self.known[self.at..to] };
        // it cannot be told how the field counts by a character at its edge: by units, else as a page
        if wide(over) && STRIDE.get().is_none() {
            return self.sound(to, shown);
        }
        let by = stride_of(over);
        self.sent = Some(Sent::Prove { right, to });
        self.move_by(if right { -by } else { by }, shown)
    }

    fn sound(&mut self, to: usize, shown: &Seen) -> WalkStep {
        self.sent = Some(Sent::Sound { to });
        self.move_by(if to > self.at { 1 } else { -1 }, shown)
    }

    fn move_by(&mut self, by: i32, shown: &Seen) -> WalkStep {
        self.from.clone_from(shown);
        self.answered = false;
        self.waits = 0;
        WalkStep::Move { by }
    }

    /// To [to], as far as it can be told how the field counts.
    fn cross(&mut self, to: usize, shown: &Seen) -> WalkStep {
        let right = to > self.at;
        let over = if right { &self.known[self.at..to] } else { &self.known[to..self.at] };
        let (mut end, by) = (to, stride_of(over));
        if STRIDE.get().is_none() {
            // up to the first of several units, then into it alone
            let mut plain = 0;
            let mut each = over.graphemes(true);
            while let Some(g) = if right { each.next() } else { each.next_back() } {
                if wide(g) {
                    if plain == 0 {
                        let to = if right { self.at + g.len() } else { self.at - g.len() };
                        return self.sound(to, shown);
                    }
                    end = if right { self.at + plain } else { self.at - plain };
                    break;
                }
                plain += g.len();
            }
        }
        let by = if end == to {
            by
        } else {
            let over = if right { &self.known[self.at..end] } else { &self.known[end..self.at] };
            over.encode_utf16().count() as i32
        };
        self.sent = Some(Sent::Cross { to: end });
        self.move_by(if right { by } else { -by }, shown)
    }

    fn peek(&mut self, right: bool, shown: &Seen) -> WalkStep {
        self.sent = Some(Sent::Peek { right });
        self.move_by(if right { 1 } else { -1 }, shown)
    }

    /// Nothing under way, the cursor surely at [Walk::at].
    fn go(&mut self, shown: &Seen) -> WalkStep {
        match self.goal {
            Goal::Whole { cut } => self.whole(cut, shown),
            Goal::After => self.after(shown),
            Goal::Edge { start } => self.edge(start, shown),
            Goal::Lines { lines, column, edge } => self.lines(lines, column, edge, shown),
        }
    }

    fn seek_start(&mut self, shown: &Seen) -> WalkStep {
        if self.at > 0 { self.cross(0, shown) } else { self.peek(false, shown) }
    }

    fn seek_end(&mut self, shown: &Seen) -> WalkStep {
        let told = self.told.map_or(self.known.len(), |t| t.1);
        if told > self.at {
            self.cross(told, shown)
        } else if self.known[self.at..].starts_with('\n') {
            // at a line's end nothing after it is shown: past the break alone, or the app never told of it
            self.cross(self.at + 1, shown)
        } else if self.known.len() > self.at {
            self.cross(self.known.len(), shown)
        } else {
            self.peek(true, shown)
        }
    }

    fn whole(&mut self, cut: bool, shown: &Seen) -> WalkStep {
        if cut && self.too_long() {
            return self.leave(shown);
        }
        if !self.start {
            return self.seek_start(shown);
        }
        if !self.end {
            return self.seek_end(shown);
        }
        if self.told != Some((0, self.known.len())) || self.known.contains([OBJECT, HALF]) {
            return self.leave(shown);
        }
        let to = if cut { self.known.len() } else { self.home };
        if self.at != to {
            return self.cross(to, shown);
        }
        self.found(self.known.clone())
    }

    fn too_long(&self) -> bool {
        self.known.graphemes(true).nth(PRESSES).is_some()
    }

    fn after(&mut self, shown: &Seen) -> WalkStep {
        // there is text before the cursor after all: that goes first
        if self.home > 0 || self.too_long() {
            return self.leave(shown);
        }
        if !self.end {
            return self.seek_end(shown);
        }
        if self.at < self.known.len() {
            return self.cross(self.known.len(), shown);
        }
        if self.told != Some((0, self.known.len())) || self.known.contains([OBJECT, HALF]) {
            return self.leave(shown);
        }
        self.found(self.known.clone())
    }

    /// Told that it goes no further is enough: nothing is written there.
    fn edge(&mut self, start: bool, shown: &Seen) -> WalkStep {
        let there = if start { self.at == 0 && self.told.is_some() && shown.before.is_empty() } else { self.end };
        if there {
            self.found(String::new())
        } else if start {
            self.seek_start(shown)
        } else {
            self.seek_end(shown)
        }
    }

    fn lines(&mut self, lines: i32, column: Option<usize>, edge: bool, shown: &Seen) -> WalkStep {
        // nothing before the cursor as the app tells it is the start, sure enough for a move
        if self.at == 0 && self.told.is_some() && shown.before.is_empty() {
            self.start = true;
        }
        let line = |text: &str| text.rfind('\n').map_or(0, |i| i + 1);
        let from = line(&self.known[..self.home]);
        let column = column.or(self.column);
        // the column needs the line's start, and up the line before it
        if (from == 0 && !self.start) && (lines < 0 || column.is_none()) {
            return self.seek_start(shown);
        }
        let column = column.unwrap_or_else(|| self.known[from..self.home].graphemes(true).count());
        self.column = Some(column);
        let mut to = self.home;
        for _ in 0..lines.unsigned_abs() {
            if lines < 0 {
                let from = line(&self.known[..to]);
                if from == 0 {
                    if !self.start {
                        return self.seek_start(shown);
                    }
                    to = if edge { 0 } else { to };
                    break;
                }
                let before = line(&self.known[..from - 1]);
                if before == 0 && !self.start {
                    return self.seek_start(shown);
                }
                to = before + first(&self.known[before..from - 1], column);
            } else {
                let Some(i) = self.known[to..].find('\n') else {
                    if !self.end {
                        return self.seek_end(shown);
                    }
                    to = if edge { self.known.len() } else { to };
                    break;
                };
                let from = to + i + 1;
                let rest = &self.known[from..];
                let to_there = first(rest.split('\n').next().unwrap_or(""), column);
                // the line may go on past what is known
                if from + to_there == self.known.len() && !self.end && rest.graphemes(true).count() < column {
                    return self.seek_end(shown);
                }
                to = from + to_there;
            }
        }
        if self.at != to {
            return self.cross(to, shown);
        }
        self.found(String::new())
    }

    fn found(&mut self, text: String) -> WalkStep {
        self.sent = None;
        let found = WalkFound {
            done: true,
            presses: text.graphemes(true).count() as u32,
            text,
            column: self.column.map_or(-1, |c| c as i32),
        };
        WalkStep::Done { found }
    }

    /// Not to be known: the cursor back where it was, which here is known.
    fn leave(&mut self, shown: &Seen) -> WalkStep {
        if self.at == self.home || matches!(self.goal, Goal::Edge { .. }) {
            return self.lost();
        }
        let right = self.home > self.at;
        let over = if right { &self.known[self.at..self.home] } else { &self.known[self.home..self.at] };
        let by = stride_of(over);
        self.sent = Some(Sent::Home);
        self.move_by(if right { by } else { -by }, shown)
    }

    fn lost(&mut self) -> WalkStep {
        self.sent = None;
        WalkStep::Done { found: WalkFound { column: -1, ..WalkFound::default() } }
    }
}

/// A walk of the field under way.
#[derive(uniffi::Object)]
pub struct FieldWalk(Mutex<Walk>);

impl FieldWalk {
    fn begin(goal: Goal, seen: &Around, news: u32) -> Arc<Self> {
        Arc::new(Self(Mutex::new(Walk::new(goal, seen, news, crate::clock_door::now_ms()))))
    }
}

#[uniffi::export]
impl FieldWalk {
    /// The whole field: 剪切's ([cut]) leaves the cursor at its end, 复制's where it was.
    #[uniffi::constructor]
    pub fn whole(seen: Around, news: u32, cut: bool) -> Arc<Self> {
        Self::begin(Goal::Whole { cut }, &seen, news)
    }

    /// All after a cursor at the field's start, for 清除: the cursor at its end.
    #[uniffi::constructor]
    pub fn after(seen: Around, news: u32) -> Arc<Self> {
        Self::begin(Goal::After, &seen, news)
    }

    /// To the field's start or end, however little of the way is shown at once.
    #[uniffi::constructor]
    pub fn edge(seen: Around, news: u32, start: bool) -> Arc<Self> {
        Self::begin(Goal::Edge { start }, &seen, news)
    }

    /// [lines] down (up negative), at [column] or, below 0, the cursor's own. On the first or last line to its end with
    /// [edge], else nowhere. A line is one to the next line break: where the app wraps it is not told.
    #[uniffi::constructor]
    pub fn lines(seen: Around, news: u32, lines: i32, column: i32, edge: bool) -> Arc<Self> {
        Self::begin(Goal::Lines { lines, column: usize::try_from(column).ok(), edge }, &seen, news)
    }

    /// Asked after each of the app's news ([news] counts them) or a wait in vain, the first after it was made.
    pub fn next(&self, seen: Around, news: u32) -> WalkStep {
        let now = crate::clock_door::now_ms();
        let lost = || WalkStep::Done { found: WalkFound { column: -1, ..WalkFound::default() } };
        crate::panics::calm(lost, || self.0.lock().unwrap_or_else(PoisonError::into_inner).next(&seen, news, now))
    }
}

/// ⌫'s swipe with [count] characters of [text]'s end to go: how many once its free end is [lines] down (up negative) at the
/// same column. Only over the line breaks of [text], and never past where the swipe began.
#[uniffi::export]
pub fn swipe_lines(text: String, count: u32, lines: i32) -> u32 {
    crate::panics::calm(|| count, || lines_taken(&text, count, lines))
}

fn lines_taken(text: &str, count: u32, lines: i32) -> u32 {
    let all = text.graphemes(true).count();
    let mut at = first(text, all.saturating_sub(count as usize));
    let start = |at: usize| text[..at].rfind('\n').map_or(0, |i| i + 1);
    let column = text[start(at)..at].graphemes(true).count();
    for _ in 0..lines.unsigned_abs() {
        let from = start(at);
        if lines < 0 {
            if from == 0 {
                break;
            }
            let before = start(from - 1);
            at = before + first(&text[before..from - 1], column);
        } else {
            let Some(i) = text[at..].find('\n') else { return 0 };
            let from = at + i + 1;
            at = from + first(text[from..].split('\n').next().unwrap_or(""), column);
        }
    }
    text[at..].graphemes(true).count() as u32
}

#[cfg(test)]
mod tests;
