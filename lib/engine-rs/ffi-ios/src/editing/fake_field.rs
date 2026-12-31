//! An app's field as a keyboard's process sees it: the proxy takes each write at once as if the app had, the app does
//! it later in its own way, and what it then shows comes back later still.

use super::{Editing, LOOK_MS, START_LOOK_MS, Write, units};
use std::cell::Cell;
use std::collections::HashMap;
use unicode_segmentation::UnicodeSegmentation;
use youmo_board::context::Context;

/// A character and who wrote it: 0 the user or the app, else the engine's word by number.
pub type Letter = (char, u32);

/// How an app treats its field.
#[derive(Clone, Debug)]
pub struct Habits {
    /// From the keyboard to the app, and from the app to the keyboard.
    pub there: i64,
    pub back: i64,
    /// What it showed before a write is told once more first.
    pub stale: bool,
    /// How much it holds; over that a text is refused, or cut with [parts].
    pub room: usize,
    pub parts: bool,
    pub drops_spaces: bool,
    /// `a ` becomes an emoji of its own.
    pub rewrites: bool,
    /// Return clears it.
    pub sends: bool,
    /// The code units it shows on each side.
    pub window: usize,
    /// It shows the cursor's line alone.
    pub lines: bool,
    /// Each change told twice.
    pub twice: bool,
    /// A write not taken as made is not told (web fields, a text field cut by its own change handler).
    pub mute: bool,
    /// Nor one that did what the proxy shows already (a SwiftUI text field on the simulator).
    pub quiet: bool,
    /// A move is first told as the proxy was before it, then as it is (a web page). Any app tells of a move.
    pub web: bool,
    /// The app puts the cursor back at the end of what is there.
    pub pinned: bool,
}

impl Habits {
    pub fn of(round_trip: i64) -> Self {
        Habits {
            there: round_trip / 2,
            back: round_trip - round_trip / 2,
            stale: false,
            room: usize::MAX,
            parts: false,
            drops_spaces: false,
            rewrites: false,
            sends: false,
            window: usize::MAX,
            lines: false,
            twice: false,
            mute: false,
            quiet: false,
            web: false,
            pinned: false,
        }
    }
}

#[derive(Clone)]
enum Event {
    /// [by]: the writer; [takes]: the word an engine's deletion is for.
    Write {
        write: Write,
        by: u32,
        takes: Option<u32>,
        /// What the proxy then showed before the cursor.
        expected: Vec<u16>,
    },
    Report(Report),
}

#[derive(Clone)]
pub struct Report {
    pub shown: Context,
    /// Told for something the keyboard did not do.
    pub by_others: bool,
    /// The second telling of the same.
    pub again: bool,
    /// Told of a move, which no app keeps to itself.
    pub moved: bool,
}

/// What a deletion of the engine's, meant for [word], took.
#[derive(Clone)]
pub struct Taken {
    pub word: u32,
    pub letters: Vec<Letter>,
}

#[derive(Clone)]
pub struct FakeField {
    pub habits: Habits,
    pub before: Vec<Letter>,
    pub selected: Vec<Letter>,
    pub after: Vec<Letter>,
    /// What the keyboard reads.
    pub proxy: Context,
    pub now: i64,
    due: Vec<(i64, Event)>,
    /// When the last change not the keyboard's is told.
    pub others_told: i64,
    /// When the last of all it tells is told: the proxy then shows that, not what was written meanwhile.
    told: i64,
    pub taken: Vec<Taken>,
    /// When the keyboard is told that a word did not go in as written: [i64::MAX] for never.
    pub refused: HashMap<u32, i64>,
}

pub fn letters(text: &str) -> Vec<Letter> {
    text.chars().map(|c| (c, 0)).collect()
}

fn text(of: &[Letter]) -> String {
    of.iter().map(|l| l.0).collect()
}

/// The units of [before]'s last character as a user sees it.
fn last_character(before: &str) -> &str {
    before.graphemes(true).next_back().unwrap_or("")
}

impl FakeField {
    pub fn new(habits: Habits, before: &str, after: &str) -> Self {
        let mut f = FakeField {
            habits,
            before: letters(before),
            selected: Vec::new(),
            after: letters(after),
            proxy: Context::default(),
            now: 0,
            due: Vec::new(),
            others_told: i64::MIN / 2,
            told: i64::MIN / 2,
            taken: Vec::new(),
            refused: HashMap::new(),
        };
        f.proxy = f.shown();
        f
    }

    /// The text around the cursor as the app tells it, cut between characters.
    pub fn shown(&self) -> Context {
        let cut = |mut t: String, end: bool| {
            if self.habits.lines {
                let line = if end { t.rsplit('\n').next() } else { t.split('\n').next() };
                t = line.unwrap_or("").to_string();
            }
            let mut kept = Vec::new();
            let mut left = self.habits.window;
            let all: Vec<&str> = t.graphemes(true).collect();
            let each: Vec<&str> = if end { all.into_iter().rev().collect() } else { all };
            for g in each {
                let n = g.encode_utf16().count();
                if n > left {
                    break;
                }
                left -= n;
                kept.push(g);
            }
            if end {
                kept.reverse();
            }
            units(&kept.concat())
        };
        let selected = if self.habits.window == 0 { Vec::new() } else { units(&text(&self.selected)) };
        Context { before: cut(text(&self.before), true), selected, after: cut(text(&self.after), false) }
    }

    /// The keyboard's writes: the proxy as if they were taken, the app's turn later.
    pub fn make(&mut self, writes: &[Write], by: u32, takes: Option<u32>) {
        for write in writes {
            if self.habits.stale {
                let shown = self.shown();
                let wait = self.habits.back.min(self.habits.there);
                self.told = self.told.max(self.now + wait);
                self.due(wait, Event::Report(Report { shown, by_others: false, again: false, moved: false }));
            }
            if self.habits.web && matches!(write, Write::Move(_)) {
                let shown = self.proxy.clone();
                self.due(
                    self.habits.there,
                    Event::Report(Report { shown, by_others: false, again: false, moved: true }),
                );
            }
            let p = &mut self.proxy;
            match write {
                Write::Insert(text) => {
                    p.selected.clear();
                    p.before.extend(units(text));
                }
                Write::Delete if !p.selected.is_empty() => p.selected.clear(),
                Write::Delete => {
                    let before = String::from_utf16_lossy(&p.before);
                    let n = last_character(&before).encode_utf16().count();
                    p.before.truncate(p.before.len() - n);
                }
                Write::Move(by) => {
                    p.selected.clear();
                    let n = by.unsigned_abs() as usize;
                    if *by > 0 {
                        let passed: Vec<u16> = p.after.drain(..n.min(p.after.len())).collect();
                        p.before.extend(passed);
                    } else {
                        let passed = p.before.split_off(p.before.len().saturating_sub(n));
                        p.after.splice(0..0, passed);
                    }
                }
            }
            let expected = p.before.clone();
            self.due(self.habits.there, Event::Write { write: write.clone(), by, takes, expected });
        }
    }

    pub fn text(&self) -> String {
        text(&self.before) + &text(&self.selected) + &text(&self.after)
    }

    /// The app clears its field.
    pub fn clear(&mut self) {
        self.before.clear();
        self.selected.clear();
        self.after.clear();
        self.tell(true, false);
    }

    /// The app clears its field and tells nothing (a web page's script).
    pub fn clear_untold(&mut self) {
        self.before.clear();
        self.selected.clear();
        self.after.clear();
    }

    /// The user selects from the [from]th place between characters to the [to]th, or taps there.
    pub fn select(&mut self, from: usize, to: usize) {
        self.put(from, to);
        self.tell(true, false);
    }

    fn put(&mut self, from: usize, to: usize) {
        let places = self.places();
        let mut all = std::mem::take(&mut self.before);
        all.append(&mut self.selected);
        all.append(&mut self.after);
        self.after = all.split_off(places[to]);
        self.selected = all.split_off(places[from]);
        self.before = all;
    }

    /// Where the cursor can be, in characters.
    pub fn places(&self) -> Vec<usize> {
        let whole = self.text();
        let mut places: Vec<usize> = whole.grapheme_indices(true).map(|(i, _)| whole[..i].chars().count()).collect();
        places.push(whole.chars().count());
        places
    }

    /// The user taps another place that shows the same as this one, if there is one.
    pub fn tap_alike(&mut self) {
        let (here, shown, was) = (self.before.len(), self.shown(), (self.before.clone(), self.after.clone()));
        let places = self.places();
        let alike = (0..places.len()).find(|&i| {
            self.put(i, i);
            places[i] != here && self.shown() == shown
        });
        match alike {
            Some(_) => self.tell(true, false),
            // not by its place: a character may have joined the one after
            None => (self.before, self.after) = was,
        }
    }

    fn due(&mut self, wait: i64, event: Event) {
        let at = self.now + wait;
        let i = self.due.iter().rposition(|d| d.0 <= at).map_or(0, |i| i + 1);
        self.due.insert(i, (at, event));
    }

    fn tell(&mut self, by_others: bool, moved: bool) {
        let shown = self.shown();
        self.told = self.now + self.habits.back;
        if by_others {
            self.others_told = self.now + self.habits.back;
        }
        for again in [false, true] {
            if !again || self.habits.twice {
                self.due(self.habits.back, Event::Report(Report { shown: shown.clone(), by_others, again, moved }));
            }
        }
    }

    /// The next thing told to the keyboard by [until], the proxy then showing it.
    pub fn next(&mut self, until: i64) -> Option<Report> {
        while self.due.first().is_some_and(|d| d.0 <= until) {
            let (at, event) = self.due.remove(0);
            self.now = at;
            match event {
                Event::Report(r) if self.habits.quiet && !r.by_others && !r.moved && r.shown == self.proxy => {
                    // a refusal that looks just like the word taken
                    self.refused.values_mut().filter(|t| **t == at).for_each(|t| *t = i64::MAX);
                }
                Event::Report(r) => return Some(r),
                Event::Write { write, by, takes, expected } => self.take(&write, by, takes, &expected),
            }
        }
        self.now = until;
        None
    }

    /// The text before the cursor once the app has done all that was written.
    pub fn settled(&self) -> String {
        let mut f = self.clone();
        while f.next(i64::MAX / 4).is_some() {}
        text(&f.before)
    }

    fn take(&mut self, write: &Write, by: u32, takes: Option<u32>, expected: &[u16]) {
        let was = (self.before.clone(), self.selected.clone());
        let mut whole = true;
        let mut by_others = false;
        match write {
            Write::Insert(t) if self.habits.sends && t == "\n" => {
                self.before.clear();
                self.selected.clear();
                self.after.clear();
                whole = false;
            }
            Write::Insert(t) => {
                let mut new: Vec<Letter> = t.chars().map(|c| (c, by)).collect();
                if self.habits.drops_spaces {
                    new.retain(|l| l.0 != ' ');
                }
                let left = self.habits.room.saturating_sub(self.before.len() + self.after.len());
                if new.len() > left && !self.habits.parts {
                    new.clear();
                } else {
                    new.truncate(left);
                    self.selected.clear();
                }
                whole = new.len() == t.chars().count();
                self.before.append(&mut new);
                if self.habits.rewrites && by > 0 && text(&self.before).ends_with("a ") {
                    self.before.truncate(self.before.len() - 2);
                    self.before.extend(letters("🙂"));
                    by_others = true;
                    whole = false;
                }
            }
            Write::Delete => {
                let gone = if self.selected.is_empty() {
                    let before = text(&self.before);
                    self.before.split_off(self.before.len() - last_character(&before).chars().count())
                } else {
                    std::mem::take(&mut self.selected)
                };
                if let Some(word) = takes {
                    self.taken.push(Taken { word, letters: gone });
                }
            }
            Write::Move(by) => {
                // the selection goes, the cursor at its end
                self.after.splice(0..0, std::mem::take(&mut self.selected));
                let mut left = by.unsigned_abs() as usize;
                if self.habits.web {
                    // whole characters, and all of the move or none of it
                    let there = text(if *by > 0 { &self.after } else { &self.before });
                    let mut on: Vec<&str> = there.graphemes(true).collect();
                    if *by < 0 {
                        on.reverse();
                    }
                    left = if left > on.len() { 0 } else { on[..left].iter().map(|g| g.encode_utf16().count()).sum() };
                }
                while left > 0 {
                    let letter = if *by > 0 { self.after.first().copied() } else { self.before.last().copied() };
                    let Some(letter) = letter else { break };
                    left = left.saturating_sub(letter.0.len_utf16());
                    if *by > 0 {
                        self.before.push(self.after.remove(0));
                    } else {
                        self.after.insert(0, letter);
                        self.before.pop();
                    }
                }
            }
        }
        let same = was == (self.before.clone(), self.selected.clone());
        // not where text comes into sight that the proxy could not know of
        let predicted = self.told <= self.now - self.habits.there && expected.ends_with(&self.shown().before);
        let moves = matches!(write, Write::Move(_));
        if moves && self.habits.pinned {
            self.before.append(&mut self.after);
        }
        let told = if moves {
            true
        } else if whole {
            !(self.habits.quiet && predicted) && !(self.habits.mute && same)
        } else {
            !self.habits.mute
        };
        if told {
            self.tell(by_others, moves);
        }
        if !whole {
            self.refused.insert(by, if told { self.now + self.habits.back } else { i64::MAX });
        }
    }
}

/// A look as the controller makes it, the keys waiting meanwhile: only what textDidChange tells is an answer. It leaves
/// the cursor where it was.
pub fn look(e: &mut Editing, f: &mut FakeField, clock: &Cell<i64>) {
    let was = f.settled();
    // a tap not told yet, or a change of the app's, moves it too; and at the start of the text or the line shown, a
    // refusal, or an old state told late, looks like a move not made
    let (h, answers) = (&f.habits, f.habits.there + f.habits.back);
    let refuses = h.room < 99 || h.drops_spaces;
    let unclear =
        if answers > START_LOOK_MS { h.stale || refuses || h.lines } else { refuses && (h.window < 99 || h.lines) };
    // nor is it known that the character sent over is another, where the text after it went untold too
    let untold = h.mute && h.sends && (h.rewrites || refuses);
    // nor which of two alike the cursor is before
    let [before, after] = [&f.proxy.before, &f.proxy.after].map(|t| String::from_utf16_lossy(t));
    let alike = after.starts_with(last_character(&before));
    let apart = unclear || untold || alike || h.pinned || answers > LOOK_MS || f.others_told > f.now;
    let mut log = format!("{:?} proxy {:?} passed {:?}", f.habits, st(&f.proxy), f.now);
    let moves = e.look(&f.proxy);
    f.make(&moves, 0, None);
    loop {
        let until = clock.get() + e.look_ms();
        let told = f.next(until);
        clock.set(f.now);
        log += &format!("\n {} {:?}", f.now, told.as_ref().map(|r| st(&r.shown)));
        if let Some(r) = &told {
            f.proxy = r.shown.clone();
            if f.habits.twice && !r.again {
                continue;
            }
        }
        if let Some(writes) = e.looked(told.map(|r| r.shown).as_ref()) {
            f.make(&writes, 0, None);
            assert!(apart || f.settled() == was, "{was:?} {:?} {log} {writes:?}", f.settled());
            return;
        }
    }
}

fn st(c: &Context) -> (String, String, String) {
    (String::from_utf16_lossy(&c.before), String::from_utf16_lossy(&c.selected), String::from_utf16_lossy(&c.after))
}
