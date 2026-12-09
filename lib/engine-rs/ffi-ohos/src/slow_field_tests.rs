//! English typed into a field that takes its writes and tells its cursor late, never or once for several, is full,
//! refuses, clears itself or gives no text: after every key what is in it is what that key may make of it, so the user's
//! own text is whole, no word is there twice and ⌫ takes one. A field that takes a correction's deletion and refuses the
//! new word whole loses the word: nothing is written again, as its cursor reads the same in one only slow or cleared.

use crate::editing::{Editing, FieldEdit, Read};
use std::cell::Cell;
use std::rc::Rc;

const CORRECTED: [(&str, &str); 4] = [("teh", "the"), ("i", "I"), ("dont", "don't"), ("alot", "a lot")];

// what a field does with an insert it has no room for, or with a space or comma in it
#[derive(Clone, Copy, Debug, PartialEq)]
enum Takes {
    // what fits
    Part,
    Whole,
    // and no space
    NoSpace,
    // what fits, and the app then takes the field's text out: a tag's or a recipient's field
    Clears,
}

#[derive(Clone, Debug)]
struct Text {
    chars: Vec<char>,
    // the word each was typed for (English::id), 0 the user's own text
    by: Vec<u32>,
    // what is selected: from the first to the cursor
    from: usize,
    cursor: usize,
    max: usize,
    takes: Takes,
    // what the app took out
    sent: String,
}

impl PartialEq for Text {
    fn eq(&self, o: &Text) -> bool {
        (&self.chars, self.from, self.cursor, &self.sent) == (&o.chars, o.from, o.cursor, &o.sent)
    }
}

impl Text {
    fn insert(&mut self, text: &str, by: u32) {
        let over = self.chars.len() - (self.cursor - self.from) + text.chars().count() > self.max;
        if (matches!(self.takes, Takes::Whole | Takes::NoSpace) && over)
            || (self.takes == Takes::NoSpace && text.contains(' '))
        {
            return;
        }
        if self.from < self.cursor {
            self.delete(1);
        }
        for c in text.chars() {
            if self.chars.len() < self.max {
                self.chars.insert(self.cursor, c);
                self.by.insert(self.cursor, by);
                self.cursor += 1;
            }
        }
        self.from = self.cursor;
        if self.takes == Takes::Clears && text.contains([' ', ',']) {
            self.sent.extend(self.chars.drain(..));
            self.by.clear();
            (self.from, self.cursor) = (0, 0);
        }
    }

    // the selection, or [n]
    fn delete(&mut self, n: usize) {
        if self.from == self.cursor {
            self.from -= n.min(self.cursor);
        }
        self.chars.drain(self.from..self.cursor);
        self.by.drain(self.from..self.cursor);
        self.cursor = self.from;
    }

    fn before(&self) -> String {
        self.chars[..self.cursor].iter().collect()
    }

    fn with(&self, n: usize, text: &str) -> Text {
        let mut t = self.clone();
        if n > 0 {
            t.delete(n);
        }
        t.insert(text, 0);
        t
    }
}

// English's session, as much of it as changes what it put in (core's english/session.rs)
#[derive(Default)]
struct English {
    // the word's, or the last one's while what went in for it can be taken back
    id: u32,
    word: String,
    // the word typed and what went in for it, its space the last thing typed
    last: Option<(String, String)>,
}

struct Rig {
    e: Editing,
    now: Rc<Cell<i64>>,
    english: English,
    // once every write is made; what reads see by when; the cursors to tell by when
    text: Text,
    seen: Vec<(i64, Text)>,
    tells: Vec<(i64, i32, i32, u32)>,
    // the user's taps and selections, and those the field told
    taps: u32,
    told_taps: u32,
    // a selection read: whether the text goes to its end, and the cursor is there
    to_end: (bool, bool),
    ids: u32,
    // where the writes left the cursor, before the key's own
    e_was: i32,
    // the last word a key was typed for with a tap not told
    tapped: u32,
    takes_ms: i64,
    tells_ms: Option<i64>,
    // whether its cursor can be asked, and its text
    asked: bool,
    gives: bool,
    // a web page's: each write takes [takes_ms] after the last, so a deletion shows before its insert
    each: bool,
    free_at: i64,
    // writes shown at once are told as one, the last
    once: bool,
    // one that clears itself shows what went in first
    shows: bool,
}

impl Rig {
    fn new(text: &str, max: usize, takes_ms: i64, tells_ms: Option<i64>, asked: bool) -> Rig {
        let chars: Vec<char> = text.chars().collect();
        let (from, cursor, by) = (chars.len(), chars.len(), vec![0; chars.len()]);
        let text = Text { chars, by, from, cursor, max, takes: Takes::Part, sent: String::new() };
        let now = Rc::new(Cell::new(0));
        let mut e = Editing::with_clock(now.clone());
        e.place(text.cursor as i32);
        let seen = vec![(0, text.clone())];
        let english = English::default();
        let (tells, to_end) = (Vec::new(), (true, true));
        Rig {
            e,
            now,
            english,
            text,
            seen,
            tells,
            taps: 0,
            told_taps: 0,
            to_end,
            ids: 0,
            e_was: 0,
            tapped: 0,
            takes_ms,
            tells_ms,
            asked,
            gives: true,
            each: false,
            free_at: 0,
            once: false,
            shows: false,
        }
    }

    fn wait(&mut self, ms: i64) {
        let until = self.now.get() + ms;
        while self.tells.first().is_some_and(|t| t.0 <= until) {
            let (at, from, cursor, taps) = self.tells.remove(0);
            self.now.set(at.max(self.now.get()));
            self.told_taps = taps;
            if self.e.moved(from, cursor) {
                self.english = English::default();
            }
        }
        self.now.set(until);
    }

    // read [takes] later, told after that
    fn changed(&mut self, takes: i64) {
        let at = if self.each { self.now.get().max(self.free_at) } else { self.now.get() } + takes;
        self.free_at = at;
        self.seen.push((at, self.text.clone()));
        let (from, cursor) = (self.text.from as i32, self.text.cursor as i32);
        if let Some(ms) = self.tells_ms.filter(|_| self.once) {
            self.tells.retain(|t| t.0 != at + ms);
        }
        self.tells.extend(self.tells_ms.map(|ms| (at + ms, from, cursor, self.taps)));
    }

    // only ⌫ takes one of the user's own characters, or of an older word's but at the place reckoned
    fn make(&mut self, key: &str, id: u32, edits: Vec<FieldEdit>) {
        for e in edits {
            let was = self.text.clone();
            if e.kind == "insert" {
                if self.shows && was.takes == Takes::Clears {
                    self.text.takes = Takes::Part;
                    self.text.insert(&e.text, id);
                    self.changed(self.takes_ms);
                    self.text = was.clone();
                }
                self.text.insert(&e.text, id);
            } else {
                let gone = &was.by[was.cursor.saturating_sub(e.count as usize)..was.cursor];
                // a tap not told, now or as the word was typed, to the same word: Editing::known says why
                let there = self.e_was == was.cursor as i32;
                let alike = (self.taps > self.told_taps && !self.asked) || (self.tapped == id && there);
                let own = gone.iter().all(|by| *by == id || (there && *by > 0)) || (key == "backspace" && e.count == 1);
                assert!(own || alike || was.from < was.cursor, "{key:?} took {} of {:?}", e.count, was.before());
                self.text.delete(e.count as usize);
            }
            if self.text != was {
                self.changed(self.takes_ms);
            }
        }
    }

    fn shown(&self) -> &Text {
        &self.seen.iter().rev().find(|s| s.0 <= self.now.get()).unwrap().1
    }

    fn visible(&self) -> (String, Option<i32>) {
        let t = self.shown();
        let end = |to_end| if to_end { t.cursor } else { t.from };
        let before = if self.gives { end(self.to_end.0) } else { 0 };
        (t.chars[..before].iter().collect(), self.asked.then_some(end(self.to_end.1) as i32))
    }

    // what the keyboard shows is what the user taps in, or selects: read at once, told late
    fn select(&mut self, from: usize, to: usize) {
        // where no text is given the place is all there is: a tap not told, to the place reckoned, is not known
        if !self.gives && self.tells_ms.is_none() {
            return;
        }
        self.wait(self.free_at.max(self.now.get()) - self.now.get());
        self.text.cursor = to.min(self.text.chars.len());
        self.text.from = from.min(self.text.cursor);
        self.taps += 1;
        self.changed(0);
        if !self.gives {
            self.wait(self.tells_ms.unwrap_or(0));
        }
    }

    fn tap(&mut self, at: usize) {
        self.select(at, at);
    }

    fn forget(&mut self) {
        self.english = English::default();
        self.e.leave();
    }

    // as Typing.key
    fn key(&mut self, key: &str) {
        let letter = key.chars().all(|c| c.is_alphabetic() || c == '\'') && key != "backspace";
        let erases = key == "backspace";
        self.e_was = self.e.reckoned();
        let (before, cursor) = self.visible();
        let read = Read { before: Some(&before), cursor };
        let may_change = !letter && !(erases && !self.english.word.is_empty());
        if may_change && !self.e.sure(read) {
            self.forget();
            let edits = if erases { self.e.backspace(Some(&before)) } else { self.e.write(key) };
            return self.make(key, 0, edits);
        }
        let last = self.english.last.take();
        if letter && self.english.word.is_empty() {
            self.ids += 1;
            self.english.id = self.ids;
        }
        let id = self.english.id;
        if self.taps > self.told_taps {
            self.tapped = id;
        }
        let word = &mut self.english.word;
        let (commit, delete) = if letter {
            word.push_str(key);
            (String::new(), 0)
        } else if erases {
            match last {
                _ if word.pop().is_some() => (String::new(), 0),
                Some((typed, put)) if put != format!("{typed} ") => {
                    word.push_str(&typed);
                    (String::new(), put.chars().count() as i32)
                }
                _ => {
                    let edits = self.e.backspace(Some(&before));
                    return self.make(key, 0, edits);
                }
            }
        } else if !word.is_empty() {
            let typed = std::mem::take(word);
            let put = corrected(&typed) + if key == " " { " " } else { ", " };
            if key == " " {
                self.english.last = Some((typed, put.clone()));
            }
            (put, 0)
        } else if last.is_some() {
            (if key == " " { ". " } else { ", " }.to_string(), 1)
        } else {
            (key.to_string(), 0)
        };
        let word = self.english.word.clone();
        let edits = self.e.reply(&commit, delete, &word, key, read);
        self.make(key, id, edits);
        // the engine learns from what it changes
        assert!(self.e.holds() || !may_change, "the engine was given {key:?}, its change not made");
        if !self.e.holds() {
            self.forget();
        }
    }
}

fn corrected(word: &str) -> String {
    CORRECTED.iter().find(|c| c.0 == word).map_or(word, |c| c.1).to_string()
}

// what [key] may make of [t], the last of the user's typing before it [word] or [last]: [t] says what it refuses.
// [shown]: the field as the user saw it, where the app has taken its text out and it does not show yet
fn allowed(t: &Text, shown: &Text, key: &str, word: &str, last: &Option<(String, String)>) -> Vec<Text> {
    let late = shown.sent != t.sent;
    let before = if late { shown.before() } else { t.before() };
    let n = word.chars().count();
    let selected = t.from < t.cursor;
    if key == "backspace" {
        let mut out = vec![t.with(1, "")];
        // what is selected goes, and what comes for it is whole
        if let Some((typed, put)) = last.as_ref().filter(|l| selected || before.ends_with(&l.1)) {
            out.push(t.with(put.chars().count(), typed));
        }
        return out;
    }
    let mut out = vec![t.with(0, key)];
    if key == "," || key == " " {
        let mark = if key == " " { " " } else { ", " };
        if !word.is_empty() && (selected || before.ends_with(word)) {
            out.push(t.with(n, &corrected(word)).with(0, mark));
        }
        // its space may not show yet either, with no text given and the place reckoned passed on the way: a mark more
        if last.is_some() && (selected || late || before.ends_with(' ')) {
            out.push(if key == " " { t.with(1, ".").with(0, " ") } else { t.with(1, ", ") });
        }
        out.push(t.with(0, mark));
    }
    out
}

fn typed(r: &mut Rig, keys: &str, every: i64) {
    for k in keys.chars() {
        let key = k.to_string();
        r.key(if k == '<' { "backspace" } else { &key });
        r.wait(every);
    }
}

fn shown(tells: Option<i64>, asked: bool, keys: &[(&str, i64)]) -> String {
    let mut r = Rig::new("a ", 99, 2, tells, asked);
    for (k, every) in keys {
        typed(&mut r, k, *every);
    }
    r.text.chars.iter().collect()
}

#[test]
fn a_slow_fields_word_is_corrected_where_its_cursor_can_be_asked() {
    for tells in [Some(5), Some(100), Some(300), None] {
        assert_eq!(shown(tells, true, &[("teh ", 80)]), "a the ", "{tells:?}");
        assert_eq!(shown(tells, true, &[("ok  ", 80)]), "a ok. ", "{tells:?}");
    }
    assert_eq!(shown(Some(300), false, &[("teh ", 80)]), "a teh ");
}

#[test]
fn a_correction_not_made_is_not_taken_back() {
    assert_eq!(shown(Some(200), false, &[("dont ", 120), ("", 0), ("<", 900)]), "a dont");
    assert_eq!(shown(Some(200), false, &[("teh", 300), (" ", 100), ("<", 100)]), "a the");
    assert_eq!(shown(None, false, &[("teh ", 1000), ("<", 10)]), "a teh");
    // made and known, it is
    assert_eq!(shown(Some(5), false, &[("teh <", 100)]), "a teh");
}

#[test]
fn backspace_in_a_slow_field_keeps_the_word() {
    let mut r = Rig::new("", 99, 2, Some(200), false);
    typed(&mut r, "sko<i", 150);
    assert_eq!(r.english.word, "ski");
    r.wait(300);
    typed(&mut r, " ", 0);
    assert_eq!(r.text.before(), "ski ");
}

#[test]
fn after_a_correction_the_next_key_may_change_it_at_once() {
    for tells in [Some(5), Some(100), Some(300), None] {
        let cases = [("teh teh ", "the the "), ("teh  ", "the. "), ("teh ,", "the, "), ("teh <", "teh")];
        for (keys, is) in cases {
            assert_eq!(shown(tells, true, &[(keys, 80)]), format!("a {is}"), "{keys:?} {tells:?}");
        }
    }
}

#[test]
fn a_mark_in_the_word_keeps_it() {
    let mut r = Rig::new("", 99, 2, Some(200), false);
    typed(&mut r, "we'll", 100);
    assert_eq!(r.english.word, "we'll");
}

#[test]
fn a_tap_not_told_yet_to_the_users_same_word_leaves_it() {
    for (key, is) in [(" ", "teh  x teh"), ("<", "te x teh")] {
        let mut r = Rig::new("teh x ", 99, 2, Some(100), true);
        typed(&mut r, "teh", 300);
        r.tap(3);
        typed(&mut r, key, 0);
        assert_eq!(r.text.chars.iter().collect::<String>(), is);
    }
}

#[test]
fn a_word_selected_and_not_told_yet_is_typed_over_whole() {
    for to_end in [(true, true), (true, false), (false, true), (false, false)] {
        for asked in [true, false] {
            let mut r = Rig::new("a ", 99, 2, Some(100), asked);
            r.to_end = to_end;
            typed(&mut r, "teh", 300);
            r.select(2, 5);
            typed(&mut r, " ", 0);
            let is = r.text.before();
            assert!(is == "a the " || is == "a  ", "{is:?} {to_end:?} {asked}");
        }
    }
}

// [keys] typed into a field with [start] that refuses what [takes] says
fn refused(start: &str, max: usize, takes: Takes, gives: bool, asked: bool, keys: &str, every: i64) -> String {
    let mut r = Rig::new(start, max, 2, Some(5), asked);
    (r.text.takes, r.gives) = (takes, gives);
    typed(&mut r, keys, every);
    r.wait(300);
    r.text.chars.iter().collect()
}

#[test]
fn a_field_that_takes_no_space_keeps_the_corrected_word() {
    for (gives, asked) in [(true, true), (true, false), (false, true)] {
        for every in [10, 80, 400] {
            let of = |start, max, takes, keys| refused(start, max, takes, gives, asked, keys, every);
            assert_eq!(of("", 99, Takes::NoSpace, "teh "), "the", "{gives} {asked} {every}");
            assert_eq!(of("", 99, Takes::Whole, "teh i "), "the I ", "{gives} {asked} {every}");
            // a new word refused whole is lost, and what was there before it is not
            assert_eq!(of("甲", 99, Takes::NoSpace, "alot "), "甲", "{gives} {asked} {every}");
            assert_eq!(of("a ", 6, Takes::Whole, "dont "), "a  ", "{gives} {asked} {every}");
        }
    }
}

#[test]
fn a_field_that_clears_itself_gets_the_word_once() {
    for (shows, once) in [(false, false), (false, true), (true, false), (true, true)] {
        for (key, sent) in [(" ", "the "), (",", "the, ")] {
            let mut r = Rig::new("", 99, 2, Some(5), true);
            (r.text.takes, r.shows, r.once) = (Takes::Clears, shows, once);
            typed(&mut r, &format!("teh{key}"), 80);
            r.wait(1000);
            typed(&mut r, "ok", 80);
            assert_eq!((r.text.sent.as_str(), r.text.before().as_str()), (sent, "ok"), "{shows} {once}");
        }
    }
}

#[test]
fn a_web_page_that_shows_the_deletion_first_gets_the_word_once() {
    for every in [61, 80, 150, 400] {
        let mut r = Rig::new("a ", 99, 60, Some(0), true);
        r.each = true;
        typed(&mut r, "teh", 400);
        typed(&mut r, " x", every);
        r.wait(1000);
        assert_eq!(r.text.before(), "a the x", "{every}");
    }
}

#[test]
fn after_a_write_that_threw_nothing_of_it_is_written_or_taken_back() {
    for (made, is) in [(0, "a teh"), (1, "a "), (2, "a the")] {
        for (key, then) in [(",", ","), ("x", "x"), ("<", "")] {
            let mut r = Rig::new("a ", 99, 0, Some(5), true);
            typed(&mut r, "teh", 100);
            let edits = r.e.reply("the ", 0, "", " ", Read { before: Some("a teh"), cursor: Some(5) });
            r.make(" ", 1, edits[..made].to_vec());
            // as Typing.write and run, then the next key's write
            r.e.start();
            r.forget();
            r.e.place(r.text.cursor as i32);
            typed(&mut r, key, 0);
            let left = if key == "<" { &is[..is.len() - 1] } else { is };
            assert_eq!(r.text.before(), format!("{left}{then}"), "{made} {key}");
        }
    }
}

#[test]
fn whatever_is_typed_into_whatever_field_each_key_does_what_it_may() {
    let runs = std::env::var("SLOW_FIELD_RUNS").map_or(20_000, |n| n.parse().unwrap());
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    let mut rnd = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 8) as usize % n
    };
    for run in 0..runs {
        let start = ["", "甲乙 ", "甲teh ", "甲i", "xiii", "甲 the "][rnd(6)];
        let max = [99, 99, start.chars().count() + rnd(5)][rnd(3)];
        let tells = [Some(0), Some(30), Some(120), Some(300), Some(2000), None][rnd(6)];
        let takes = [0, 5, 60][rnd(3)];
        let asked = rnd(2) == 0;
        let mut r = Rig::new(start, max, takes, tells, asked);
        r.to_end = (rnd(2) == 0, rnd(2) == 0);
        let spaceless = if start.contains(' ') { Takes::Whole } else { Takes::NoSpace };
        r.text.takes = [Takes::Part, Takes::Part, Takes::Whole, spaceless, Takes::Clears][rnd(5)];
        (r.each, r.once, r.shows) = (rnd(3) == 0, rnd(3) == 0, rnd(2) == 0);
        // refusing and giving no text, it says nothing of what is at the place reckoned
        r.gives = rnd(4) > 0 || max < 99 || r.text.takes == Takes::NoSpace;
        let mut did = format!("run {run}: {start:?} max {max} takes {takes} tells {tells:?} asked {asked}");
        did += &format!(" {:?} gives {} each {} once {}", r.text.takes, r.gives, r.each, r.once);
        did += &format!(" shows {} to_end {:?}:", r.shows, r.to_end);
        for _ in 0..14 {
            let keys: &[&str] = match rnd(11) {
                0..4 => [&["t", "e", "h"], &["d", "o", "n", "t"][..], &["i"], &["a", "l", "o", "t"]][rnd(4)],
                4 | 5 => &[" "],
                6 => &[" ", " "],
                7 => &[","],
                8 => &["backspace"],
                9 => {
                    let to = rnd(r.text.chars.len() + 1);
                    let from = to - rnd(to.min(5) + 1);
                    did += &format!(" select {from}..{to}");
                    r.select(from, to);
                    &[]
                }
                _ => {
                    let at = rnd(r.text.chars.len() + 1);
                    did += &format!(" tap {at}");
                    r.tap(at);
                    &[]
                }
            };
            for key in keys {
                let (was, word, last) = (r.text.clone(), r.english.word.clone(), r.english.last.clone());
                let shown = r.shown().clone();
                did += &format!(" {key:?}");
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.key(key))).is_err() {
                    panic!("{did}");
                }
                let may = allowed(&was, &shown, key, &word, &last);
                assert!(may.contains(&r.text), "{did}\n{was:?}\nto {:?}", r.text);
                let ms = [0, 20, 80, 150, 400, 7000][rnd(6)];
                did += &format!(" {ms}");
                r.wait(ms as i64);
            }
        }
    }
}

// the field's cursor told at [at], every write so far among them
fn told_at(at: i32) -> (Editing, Rc<Cell<i64>>) {
    let now = Rc::new(Cell::new(10_000));
    let mut e = Editing::with_clock(now.clone());
    e.moved(at, at);
    e.place(at);
    (e, now)
}

#[test]
fn a_backspace_swipe_taken_back_deletes_nothing() {
    let (mut e, _) = told_at(4);
    e.begin_select(Some(4), Default::default());
    assert_eq!(e.select(-2).len(), 1);
    e.select(2);
    assert_eq!(e.delete_selected(Default::default()), []);
    e.begin_select(Some(4), Default::default());
    e.select(1);
    assert_eq!(e.delete_selected(Default::default()), []);
    e.begin_select(Some(4), Default::default());
    e.select(-2);
    // told, each selection made
    assert!(!e.moved(2, 4) && !e.moved(4, 4) && !e.moved(2, 4));
    let gone = e.delete_selected(Default::default());
    assert_eq!((gone.len(), gone[0].kind.as_str()), (1, "delete"));
}

#[test]
fn a_backspace_swipe_goes_by_the_cursor_read_or_not_at_all() {
    // a tap not told yet
    let (mut e, _) = told_at(40);
    e.begin_select(Some(5), Default::default());
    let made = e.select(-2);
    assert_eq!((made[0].count, made[0].to), (3, 5));
    // a field that gives no cursor
    for none in [None, Some(-1)] {
        let (mut e, _) = told_at(40);
        e.begin_select(none, Default::default());
        assert!(e.select(-2).is_empty() && e.delete_selected(Default::default()).is_empty());
    }
    // a full field's refused write, told never
    let (mut e, now) = told_at(40);
    e.write("abc");
    e.begin_select(Some(40), Default::default());
    assert!(e.select(-2).is_empty() && e.delete_selected(Default::default()).is_empty());
    now.set(now.get() + 7_000);
    e.begin_select(Some(40), Default::default());
    assert!(e.select(-2).is_empty() && e.delete_selected(Default::default()).is_empty());
    // one only slow to tell
    let (mut e, _) = told_at(40);
    e.write("abc");
    e.begin_select(Some(43), Default::default());
    assert_eq!(e.select(-2)[0].to, 43);
}

#[test]
fn the_spaces_slide_told_late_is_no_move_of_the_users() {
    let (mut e, now) = told_at(10);
    e.sliding(-3);
    now.set(now.get() + 200);
    assert!(!e.moved(7, 7) && e.slid());
    // a tap the other way, one long after, a selection
    assert!(e.moved(20, 20) && !e.slid());
    let (mut e, now) = told_at(10);
    e.sliding(-3);
    now.set(now.get() + 2_000);
    assert!(e.moved(7, 7));
    let (mut e, _) = told_at(10);
    e.sliding(-3);
    assert!(e.moved(3, 7));
    // written after it, at the cursor read again: the slide's places told late, then the write's
    let (mut e, _) = told_at(10);
    e.sliding(-3);
    assert!(!e.placed());
    e.place(7);
    e.write("a");
    assert!(!e.moved(9, 9) && !e.moved(7, 7) && !e.moved(8, 8));
    assert!(e.settled());
}

#[test]
fn english_dropped_takes_its_word_out_of_the_field() {
    let (mut e, _) = told_at(3);
    e.reply("", 0, "hello", "hello", Read::default());
    e.moved(8, 8);
    let made = e.reply("", 0, "", "", Read { before: Some("my hello"), cursor: Some(8) });
    assert_eq!((made.len(), made[0].kind.as_str(), made[0].count), (1, "delete", 5));
}
