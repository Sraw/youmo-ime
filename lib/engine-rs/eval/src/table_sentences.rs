// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `table-sentences`: a table's codes typed on end with no space, 整句连打, through the session the app has.

use crate::args::Options;
use crate::engine::{self, Models, Words, dealt, text_words};
use crate::learner::EvalUser;
use crate::metrics::{percent, percentile};
use crate::sets::{self, HALVES, Sample, of_half};
use crate::table::{PRESETS, dictionary, session};
use crate::table_grouped::{KEYS, groups};
use crate::{Result, ensure, fail, read, write_lines};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use youmo_engine::lattice::char_readings_of;
use youmo_engine::learn::record::kinds;
use youmo_engine::pinyin::{NineKeyLetters, syllables};
use youmo_engine::session::{Action, Context, Session};
use youmo_engine::table::{
    Grouping, NoShared, SharedWords, TableDictionary, TableLanguage, TableOptions, TableSession, TableUser,
};
use youmo_engine::text::{Text, code_point_count, code_points, lossy, u16s};

/// How a sentence is typed: its words by the shortest code each is first of, by their longest, or a character at a time by
/// theirs; mixed, every other word as in full, the rest as in short. A word the table lacks is typed in the fewest it has.
const CODES: [&str; 4] = ["short", "full", "chars", "mixed"];
/// The same where the table has pinyin too (五笔拼音), the rest of the words by their short codes: every fourth word in
/// pinyin, every other, all.
const PINYIN: [(&str, usize); 3] = [("some", 4), ("half", 2), ("pinyin", 1)];
const FIVE: usize = 5;
/// How far a word wanted is looked for among those of its keys.
const LISTED: i32 = 200;
const SEPARATOR: u16 = b'\'' as u16;
/// What placing a table's guesses is told a character is worth, as the app has it.
const PICKED_CHAR: f32 = 0.4;

/// What typing a sentence gave.
struct Went {
    chars: usize,
    keys: usize,
    first: bool,
    five: bool,
    micros: Vec<i64>,
    /// A key put in the middle, and its Backspace.
    middle: Vec<i64>,
    miss: String,
}

struct Typist {
    dictionary: Rc<TableDictionary<'static>>,
    words: Words,
    /// A text to its codes, the shortest first, and whether it is the code's first.
    codes: HashMap<Text, Vec<(Text, bool)>>,
    /// A text to how it is spelt, where most, and its place there.
    spelt: HashMap<Text, (usize, Text)>,
}

impl Typist {
    fn new(table: &str, pinyin: &str) -> Result<Self> {
        let dictionary = dictionary(table)?;
        let mut codes: HashMap<Text, Vec<(Text, bool)>> = HashMap::new();
        let mut spelt: HashMap<Text, (usize, Text)> = HashMap::new();
        let mut place = 0;
        for i in 0..dictionary.size() {
            let code = dictionary.code(i);
            place = if i > 0 && dictionary.code(i - 1) == code { place + 1 } else { 0 };
            if dictionary.is_pinyin(i) {
                let spelling = spelt.entry(dictionary.text(i)).or_insert((place, dictionary.keys_of(i)));
                if place < spelling.0 {
                    *spelling = (place, dictionary.keys_of(i));
                }
            } else if !code.is_empty() && code.iter().all(|&c| dictionary.keys.contains(c)) {
                let first = i == 0 || dictionary.code(i - 1) != code;
                codes.entry(dictionary.text(i)).or_default().push((code, first));
            }
        }
        codes.values_mut().for_each(|c| c.sort_by_key(|c| c.0.len()));
        let data = engine::data(pinyin)?;
        Ok(Typist { dictionary, words: text_words(data, engine::index(data)), codes, spelt })
    }

    fn language<'a>(&'a self, pinyin: &str, models: Option<&'a Models>) -> Result<TableLanguage<'a>> {
        let mut l = TableLanguage::of(&self.words);
        l.coarse = Some(engine::coarse(engine::index(engine::data(pinyin)?)));
        l.reranker = models.and_then(Models::small_picker).map(|p| Box::new(p) as _);
        Ok(l)
    }

    fn code(&self, text: &[u16], how: &str) -> Option<&Text> {
        let codes = self.codes.get(text)?;
        let longest = codes.iter().find(|c| c.0.len() == codes[codes.len() - 1].0.len());
        codes.iter().find(|c| how == "short" && c.1).or(longest).map(|c| &c.0)
    }

    // [text] in the fewest words the table has, the last the longest; only characters where [apart]
    fn fewest(&self, text: &[u16], apart: bool) -> Option<Vec<Text>> {
        let mut best: Vec<Option<(usize, usize)>> = vec![Some((0, 0))];
        for end in 1..=text.len() {
            let of = |from: usize| {
                let word = &text[from..end];
                let known = self.codes.contains_key(word) && (!apart || code_point_count(word) == 1);
                Some((best[from].filter(|_| known)?.0 + 1, from))
            };
            best.push((0..end).filter_map(of).min());
        }
        let (mut out, mut at) = (Vec::new(), text.len());
        while at > 0 {
            let from = best[at]?.1;
            out.push(text[from..at].to_vec());
            at = from;
        }
        out.reverse();
        Some(out)
    }

    /// The words [text] is typed in, each with its code; None with a character the table lacks.
    fn typed(&self, text: &[u16], how: &str) -> Option<Vec<(Text, Text)>> {
        let words = if how == "chars" {
            self.fewest(text, true)?
        } else {
            let ends = self.words.boundaries(text);
            let words = ends.windows(2).map(|w| self.fewest(&text[w[0]..w[1]], false));
            words.collect::<Option<Vec<_>>>()?.concat()
        };
        let way = |at: usize| match how {
            "mixed" => CODES[at % 2],
            _ if CODES.contains(&how) => how,
            _ => "short",
        };
        let coded = |(at, w): (usize, Text)| {
            let pinyin = PINYIN.iter().any(|&(name, every)| name == how && at % every == every - 1);
            let spelling = self.spelt.get(&w).filter(|_| pinyin).map(|s| &s.1);
            let code = spelling.or_else(|| self.code(&w, way(at)))?.clone();
            Some((w, code))
        };
        words.into_iter().enumerate().map(coded).collect()
    }

    fn sentence(
        &self,
        session: &mut TableSession,
        letters: Option<&NineKeyLetters>,
        s: &Sample,
        how: &str,
        puts_in: bool,
    ) -> Option<Went> {
        let expected = u16s(&s.expected);
        let words = self.typed(&expected, how)?;
        let codes: Vec<Text> = words.iter().map(|w| w.1.clone()).collect();
        session.apply(&Action::Context(Context::of(u16s(&s.context))));
        let mut micros = Vec::new();
        let mut committed = Text::new();
        for &c in codes.iter().flatten() {
            let key = Action::key(letters.map_or(c, |l| l.key(c)));
            let started = Instant::now();
            let shown = session.apply(&key);
            micros.push(started.elapsed().as_micros() as i64);
            committed.extend(shown.commit);
        }
        assert!(committed.is_empty(), "{} put in on its own", lossy(&committed));
        let mut read = session.sentences(FIVE);
        if read.is_empty() {
            // one code
            read = session.candidates(0, FIVE as i32).into_iter().map(|c| c.text).collect();
        }
        let first = read.first() == Some(&expected);
        assert_eq!(first, session.candidates(0, 1).first().is_some_and(|c| c.text == expected), "as listed");
        let row = session.apply(&Action::Step(0)).preedit;
        let miss =
            [&lossy(&codes.join(&u16::from(b' '))), &s.expected, &lossy(&row), &lossy(&read.join(&u16::from(b' ')))]
                .map(String::as_str)
                .join("\t");
        let middle = if puts_in { Vec::new() } else { Self::edited(session, &codes, letters) };
        if puts_in {
            Self::put_in(session, &words, letters, s);
        }
        session.apply(&Action::Reset);
        let five = read.contains(&expected);
        let keys = codes.iter().map(Vec::len).sum();
        Some(Went { chars: code_point_count(&expected), keys, first, five, micros, middle, miss })
    }

    // the sentence shown put in, as one who wants [words] does: where its keys are parted otherwise they are typed again
    // with 分词 between the words, and each word that is not the one wanted is changed by a tap; false where one is not
    // listed, and nothing is put in
    fn put_in(
        session: &mut TableSession,
        words: &[(Text, Text)],
        letters: Option<&NineKeyLetters>,
        s: &Sample,
    ) -> bool {
        let mut at = 0;
        let wanted: Vec<(usize, usize, Text)> = words
            .iter()
            .map(|(text, code)| {
                at += code.len();
                (at - code.len(), at, text.clone())
            })
            .collect();
        let expected = words.iter().flat_map(|w| w.0.clone()).collect::<Text>();
        let picked = |session: &mut TableSession, text: &Text| {
            let place = session.candidates(0, LISTED).iter().position(|c| c.text == *text);
            place.map(|p| session.apply(&Action::Pick(p as i32)))
        };
        if session.candidates(0, 1).first().is_some_and(|c| c.text == expected) {
            session.apply(&Action::Select(0));
            return true;
        }
        if wanted.len() == 1 {
            return picked(session, &expected).is_some();
        }
        let ends = |words: &[(usize, usize, Text)]| words.iter().map(|w| w.1).collect::<Vec<_>>();
        if ends(&session.sentence_words()) != ends(&wanted) {
            session.apply(&Action::Reset);
            session.apply(&Action::Context(Context::of(u16s(&s.context))));
            for (k, (_, code)) in words.iter().enumerate() {
                if k > 0 {
                    session.apply(&Action::key(SEPARATOR));
                }
                code.iter().for_each(|&c| _ = session.apply(&Action::key(letters.map_or(c, |l| l.key(c)))));
            }
        }
        for (k, word) in wanted.iter().enumerate() {
            if session.sentence_words().get(k) != Some(word) {
                let part = session.apply(&Action::Step(0)).preedit_syllables.get(k).copied();
                let Some((from, _)) = part else { return false };
                session.apply(&Action::Tap(from));
                if picked(session, &word.2).is_none() {
                    return false;
                }
            }
        }
        session.apply(&Action::Select(0)).commit == expected
    }

    // the times of a key typed in the middle of [codes] and of its Backspace
    fn edited(session: &mut TableSession, codes: &[Text], letters: Option<&NineKeyLetters>) -> Vec<i64> {
        let keys = codes.concat();
        session.apply(&Action::Step(-((keys.len() / 2) as i32)));
        let key = Action::key(letters.map_or(keys[0], |l| l.key(keys[0])));
        let timed = |action: Action| {
            let started = Instant::now();
            session.apply(&action);
            started.elapsed().as_micros() as i64
        };
        [key, Action::Backspace].map(timed).into()
    }
}

/// The user's words learned so far, by the table's rules, as the app shares them.
#[derive(Default)]
struct Learned(RefCell<BTreeMap<Text, Vec<Text>>>);

impl Learned {
    fn read(&self, user: &EvalUser, table: &TableDictionary) {
        let log = user.log();
        let mut own: BTreeMap<Text, Vec<Text>> = BTreeMap::new();
        for text in log.state().mine.keys() {
            if let Some(code) = table.encode(text).filter(|c| !table.contains(c, text)) {
                own.entry(code).or_default().push(text.clone());
            }
        }
        own.values_mut().for_each(|w| w.sort());
        *self.0.borrow_mut() = own;
    }
}

impl SharedWords for Learned {
    fn words(&self, prefix: &[u16]) -> Vec<(Text, Text)> {
        let own = self.0.borrow();
        let own = own.range(prefix.to_vec()..).take_while(|(c, _)| c.starts_with(prefix));
        own.flat_map(|(c, words)| words.iter().map(|w| (c.clone(), w.clone()))).collect()
    }

    fn mine(&self, code: &[u16]) -> Vec<(Text, Text)> {
        self.0.borrow().get(code).into_iter().flatten().map(|w| (code.to_vec(), w.clone())).collect()
    }

    fn under(&self, codes: &[Text]) -> Vec<(Text, Text)> {
        self.mine_under(codes)
    }

    fn leads_anywhere(&self, prefix: &[u16]) -> bool {
        !self.words(prefix).is_empty()
    }

    fn blocked(&self, _: &[u16]) -> bool {
        false
    }

    fn blockable(&self, _: &[u16]) -> bool {
        false
    }
}

// [table]'s own, on [keys]
fn options_of(table: &str, keys: &str) -> Result<TableOptions> {
    let Some(preset) = PRESETS.iter().find(|p| p.0 == table) else { return fail(format!("no table {table}")) };
    let mut options = preset.1();
    if keys != "26" {
        let spec = KEYS.iter().find(|k| k.0 == keys).map_or(keys, |k| k.1);
        let letters = NineKeyLetters::custom(&groups(spec));
        options.grouping = Some(Arc::new(Grouping { letters, by_place: false, picked_char: Some(PICKED_CHAR) }));
    }
    Ok(options)
}

// a row's figures, from how many there are
fn figures(went: &[Option<Went>]) -> String {
    let typed: Vec<&Went> = went.iter().flatten().collect();
    let count = |f: fn(&Went) -> bool| percent(typed.iter().filter(|w| f(w)).count(), typed.len(), 1);
    let sum = |f: fn(&Went) -> usize| typed.iter().map(|w| f(w)).sum::<usize>();
    let times = |f: fn(&Went) -> &[i64]| {
        let mut micros: Vec<i64> = typed.iter().flat_map(|w| f(w)).copied().collect();
        micros.sort_unstable();
        move |p| percentile(&micros, p).unwrap_or(0).to_string()
    };
    let (time, middle) = (times(|w| &w.micros), times(|w| &w.middle));
    let row = [
        typed.len().to_string(),
        (went.len() - typed.len()).to_string(),
        count(|w| w.first),
        count(|w| w.five),
        // and the space that puts the sentence in
        format!("{:.2}", (sum(|w| w.keys) + typed.len()) as f64 / sum(|w| w.chars).max(1) as f64),
        time(50),
        time(95),
        time(99),
        time(100),
        middle(95),
        middle(100),
    ];
    row.join("\t")
}

/// `table-sentences <table.data> <pinyin.data> <set.tsv>`.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let (name, keys) = (o.get("table").unwrap_or("wubi"), o.get("keys").unwrap_or("26"));
    let options = options_of(name, keys)?.in_sentences();
    let tier = o.one_of("tier", &["low", "medium", "high"])?.unwrap_or("low");
    // the app's tables go no further than the small model
    let models = Models::new(o);
    if tier != "low" {
        models.check()?;
        ensure!(models.small().is_some(), "--tier {tier} with --models <dir>");
    }
    let codes = o.get("codes").unwrap_or("short,full,chars,mixed");
    let mut samples = of_half(sets::parse(&read(&operands[2])?)?, o.one_of("half", &HALVES)?);
    samples.truncate(o.count("limit", samples.len())?);
    let models = (tier != "low").then_some(&models);
    if let Some(typed) = o.get("type") {
        let typist = Typist::new(&operands[0], &operands[1])?;
        let mut s = session(
            &typist.dictionary,
            &options,
            Some(typist.language(&operands[1], models)?),
            None,
            Rc::new(NoShared),
        );
        let letters = options.grouping.as_ref().map(|g| &g.letters);
        for c in u16s(typed) {
            let shown = s.apply(&Action::key(letters.map_or(c, |l| l.key(c))));
            let listed: Vec<String> = s.candidates(0, 12).iter().map(|c| lossy(&c.text)).collect();
            println!("{}\t{}", lossy(&shown.preedit), listed.join(" "));
        }
        return Ok(0);
    }
    println!(
        "table\tkeys\tcodes\ttier\thalf\tsentences\tuntyped\tfirst\tfive\tkeys/char\tp50 us\tp95 us\tp99 us\tslowest us\tmiddle p95 us\tmiddle slowest us"
    );
    let half = o.get("half").unwrap_or("all");
    let mut missed = Vec::new();
    let mut told = |how: &str, half: &str, went: &[Option<Went>]| {
        println!("{}", [name, keys, how, tier, half, &figures(went)].join("\t"));
        let of = went.iter().flatten().filter(|w| !w.first);
        missed.extend(of.map(|w| format!("{how}\t{half}\t{}", w.miss)));
    };
    let letters = options.grouping.as_ref().map(|g| &g.letters);
    let learns = o.count("learn", 0)?;
    let other = HALVES.iter().find(|h| **h != half).filter(|_| half != "all");
    let others = match other {
        Some(other) if learns > 0 => of_half(sets::parse(&read(&operands[2])?)?, Some(other)),
        _ => Vec::new(),
    };
    for how in codes.split(',') {
        let known = CODES.contains(&how) || PINYIN.iter().any(|p| p.0 == how && options.pinyin_key.is_none());
        ensure!(known, "{how}: not one of {}, or some, half, pinyin with --table wubipinyin", CODES.join(", "));
        if learns == 0 {
            let went = dealt(&samples, o.threads()?, |mine| {
                let typist = Typist::new(&operands[0], &operands[1])?;
                let language = typist.language(&operands[1], models)?;
                let mut s = session(&typist.dictionary, &options, Some(language), None, Rc::new(NoShared));
                Ok(mine.into_iter().map(|sample| typist.sentence(&mut s, letters, sample, how, false)).collect())
            })?;
            told(how, half, &went);
            continue;
        }
        let typist = Typist::new(&operands[0], &operands[1])?;
        let mut language = typist.language(&operands[1], models)?;
        let data = engine::data(&operands[1])?;
        let mut user = EvalUser::new(data, engine::index(data));
        language.user = TableUser::Lent(Rc::new(RefCell::new(user.side.take())));
        language.scored_by_user = true;
        language.habits = user.habits.clone();
        language.kind = kinds::table(&u16s(name));
        let readings = char_readings_of(&data.dictionary, &data.vocabulary);
        language.pinyin = Box::new(move |t| {
            let each = code_points(t).map(|c| Some(syllables().spelling(*readings.get(&c)?.first()?)));
            Some(u16s(&each.collect::<Option<Vec<_>>>()?.join(" ")))
        });
        let learned = Rc::new(Learned::default());
        let mut s = session(&typist.dictionary, &options, Some(language), None, learned.clone());
        for pass in 1..=learns {
            let mut went = Vec::with_capacity(samples.len());
            for x in &samples {
                learned.read(&user, &typist.dictionary);
                went.push(typist.sentence(&mut s, letters, x, how, true));
            }
            told(how, &format!("{half} {pass}"), &went);
        }
        learned.read(&user, &typist.dictionary);
        println!("words learned: {}", user.log().state().mine.len());
        if let Some(other) = other {
            let went: Vec<_> = others.iter().map(|x| typist.sentence(&mut s, letters, x, how, false)).collect();
            told(how, &format!("{other} after"), &went);
        }
    }
    if let Some(path) = o.get("misses") {
        write_lines(path, missed)?;
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity");

    fn typist(file: &str) -> Typist {
        Typist::new(&format!("{PARITY}/engine/files/engine/table/{file}.data"), &format!("{PARITY}/fixture.data"))
            .unwrap()
    }

    fn typing<'a>(typist: &'a Typist, options: &TableOptions) -> TableSession<'a> {
        let language = typist.language(&format!("{PARITY}/fixture.data"), None).unwrap();
        session(&typist.dictionary, options, Some(language), None, Rc::new(NoShared))
    }

    #[test]
    fn every_code_alone_lists_what_it_lists_with_the_option_off() {
        let tables = [("wbx", "wubi"), ("wbx98", "wubi98"), ("wbpy", "wubipinyin"), ("wbpy98", "wubipinyin98")];
        for (file, table) in tables {
            let typist = typist(file);
            for keys in ["26", "18", "17", "14", "9"] {
                let off = TableOptions { auto_select: false, top_on_next: false, ..options_of(table, keys).unwrap() };
                let (mut a, mut b) = (typing(&typist, &off.clone().in_sentences()), typing(&typist, &off));
                let letters = off.grouping.as_ref().map(|g| &g.letters);
                let mut codes: Vec<Text> = typist.codes.values().flatten().map(|c| c.0.clone()).collect();
                codes.extend(typist.spelt.values().map(|s| s.1.clone()));
                codes.iter_mut().flatten().for_each(|c| *c = letters.map_or(*c, |l| l.key(*c)));
                codes.sort();
                codes.dedup();
                for code in &codes {
                    for &key in code {
                        let key = Action::key(key);
                        assert_eq!(a.apply(&key), b.apply(&key), "{table} on {keys}: {}", lossy(code));
                        let listed = |s: &mut TableSession| s.candidates(0, 1000).into_iter().map(|c| (c.text, c.hint));
                        assert!(listed(&mut a).eq(listed(&mut b)), "{table} on {keys}: {}", lossy(code));
                    }
                    a.apply(&Action::Reset);
                    b.apply(&Action::Reset);
                }
            }
        }
    }

    #[test]
    fn a_sentence_is_typed_by_the_codes_its_way_has_and_found() {
        let typist = typist("wbx");
        // the longest code of each character, each there
        let mut texts: Vec<&Text> = typist.codes.keys().filter(|t| code_point_count(t) == 1).collect();
        texts.sort();
        let two = [texts[0].clone(), texts[texts.len() / 2].clone()].concat();
        let codes: Vec<Text> = typist.typed(&two, "chars").unwrap().into_iter().map(|w| w.1).collect();
        let longest = |t: &Text| typist.codes[t].iter().map(|c| c.0.len()).max();
        assert_eq!(
            codes.iter().map(|c| Some(c.len())).collect::<Vec<_>>(),
            [longest(texts[0]), longest(texts[texts.len() / 2])]
        );
        let mut session = typing(&typist, &options_of("wubi", "26").unwrap().in_sentences());
        let sample = Sample { expected: lossy(&two), ..Sample::default() };
        let went = typist.sentence(&mut session, None, &sample, "chars", false).unwrap();
        assert_eq!((went.keys, went.chars, went.micros.len()), (codes.concat().len(), 2, codes.concat().len()));
    }
}
