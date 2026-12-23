//! English as KeyboardViewController runs it, its word written into the field letter by letter, in fields of every habit:
//! the field held to a plain model of the text, the words learned to what was typed.

use super::fake_field::{FakeField, Habits, Report, look};
use super::*;
use std::cell::Cell;
use std::rc::Rc;
use youmo_engine::runtime::im::ENGLISH;

#[derive(Clone, Default, Debug)]
struct Reply {
    commit: String,
    delete: usize,
    handed_back: bool,
}

/// What core's English session does, its words made up: the first `b` of a word is a slip for `a`.
#[derive(Default)]
struct English {
    input: String,
    last: String,
    keep: bool,
    /// The word as typed, and what was committed for it.
    corrected: Option<(String, String)>,
    learned: Vec<String>,
}

impl English {
    fn typed(&self) -> String {
        if self.input == "i" { "I".into() } else { self.input.clone() }
    }

    fn correction(&self) -> Option<String> {
        (!self.keep && self.input.len() > 1 && self.input.contains('b')).then(|| self.input.replacen('b', "a", 1))
    }

    fn offered(&self) -> Vec<String> {
        if self.input.is_empty() {
            let after = self.last.ends_with(' ');
            return if after { vec!["cd".into(), "da".into()] } else { Vec::new() };
        }
        let typed = self.typed();
        let mut all: Vec<String> = self.correction().into_iter().collect();
        all.extend([typed.clone(), format!("{typed}cd"), format!("d{}", &typed[1..])]);
        all
    }

    fn commit(&mut self, text: &str, end: &str) -> Reply {
        self.learned.push(text.into());
        self.input.clear();
        self.keep = false;
        self.last = format!("{text}{end}");
        Reply { commit: self.last.clone(), ..Reply::default() }
    }

    fn mark(&mut self, swapped: &str, plain: &str) -> Reply {
        let own =
            self.last.len() > 1 && self.last.ends_with(' ') && !self.last.ends_with(". ") && !self.last.ends_with(", ");
        self.last = if own { swapped.into() } else { String::new() };
        Reply { commit: if own { swapped } else { plain }.into(), delete: usize::from(own), handed_back: false }
    }

    fn key(&mut self, key: &str) -> Reply {
        let undo = self.corrected.take();
        let typed = self.typed();
        let word = self.correction().unwrap_or_else(|| typed.clone());
        let idle = self.input.is_empty();
        match key {
            "backspace" if idle => {
                if let Some((typed, made)) = undo.filter(|u| u.1 == self.last) {
                    self.learned.pop();
                    self.learned.push(typed.clone());
                    self.input = typed;
                    self.keep = true;
                    self.last.clear();
                    return Reply { delete: made.len(), ..Reply::default() };
                }
                self.last.clear();
                Reply { handed_back: true, ..Reply::default() }
            }
            "backspace" => {
                self.input.pop();
                self.last.clear();
                Reply::default()
            }
            "space" if idle => self.mark(". ", " "),
            "," if idle => self.mark(", ", ","),
            "," => self.commit(&word, ", "),
            "space" => {
                let r = self.commit(&word, " ");
                self.corrected = (word != typed).then_some((typed, r.commit.clone()));
                r
            }
            "enter" => {
                self.input.clear();
                self.last.clear();
                Reply { commit: typed, handed_back: true, ..Reply::default() }
            }
            letter => {
                self.input.push_str(letter);
                Reply::default()
            }
        }
    }

    fn pick(&mut self, text: &str) -> Reply {
        self.corrected = None;
        self.commit(text, " ")
    }

    fn reset(&mut self) {
        *self = English { learned: std::mem::take(&mut self.learned), ..English::default() };
    }
}

#[derive(Default, Debug)]
struct Tally {
    /// The engine deleted text not of the word it changed: though the app had told enough, or had not.
    lost: usize,
    untold: usize,
    /// It learned from a word that was not there, likewise.
    mislearned: usize,
    mislearned_untold: usize,
    /// It learned, and its deletion was refused.
    refused: usize,
    /// The word being typed forgotten with nothing done but typing.
    dropped: usize,
    /// Keys that go on a word after a pause of [UNHEARD_MS] or more, and those at which the word was dropped for it.
    pauses: usize,
    paused: usize,
    /// Slips at a space, and those corrected; slips in a word dropped for a pause, never corrected.
    slips: usize,
    fixed: usize,
    slips_paused: usize,
    /// Picks, and those taken.
    picks: usize,
    picked: usize,
}

struct Board {
    e: Editing,
    f: FakeField,
    clock: Rc<Cell<i64>>,
    english: English,
    ask_again: Option<i64>,
    /// The word typed, or last committed, by number: what the engine may delete from.
    unit: u32,
    tally: Tally,
    /// The text as typed into a plain field, and the word typed there last.
    before: String,
    typed: String,
    /// That word was dropped for a pause, or by a pick over letters no longer the engine's.
    paused: bool,
    /// When the user or the app last did something but type.
    others: i64,
    /// When the keyboard last wrote, and the engine in place of something.
    wrote: i64,
    replaced: i64,
    /// Looks made, and keys pressed.
    looks: usize,
    keys: usize,
}

impl Board {
    fn new(habits: Habits, before: &str) -> Self {
        let f = FakeField::new(habits, before, "");
        let clock = Rc::new(Cell::new(0));
        let c = clock.clone();
        let mut e = Editing::clocked(Box::new(move || c.get()));
        e.start(&f.proxy);
        let mut b = Board {
            e,
            f,
            clock,
            english: English::default(),
            ask_again: None,
            unit: 1,
            tally: Tally::default(),
            before: before.into(),
            typed: String::new(),
            paused: false,
            others: i64::MIN / 2,
            wrote: 0,
            replaced: 0,
            looks: 0,
            keys: 0,
        };
        b.wait(1000);
        b
    }

    fn wait(&mut self, ms: i64) {
        let until = self.clock.get() + ms;
        loop {
            let stop = self.ask_again.map_or(until, |a| a.min(until));
            while let Some(r) = self.f.next(stop) {
                self.clock.set(self.f.now);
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
        self.f.proxy = r.shown;
        self.tell(if self.f.habits.twice && !r.again { News::Selection } else { News::Text });
    }

    fn tell(&mut self, news: News) {
        match self.e.told(&self.f.proxy, news) {
            Told::Own => {}
            Told::Later(ms) => {
                let at = self.clock.get() + ms;
                self.ask_again = Some(self.ask_again.map_or(at, |a| a.min(at)));
            }
            Told::Moved => self.drop(),
        }
    }

    /// The app's doings not all told to the keyboard yet, or never.
    fn secret(&self) -> bool {
        let now = self.clock.get();
        self.f.habits.window == 0
            || self.f.habits.there + self.f.habits.back > SILENT_MS
            || self.f.others_told >= now
            || self.f.refused.values().any(|t| *t >= now)
    }

    fn count_taken(&mut self) {
        for t in std::mem::take(&mut self.f.taken) {
            if t.letters.iter().any(|l| l.1 != t.word) {
                *(if self.secret() || self.f.others_told > self.replaced {
                    &mut self.tally.untold
                } else {
                    &mut self.tally.lost
                }) += 1;
            }
        }
    }

    fn drop(&mut self) {
        self.drop_for(false);
    }

    /// [paused]: by the rule for a word unheard over a pause.
    fn drop_for(&mut self, paused: bool) {
        // a correction asked for before the app could have refused the letters
        let soon = self.clock.get() - self.wrote < SILENT_MS
            && (self.english.correction().is_some() || self.english.input == "i");
        let counted =
            !self.english.input.is_empty() && self.others < self.clock.get() - 3000 && !self.mid_word() && !soon;
        // the rest of a word dropped for a pause goes on letters the engine does not know: dropped again at its end
        if counted && !self.paused {
            *(if paused { &mut self.tally.paused } else { &mut self.tally.dropped }) += 1;
        }
        self.paused |= paused;
        self.english.reset();
    }

    fn reground(&mut self, key: Option<&str>, picked: Option<&str>, wanted: bool) -> bool {
        let composing = !self.english.input.is_empty();
        let mut ready = self.e.ask(&self.f.proxy, ENGLISH, key, picked, composing, wanted);
        if ready == Ready::Look {
            self.looks += 1;
            look(&mut self.e, &mut self.f, &self.clock);
            ready = self.e.ask(&self.f.proxy, ENGLISH, key, picked, composing, wanted);
            assert_ne!(ready, Ready::Look, "one look at most");
        }
        if ready == Ready::Reset {
            let goes_on = key.is_some_and(|k| (k.len() == 1 && k != ",") || k == "backspace");
            self.drop_for(composing && goes_on && !self.e.heard && self.clock.get() - self.e.edited_at >= UNHEARD_MS);
        }
        matches!(ready, Ready::Go | Ready::Unseen(_))
    }

    /// The letters typed go on others, not the engine's.
    fn mid_word(&self) -> bool {
        self.before.strip_suffix(&self.typed).is_some_and(mid_word)
    }

    /// As the controller's apply; false where refused.
    fn apply(&mut self, r: &Reply) -> bool {
        let typed = self.english.input.clone();
        let Some(writes) = self.e.reply(&r.commit, &typed, r.delete as i32, &self.english.offered(), &self.f.proxy)
        else {
            self.drop();
            return false;
        };
        // a Backspace that leaves the rest of the word is the user's
        let engines = r.delete > 0 || !r.commit.is_empty();
        self.replaced = if engines { self.clock.get() } else { self.replaced };
        self.wrote = self.clock.get();
        self.f.make(&writes, self.unit, engines.then_some(self.unit));
        true
    }

    /// Before the engine learns [word] from what is in the field; [whole]: by itself, not for a pick the user made.
    fn learns(&mut self, word: &str, whole: bool) {
        let there = self.f.settled();
        if there.strip_suffix(word).is_none_or(|b| whole && mid_word(b)) {
            let secret = self.secret();
            *(if secret { &mut self.tally.mislearned_untold } else { &mut self.tally.mislearned }) += 1;
        }
    }

    /// [key] sent as the controller sends it, and the plain text as it should leave it.
    fn press(&mut self, key: &str) {
        self.keys += 1;
        let letter = key.len() == 1 && key != ",";
        if letter && self.typed.is_empty() {
            self.paused = false;
        }
        let on = letter || key == "backspace";
        self.tally.pauses += usize::from(on && !self.typed.is_empty() && self.clock.get() - self.wrote >= UNHEARD_MS);
        let slip = key == "space" && self.typed.len() > 1 && self.typed.contains('b') && !self.mid_word();
        self.tally.slips_paused += usize::from(slip && self.paused);
        let slip = slip && !self.paused;
        self.tally.slips += usize::from(slip);
        self.reground(Some(key), None, false);
        for _ in 0..2 {
            let was = self.english.input.clone();
            let learned = self.english.learned.len();
            if was.is_empty() && letter {
                self.unit += 1;
            }
            if !was.is_empty() && ["space", ","].contains(&key) {
                self.learns(&was, true);
            }
            let r = self.english.key(key);
            if !self.apply(&r) {
                // the plain text is as if it had not been asked
                self.tally.refused += usize::from(self.english.learned.len() != learned || key == "backspace");
                continue;
            }
            let undone = r.delete > 1;
            if letter {
                self.before += key;
                self.typed += key;
            } else if undone {
                self.before.truncate(self.before.len() - r.delete);
                self.typed = self.english.input.clone();
                self.before += &self.typed;
            } else if key == "backspace" {
                self.before.pop();
                self.typed.pop();
            } else {
                self.before.truncate(self.before.len().saturating_sub(was.len() + r.delete));
                self.before += &r.commit;
                self.typed.clear();
            }
            self.tally.fixed += usize::from(slip && r.commit.contains('a') && !r.commit.contains(&was));
            if r.handed_back {
                let writes = match key {
                    "backspace" => self.e.backspace(&self.f.proxy),
                    _ => self.e.enter("\n", &self.f.proxy),
                };
                if key == "enter" {
                    self.before += "\n";
                }
                self.f.make(&writes, 0, None);
            }
            return;
        }
        unreachable!("{key} refused twice");
    }

    fn pick(&mut self, i: usize) {
        let bar = self.english.offered();
        let Some(text) = bar.get(i).cloned() else { return };
        self.tally.picks += 1;
        // letters no longer the engine's: the word was lost before, and this counts as a pick not taken, the rest of the
        // word as one's dropped for a pause
        let was = self.paused;
        self.paused |= self.e.own < units(&self.english.input).len();
        if !self.reground(None, Some(&text), true) {
            if !self.english.input.is_empty() {
                self.paused = was;
            }
            return;
        }
        let was = self.english.input.clone();
        if !was.is_empty() {
            self.learns(&was, false);
        }
        let r = self.english.pick(&text);
        if self.apply(&r) {
            self.tally.picked += 1;
            self.before.truncate(self.before.len().saturating_sub(was.len()));
            self.before += &r.commit;
            self.typed.clear();
        } else {
            self.tally.refused += 1;
        }
    }

    /// 🌐 to another input method, its first key then back: the word goes in as Return commits it.
    fn leave(&mut self) {
        self.reground(None, None, true);
        let typed = self.english.typed();
        let r = Reply { commit: typed.clone(), ..Reply::default() };
        self.english.reset();
        if self.apply(&r) && typed == "I" {
            self.before.pop();
            self.before += "I";
        }
        self.typed.clear();
    }

    /// Past the engine.
    fn symbol(&mut self, text: &str) {
        let writes = self.e.type_text(text, &self.f.proxy);
        self.f.make(&writes, 0, None);
        self.before += text;
        self.typed.clear();
        let others = std::mem::replace(&mut self.others, self.clock.get());
        self.reground(Some(text), None, false);
        self.others = others;
    }

    fn clear(&mut self) {
        self.f.clear();
        self.others = self.clock.get();
        self.typed.clear();
    }

    fn tap(&mut self, from: usize, to: usize) {
        self.f.select(from, to);
        self.others = self.clock.get();
        self.typed.clear();
    }

    fn word(&mut self, letters: &str, apart: i64) {
        for c in letters.chars() {
            self.press(&c.to_string());
            self.wait(apart);
        }
    }
}

fn quiet(round_trip: i64) -> Habits {
    Habits { quiet: true, ..Habits::of(round_trip) }
}

#[test]
fn a_sent_message_does_not_start_the_next_word() {
    for next in [40, 150, 400, 700] {
        let mut b = Board::new(quiet(20), "");
        b.word("co", 100);
        b.wait(200);
        b.f.clear();
        b.wait(next);
        b.word("ad", 100);
        b.press("space");
        b.wait(1000);
        assert_eq!(b.f.text(), "ad ", "{next}");
        assert!(!b.english.learned.contains(&"coad".to_string()), "{next}: {:?}", b.english.learned);
    }
}

#[test]
fn backspace_leaves_the_engine_the_rest_of_the_word() {
    let mut b = Board::new(quiet(20), "x ");
    b.word("rec", 100);
    b.press("w");
    b.wait(30);
    b.press("e");
    b.wait(300);
    for _ in 0..2 {
        b.press("backspace");
        b.wait(100);
    }
    assert_eq!((b.english.input.as_str(), b.f.text().as_str()), ("rec", "x rec"));
}

#[test]
fn backspace_held_goes_through_the_word() {
    for every in [57, 59, 60, 61] {
        let mut b = Board::new(quiet(20), "x ");
        b.word("international", 100);
        for _ in 0..13 {
            assert!(!b.english.input.is_empty(), "stopped at {} of every {every} ms", b.f.text());
            b.press("backspace");
            b.wait(every);
        }
        b.wait(300);
        assert_eq!((b.english.input.as_str(), b.f.text().as_str()), ("", "x "));
    }
}

#[test]
fn a_prediction_goes_in_after_letters_typed_fast() {
    let mut b = Board::new(quiet(20), "");
    b.word("cad", 30);
    b.wait(100);
    b.press("space");
    b.wait(500);
    b.pick(0);
    b.wait(500);
    assert_eq!(b.f.text(), "cad cd ");
}

#[test]
fn a_candidate_goes_in_after_letters_typed_fast() {
    let mut b = Board::new(quiet(20), "x ");
    b.word("cb", 100);
    b.word("dc", 30);
    b.wait(300);
    b.pick(0);
    b.wait(500);
    assert_eq!((b.f.text().as_str(), b.tally.refused), ("x cadc ", 0));
}

#[test]
fn a_sent_message_is_known_before_the_next_starts() {
    for since in [20, 150, 300] {
        let mut b = Board::new(Habits { twice: true, ..quiet(20) }, "");
        b.word("co", 100);
        b.wait(since);
        b.f.clear();
        b.wait(100);
        assert!(b.english.input.is_empty(), "{since}");
    }
}

#[test]
fn a_page_that_clears_its_field_untold_gets_the_next_word_as_typed() {
    let mut b = Board::new(quiet(20), "");
    b.word("co", 100);
    b.wait(1500);
    b.f.clear_untold();
    b.word("cb", 300);
    b.press("space");
    b.wait(1000);
    assert_eq!(b.f.text(), "cb ");
    assert!(!b.english.learned.iter().any(|w| w.contains("cb")), "{:?}", b.english.learned);
    // one typed with pauses short of the rule's in a field that never tells is still corrected, one with a longer not
    let mut b = Board::new(quiet(20), "x ");
    b.word("cb", UNHEARD_MS - 10);
    b.press("space");
    b.wait(500);
    assert_eq!(b.f.text(), "x ca ");
    b.word("cb", UNHEARD_MS);
    b.press("space");
    b.wait(500);
    assert_eq!(b.f.text(), "x ca cb ");
    assert!(!b.english.learned.iter().any(|w| w.contains('b')), "{:?}", b.english.learned);
    // and one ended after a pause
    b.word("cb", 100);
    b.wait(2000);
    b.press("space");
    b.wait(500);
    assert_eq!(b.f.text(), "x ca cb ca ");
}

#[test]
fn a_message_sent_and_the_next_begun_soon_after_in_a_page_that_clears_untold() {
    // begun [UNHEARD_MS] or more after the last letter, the next message is typed as is; begun sooner, the field still
    // gets the letters typed but the engine takes them for the old word and learns it: the risk taken (072-pending)
    for (gap, learned) in [(UNHEARD_MS - 10, vec!["okyes".to_string()]), (UNHEARD_MS, vec![])] {
        let mut b = Board::new(quiet(20), "");
        b.word("ok", 100);
        b.wait(gap - 100);
        b.f.clear_untold();
        b.word("yes", 100);
        b.press("space");
        b.wait(1000);
        assert_eq!(b.f.text(), "yes ", "{gap}");
        assert_eq!(b.english.learned, learned, "{gap}");
    }
}

#[test]
fn a_field_that_tells_of_each_letter_corrects_a_word_typed_slowly() {
    let mut b = Board::new(Habits::of(20), "x ");
    b.word("cb", 2000);
    b.press("space");
    b.wait(500);
    assert_eq!(b.f.text(), "x ca ");
}

#[test]
fn a_candidate_that_may_not_replace_the_letters_leaves_the_bar() {
    let mut b = Board::new(quiet(20), "x ");
    b.word("cb", 100);
    b.press("d");
    b.wait(30);
    // only just typed, they are looked for
    b.pick(0);
    b.wait(500);
    assert_eq!((b.f.text().as_str(), b.looks), ("x cad ", 1));
    // one that goes on from them needs none
    b.word("cbd", 100);
    b.pick(2);
    b.wait(500);
    assert_eq!((b.f.text().as_str(), b.looks), ("x cad cbdcd ", 1));
    // the app shows the field as it was before them: perhaps late
    b.word("cb", 100);
    b.f.proxy = Context { before: units("x cad cbdcd "), ..Context::default() };
    b.tell(News::Text);
    b.pick(1);
    assert_eq!((b.tally.picked, b.english.input.as_str()), (2, "cb"));
    // refused by a full field
    let mut b = Board::new(Habits { room: 7, ..quiet(20) }, "xbc xbc");
    b.word("cb", 100);
    b.pick(0);
    b.wait(500);
    assert_eq!((b.tally.picked, b.f.text().as_str()), (0, "xbc xbc"));
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum App {
    /// It takes what is typed, and only the keyboard changes it.
    Quiet,
    /// A web page: the same, and a move told twice.
    Web,
    /// It tells of each change.
    Telling,
    Odd,
}

/// Forty doings in a field.
fn run(seed: u64, round_trip: i64, app: App) -> Board {
    let plain = app != App::Odd;
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut pick = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 33) as usize % n
    };
    let untold = [App::Quiet, App::Web].contains(&app);
    let quiet = untold || (!plain && pick(4) > 0);
    let mut h = Habits { quiet, mute: app == App::Web, web: app == App::Web, ..Habits::of(round_trip) };
    if !plain {
        h.stale = pick(4) == 0;
        h.room = [usize::MAX, usize::MAX, 9, 14][pick(4)];
        h.parts = pick(2) == 0;
        h.drops_spaces = pick(6) == 0;
        h.rewrites = pick(6) == 0;
        h.sends = pick(3) == 0;
        h.window = [usize::MAX, usize::MAX, usize::MAX, 0, 12][pick(5)];
        h.lines = pick(3) == 0;
        h.twice = pick(4) == 0;
        h.mute = pick(6) == 0;
        h.web = pick(3) == 0;
        h.pinned = pick(8) == 0;
    }
    let mut b = Board::new(h, ["", "ca ", "ab", "你好", "cab cab "][pick(5)]);
    for _ in 0..40 {
        // two thumbs, one, a thought
        b.wait([20, 35, 55, 59, 60, 90, 130, 200, 200, 700, 1200][pick(11)] as i64 + pick(3) as i64);
        match pick(24) {
            0..=10 => {
                for _ in 0..1 + pick(4) {
                    b.press(["a", "b", "c", "i", "d"][pick(5)]);
                    b.wait(20 + pick(181) as i64);
                }
            }
            11..=14 => b.press("space"),
            15 => b.press(","),
            16 => b.press("enter"),
            17 | 18 => b.press("backspace"),
            19 => {
                for _ in 0..2 + pick(8) {
                    b.press("backspace");
                    b.wait(57 + pick(6) as i64);
                }
            }
            20 | 21 => b.pick(pick(4)),
            22 => b.leave(),
            _ if plain => b.symbol("☆"),
            _ => match pick(4) {
                0 | 1 => b.clear(),
                2 => b.symbol("☆"),
                _ => {
                    let n = b.f.places().len();
                    let from = pick(n);
                    b.tap(from, if pick(4) == 0 { from + pick(n - from) } else { from });
                }
            },
        }
    }
    b.wait(3000);
    b
}

#[test]
fn the_field_has_what_was_typed_and_the_engine_learns_nothing_else() {
    let runs = std::env::var("YOUMO_FIELD_RUNS").map_or(200, |n| n.parse().expect("a number"));
    let mut bad = 0;
    for app in [App::Quiet, App::Web, App::Telling, App::Odd] {
        let plain = app != App::Odd;
        let silent = [App::Quiet, App::Web].contains(&app);
        for round_trip in [20, 60, 120, 250] {
            // the runs with each, and the first of them
            let (mut n, mut first) = ([0; 7], [0; 7]);
            let (mut slips, mut fixed, mut picks, mut picked) = (0, 0, 0, 0);
            let (mut pauses, mut paused, mut slips_paused) = (0, 0, 0);
            let (mut looks, mut keys) = (0, 0);
            for seed in 1..=runs {
                let b = run(seed, round_trip, app);
                let t = &b.tally;
                let wrong = usize::from(plain && b.f.text() != b.before);
                let counts = [t.lost, t.mislearned, t.refused, wrong, t.dropped, t.untold, t.mislearned_untold];
                for (i, _) in counts.iter().enumerate().filter(|c| *c.1 > 0) {
                    n[i] += 1;
                    if first[i] == 0 {
                        first[i] = seed;
                    }
                }
                slips += t.slips;
                fixed += t.fixed;
                picks += t.picks;
                picked += t.picked;
                pauses += t.pauses;
                paused += t.paused;
                slips_paused += t.slips_paused;
                looks += b.looks;
                keys += b.keys;
            }
            println!(
                "words {app:?} {round_trip} ms, {runs} runs, looks at {looks} of {keys} keys: lost, mislearned, refused, wrong, dropped, untold, \
                 mislearned untold {n:?} first {first:?}; fixed {fixed} of {slips}, picked {picked} of {picks}; \
                 dropped for a pause {paused} of {pauses}, slips there {slips_paused}"
            );
            // a field that tells of each letter is heard before the pause is over
            assert!(app != App::Telling || round_trip >= UNHEARD_MS || paused == 0, "{round_trip}: {paused}");
            bad += n[..4].iter().sum::<usize>();
            let untold = (n[5], n[6]);
            let runs = runs as usize;
            // what the rule costs where the app does not tell in time, not what is wanted: per 1000 runs, measured in
            // 3000 at most 1 and 2.7 (Quiet, Telling), 1.7 and 135 (Odd; 0 and 175 in the first 200)
            let (lost, mislearned) = match app {
                App::Quiet | App::Web => (0, usize::from(round_trip > 120)),
                App::Telling => (0, usize::from(round_trip > SILENT_MS) * 3),
                App::Odd => (usize::from(round_trip > SILENT_MS) * 5, 200),
            };
            assert!(
                untold.0 * 1000 <= runs * lost && untold.1 * 1000 <= runs * mislearned,
                "{app:?} {round_trip}: {untold:?}"
            );
            assert!(
                !silent || round_trip > 120 || picked * 20 >= picks * 19,
                "{round_trip}: picked {picked} of {picks}"
            );
            // told late of each letter the engine cannot tell one refused, and leaves the word as typed
            if plain && round_trip <= if app == App::Quiet { 120 } else { SILENT_MS } {
                // a look's moves are told late too, in the middle of the next word
                let dropped = n[4] * if round_trip <= if app == App::Web { 20 } else { SILENT_MS } { 50 } else { 20 };
                assert!(dropped <= runs && fixed * 10 >= slips * 9, "{app:?} {round_trip}: {n:?} {fixed} of {slips}");
            }
        }
    }
    assert_eq!(bad, 0);
}

#[test]
fn a_pick_over_letters_no_longer_surely_the_engines_empties_the_bar() {
    // a tap where the cursor was already: the word shows as before, but it may be another just like it
    let mut b = Board::new(quiet(20), "x ");
    b.word("cb", 100);
    b.wait(1000);
    b.tap(4, 4);
    b.wait(1000);
    assert_eq!(b.english.input, "cb");
    b.pick(0);
    b.wait(500);
    assert_eq!((b.f.text().as_str(), b.english.input.as_str(), b.tally.picked), ("x cb", "", 0));
}

/// As typed_fields' `fills`, English's letters in the field as they are typed.
fn fills(seed: u64, parts: bool, web: bool) -> (usize, usize) {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut pick = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 33) as usize % n
    };
    let mut b = Board::new(Habits { room: 20 + pick(40), parts, web, mute: true, ..quiet(20) }, "hello ");
    loop {
        let older = b.f.text();
        let lost = |b: &Board| older.len() - older.bytes().zip(b.f.text().bytes()).take_while(|(a, b)| a == b).count();
        for _ in 0..2 + pick(7) {
            b.wait(100 + pick(200) as i64);
            b.press("b");
        }
        b.wait(100 + pick(200) as i64);
        b.press("space");
        b.wait(300 + pick(2000) as i64);
        if b.f.text() != b.before {
            let engine = lost(&b);
            b.press("backspace");
            b.wait(1000);
            return (engine, lost(&b));
        }
    }
}

#[test]
fn a_silent_field_that_fills_up_loses_nothing_to_the_engine() {
    for (web, parts) in [(true, true), (true, false), (false, true), (false, false)] {
        for seed in 1..=1000 {
            let (engine, user) = fills(seed, parts, web);
            // the one character the user's own Backspace asks for
            assert!(engine == 0 && user <= 1, "{web} {parts} {seed}: {engine} {user}");
        }
    }
}
