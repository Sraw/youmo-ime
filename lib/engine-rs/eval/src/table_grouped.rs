// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A table typed on keys of several letters (`table-grouped`): whole sentences, a word at a time, through the session
//! the app has. On the 26 keys by `table`'s own cut (`--typing table`) it gives that command's numbers.

use crate::args::Options;
use crate::engine::{self, Models, Words, dealt, text_words};
use crate::learner::{StepClock, silent};
use crate::metrics::{percent, percentile};
use crate::random::Random;
use crate::sets::{self, HALVES, Sample, of_half};
use crate::table::{PRESETS, TableRun, dictionary, session, texts};
use crate::touch::{TouchSim, with_places};
use crate::{Result, ensure, fail, read, write_lines};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use youmo_engine::data::PinyinData;
use youmo_engine::learn::Habits;
use youmo_engine::learn::habits::LogHabits;
use youmo_engine::learn::log::{LearnLog, LogOptions};
use youmo_engine::pinyin::{NineKeyLetters, Touch};
use youmo_engine::rerank::Reranker;
use youmo_engine::rerank::reranker::{LIMIT, WEIGHT};
use youmo_engine::session::{Action, Context, Session, Snapshot};
use youmo_engine::table::{
    Grouping, MAX_MATCHES, NoShared, SHORT, SLIPS, SharedWords, TableDictionary, TableLanguage, TableOptions,
    TableSession,
};
use youmo_engine::text::{Text, code_point_count, is_han, lossy, u16s};

/// Keyboards as `--touch`'s boards are written: rows by `/`, keys by `,`, a key's width after `*`.
const KEYS: [(&str, &str); 5] = [
    ("18", "q,we,rt,y,u,io,p/a,sd,fg,h,jk,l/*1.5,z*1.4,xc*1.4,v*1.4,bn*1.4,m*1.4,*1.5"),
    ("17", "qw,er,ty,u,i,op/as,df,gh,j,k,l/*1.5,zx*1.4,c*1.4,v*1.4,bn*1.4,m*1.4,*1.5"),
    ("14", "qw,er,ty,ui,op/as,df,gh,jk,l/*1,zx*2,cv*2,bn*2,m*2,*1"),
    ("9", "*3.8,abc*2.2,def*2.2,*1.8/*1.6,ghi*2.2,jkl*2.2,mno*2.2,*1.8/*1.6,pqrs*2.2,tuv*2.2,wxyz*2.2,*1.8"),
    ("6", "qwert,yuiop/asdfg,hjkl/zxcv,bnm"),
];

/// `--learned` types all of it this many times.
const TIMES: usize = 4;
/// A word is looked for among this many.
const LISTED: i32 = 50;
const PAGE: usize = 5;

fn groups(spec: &str) -> Vec<&str> {
    spec.split(['/', ',']).map(|k| k.split('*').next().unwrap_or_default()).filter(|k| !k.is_empty()).collect()
}

/// A word as the typist types it: [homograph], one `table` counts among its 重码.
#[derive(Clone)]
struct Unit {
    word: Text,
    code: Text,
    homograph: bool,
    /// Characters the table lacks come before it.
    after_gap: Text,
}

/// What typing one sentence gave.
#[derive(Default)]
struct Went {
    chars: usize,
    missing: usize,
    words: usize,
    first: usize,
    five: usize,
    keys: usize,
    homographs: (usize, usize),
    /// First once the first key's letter is told.
    fixed: usize,
    /// Words of a full code left waiting, and those with another word first, which the next key puts in.
    full: (usize, usize),
    /// Of those, the ones a next word's key follows at once, and those it puts in.
    followed: (usize, usize),
    micros: Vec<i64>,
    misses: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Typing {
    Full,
    Simple,
    Table,
}

struct Setup<'o> {
    table: &'o str,
    preset: TableOptions,
    options: TableOptions,
    typing: Typing,
    weighed: bool,
    models: &'o Models,
    pinyin: &'o str,
    touch: Option<TouchSim>,
    /// The user's own words, others than the text's.
    own: usize,
    /// Made-up words of a merged dictionary.
    merged: usize,
}

/// A typist's own: the table, the word model, and what each word is typed by.
struct Typist<'s> {
    setup: &'s Setup<'s>,
    dictionary: Rc<TableDictionary<'static>>,
    words: Words,
    codes: HashMap<Text, Vec<Text>>,
    longest: usize,
    own: Rc<Own>,
}

/// Words from outside the table under their codes, the user's own first.
struct Own {
    own: BTreeMap<Text, Vec<Text>>,
    merged: Rc<Merged>,
}

/// Words under their codes, the shorter codes before the longer: read lazily, as the app's index of a merged dictionary is.
struct Merged(Vec<(Text, Text)>);

impl Merged {
    fn at(&self, length: usize, prefix: &[u16]) -> usize {
        self.0.partition_point(|(c, _)| (c.len(), c.as_slice()) < (length, prefix))
    }

    // the word at [i], if of a code of [length] going on from [prefix]
    fn on(&self, i: usize, length: usize, prefix: &[u16]) -> Option<&(Text, Text)> {
        self.0.get(i).filter(|(c, _)| c.len() == length && c.starts_with(prefix))
    }

    fn under(&self, code: &[u16]) -> impl Iterator<Item = &(Text, Text)> {
        (self.at(code.len(), code)..).map_while(move |i| self.on(i, code.len(), code))
    }

    fn lengths(&self, from: usize) -> std::ops::RangeInclusive<usize> {
        from..=self.0.last().map_or(0, |(c, _)| c.len())
    }
}

impl SharedWords for Own {
    fn words(&self, prefix: &[u16]) -> Vec<(Text, Text)> {
        let own = self.own.range(prefix.to_vec()..).take_while(|(c, _)| c.starts_with(prefix));
        let own = own.flat_map(|(c, words)| words.iter().map(|w| (c.clone(), w.clone())));
        own.chain(self.merged.under(prefix).cloned()).collect()
    }

    fn longer<'a>(&self, prefix: &[u16], by_length: bool) -> Box<dyn Iterator<Item = (Text, Text)> + 'a>
    where
        Self: 'a,
    {
        let (merged, prefix) = (self.merged.clone(), prefix.to_vec());
        let mut runs: Vec<(usize, usize)> =
            merged.lengths(prefix.len() + 1).map(|n| (n, merged.at(n, &prefix))).collect();
        Box::new(std::iter::from_fn(move || {
            let left = runs.iter_mut().filter_map(|run| merged.on(run.1, run.0, &prefix).map(|w| (run, w)));
            let (run, word) =
                if by_length { left.min_by_key(|(run, _)| run.0) } else { left.min_by_key(|(_, w)| &w.0) }?;
            run.1 += 1;
            Some(word.clone())
        }))
    }

    fn mine(&self, code: &[u16]) -> Vec<(Text, Text)> {
        self.own.get(code).into_iter().flatten().map(|w| (code.to_vec(), w.clone())).collect()
    }

    // as an index has them: none read but those asked for
    fn under(&self, codes: &[Text]) -> Vec<(Text, Text)> {
        codes.iter().flat_map(|c| self.mine(c).into_iter().chain(self.merged.under(c).cloned())).collect()
    }

    fn leads_anywhere(&self, prefix: &[u16]) -> bool {
        let own = self.own.range(prefix.to_vec()..).next().is_some_and(|(c, _)| c.starts_with(prefix));
        let merged = &self.merged;
        own || merged.lengths(prefix.len()).any(|n| merged.on(merged.at(n, prefix), n, prefix).is_some())
    }

    fn blocked(&self, _: &[u16]) -> bool {
        false
    }

    fn blockable(&self, _: &[u16]) -> bool {
        false
    }
}

/// [n] words of the pinyin dictionary the table lacks, from all over it, by the table's rules.
fn own_words(
    n: usize,
    data: &PinyinData,
    table: &TableDictionary,
    known: &HashMap<Text, Vec<Text>>,
) -> BTreeMap<Text, Vec<Text>> {
    let lacked = |id: usize| {
        let word = data.vocabulary.utf16(id);
        let code = (2..=4).contains(&word.len()).then(|| table.encode(&word)).flatten()?;
        (word.iter().all(|&c| is_han(u32::from(c))) && !known.contains_key(&word)).then_some((code, word))
    };
    let all: Vec<(Text, Text)> = (0..data.vocabulary.size()).filter_map(lacked).collect();
    let mut own: BTreeMap<Text, Vec<Text>> = BTreeMap::new();
    for i in 0..n.min(all.len()) {
        let (code, word) = all[i * all.len() / n].clone();
        own.entry(code).or_default().push(word);
    }
    own
}

/// [n] words of two to four of the table's characters, by its rules.
fn made_words(n: usize, table: &TableDictionary, known: &HashMap<Text, Vec<Text>>) -> Merged {
    let mut chars: Vec<u16> = known.keys().filter(|t| t.len() == 1).map(|t| t[0]).collect();
    chars.sort_unstable();
    let mut random = Random::new(2);
    let mut made = Vec::new();
    for _ in 0..n {
        let word: Text = (0..2 + random.int(3)).map(|_| chars[random.int(chars.len())]).collect();
        if let Some(code) = table.encode(&word) {
            made.push((code, word));
        }
    }
    made.sort_by(|(a, _), (b, _)| (a.len(), a).cmp(&(b.len(), b)));
    Merged(made)
}

impl<'s> Typist<'s> {
    fn new(setup: &'s Setup<'s>) -> Result<Self> {
        let dictionary = dictionary(setup.table)?;
        let mut codes: HashMap<Text, Vec<Text>> = HashMap::new();
        for i in 0..dictionary.size() {
            let code = dictionary.code(i);
            if !code.is_empty() && code.iter().all(|&c| dictionary.keys.contains(c)) {
                codes.entry(dictionary.text(i)).or_default().push(code);
            }
        }
        codes.values_mut().for_each(|c| c.sort_by_key(Vec::len));
        let longest = codes.keys().map(Vec::len).max().unwrap_or(0);
        let data = engine::data(setup.pinyin)?;
        let words = text_words(data, engine::index(data));
        let own = own_words(setup.own, data, &dictionary, &codes);
        let own = Own { own, merged: Rc::new(made_words(setup.merged, &dictionary, &codes)) };
        Ok(Typist { setup, dictionary, words, codes, longest, own: Rc::new(own) })
    }

    fn language(&self) -> Option<TableLanguage<'_>> {
        self.setup.weighed.then(|| {
            let mut language = TableLanguage::of(&self.words);
            language.reranker = self.setup.models.small().map(|m| Box::new(Reranker::new(m, WEIGHT, LIMIT)) as _);
            language
        })
    }

    fn session(&self, record: Option<&Arc<LogHabits>>) -> TableSession<'_> {
        let mut language = self.language();
        if let (Some(l), Some(record)) = (&mut language, record) {
            l.habits = record.clone();
            l.kind = u16s("table");
        }
        let slips = self.setup.touch.as_ref().map(|_| SLIPS);
        session(&self.dictionary, &self.setup.options, language, slips, self.own.clone())
    }

    /// [text] as cut by the word model, each word in the fewest the table has.
    fn cut(&self, text: &[u16]) -> Vec<(Text, bool)> {
        const MISSING: usize = 1 << 16;
        let mut out = Vec::new();
        for w in self.words.boundaries(text).windows(2) {
            let word = &text[w[0]..w[1]];
            let mut at = vec![0];
            char::decode_utf16(word.iter().copied())
                .for_each(|c| at.push(at[at.len() - 1] + c.map_or(1, char::len_utf16)));
            let mut best = vec![(0usize, 0usize, true)];
            for j in 1..at.len() {
                let whole = (0..j).filter(|&i| at[j] - at[i] <= self.longest);
                let known = whole.filter(|&i| self.codes.contains_key(&word[at[i]..at[j]]));
                let least = known.map(|i| (best[i].0 + 1, i, true)).min_by_key(|b| b.0);
                best.push(least.unwrap_or((best[j - 1].0 + MISSING, j - 1, false)));
            }
            let from = out.len();
            let mut j = at.len() - 1;
            while j > 0 {
                let (_, i, known) = best[j];
                out.insert(from, (word[at[i]..at[j]].to_vec(), known));
                j = i;
            }
        }
        out
    }

    /// The code [word] is typed by: its longest, or the shortest it is first at on the 26 keys.
    fn code(&self, word: &[u16], known: &mut HashMap<Text, Text>) -> Text {
        if let Some(code) = known.get(word) {
            return code.clone();
        }
        let codes = &self.codes[word];
        let longest = codes.iter().find(|c| c.len() == codes[codes.len() - 1].len()).expect("a code");
        let first = |code: &&Text| {
            let mut s = session(
                &self.dictionary,
                &self.setup.preset,
                Some(TableLanguage::of(&self.words)),
                None,
                Rc::new(NoShared),
            );
            let shown: Vec<Snapshot> = code.iter().map(|&c| s.apply(&Action::key(c))).collect();
            let committed: Text = shown.iter().flat_map(|s| s.commit.iter().copied()).collect();
            committed == word
                || committed.is_empty() && shown[shown.len() - 1].candidates.first().is_some_and(|c| c == word)
        };
        let code = if self.setup.typing == Typing::Simple { codes.iter().find(first) } else { None };
        let code = code.unwrap_or(longest).clone();
        known.insert(word.to_vec(), code.clone());
        code
    }

    fn plan(&self, text: &[u16], run: &mut TableRun, known: &mut HashMap<Text, Text>) -> (Vec<Unit>, usize) {
        if self.setup.typing == Typing::Table {
            let (words, missing) = run.plan(text);
            let unit = |p: crate::table::Planned| {
                let several = self.dictionary.table().exact_range(&p.code).len() >= 2;
                let homograph = !p.typed.auto && several && p.code.len() > SHORT;
                Unit { word: p.word, code: p.code, homograph, after_gap: Text::new() }
            };
            return (words.into_iter().map(unit).collect(), missing);
        }
        let (mut units, mut gap, mut missing) = (Vec::new(), Text::new(), 0);
        for (word, has) in self.cut(text) {
            if !has {
                missing += code_point_count(&word);
                gap.extend(word);
                continue;
            }
            let code = self.code(&word, known);
            units.push(Unit { word, code, homograph: false, after_gap: std::mem::take(&mut gap) });
        }
        (units, missing)
    }

    /// [units]' keys as tapped, each with its place.
    fn tapped(&self, units: &[Unit], sentence: &str) -> Vec<Vec<Action>> {
        let letters = self.setup.options.grouping.as_ref().map(|g| &g.letters);
        let key = |c: u16, at: f32, touch: Option<Touch>| Action::Key {
            char: letters.map_or(c, |l| l.key(c)),
            glided: false,
            at,
            touch,
            caps_lock: false,
        };
        let plain = |u: &Unit| -> Vec<Action> { u.code.iter().map(|&c| key(c, f32::NAN, None)).collect() };
        let (Some(sim), Some(letters)) = (&self.setup.touch, letters) else { return units.iter().map(plain).collect() };
        let one = |(i, u): (usize, &Unit)| {
            // its draws are its own: the hand is seeded by the place in the set
            let mut samples = vec![Sample::default(); sets::pick(&format!("{sentence}{i}"), 1 << 12) + 1];
            let at = samples.len() - 1;
            samples[at] = Sample { input: lossy(&u.code), expected: lossy(&u.word), ..Sample::default() };
            let Some(s) = with_places(sim.convert(&samples), letters).pop() else { return plain(u) };
            let touches = s.touches.unwrap_or_default();
            let taps = s.taps.unwrap_or_default();
            let place = |i: usize| taps.get(i).copied().unwrap_or(f32::NAN);
            u16s(&s.input).into_iter().enumerate().map(|(i, c)| key(c, place(i), touches[i].clone())).collect()
        };
        units.iter().enumerate().map(one).collect()
    }

    /// Types [units] after [before] in [session]; [counted]: what is told of it beside the words first.
    fn type_(
        &self,
        session: &mut TableSession,
        units: &[Unit],
        keys: &[Vec<Action>],
        before: &str,
        went: &mut Went,
        fixing: bool,
    ) -> Result<Vec<bool>> {
        let mut before = u16s(before);
        let mut firsts = Vec::with_capacity(units.len());
        // the last word, left to the next one's first key
        let mut topped = Text::new();
        session.apply(&Action::Context(Context::of(before.clone())));
        for (i, (unit, keys)) in units.iter().zip(keys).enumerate() {
            if !unit.after_gap.is_empty() {
                before.extend_from_slice(&unit.after_gap);
                session.apply(&Action::Context(Context::of(before.clone())));
            }
            let mut committed = Text::new();
            for (k, key) in keys.iter().enumerate() {
                let started = Instant::now();
                let shown = session.apply(key);
                went.micros.push(started.elapsed().as_micros() as i64);
                let mut commit = shown.commit.as_slice();
                if k == 0 && !topped.is_empty() {
                    let Some(rest) = commit.strip_prefix(topped.as_slice()) else {
                        return fail(format!("{} not committed by the next key", lossy(&topped)));
                    };
                    commit = rest;
                    topped.clear();
                }
                committed.extend_from_slice(commit);
            }
            went.keys += keys.len();
            let auto = committed == unit.word;
            let listed: Vec<Text> = if auto {
                vec![unit.word.clone()]
            } else if committed.is_empty() {
                session.candidates(0, LISTED).into_iter().map(|c| c.text).collect()
            } else {
                Vec::new()
            };
            let at = listed.iter().position(|t| *t == unit.word);
            let first = at == Some(0);
            if !auto && unit.code.len() == self.dictionary.max_length {
                went.full.0 += 1;
                went.full.1 += usize::from(!first);
            }
            firsts.push(first);
            went.words += 1;
            went.first += usize::from(first);
            went.five += usize::from(at.is_some_and(|a| a < PAGE));
            if unit.homograph {
                went.homographs.0 += 1;
                went.homographs.1 += usize::from(first);
            }
            if fixing {
                let fixed = first || self.first_once_fixed(unit, keys, &before);
                went.fixed += usize::from(fixed);
                if !first {
                    let shown = listed.iter().take(PAGE).map(|t| lossy(t)).collect::<Vec<_>>().join(" ");
                    let place = at.map_or("-".into(), |a| (a + 1).to_string());
                    let row = [lossy(&before), lossy(&unit.word), lossy(&unit.code), place, fixed.to_string(), shown];
                    went.misses.push(row.join("\t"));
                }
            }
            before.extend_from_slice(&unit.word);
            if auto {
                continue;
            }
            // a gap is another key's
            let next = units.get(i + 1).filter(|u| u.after_gap.is_empty()).map(|u| u.code[0]);
            let next = next.map(|c| self.setup.options.grouping.as_ref().map_or(c, |g| g.letters.key(c)));
            if let Some(c) = next.filter(|_| unit.code.len() == self.dictionary.max_length) {
                went.followed.0 += 1;
                went.followed.1 += usize::from(session.tops(c));
            }
            match at {
                Some(0) if next.is_some_and(|c| session.tops(c)) => topped.clone_from(&unit.word),
                Some(0) => {
                    went.keys += 1;
                    session.apply(&Action::Select(0));
                }
                Some(a) => {
                    went.keys += 1 + a / PAGE;
                    session.apply(&Action::Pick(a as i32));
                }
                None => {
                    went.keys += 1 + LISTED as usize / PAGE;
                    session.apply(&Action::Context(Context::of(before.clone())));
                }
            }
        }
        Ok(firsts)
    }

    // the first key that may be several letters told as the one meant; none open leaves the order as it is
    fn first_once_fixed(&self, unit: &Unit, keys: &[Action], before: &[u16]) -> bool {
        let mut session = self.session(None);
        session.apply(&Action::Context(Context::of(before.to_vec())));
        keys.iter().for_each(|k| drop(session.apply(k)));
        if let Some((at, _)) = session.open_key() {
            assert!(session.fix_letter(unit.code[at]), "{}: its letter {at} not offered", lossy(&unit.word));
        }
        session.candidates(0, 1).first().is_some_and(|c| c.text == unit.word)
    }

    fn sentence(&self, s: &Sample, run: &mut TableRun, known: &mut HashMap<Text, Text>) -> Result<Went> {
        let text = u16s(&s.expected);
        let (units, missing) = self.plan(&text, run, known);
        let mut went = Went { chars: code_point_count(&text), missing, ..Went::default() };
        let keys = self.tapped(&units, &s.expected);
        // `table` types with nothing before the text
        let before = if self.setup.typing == Typing::Table { "" } else { s.context.as_str() };
        self.type_(&mut self.session(None), &units, &keys, before, &mut went, true)?;
        Ok(went)
    }

    /// The words first, and among five, in each of [TIMES] times all of [samples] are typed, one record learning
    /// throughout.
    fn learning(&self, samples: &[Sample]) -> Result<Vec<(usize, usize)>> {
        // 2026-10-01 12:00 UTC
        let clock = Arc::new(StepClock(AtomicI64::new(1_790_856_000_000)));
        let log = LearnLog::new(None, clock, LogOptions::default());
        let record = Arc::new(LogHabits::new(Arc::new(Mutex::new(log)), silent()));
        for word in self.own.own.values().flatten() {
            record.make_mine(word, &u16s(&vec!["a"; word.len()].join(" ")));
            ensure!(record.mine_order(word) >= 0, "{} not the user's", lossy(word));
        }
        let mut run = TableRun::new(self.dictionary.clone(), self.setup.preset.clone(), None);
        let mut known = HashMap::new();
        let mut all = Vec::with_capacity(TIMES);
        for _ in 0..TIMES {
            let mut went = Went::default();
            for s in samples {
                let (units, _) = self.plan(&u16s(&s.expected), &mut run, &mut known);
                let keys = self.tapped(&units, &s.expected);
                self.type_(&mut self.session(Some(&record)), &units, &keys, &s.context, &mut went, false)?;
            }
            all.push((went.first, went.five));
        }
        Ok(all)
    }

    /// The texts [keys] list and a scan of the whole table does not find, or the other way.
    fn unlike_scanned(&self, keys: &[u16]) -> Vec<Text> {
        let options = &self.setup.options;
        let letters = &options.grouping.as_ref().expect("a grouping").letters;
        let t = &self.dictionary;
        let wild = keys.iter().any(|&k| Some(k) == options.matching_key);
        let reads = |k: u16, c: u16| match letters.letters(k) {
            [] if Some(k) == options.matching_key => t.keys.contains(c),
            [] => k == c,
            on => on.contains(&c) && (on.len() == 1 || Some(c) != options.matching_key),
        };
        let meant = |code: &Text| {
            (if wild { code.len() == keys.len() } else { code.len() >= keys.len() })
                && code.iter().all(|&c| t.keys.contains(c))
                && keys.iter().zip(code).all(|(&k, &c)| reads(k, c))
        };
        let scanned: HashSet<Text> = (0..t.size()).filter(|&i| meant(&t.code(i))).map(|i| t.text(i)).collect();
        // keys leading nowhere list nothing, where topping would commit those before
        let options = TableOptions { top_on_next: false, ..options.clone() };
        let mut session = session(&self.dictionary, &options, None, None, Rc::new(NoShared));
        // a key no code starts is the app's, or does nothing where it is several letters
        let typed = keys.iter().all(|&k| {
            let s = session.apply(&Action::key(k));
            s.handled && !s.preedit.is_empty()
        });
        let listed = if typed { session.candidates(0, t.size() as i32 + 1) } else { Vec::new() };
        let listed: HashSet<Text> = listed.into_iter().map(|c| c.text).collect();
        if wild && scanned.len() > MAX_MATCHES {
            return listed.difference(&scanned).cloned().collect();
        }
        scanned.symmetric_difference(&listed).cloned().collect()
    }
}

/// `table-grouped <table.data> <pinyin.data> <set.tsv>`.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let Some(name) = o.one_of("table", &PRESETS.map(|p| p.0))? else { return fail("--table <preset>".into()) };
    let preset = PRESETS.iter().find(|p| p.0 == name).expect("a preset").1();
    let keys = o.get("keys").unwrap_or("26");
    let spec = KEYS.iter().find(|k| k.0 == keys).map_or(keys, |k| k.1);
    let typing = match o.one_of("typing", &["full", "simple", "table"])? {
        Some("simple") => Typing::Simple,
        Some("table") => Typing::Table,
        _ => Typing::Full,
    };
    let picked = match o.get("picked-char") {
        Some("off") => None,
        _ => Some(o.float("picked-char", 0.0)?),
    };
    let mut options = preset.clone();
    options.top_on_next &= o.on("top", true)?;
    if keys != "26" {
        let groups = groups(spec);
        ensure!(NineKeyLetters::fits(&groups), "no groups: {keys}");
        let letters = NineKeyLetters::custom(&groups);
        let by_place = o.on("by-place", false)?;
        options.grouping = Some(Arc::new(Grouping { letters, by_place, picked_char: picked }));
    }
    let tier = o.one_of("tier", &["low", "medium"])?.unwrap_or("none");
    let models = Models::new(o);
    if tier == "medium" {
        models.check()?;
        ensure!(models.small().is_some(), "--tier medium with --models <dir>");
    }
    let touch = match o.get("hand") {
        Some(_) if keys == "26" => return fail("--hand on keys of several letters".into()),
        hand => hand.map(|hand| TouchSim::parse(&format!("{spec}:{hand}:clean:1"))).transpose()?,
    };
    let half = o.one_of("half", &HALVES)?;
    let samples = of_half(sets::parse(&read(&operands[2])?)?, half);
    let samples = if typing == Typing::Table {
        texts(samples).into_iter().map(|t| Sample { expected: t, ..Sample::default() }).collect()
    } else {
        samples
    };
    let setup = Setup {
        table: &operands[0],
        preset,
        options,
        typing,
        weighed: tier != "none",
        models: &models,
        pinyin: &operands[1],
        touch,
        own: o.of("own", |_: &usize| true)?.unwrap_or(0),
        merged: o.of("merged", |_: &usize| true)?.unwrap_or(0),
    };
    if let Some(n) = o.of("scan", |n: &usize| *n > 0)? {
        return scan(&setup, n);
    }
    let all = dealt(&samples, o.threads()?, |mine| {
        let typist = Typist::new(&setup)?;
        let mut run = TableRun::new(typist.dictionary.clone(), setup.preset.clone(), None);
        let mut known = HashMap::new();
        mine.into_iter().map(|s| typist.sentence(s, &mut run, &mut known)).collect()
    })?;
    let learned = if o.has("learned") { Typist::new(&setup)?.learning(&samples)? } else { Vec::new() };
    report(&format!("{name}\t{keys}\t{}", o.get("typing").unwrap_or("full")), tier, o, &all, &learned);
    if let Some(path) = o.get("misses") {
        write_lines(path, all.iter().flat_map(|w| w.misses.iter().cloned()))?;
    }
    Ok(0)
}

fn report(what: &str, tier: &str, o: &Options, all: &[Went], learned: &[(usize, usize)]) {
    let sum = |f: fn(&Went) -> usize| all.iter().map(f).sum::<usize>();
    let words = sum(|w| w.words);
    let of = |n: usize| percent(n, words, 1);
    let typed = all.iter().filter(|w| w.words > 0);
    let (sentences, right) = typed.fold((0, 0), |(n, r), w| (n + 1, r + usize::from(w.first == w.words)));
    let mut micros: Vec<i64> = all.iter().flat_map(|w| w.micros.iter().copied()).collect();
    micros.sort_unstable();
    let time = |p| percentile(&micros, p).unwrap_or(0).to_string();
    let homographs = sum(|w| w.homographs.0);
    let (full, followed) = (sum(|w| w.full.0), sum(|w| w.followed.0));
    let or_none = |has: bool, of: String| if has { of } else { "-".into() };
    let options = ["picked-char", "by-place", "hand", "own", "merged", "top"]
        .iter()
        .filter_map(|n| Some(format!("{n}={}", o.get(n)?)))
        .collect::<Vec<_>>();
    println!(
        "table\tkeys\ttyping\ttier\toptions\thalf\twords\tmissing\tfirst\tfive\tsentence\tkeys/char\tp50 us\tp95 us\tp99 us\tslowest us\tfixed\tlearning: first by time\tfive by time\tfull codes\tanother first\tnext key tops\thomographs\thomographs first"
    );
    let row = [
        what.to_string(),
        tier.into(),
        or_none(!options.is_empty(), options.join(" ")),
        o.get("half").unwrap_or("all").into(),
        words.to_string(),
        sum(|w| w.missing).to_string(),
        of(sum(|w| w.first)),
        of(sum(|w| w.five)),
        percent(right, sentences, 1),
        format!("{:.3}", sum(|w| w.keys) as f64 / (sum(|w| w.chars) - sum(|w| w.missing)).max(1) as f64),
        time(50),
        time(95),
        time(99),
        time(100),
        or_none(o.get("keys").is_some_and(|k| k != "26"), of(sum(|w| w.fixed))),
        or_none(!learned.is_empty(), learned.iter().map(|l| of(l.0)).collect::<Vec<_>>().join(" ")),
        or_none(!learned.is_empty(), learned.iter().map(|l| of(l.1)).collect::<Vec<_>>().join(" ")),
        sum(|w| w.full.0).to_string(),
        or_none(full > 0, percent(sum(|w| w.full.1), full, 1)),
        or_none(followed > 0, percent(sum(|w| w.followed.1), followed, 1)),
        homographs.to_string(),
        or_none(homographs > 0, percent(sum(|w| w.homographs.1), homographs, 1)),
    ];
    println!("{}", row.join("\t"));
}

/// [n] random strings of keys: what each lists beside what a scan of the whole table finds.
fn scan(setup: &Setup, n: usize) -> Result<i32> {
    ensure!(setup.options.grouping.is_some(), "--scan on keys of several letters");
    let typist = Typist::new(setup)?;
    let t = &typist.dictionary;
    ensure!(t.pinyin_marker.is_none(), "--scan on a table with no pinyin entries");
    let letters = &setup.options.grouping.as_ref().expect("a grouping").letters;
    let mut random = Random::new(1);
    let mut wrong = 0;
    for _ in 0..n {
        // half the strings some code's own, most random ones being none's
        let code = t.code(random.int(t.size()));
        let length = 1 + random.int(t.max_length);
        let mut keys: Text = if random.int(2) == 0 && code.iter().all(|&c| t.keys.contains(c)) {
            code
        } else {
            (0..length).map(|_| t.sorted_keys()[random.int(t.sorted_keys().len())]).collect()
        };
        keys.truncate(length);
        for k in &mut keys {
            *k = match random.int(12) {
                // a letter fixed, or a wildcard
                0 => *k,
                1 => setup.options.matching_key.unwrap_or(*k),
                _ => letters.key(*k),
            };
        }
        let unlike = typist.unlike_scanned(&keys);
        if !unlike.is_empty() {
            wrong += 1;
            let keys: Vec<Text> = keys
                .iter()
                .map(|&k| Some(letters.letters(k).to_vec()).filter(|l| !l.is_empty()).unwrap_or(vec![k]))
                .collect();
            println!(
                "{}: {} not as scanned",
                lossy(&keys.join(&u16::from(b' '))),
                lossy(&unlike.join(&u16::from(b' ')))
            );
        }
    }
    if let Some(any) = setup.options.matching_key {
        // [n] strings beginning with two wildcards, as the app types them: what a key costs at its worst
        let mut wild = Vec::new();
        let mut session = typist.session(None);
        for _ in 0..n {
            session.apply(&Action::Reset);
            for at in 0..t.max_length {
                let c = t.sorted_keys()[random.int(t.sorted_keys().len())];
                let key = if at < 2 || random.int(3) == 0 { any } else { letters.key(c) };
                let started = Instant::now();
                session.apply(&Action::key(key));
                wild.push(started.elapsed().as_micros() as i64);
            }
        }
        wild.sort_unstable();
        let at = |p| percentile(&wild, p).unwrap_or(0);
        println!("wildcards first: a key p50 {} p95 {} slowest {} us", at(50), at(95), at(100));
    }
    println!("{n} strings of keys, {wrong} not as scanned");
    Ok(i32::from(wrong > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/fixture.data");

    fn table(name: &str) -> String {
        format!("{}/../parity/engine/files/engine/table/{name}.data", env!("CARGO_MANIFEST_DIR"))
    }

    fn setup<'o>(table: &'o str, models: &'o Models, preset: &str, keys: &str, typing: Typing) -> Setup<'o> {
        let preset = PRESETS.iter().find(|p| p.0 == preset).expect("a preset").1();
        let mut options = preset.clone();
        if let Some(spec) = KEYS.iter().find(|k| k.0 == keys) {
            let letters = NineKeyLetters::custom(&groups(spec.1));
            options.grouping = Some(Arc::new(Grouping { letters, by_place: false, picked_char: None }));
        }
        Setup { table, preset, options, typing, weighed: false, models, pinyin: DATA, touch: None, own: 0, merged: 0 }
    }

    /// Words of the table, a few a sentence.
    fn sentences(t: &Typist) -> Vec<Sample> {
        let mut words: Vec<&Text> = t.codes.keys().collect();
        words.sort();
        let step = (words.len() / 120).max(1);
        let words: Vec<String> = words.into_iter().step_by(step).map(|w| lossy(w)).collect();
        words.chunks(4).map(|w| Sample { expected: w.concat(), ..Sample::default() }).collect()
    }

    fn typed(setup: &Setup) -> Vec<Went> {
        let typist = Typist::new(setup).unwrap();
        let mut run = TableRun::new(typist.dictionary.clone(), setup.preset.clone(), None);
        let mut known = HashMap::new();
        sentences(&typist).iter().map(|s| typist.sentence(s, &mut run, &mut known).unwrap()).collect()
    }

    #[test]
    fn on_the_26_keys_a_sentence_costs_what_table_says_word_by_word() {
        let models = Models::new(&Options::default());
        for (file, preset) in
            [("wbx98", "wubi98"), ("wbx", "wubi"), ("cj", "cangjie"), ("erbi", "erbi"), ("zrm", "ziranma")]
        {
            let path = table(file);
            let setup = setup(&path, &models, preset, "26", Typing::Table);
            let typist = Typist::new(&setup).unwrap();
            let mut run = TableRun::new(typist.dictionary.clone(), setup.preset.clone(), None);
            let (mut words, mut first, mut keys) = (0, 0, 0);
            for s in sentences(&typist) {
                for p in run.plan(&u16s(&s.expected)).0 {
                    words += 1;
                    first += usize::from(p.typed.first);
                    keys += p.typed.keys - usize::from(p.next.is_some());
                }
            }
            assert!(words > 20, "{file}: {words} words");
            let went = typed(&setup);
            let sum = |f: fn(&Went) -> usize| went.iter().map(f).sum::<usize>();
            assert_eq!((sum(|w| w.words), sum(|w| w.first), sum(|w| w.keys)), (words, first, keys), "{file}");
        }
    }

    #[test]
    fn a_letter_told_puts_no_word_back_and_what_was_picked_twice_comes_first_more() {
        let models = Models::new(&Options::default());
        let path = table("wbx98");
        let mut nine = setup(&path, &models, "wubi98", "9", Typing::Full);
        nine.weighed = true;
        let went = typed(&nine);
        let sum = |f: fn(&Went) -> usize| went.iter().map(f).sum::<usize>();
        let (words, first, five) = (sum(|w| w.words), sum(|w| w.first), sum(|w| w.five));
        assert!(words > 20 && first <= five && five <= words);
        assert!(sum(|w| w.fixed) >= first);
        let typist = Typist::new(&nine).unwrap();
        let times = typist.learning(&sentences(&typist)).unwrap();
        assert!(times[2].0 > times[0].0, "{times:?}");
        assert_eq!(went.iter().map(|w| w.misses.len()).sum::<usize>(), words - first);
        // the fixture's 五笔 has pinyin entries, which the scan does not read
        let path = table("cj");
        assert_eq!(scan(&setup(&path, &models, "cangjie", "9", Typing::Full), 200).unwrap(), 0);
    }
}
