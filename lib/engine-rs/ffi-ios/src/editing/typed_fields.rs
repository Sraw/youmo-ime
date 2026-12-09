//! The keyboard as KeyboardViewController runs it, with an engine that corrects as English does, typing into fields of
//! every habit.

use super::fake_field::{FakeField, Habits, Report};
use super::*;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

/// What went wrong, and what did not.
#[derive(Default, Debug)]
struct Tally {
    /// The engine deleted text not its last word's, though the app had told enough.
    lost: usize,
    /// The same with the app's refusal of the word told only later, or never.
    late: usize,
    never: usize,
    /// The same with the tap, or the app's change, not told yet.
    untold: usize,
    /// The same with it told just as a second telling of the last edit would be.
    alike: usize,
    /// Dropped from the bar with nothing changed but by the keyboard.
    dropped: usize,
    /// Left on the bar though the cursor went elsewhere, a while after the last edit.
    kept: usize,
    /// A deletion the engine had learned from was refused.
    learned: usize,
    /// Backspaces next after the engine's word, and those that took it back.
    asked: usize,
    undone: usize,
}

struct Typist {
    e: Editing,
    f: FakeField,
    clock: Rc<Cell<i64>>,
    /// The engine's last word as it believes it written, and that word's number.
    last: Option<(String, u32)>,
    /// Nothing was done since it was written, nor a tap in the second before, nor a symbol past the engine; a skin tone alone is no word.
    just: bool,
    bar: Option<String>,
    bar_since: i64,
    words: u32,
    ask_again: Option<i64>,
    edited: i64,
    /// The cursor is in another place that shows the same, told too soon after an edit to be told from it.
    alike: bool,
    /// When each word's deletion was decided, and whether [Typist::alike] then.
    decided: HashMap<u32, (i64, bool)>,
    tally: Tally,
}

impl Typist {
    fn new(habits: Habits, before: &str, after: &str) -> Self {
        let f = FakeField::new(habits, before, after);
        let clock = Rc::new(Cell::new(0));
        let mut e = Editing::default();
        let c = clock.clone();
        e.session.clock = Box::new(move || c.get());
        e.start(&f.proxy);
        let mut t = Typist {
            e,
            f,
            clock,
            last: None,
            just: false,
            bar: None,
            bar_since: 0,
            words: 0,
            ask_again: None,
            edited: 0,
            alike: false,
            decided: HashMap::new(),
            tally: Tally::default(),
        };
        t.wait(1000);
        t
    }

    fn wait(&mut self, ms: i64) {
        let until = self.clock.get() + ms;
        loop {
            let stop = self.ask_again.map_or(until, |a| a.min(until));
            while let Some(r) = self.f.next(stop) {
                self.clock.set(self.f.now);
                self.count_taken();
                self.report(r);
            }
            self.count_taken();
            self.clock.set(stop);
            if self.ask_again.is_none_or(|a| a > stop) {
                return;
            }
            self.ask_again = None;
            self.tell(News::Again);
        }
    }

    fn report(&mut self, r: Report) {
        if r.by_others && !r.again {
            self.alike = r.shown == self.f.proxy && self.clock.get() - self.edited <= TOLD_WITHIN_MS;
        }
        // back where the edits left it is no move
        let moved = r.by_others
            && r.shown != self.f.proxy
            && r.shown != self.e.field()
            && self.clock.get() - self.edited > TOLD_WITHIN_MS;
        self.f.proxy = r.shown;
        self.tell(if self.f.habits.twice && !r.again { News::Selection } else { News::Text });
        self.tally.kept += usize::from(moved && self.bar.is_some());
    }

    fn tell(&mut self, news: News) {
        match self.e.told(&self.f.proxy, news) {
            Told::Own => {}
            Told::Later(ms) => {
                let at = self.clock.get() + ms;
                self.ask_again = Some(self.ask_again.map_or(at, |a| a.min(at)));
            }
            Told::Moved => self.reset(),
        }
    }

    fn reset(&mut self) {
        if self.bar.is_some() && self.f.others_told < self.bar_since {
            // taken back from what the app never said it had refused, its deletions then show what is there
            let never = self.decided.keys().any(|w| self.f.refused.get(w) == Some(&i64::MAX));
            *(if never { &mut self.tally.never } else { &mut self.tally.dropped }) += 1;
        }
        (self.bar, self.last) = (None, None);
    }

    fn count_taken(&mut self) {
        for t in std::mem::take(&mut self.f.taken) {
            if t.letters.iter().all(|l| l.1 == t.word) {
                continue;
            }
            let (at, alike) = self.decided[&t.word];
            let refused = self.f.refused.get(&t.word).copied().unwrap_or(i64::MIN);
            let count = match () {
                _ if refused == i64::MAX => &mut self.tally.never,
                _ if refused > at => &mut self.tally.late,
                _ if self.f.others_told > at => &mut self.tally.untold,
                _ if alike => &mut self.tally.alike,
                _ => &mut self.tally.lost,
            };
            *count += 1;
        }
    }

    fn make(&mut self, writes: Vec<Write>, by: u32, takes: Option<u32>) {
        self.f.make(&writes, by, takes);
        self.edited = self.clock.get();
    }

    fn ready(&mut self, key: &str, composing: bool) -> bool {
        let deletes = Deletes::of("engine-wbx", Some(key), None, composing);
        let reset = self.e.ready(&self.f.proxy, deletes, composing);
        if reset {
            self.reset();
        }
        reset
    }

    /// The engine's reply; false where the field does not allow it.
    fn write(&mut self, text: &str, delete: usize) -> bool {
        let Some(writes) = self.e.write(text, delete as i32, &self.f.proxy) else {
            assert!(delete > 0, "a reply with nothing to delete is never refused");
            self.tally.learned += 1;
            self.reset();
            return false;
        };
        assert_eq!(writes.iter().filter(|w| **w == Write::Delete).count(), delete.min(writes.len()));
        let takes = (delete > 0).then(|| self.last.as_ref().expect("a word to delete").1);
        if let Some(word) = takes {
            self.decided.insert(word, (self.clock.get(), self.alike));
        }
        if !text.is_empty() {
            self.just = !self.e.astray && self.f.others_told + 1000 < self.clock.get() && text != "\u{1f3fd}";
            self.words += 1;
            self.last = Some((text.into(), self.words));
        }
        self.alike = false;
        self.make(writes, self.words, takes);
        true
    }

    fn letter(&mut self) {
        self.ready("x", self.bar.is_some());
        if self.bar.is_none() {
            self.bar_since = self.clock.get();
        }
        self.bar.get_or_insert_default().push('x');
    }

    /// Space, or a pick: [word] for what is on the bar; else a space or a full stop.
    fn space(&mut self, word: &str) {
        let composing = self.bar.is_some();
        if self.ready("space", composing) && composing {
            return;
        }
        if self.bar.take().is_some() {
            self.write(word, 0);
        } else {
            self.mark(". ", " ");
        }
    }

    fn comma(&mut self) {
        let composing = self.bar.is_some();
        self.ready(",", composing);
        if self.bar.take().is_some() {
            self.write("a, ", 0);
        } else {
            self.mark(", ", ",");
        }
    }

    /// [swapped] for the space after the engine's word, [plain] where there is none.
    fn mark(&mut self, swapped: &str, plain: &str) {
        let own_space = self.last.as_ref().is_some_and(|(w, _)| w.ends_with(' ') && w.trim().len() > 1);
        if !(own_space && self.write(swapped, 1)) {
            self.write(plain, 0);
        }
    }

    fn backspace(&mut self) {
        let composing = self.bar.is_some();
        let just = !composing && self.last.is_some() && self.just;
        self.tally.asked += usize::from(just);
        if self.ready("backspace", composing) && composing {
            return;
        }
        if let Some(b) = &mut self.bar {
            b.pop();
            self.bar = self.bar.take().filter(|b| !b.is_empty());
            return;
        }
        if let Some((word, _)) = self.last.clone()
            && self.write("", word.chars().count())
        {
            self.tally.undone += usize::from(just);
            self.last = None;
            self.bar = Some("xx".into());
            self.bar_since = self.clock.get();
            return;
        }
        let writes = self.e.backspace(&self.f.proxy);
        assert_eq!(writes, [Write::Delete]);
        self.last = None;
        self.make(writes, 0, None);
    }

    fn enter(&mut self) {
        let composing = self.bar.is_some();
        if self.ready("enter", composing) && composing {
            return;
        }
        if self.bar.take().is_some() {
            self.write("xx", 0);
            return;
        }
        self.last = None;
        let writes = self.e.enter("\n", &self.f.proxy);
        self.make(writes, 0, None);
    }

    fn symbol(&mut self, text: &str) {
        let writes = self.e.type_text(text, &self.f.proxy);
        self.make(writes, 0, None);
        self.ready("x", self.bar.is_some());
    }
}

fn run(seed: u64, round_trip: i64, plain: bool, quiet: bool) -> Tally {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut pick = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 33) as usize % n
    };
    let texts = ["", "a ", "the ", "a a ", "the the ", "the a", "好👍", "e\u{301}👨\u{200d}👩\u{200d}👧", "the\nthe "];
    let mut h = Habits { quiet, ..Habits::of(round_trip) };
    if !plain {
        h.stale = pick(3) == 0;
        h.room = [usize::MAX, usize::MAX, 9, 12][pick(4)];
        h.parts = pick(2) == 0;
        h.drops_spaces = pick(6) == 0;
        h.rewrites = pick(8) == 0;
        h.sends = pick(3) == 0;
        h.window = [usize::MAX, usize::MAX, 0, 5, 12][pick(5)];
        h.lines = pick(3) == 0;
        h.twice = pick(3) == 0;
        h.mute = pick(4) == 0;
    }
    // lines like the words the engine writes
    let list = h.lines.then_some(["the \na \nthe \n", ""]);
    let [before, after] = list.unwrap_or_else(|| [texts[pick(texts.len())], texts[pick(texts.len())]]);
    let mut t = Typist::new(h, before, after);
    for _ in 0..40 {
        t.wait(if plain { [100, 150, 200, 700, 1500] } else { [40, 90, 200, 700, 1500] }[pick(5)]);
        let action = pick(14);
        t.just &= (10..=12).contains(&action);
        match action {
            0 => match pick(4) {
                0 => t.f.clear(),
                1 if t.f.selected.is_empty() => t.f.tap_alike(),
                _ => {
                    let n = t.f.places().len();
                    let from = pick(n);
                    t.f.select(from, if pick(4) == 0 { from + pick(n - from) } else { from });
                }
            },
            1 => t.symbol(["a", "☆"][pick(2)]),
            2..=5 => t.letter(),
            6..=8 => t.space(["a ", "the ", "a a ", "好", "\u{1f3fd}", "🙂 "][pick(6)]),
            9 => t.comma(),
            10..=12 => t.backspace(),
            _ => t.enter(),
        }
    }
    t.wait(5000);
    t.tally
}

/// YOUMO_FIELD_RUNS: more of them than a test's time allows.
#[test]
fn whatever_the_app_does_the_users_text_stays() {
    let runs = std::env::var("YOUMO_FIELD_RUNS").map_or(500, |n| n.parse().expect("a number"));
    let mut bad = 0;
    for (quiet, plain) in [(true, true), (true, false)] {
        for round_trip in [20, 60, 120, 250, 500] {
            // the runs with each, and the first of them; how often words were taken back
            let (mut n, mut first, mut asked, mut undone) = ([0; 8], [0; 8], 0, 0);
            for seed in 1..=runs {
                let t = run(seed, round_trip, plain, quiet);
                let counts = [t.lost, t.learned, t.dropped, t.kept, t.late, t.never, t.untold, t.alike];
                for (i, _) in counts.iter().enumerate().filter(|c| *c.1 > 0) {
                    n[i] += 1;
                    if first[i] == 0 {
                        first[i] = seed;
                    }
                }
                asked += t.asked;
                undone += t.undone;
            }
            println!(
                "quiet {quiet} plain {plain} {round_trip} ms, {runs} runs: \
                 lost, learned, dropped, kept, late, never, untold, alike {n:?} first {first:?}; undone {undone} of {asked}"
            );
            bad += n[..4].iter().sum::<usize>();
            // told within the silence waited for
            bad += if round_trip <= SILENT_MS { n[4] } else { 0 };
            // a slower field's answer to a tap comes after the keys
            assert!(!plain || round_trip > 120 || undone * 100 >= asked * 95, "{undone} of {asked}");
        }
    }
    assert_eq!(bad, 0);
}

fn typist(habits: Habits, before: &str) -> Typist {
    Typist::new(habits, before, "")
}

/// [word] typed and committed by a space.
fn commit(t: &mut Typist, word: &str) {
    t.letter();
    t.space(word);
}

#[test]
fn text_a_full_field_has_not_yet_refused_is_not_taken_back() {
    let mut t = typist(Habits { room: 4, ..Habits::of(120) }, "the ");
    commit(&mut t, "the ");
    t.wait(SILENT_MS - 1);
    t.backspace();
    t.wait(1000);
    assert_eq!((t.f.text(), t.tally.learned), ("the".into(), 0));
}

/// A field that fills up and says nothing of what it refuses, as web fields do. Each word is corrected; the user goes on
/// till the field visibly lacks some of what was typed, then presses Backspace. How much older text goes with the undo.
/// [in_field]: the letters go to the field as they are typed, else the word goes there whole, as the keyboard does it.
fn fills(seed: u64, parts: bool, in_field: bool) -> usize {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut pick = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 33) as usize % n
    };
    let mut t = typist(Habits { room: 20 + pick(40), parts, mute: true, quiet: true, ..Habits::of(20) }, "hello ");
    loop {
        let older = t.f.text();
        let n = 2 + pick(7);
        let typed = "x".repeat(n);
        for i in 0..n {
            t.wait(100 + pick(200) as i64);
            if !in_field {
                t.letter();
                continue;
            }
            t.ready("x", true);
            t.write("x", 0);
            t.wait(50);
            if t.f.text().len() < older.len() + i + 1 {
                // seen at once: the word is never finished
                return 0;
            }
        }
        t.wait(100 + pick(200) as i64);
        let word = "y".repeat(n) + " ";
        if in_field {
            t.last = Some((typed, t.words));
            assert!(t.write(&word, n));
        } else {
            t.space(&word);
        }
        t.wait(300 + pick(2000) as i64);
        if t.f.text() != older.clone() + &word {
            t.backspace();
            t.wait(1000);
            let left = t.f.text();
            return older.len() - older.bytes().zip(left.bytes()).take_while(|(a, b)| a == b).count();
        }
    }
}

/// What the rule costs, not what is wanted.
#[test]
fn a_silent_field_that_fills_up_loses_at_most_a_word() {
    for (in_field, parts) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut lost = [0; 10];
        (1..=1000).for_each(|seed| lost[fills(seed, parts, in_field)] += 1);
        println!("fills in_field {in_field} parts {parts}: 1000 fields by characters lost {lost:?}");
        assert!(lost[0] < 1000);
    }
}

#[test]
fn a_word_the_app_was_silent_about_is_taken_back_only_soon() {
    for (quiet, wait, left) in [(true, 5000, ""), (true, 5001, "the"), (false, 5001, "")] {
        let mut t = typist(Habits { quiet, ..Habits::of(20) }, "");
        commit(&mut t, "the ");
        t.wait(wait);
        t.backspace();
        t.wait(1000);
        assert_eq!((t.f.text(), t.tally.learned), (left.into(), 0), "{wait}");
        // a mark takes one space at most
        commit(&mut t, "the ");
        t.wait(wait);
        t.comma();
        t.wait(1000);
        assert!(t.f.text().ends_with("the, "));
    }
}

#[test]
fn a_mark_that_may_join_a_character_not_shown_is_not_taken_back() {
    let mut t = typist(Habits { window: 0, quiet: true, ..Habits::of(20) }, "a");
    commit(&mut t, "\u{1f3fd}");
    t.wait(1000);
    assert!(t.e.write("", 1, &t.f.proxy).is_none());
}

#[test]
fn after_a_refusal_the_apps_silence_says_nothing_till_another_field() {
    let mut t = typist(Habits { room: 8, quiet: true, ..Habits::of(20) }, "the the");
    commit(&mut t, "the ");
    t.wait(1000);
    t.f.habits.room = 99;
    for taken in [false, true] {
        commit(&mut t, "the ");
        t.wait(1000);
        assert_eq!(t.e.write("", 4, &t.f.proxy).is_some(), taken);
        t.e.start(&t.f.proxy);
        t.wait(1000);
    }
}

#[test]
fn a_space_the_app_has_not_yet_dropped_is_not_taken_back() {
    let mut t = typist(Habits { drops_spaces: true, ..Habits::of(120) }, "");
    commit(&mut t, "word ");
    t.wait(SILENT_MS - 1);
    t.comma();
    t.wait(1000);
    assert_eq!((t.f.text(), t.tally.learned), ("word,".into(), 0));
}

#[test]
fn letters_typed_while_the_app_tells_an_old_state_stay() {
    let mut t = typist(Habits { there: 40, back: 120, stale: true, ..Habits::of(0) }, "");
    commit(&mut t, "你好");
    // the empty field is told at 40, 你好 at 160
    t.wait(120);
    t.letter();
    t.wait(1000);
    assert_eq!(t.bar.as_deref(), Some("x"));
}

#[test]
fn a_word_is_taken_back_though_the_app_shows_less_before_it() {
    let mut t = typist(Habits { window: 8, ..Habits::of(20) }, "Yes, I saw ");
    commit(&mut t, "the ");
    t.wait(2000);
    t.backspace();
    t.wait(1000);
    assert_eq!((t.f.text(), t.tally.undone), ("Yes, I saw ".into(), 1));
}

#[test]
fn a_tap_on_a_line_just_alike_leaves_it() {
    // told too soon after the word it passes for a second telling of that
    for (wait, alike) in [(100, 1), (700, 0)] {
        let mut t = typist(Habits { lines: true, ..Habits::of(20) }, "the \n");
        commit(&mut t, "the ");
        t.wait(wait);
        t.f.tap_alike();
        t.wait(100);
        t.backspace();
        t.wait(1000);
        assert_eq!((t.tally.lost, t.tally.learned, t.tally.alike.min(1)), (0, 0, alike), "{wait}");
    }
}

#[test]
fn letters_typed_before_a_sent_field_is_cleared_stay() {
    let mut t = typist(Habits { sends: true, ..Habits::of(150) }, "你好");
    t.enter();
    t.wait(120);
    t.letter();
    t.wait(1000);
    assert_eq!(t.bar.as_deref(), Some("x"));
}
