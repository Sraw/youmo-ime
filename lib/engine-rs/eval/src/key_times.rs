// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a key costs a user with thousands of words of their own, in a table, 全拼 and 笔画 (`key-times`).

use crate::args::Options;
use crate::learner::choose;
use crate::metrics::percentile;
use crate::sets::{self, Sample};
use crate::strokes::on_screen;
use crate::typist::{self, As, Dice, Files, Keyboard, Order, Table, Unit, World, characters, columns, tier};
use crate::{Result, ensure, read};
use std::time::Instant;
use youmo_engine::runtime::im;
use youmo_engine::runtime::settings::ModelLevel;
use youmo_engine::session::Snapshot;
use youmo_engine::stroke::StrokeKeys;
use youmo_engine::text::{Text, u16s};

const LOOKED: i32 = 50;
/// Strokes of each character of a word typed by 分词.
const WORD_STROKES: usize = 3;
/// Samples typed into one field.
const FIELD: usize = 5;

/// What is typed with.
enum Method {
    Table(Table, Box<Order>),
    Pinyin,
    Strokes,
}

impl Method {
    fn name(&self) -> &'static str {
        match self {
            Method::Table(t, _) => t.name,
            Method::Pinyin => "pinyin",
            Method::Strokes => "strokes",
        }
    }

    fn keyboard(&self, w: &World, level: ModelLevel) -> Keyboard {
        let (listed, own) = match self {
            Method::Table(t, _) => (t.listed, t.own),
            Method::Pinyin => (im::PINYIN, im::PINYIN),
            Method::Strokes => (im::STROKE, im::STROKE),
        };
        w.keyboard(listed, own, &As { level, as_typed: true })
    }
}

/// What the key before did.
#[derive(Clone, Copy, PartialEq)]
enum After {
    Key,
    Commit,
    NewWord,
}

#[derive(Default)]
struct Times {
    keys: Vec<i64>,
    picks: Vec<i64>,
    after_commit: Vec<i64>,
    after_word: Vec<i64>,
    /// 笔画's first 分词 after a commit, which takes in what the commit changed of the user's words.
    split: Vec<i64>,
    /// A 分词 after two characters' strokes or more, which leaves what was listed first.
    later_split: Vec<i64>,
}

struct Timed<'w> {
    k: Keyboard,
    w: &'w World,
    after: After,
    splits: usize,
    times: Times,
}

impl Timed<'_> {
    // what the app reads between keys is no key's time
    fn rest(&mut self) {
        while self.k.engines.read_ahead(&mut || false) {}
    }

    fn key(&mut self, c: u16) -> Snapshot {
        let from = Instant::now();
        let s = self.k.key(c);
        let took = from.elapsed().as_nanos() as i64;
        self.times.keys.push(took);
        match self.after {
            After::Key => {}
            After::Commit => self.times.after_commit.push(took),
            After::NewWord => self.times.after_word.push(took),
        }
        if c == StrokeKeys::SPLIT {
            if self.splits == 0 { &mut self.times.split } else { &mut self.times.later_split }.push(took);
            self.splits += 1;
        }
        self.went(&s);
        s
    }

    // after a key or a pick: what it did, and what the app then reads
    fn went(&mut self, s: &Snapshot) {
        self.after = if s.commit.is_empty() { After::Key } else { After::Commit };
        if !s.commit.is_empty() {
            self.splits = 0;
        }
        self.rest();
    }

    fn pick(&mut self, at: i32) -> Snapshot {
        let from = Instant::now();
        let s = self.k.pick(at);
        self.times.picks.push(from.elapsed().as_nanos() as i64);
        self.went(&s);
        s
    }

    fn drop_code(&mut self) {
        self.k.drop_code();
        self.splits = 0;
        self.after = After::Key;
    }

    /// [text] under [code]; whether it went in.
    fn word(&mut self, code: &[u16], text: &Text) -> bool {
        for &c in code {
            let s = self.key(c);
            if !s.commit.is_empty() {
                return s.commit == *text;
            }
        }
        match self.k.at(text, LOOKED) {
            Some(at) => self.pick(at).commit == *text,
            None => {
                self.drop_code();
                false
            }
        }
    }

    fn order_of(&self, c: &Text) -> Option<Text> {
        let c = char::decode_utf16(c.iter().copied()).next()?.ok()?;
        let order = self.w.strokes.expect("笔画's data").orders_of(c as i32).into_iter().next()?;
        Some(order.into_iter().map(on_screen).collect())
    }

    /// A word by 分词, where it is found so; else its characters, every stroke.
    fn strokes(&mut self, word: &Text) {
        let each = characters(word);
        let Some(orders) = each.iter().map(|c| self.order_of(c)).collect::<Option<Vec<_>>>() else {
            return self.k.other(&youmo_engine::text::lossy(word));
        };
        if each.len() > 1 {
            let first: Vec<&[u16]> = orders.iter().map(|o| &o[..o.len().min(WORD_STROKES)]).collect();
            if self.word(&first.join(&StrokeKeys::SPLIT), word) {
                return;
            }
        }
        for (c, order) in each.iter().zip(&orders) {
            self.word(order, c);
        }
    }

    /// [keys] typed, then [text] put together from the longest pieces shown.
    fn pinyin(&mut self, keys: &str, text: &str) {
        u16s(keys).into_iter().for_each(|c| drop(self.key(c)));
        let text = u16s(text);
        let mut rest = text.as_slice();
        while !rest.is_empty() {
            let shown: Vec<Text> =
                self.k.engines.candidates(im::PINYIN, 0, LOOKED).into_iter().map(|c| c.text).collect();
            let Some(at) = choose(&shown, rest) else { return self.drop_code() };
            self.pick(at as i32);
            rest = &rest[shown[at].len()..];
        }
    }

    /// [word] made the user's: typed twice, split by strokes, else in pinyin, by a table too (a made-up word is learned
    /// from runs only once seen apart, which a few lines do not give; the words are one copy). Whether it is.
    fn new_word(&mut self, method: &Method, (word, reading): &(Text, String)) -> bool {
        match method {
            Method::Strokes => (0..2).for_each(|_| self.strokes(word)),
            _ => {
                let was = std::mem::replace(&mut self.k.im, im::PINYIN);
                let text = youmo_engine::text::lossy(word);
                (0..2).for_each(|_| self.pinyin(&reading.replace(' ', ""), &text));
                self.k.im = was;
                self.k.context(false);
            }
        }
        self.rest();
        self.k.is_own(word)
    }
}

/// [samples] typed on [method], a word new to the user made [new] times on the way.
fn typed(w: &World, method: &Method, k: Keyboard, samples: &[Sample], fresh: &[(Text, String)], new: usize) -> Times {
    let mut t = Timed { k, w, after: After::Key, splits: 0, times: Times::default() };
    let mut dice = Dice::new(1);
    let mut fresh = fresh.iter();
    let every = (samples.len() / new.max(1)).max(1);
    t.k.context(true);
    while t.k.engines.warm_up() {}
    // the first field is typed once before, untimed
    let warm = samples.len().min(FIELD);
    for (i, s) in samples[..warm].iter().chain(samples).enumerate() {
        if i == warm {
            t.times = Times::default();
        }
        if i % FIELD == 0 {
            t.k.context(true);
            t.after = After::Key;
        }
        if i >= warm && i % every == 0 {
            let before = std::mem::take(&mut t.times);
            // tried till one is taken: not every word is the user's once typed
            let made = fresh.by_ref().take(20).any(|word| t.new_word(method, word));
            t.times = before;
            if made {
                t.after = After::NewWord;
            }
        }
        match method {
            Method::Table(_, order) => {
                for unit in w.units(&s.expected, order, &mut dice, 0.0) {
                    match unit {
                        Unit::Word(word) => {
                            let known = order.known(&word).expect("a unit of the table's");
                            t.word(&known.code, &word);
                        }
                        Unit::Other(other) => t.k.other(&other),
                    }
                }
            }
            Method::Pinyin => t.pinyin(&s.input, &s.expected),
            Method::Strokes => w.words(&u16s(&s.expected)).iter().for_each(|word| t.strokes(word)),
        }
    }
    t.times
}

/// `key-times <data dir> <set.tsv>`: alone on the machine, one thread.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let (tables, levels) = (typist::tables(o, "wubi")?, typist::tiers(o, "low")?);
    let own = o.list("own", "0,5000,50000", |_: &usize| true)?;
    let new = o.count("new-words", 50)?;
    let imported = o.count("imported", 0)?;
    let seed = o.count("seed", 1)? as i64;
    let samples = sets::parse(&read(&operands[1])?)?;
    let samples = &samples[..samples.len().min(o.count("limit", 500)?)];
    ensure!(!samples.is_empty(), "a set with no sample");
    let files = Files::read(&operands[0], &levels)?;
    let world = World::new(&files)?.with_strokes()?;
    let most = own.iter().copied().max().unwrap_or(0);
    let words = world.made_up(imported + most + new * 20, seed);
    ensure!(words.len() > imported + most, "only {} words to be made of this data", words.len());
    let (imports, words) = words.split_at(imported);
    let (words, fresh) = words.split_at(most);
    let mut methods = Vec::new();
    for t in tables {
        methods.push(Method::Table(t, Box::new(Order::new(&files, t)?)));
    }
    methods.extend([Method::Pinyin, Method::Strokes]);

    let head = "tier,typed with,own words,what,n,median µs,p95 µs,max µs";
    let mut rows = vec![head.split(',').map(String::from).collect::<Vec<_>>()];
    for level in levels {
        for method in &methods {
            for &n in &own {
                let mut k = method.keyboard(&world, level);
                k.import(imports);
                k.own(&words[..n]);
                let t = typed(&world, method, k, samples, fresh, new);
                let of = [
                    ("a key of a code", t.keys),
                    ("the first after a commit", t.after_commit),
                    ("the first after a new word", t.after_word),
                    ("the first 分词 after a commit", t.split),
                    ("a 分词 after two characters or more", t.later_split),
                    ("a pick", t.picks),
                ];
                for (what, mut each) in of.into_iter().filter(|t| !t.1.is_empty()) {
                    each.sort_unstable();
                    let at = |p| percentile(&each, p).map_or("-".into(), |v| format!("{:.1}", v as f64 / 1000.0));
                    let head = [tier(level).into(), method.name().into(), n.to_string(), what.into()];
                    rows.push(head.into_iter().chain([each.len().to_string(), at(50), at(95), at(100)]).collect());
                }
            }
        }
    }
    print!("{}", columns(&rows));
    Ok(0)
}
