//! Pairs, a run on one nine key and the space's slide in a field that refuses, trims, answers late or tells twice, each
//! key by the calls Typing.ets makes: whatever the field does with a write, the user's own text stays.

use crate::editing::{Asks, Editing, FieldEdit, Read};
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Takes {
    All,
    Digits,
    // what fits
    Part(usize),
    // an insert that fits whole
    Whole(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tells {
    Each,
    Twice,
    // several writes as one
    Last,
    Never,
}

struct Field {
    e: Editing,
    now: Rc<Cell<i64>>,
    text: Vec<u16>,
    at: usize,
    takes: Takes,
    tells: Tells,
    // an app held up: its writes wait, reads answer from before them
    held: bool,
    waiting: VecDeque<FieldEdit>,
    places: Vec<usize>,
    // reads answer as it was so many ms ago, whatever it told since: ArkWeb's (measured)
    late: i64,
    was: Vec<(i64, Vec<u16>, usize)>,
    // a deletion made a character at a time, each place told: ArkWeb's (measured)
    stepwise: bool,
}

impl Field {
    /// `ab|c`, its cursor at the bar.
    fn new(shown: &str, takes: Takes, tells: Tells) -> Field {
        let now = Rc::new(Cell::new(10_000));
        let mut e = Editing::with_clock(now.clone());
        let (before, after) = shown.split_once('|').unwrap();
        let at = before.encode_utf16().count();
        e.place(at as i32);
        let text = before.encode_utf16().chain(after.encode_utf16()).collect();
        Field {
            e,
            now,
            text,
            at,
            takes,
            tells,
            held: false,
            waiting: VecDeque::new(),
            places: vec![],
            late: 0,
            was: vec![],
            stepwise: false,
        }
    }

    fn shown(&self) -> String {
        format!("{}|{}", self.part(0..self.at), self.part(self.at..self.text.len()))
    }

    fn part(&self, of: std::ops::Range<usize>) -> String {
        String::from_utf16_lossy(&self.text[of])
    }

    fn insert(&mut self, text: &str) {
        let n = text.encode_utf16().count();
        match self.takes {
            Takes::Digits if !text.chars().all(|c| c.is_ascii_digit()) => return,
            Takes::Whole(max) if self.text.len() + n > max => return,
            _ => {}
        }
        for c in text.encode_utf16() {
            if !matches!(self.takes, Takes::Part(max) if self.text.len() >= max) {
                self.text.insert(self.at, c);
                self.at += 1;
            }
        }
    }

    fn make(&mut self, edits: Vec<FieldEdit>) {
        self.waiting.extend(edits);
        if !self.held {
            self.catch_up();
        }
    }

    fn catch_up(&mut self) {
        self.was.push((self.now.get(), self.text.clone(), self.at));
        while let Some(e) = self.waiting.pop_front() {
            let was = self.at;
            match e.kind.as_str() {
                "insert" => self.insert(&e.text),
                "delete" => {
                    let from = self.at - self.at.min(e.count as usize);
                    if self.stepwise {
                        self.places.extend((from + 1..self.at).rev());
                    }
                    self.text.drain(from..self.at);
                    self.at = from;
                }
                "delete-after" => drop(self.text.drain(self.at..self.text.len().min(self.at + e.count as usize))),
                "move" => self.at = (self.at as i32 + e.count).clamp(0, self.text.len() as i32) as usize,
                // ArkUI's: past the end is the end
                "select" => self.at = self.text.len().min(e.count as usize),
                other => panic!("{other}"),
            }
            if self.at != was {
                self.places.push(self.at);
            }
        }
    }

    fn go_on(&mut self) {
        self.held = false;
        self.catch_up();
    }

    /// Some ms pass, the field telling what it did: as Typing.selectionChanged.
    fn wait(&mut self, ms: i64) {
        self.now.set(self.now.get() + ms);
        for _ in 0..4 {
            let places = std::mem::take(&mut self.places);
            let places: Vec<usize> = match self.tells {
                Tells::Each => places,
                Tells::Twice => places.iter().flat_map(|p| [*p, *p]).collect(),
                Tells::Last => places.last().copied().into_iter().collect(),
                Tells::Never => vec![],
            };
            for at in places {
                self.told(at);
            }
        }
    }

    fn type_all(&mut self, keys: &str, every: i64) {
        for k in keys.chars() {
            if k == '<' {
                self.back()
            } else {
                self.text(&k.to_string())
            }
            self.wait(every);
        }
    }
}

// as Typing.ets
impl Field {
    fn read(&self, asks: Asks) -> (Option<String>, Option<i32>, Option<String>) {
        // as it was before the first write since
        let since = self.was.iter().find(|(when, ..)| self.late > 0 && *when > self.now.get() - self.late);
        let (text, at) = since.map_or((&self.text, self.at), |(_, text, at)| (text, *at));
        (
            asks.before.then(|| String::from_utf16_lossy(&text[..at])),
            asks.before.then_some(at as i32),
            asks.after.then(|| String::from_utf16_lossy(&text[at..text.len().min(at + 2)])),
        )
    }

    fn told(&mut self, at: usize) {
        self.e.moved(at as i32, at as i32);
        if self.e.steps() {
            let (before, cursor, _) = self.read(Asks { before: true, after: false });
            let made = self.e.step(Read { before: before.as_deref(), cursor }, false);
            self.make(made);
        }
    }

    fn text(&mut self, text: &str) {
        self.answer("", text, 0);
    }

    fn answer(&mut self, key: &str, commit: &str, delete: i32) {
        let (before, cursor, after) = self.read(self.e.answer_asks(commit, delete, "", key, true));
        let read = Read { before: before.as_deref(), cursor };
        let made = self.e.answer(commit, delete, "", key, commit, true, read, after.as_deref());
        self.make(made);
    }

    fn back(&mut self) {
        let (before, cursor, after) = self.read(self.e.erase_asks(true));
        let made = self.e.erase(true, Read { before: before.as_deref(), cursor }, after.as_deref());
        self.make(made);
    }

    fn again(&mut self, text: &str, replacing: &str) {
        let (before, cursor, after) = self.read(self.e.erase_asks(true));
        let made = self.e.replace(text, replacing, true, Read { before: before.as_deref(), cursor }, after.as_deref());
        self.make(made);
    }
}

const TELLS: [Tells; 4] = [Tells::Each, Tells::Twice, Tells::Last, Tells::Never];

#[test]
fn a_bracket_refused_leaves_the_text_and_the_cursor() {
    for tells in TELLS {
        for every in [0, 100, 700] {
            for (is, then) in [("12|", "123|"), ("|-5", "3|-5"), ("1|-5", "13|-5")] {
                let mut f = Field::new(is, Takes::Digits, tells);
                f.type_all("(", every);
                assert_eq!(f.shown(), is, "{tells:?} {every}");
                f.type_all("3", every);
                assert_eq!(f.shown(), then, "{tells:?} {every}");
            }
        }
    }
}

#[test]
fn backspace_after_a_bracket_refused_takes_one_before_the_cursor() {
    for tells in TELLS {
        for every in [0, 100, 700] {
            for (is, takes, then) in [
                ("12|", Takes::Part(2), "1|"),
                ("12|", Takes::Whole(2), "1|"),
                ("|-5", Takes::Digits, "|-5"),
                ("|)5", Takes::Digits, "|)5"),
                ("1|)5", Takes::Digits, "|)5"),
            ] {
                let mut f = Field::new(is, takes, tells);
                f.type_all("(<", every);
                assert_eq!(f.shown(), then, "{is} {takes:?} {tells:?} {every}");
            }
        }
    }
}

#[test]
fn the_last_place_of_a_field_takes_the_opener_alone_and_the_cursor_stays_after_it() {
    for tells in TELLS {
        for every in [0, 100, 700] {
            let mut f = Field::new("12|", Takes::Part(3), tells);
            f.type_all("(", every);
            assert_eq!(f.shown(), "12(|", "{tells:?} {every}");
            f.type_all("<", every);
            assert_eq!(f.shown(), "12|", "{tells:?} {every}");
        }
    }
}

#[test]
fn a_pair_is_typed_in_closed_and_taken_back() {
    for tells in TELLS {
        for every in [0, 100, 700] {
            for (keys, then) in [
                ("(a)b", "x(a)b|"),
                ("()b", "x()b|"),
                ("(a", "x(a|)"),
                ("(<", "x|"),
                ("(a<<", "x|"),
                ("((a))b", "x((a))b|"),
                ("(<(a)", "x(a)|"),
                ("((<a)", "x(a)|"),
            ] {
                let mut f = Field::new("x|", Takes::All, tells);
                f.type_all(keys, every);
                assert_eq!(f.shown(), then, "{keys} {tells:?} {every}");
            }
        }
    }
}

// a key's whole pair, as a swipe's text: the cursor between, as one opener's
// @Uat("KB-348")
#[test]
fn a_whole_pair_goes_in_with_the_cursor_between() {
    for tells in TELLS {
        for every in [0, 100, 700] {
            for (texts, then) in [
                (&["“”", "a"][..], "x“a|”"),
                (&["“”", "a", "”"], "x“a”|"),
                (&["“”", "<"], "x|"),
                (&["（）", "（）", "a"], "x（（a|））"),
                (&["\"", "\"\"", "\""], "x \"\"\"|\""),
            ] {
                let mut f = Field::new(if texts[0] == "\"" { "x |" } else { "x|" }, Takes::All, tells);
                for t in texts {
                    if *t == "<" {
                        f.back()
                    } else {
                        f.text(t)
                    }
                    f.wait(every);
                }
                assert_eq!(f.shown(), then, "{texts:?} {tells:?} {every}");
            }
        }
    }
}

// what was typed before it answers is whole and in its order
#[test]
fn an_app_held_up_keeps_what_the_user_wrote() {
    for tells in TELLS {
        for takes in [Takes::All, Takes::Digits, Takes::Part(4), Takes::Whole(4), Takes::Part(5), Takes::Whole(5)] {
            for own in ["12|", "|-5", "1|)5", "(|)", "12|34"] {
                for keys in ["(", "(3", "()", "(<", "(3)", "(3<", "((", "(3<<", "()<"] {
                    let mut f = Field::new(own, takes, tells);
                    f.held = true;
                    f.type_all(keys, 80);
                    f.go_on();
                    f.wait(80);
                    let left = f.shown().replace('|', "");
                    let (before, after) = own.split_once('|').unwrap();
                    let said = format!("{own} {keys} {takes:?} {tells:?}: {}", f.shown());
                    // each ⌫ is the user's own, for one before the cursor
                    let gone = keys.matches('<').count();
                    assert!(left.ends_with(after), "{said}");
                    assert!(left.starts_with(&before[..before.len() - gone.min(before.len())]), "{said}");
                    // what is typed next is before what followed
                    f.type_all("7", 80);
                    assert!(f.part(f.at..f.text.len()).ends_with(after), "{said} then {}", f.shown());
                }
            }
        }
    }
}

#[test]
fn a_mark_that_takes_back_englishs_space_steps_over_the_closer() {
    for tells in TELLS {
        for (open, close) in [("(", ")"), ("[", "]"), ("{", "}"), ("\"", "\"")] {
            let mut f = Field::new("|", Takes::All, tells);
            f.text(open);
            f.wait(100);
            f.answer("", "hello ", 0);
            f.wait(100);
            f.answer(close, &format!("{close} "), 1);
            f.wait(100);
            assert_eq!(f.shown(), format!("{open}hello{close} |"), "{tells:?}");
        }
    }
}

// as Android's: what it put in there may not be ours any more
#[test]
fn a_closer_is_not_stepped_over_once_the_app_started_the_field_again() {
    let typed = |again: bool| {
        let mut f = Field::new("|", Takes::All, Tells::Each);
        f.type_all("(你", 100);
        assert!(!again || f.e.same_field(Read { before: Some("(你"), cursor: Some(2) }));
        f.type_all(")", 100);
        f.shown()
    };
    assert_eq!(typed(false), "(你)|");
    assert_eq!(typed(true), "(你)|)");
}

#[test]
fn a_run_takes_back_only_its_own_letter() {
    for tells in TELLS {
        let mut f = Field::new("x|", Takes::All, tells);
        f.text("a");
        f.wait(100);
        f.again("b", "a");
        f.wait(100);
        assert_eq!(f.shown(), "xb|", "{tells:?}");
        // another field told, or ⌫: the letter is gone
        let mut f = Field::new("x|", Takes::All, tells);
        f.type_all("a<", 100);
        f.again("b", "a");
        assert_eq!(f.shown(), "xb|", "{tells:?}");
        let mut f = Field::new("x|", Takes::Whole(1), tells);
        f.type_all("a", 700);
        f.again("b", "a");
        assert_eq!(f.shown(), "x|", "{tells:?}");
    }
}

#[test]
fn a_run_starting_with_a_bracket_takes_its_closer_back_too() {
    for tells in TELLS {
        for every in [0, 100, 700] {
            let mut f = Field::new("x|", Takes::All, tells);
            f.type_all("(", every);
            f.again("~", "(");
            f.wait(700);
            assert_eq!(f.shown(), "x~|", "{tells:?} {every}");
            // a pair typed whole
            let mut f = Field::new("x|", Takes::All, tells);
            f.text("()");
            f.wait(every);
            f.again("~", "()");
            f.wait(700);
            assert_eq!(f.shown(), "x~|", "{tells:?} {every}: whole");
            // a closer of the user's own stays
            let mut f = Field::new("(|)", Takes::All, tells);
            f.again("~", "(");
            f.wait(700);
            assert_eq!(f.shown(), "~|)", "{tells:?} {every}");
        }
    }
}

#[test]
fn a_pair_typed_right_after_the_spaces_slide_is_kept() {
    for tells in [Tells::Each, Tells::Twice, Tells::Last] {
        let mut f = Field::new("|你好", Takes::All, tells);
        f.e.sliding(1);
        f.at = 2;
        f.places = vec![1, 2];
        f.wait(100);
        f.type_all("（我）", 100);
        assert_eq!(f.shown(), "你好（我）|", "{tells:?}");
    }
}

#[test]
fn a_mark_after_a_candidate_of_two_units_leaves_it_whole() {
    let mut f = Field::new("|", Takes::All, Tells::Each);
    f.type_all("（", 100);
    f.answer("#", "𠀀", 0);
    f.wait(100);
    f.answer(")", "𠀀）", 0);
    f.wait(100);
    assert_eq!(f.shown(), "（𠀀𠀀）|");
}

// English's nine keys: each press the engine's whole word anew, or what the key commits
impl Field {
    fn word(&mut self, commit: &str, word: &str) {
        if !commit.is_empty() {
            let (before, cursor, _) = self.read(Asks { before: true, after: false });
            assert!(self.e.sure(Read { before: before.as_deref(), cursor }), "{}", self.shown());
        }
        let (before, cursor, after) = self.read(self.e.answer_asks(commit, 0, word, "", true));
        let read = Read { before: before.as_deref(), cursor };
        let made = self.e.answer(commit, 0, word, "", "m", true, read, after.as_deref());
        self.make(made);
        assert!(self.e.holds());
    }

    // ArkTS's timer
    fn ask_again(&mut self) {
        for _ in 0..20 {
            self.wait(400);
            if self.e.owes() {
                let (before, cursor, _) = self.read(Asks { before: true, after: false });
                let made = self.e.step(Read { before: before.as_deref(), cursor }, false);
                self.make(made);
            }
        }
    }
}

#[test]
fn englishs_word_is_in_the_field_as_it_is_typed() {
    for tells in TELLS {
        let mut f = Field::new("x |", Takes::All, tells);
        for (word, then) in [("g", "x g|"), ("go", "x go|"), ("goo", "x goo|")] {
            f.word("", word);
            assert_eq!(f.shown(), then, "{tells:?}");
            f.wait(100);
        }
    }
}

#[test]
fn nine_keys_typed_sooner_than_the_field_answers_leave_the_word_meant() {
    for tells in TELLS {
        for free_after in 1..6 {
            let mut f = Field::new("x|y", Takes::All, tells);
            f.held = true;
            for (n, (commit, word)) in
                [("", "i"), ("", "go"), ("", "inn"), ("", "home"), ("home ", ""), ("", "i"), ("", "go")]
                    .iter()
                    .enumerate()
            {
                f.word(commit, word);
                f.wait(if n == free_after { 600 } else { 90 });
                if n == free_after {
                    f.go_on();
                    f.wait(90);
                }
            }
            f.ask_again();
            assert_eq!(f.shown(), "xhome go|y", "{tells:?} {free_after}");
            assert!(!f.e.owes());
        }
    }
}

#[test]
fn nine_keys_in_a_field_read_late_leave_the_word_meant() {
    for tells in [Tells::Each, Tells::Twice, Tells::Last] {
        for every in [40, 90, 140, 300] {
            let mut f = Field::new("x|y", Takes::All, tells);
            f.late = 120;
            for (commit, word) in [("", "i"), ("", "go"), ("", "inn"), ("", "home"), ("", "homes"), ("", "good")] {
                f.word(commit, word);
                f.wait(every);
            }
            f.ask_again();
            assert_eq!(f.shown(), "xgood|y", "{tells:?} {every}");
        }
    }
}

#[test]
fn nine_keys_in_a_field_that_deletes_a_character_at_a_time_leave_the_word_meant() {
    for tells in [Tells::Each, Tells::Twice, Tells::Last] {
        for every in [40, 90, 300] {
            for late in [0, 120] {
                let mut f = Field::new("x |y", Takes::All, tells);
                (f.stepwise, f.late) = (true, late);
                for _ in 0..2 {
                    for (commit, word) in [("", "i"), ("", "in"), ("", "inn"), ("", "good"), ("good ", "")] {
                        f.word(commit, word);
                        f.wait(every);
                    }
                }
                f.ask_again();
                assert_eq!(f.shown(), "x good good |y", "{tells:?} {every} {late}");
            }
        }
    }
}

#[test]
fn a_word_owed_to_a_field_that_takes_no_letters_takes_nothing_of_the_users() {
    for tells in TELLS {
        for every in [0, 100, 700] {
            let mut f = Field::new("12|5", Takes::Digits, tells);
            for word in ["i", "go", "inn", "home"] {
                let (before, cursor, _) = f.read(Asks { before: true, after: false });
                let read = Read { before: before.as_deref(), cursor };
                let made = f.e.answer("", 0, word, "", "m", true, read, None);
                f.make(made);
                f.wait(every);
            }
            f.ask_again();
            assert_eq!(f.shown(), "12|5", "{tells:?} {every}");
        }
    }
}

#[test]
fn backspace_and_return_go_by_the_word_owed() {
    let mut f = Field::new("x|", Takes::All, Tells::Each);
    f.held = true;
    f.word("", "i");
    f.word("", "go");
    f.e.leave();
    f.back();
    f.go_on();
    f.ask_again();
    assert_eq!(f.shown(), "xg|");

    // sent before the field answers: every key is there
    let mut f = Field::new("x|", Takes::All, Tells::Each);
    f.held = true;
    f.word("", "i");
    f.word("", "go");
    let made = f.e.step(Read { before: Some("x"), cursor: Some(1) }, true);
    f.make(made);
    f.go_on();
    assert_eq!(f.shown(), "xio|");
}
