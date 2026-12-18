// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A table typed by someone who knows every code (`table`), its slips read (`table-slips`), and the words it offers to
//! remember (`table-offers`).

use crate::args::Options;
use crate::engine::{self, Models, Words, text_words};
use crate::learner::nothing_shown;
use crate::metrics::percent;
use crate::sets::{self, Sample, of_half};
use crate::touch::TouchSim;
use crate::{Result, fail, read, usage, write_lines};
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};
use youmo_engine::phrase::{CustomPhrases, PhraseBook};
use youmo_engine::pinyin::Touch;
use youmo_engine::session::table_word_offers::{TableWordOffers, is_han_script};
use youmo_engine::session::{Action, Clock, Context, Session, Snapshot};
use youmo_engine::table::{
    NoShared, SLIPS, SavedPhrases, SlipCosts, TableDictionary, TableLanguage, TableOptions, TableParts, TableSession,
    table_code,
};
use youmo_engine::text::{Text, code_point_count, lossy, u16s};

pub type Preset = (&'static str, fn() -> TableOptions);

/// `plain` is a table that orders by nothing, the default.
pub const PRESETS: [Preset; 8] = [
    ("wubi", TableOptions::wubi),
    ("cangjie", TableOptions::cangjie),
    ("ziranma", TableOptions::ziranma),
    ("erbi", TableOptions::erbi),
    ("wubipinyin", TableOptions::wubi_pinyin),
    ("wubi98", TableOptions::wubi98),
    ("wubipinyin98", TableOptions::wubi_pinyin98),
    ("plain", TableOptions::default),
];

fn preset(o: &Options) -> Result<(&str, TableOptions)> {
    let name = o.one_of("preset", &PRESETS.map(|p| p.0))?.unwrap_or("plain");
    let of = PRESETS.iter().find(|p| p.0 == name).map_or(TableOptions::default as fn() -> _, |p| p.1);
    Ok((name, of()))
}

pub fn dictionary(path: &str) -> Result<Rc<TableDictionary<'static>>> {
    Ok(Rc::new(TableDictionary::new(engine::table(path)?).or_else(|e| fail(format!("{path}: {e}")))?))
}

/// The texts of a set, each once.
pub fn texts(samples: Vec<Sample>) -> Vec<String> {
    let mut seen = HashSet::new();
    samples.into_iter().map(|s| s.expected).filter(|t| seen.insert(t.clone())).collect()
}

/// [dictionary] typed with no one's habits, in its own order where [language] is None.
pub fn session<'s>(
    dictionary: &Rc<TableDictionary<'static>>,
    options: &TableOptions,
    language: Option<TableLanguage<'s>>,
    slips: Option<SlipCosts>,
) -> TableSession<'s> {
    let parts = TableParts {
        options: options.clone(),
        pinyin: None,
        saved: Rc::new(SavedPhrases::new(dictionary.clone(), Text::new(), None)),
        shared: Rc::new(NoShared),
        language,
        clock: Clock::shared(),
        phrases: PhraseBook::new(CustomPhrases::empty(), CustomPhrases::empty(), Box::new(|_| Ok(()))),
        look_up_mode: Rc::new(Cell::new(false)),
        slips,
    };
    TableSession::new(dictionary.clone(), parts)
}

/// How one code went: keys pressed, whether the word came first, whether it committed itself.
#[derive(Clone, Copy)]
struct Typed {
    keys: usize,
    first: bool,
    auto: bool,
}

// a word as typed: its code and how it went
type Step = (Text, Typed);

#[derive(Default)]
struct Tally {
    chars: usize,
    missing: usize,
    words: usize,
    keys: usize,
    first: usize,
    auto: usize,
    spared: usize,
}

#[derive(Default, Clone, Copy)]
struct Times {
    total: Duration,
    actions: u32,
    slowest: Duration,
}

impl Times {
    fn timed(&mut self, session: &mut TableSession, action: &Action) -> Snapshot {
        let started = Instant::now();
        let shown = session.apply(action);
        let took = started.elapsed();
        self.total += took;
        self.actions += 1;
        self.slowest = self.slowest.max(took);
        shown
    }
}

struct TableRun<'r> {
    dictionary: Rc<TableDictionary<'static>>,
    options: TableOptions,
    /// The word model the app's tables weigh by; None: the table's order.
    language: Option<&'r Words>,
    /// A text to its codes, shortest first; entries under a marker (拼音, 构词) are not typed.
    codes: HashMap<Text, Vec<Text>>,
    longest: usize,
    // a word is typed by the same code wherever it is, as is whether a key after it commits it
    cheapest: HashMap<Text, Option<Step>>,
    commits: HashMap<(Text, Text, u16), bool>,
    times: Times,
}

/// A cut of a text: the units it is cut at, and each piece's word as typed (None: missing).
struct Piece {
    from: usize,
    to: usize,
    step: Option<Step>,
}

/// A word as `type_` types it: by [code], committed by the next word's first key [next] (顶字) or not; [follow] that key
/// whatever commits it.
#[derive(Clone)]
struct Planned {
    word: Text,
    code: Text,
    typed: Typed,
    next: Option<u16>,
    follow: Option<u16>,
}

impl<'r> TableRun<'r> {
    fn new(dictionary: Rc<TableDictionary<'static>>, options: TableOptions, language: Option<&'r Words>) -> Self {
        let mut codes: HashMap<Text, Vec<Text>> = HashMap::new();
        for i in 0..dictionary.size() {
            let code = dictionary.code(i);
            if code.iter().all(|&c| dictionary.keys.contains(c)) {
                codes.entry(dictionary.text(i)).or_default().push(code);
            }
        }
        codes.values_mut().for_each(|c| c.sort_by_key(Vec::len));
        let longest = codes.keys().map(|t| code_point_count(t)).max().unwrap_or(0);
        let (cheapest, commits) = Default::default();
        TableRun { dictionary, options, language, codes, longest, cheapest, commits, times: Times::default() }
    }

    fn session<'s>(&self, language: Option<TableLanguage<'s>>, slips: Option<SlipCosts>) -> TableSession<'s> {
        session(&self.dictionary, &self.options, language, slips)
    }

    fn weighed(&self) -> Option<TableLanguage<'r>> {
        self.language.map(TableLanguage::of)
    }

    /// Types [code] afresh, then picks [word]; None if it cannot be picked.
    fn type_code(&mut self, code: &[u16], word: &[u16]) -> Option<Typed> {
        const MAX_PAGES: usize = 10;
        let mut session = self.session(None, None);
        let mut committed = Text::new();
        let mut shown = nothing_shown();
        for &c in code {
            shown = self.times.timed(&mut session, &Action::key(c));
            committed.extend_from_slice(&shown.commit);
        }
        if !committed.is_empty() {
            return (committed == word).then_some(Typed { keys: code.len(), first: true, auto: true });
        }
        for page in 0..MAX_PAGES {
            if let Some(at) = shown.candidates.iter().position(|c| c == word) {
                return Some(Typed { keys: code.len() + page + 1, first: page + at == 0, auto: false });
            }
            if !shown.has_next_page {
                return None;
            }
            shown = self.times.timed(&mut session, &Action::NextPage);
        }
        None
    }

    /// The cheapest code for [word] and how it went, or None if none of its codes reaches it.
    fn type_word(&mut self, word: &[u16]) -> Option<Step> {
        if let Some(known) = self.cheapest.get(word) {
            return known.clone();
        }
        let codes = self.codes.get(word)?.clone();
        let each = codes.into_iter().filter_map(|code| Some((self.type_code(&code, word)?, code)));
        let best =
            each.map(|(t, code)| (code, t)).collect::<Vec<_>>().into_iter().min_by_key(|s| (s.1.keys, !s.1.first));
        self.cheapest.insert(word.to_vec(), best.clone());
        best
    }

    /// Whether [word], picked first by [step], needs no pick before a code starting with [next].
    fn spares(&mut self, step: &Step, word: &[u16], next: u16) -> bool {
        let (code, typed) = step;
        if !typed.first || typed.auto {
            return false;
        }
        let key = (code.clone(), word.to_vec(), next);
        if let Some(&known) = self.commits.get(&key) {
            return known;
        }
        let mut session = self.session(None, None);
        for &c in code {
            self.times.timed(&mut session, &Action::key(c));
        }
        let shown = self.times.timed(&mut session, &Action::key(next));
        let spares = shown.commit == word && shown.preedit == [next];
        self.commits.insert(key, spares);
        spares
    }

    /// [text] cut into the words typed with the fewest keys, a missing character weighing more than any word.
    fn cut(&mut self, text: &[u16]) -> Vec<Piece> {
        const MISSING: u64 = 1 << 32;
        // where each character starts, and the text's end
        let mut at = vec![0];
        char::decode_utf16(text.iter().copied()).for_each(|c| at.push(at[at.len() - 1] + c.map_or(1, char::len_utf16)));
        let mut best: Vec<(u64, usize, Option<Step>)> = vec![(0, 0, None)];
        for j in 1..at.len() {
            let mut least = (best[j - 1].0 + MISSING, j - 1, None);
            for n in 1..=self.longest.min(j) {
                let Some(step) = self.type_word(&text[at[j - n]..at[j]]) else { continue };
                let cost = best[j - n].0 + step.1.keys as u64;
                if cost < least.0 {
                    least = (cost, j - n, Some(step));
                }
            }
            best.push(least);
        }
        let mut pieces = Vec::new();
        let mut j = at.len() - 1;
        while j > 0 {
            let (_, from, step) = best[j].clone();
            pieces.push(Piece { from: at[from], to: at[j], step });
            j = from;
        }
        pieces.reverse();
        pieces
    }

    /// The words of [text] the table has, as typed; with them its characters and how many the table has not.
    fn plan(&mut self, text: &[u16]) -> (Vec<Planned>, usize) {
        let pieces = self.cut(text);
        let mut out = Vec::new();
        for (k, piece) in pieces.iter().enumerate() {
            let Some(step) = &piece.step else { continue };
            let word = text[piece.from..piece.to].to_vec();
            let follow = pieces.get(k + 1).and_then(|p| p.step.as_ref()).map(|s| s.0[0]);
            let next = follow.filter(|&n| self.spares(step, &word, n));
            out.push(Planned { word, code: step.0.clone(), typed: step.1, next, follow });
        }
        (out, pieces.iter().filter(|p| p.step.is_none()).count())
    }

    fn type_(&mut self, text: &str, sum: &mut Tally) {
        let text = u16s(text);
        let (words, missing) = self.plan(&text);
        sum.chars += code_point_count(&text);
        sum.missing += missing;
        sum.words += words.len();
        for w in words {
            let spared = w.next.is_some() as usize;
            sum.keys += w.typed.keys - spared;
            sum.first += w.typed.first as usize;
            sum.auto += w.typed.auto as usize;
            sum.spared += spared;
        }
    }

    fn report(&mut self, text: &Tally) {
        let Tally { chars, missing, words, .. } = *text;
        let of = |n: usize| percent(n, words, 1);
        let per =
            if chars == missing { "-".into() } else { format!("{:.3}", text.keys as f64 / (chars - missing) as f64) };
        println!("text: {chars} characters, {missing} not in the table, {words} words");
        println!(
            "  first      {} of words (committed by itself: {}, by the next key: {})",
            of(text.first),
            of(text.auto),
            of(text.spared)
        );
        println!("  keys/char  {per}");
        let Times { total, actions, slowest } = self.times;
        let mean = total.as_secs_f64() * 1e6 / actions.max(1) as f64;
        println!("  latency    {mean:.1} µs/action mean, {:.2} ms slowest", slowest.as_secs_f64() * 1e3);
        // every 50th entry of the table typed by its own code
        let (mut n, mut first, mut first_page, mut unreachable) = (0, 0, 0, 0);
        for i in (0..self.dictionary.size()).step_by(50) {
            let code = self.dictionary.code(i);
            if !code.iter().all(|&c| self.dictionary.keys.contains(c)) {
                continue;
            }
            n += 1;
            match self.type_code(&code, &self.dictionary.text(i)) {
                None => unreachable += 1,
                Some(t) => {
                    first += t.first as usize;
                    first_page += (t.first || t.keys == code.len() + 1) as usize;
                }
            }
        }
        let of = |c: usize| percent(c, n, 1);
        println!(
            "entries: {n} sampled, first {}, on page one {}, unreachable {}",
            of(first),
            of(first_page),
            of(unreachable)
        );
    }

    /// The words of [text] with a 重码 code the language sorts, each with its code and the text before it.
    fn homographs(&mut self, text: &[u16]) -> Vec<(Text, Text, Text)> {
        let mut out = Vec::new();
        for piece in self.cut(text) {
            // nothing to pick: a word missing or committing itself, one with no 重码, or a code too short to be sorted
            let Some((code, typed)) = piece.step else { continue };
            let shared = self.dictionary.table().exact_range(&code).len() >= 2;
            if !typed.auto && shared && code.len() as i32 > self.options.no_sort_input_length {
                out.push((text[piece.from..piece.to].to_vec(), code, text[..piece.from].to_vec()));
            }
        }
        out
    }
}

/// `table <table.data> <set.tsv>`.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let (_, options) = preset(o)?;
    if o.has("models") && !o.has("pinyin") {
        return usage("--models with --pinyin".into());
    }
    if o.has("pinyin") && !options.order_by_use {
        // a table that does not order by use keeps its order whatever the text before
        return usage("--pinyin with a preset that orders by use (常用的字词排前面)".into());
    }
    let texts = texts(sets::parse(&read(&operands[1])?)?);
    let mut run = TableRun::new(dictionary(&operands[0])?, options, None);
    let mut sum = Tally::default();
    texts.iter().for_each(|t| run.type_(t, &mut sum));
    run.report(&sum);
    let Some(path) = o.get("pinyin") else { return Ok(0) };
    // the 重码 after the preceding text, as the app ranks them
    let data = engine::data(path)?;
    let words = text_words(data, engine::index(data));
    let models = Models::new(o);
    models.check()?;
    let mut labels = vec!["table's order".to_string(), "word model (low)".into()];
    labels.extend(models.small().map(|_| format!("+ small model ({})", models.tier())));
    let all: Vec<_> = texts.iter().flat_map(|t| run.homographs(&u16s(t))).collect();
    println!("重码 words: {}", all.len());
    for (i, label) in labels.iter().enumerate() {
        let mut first = 0;
        for (word, code, before) in &all {
            let language = (i > 0).then(|| {
                let mut language = TableLanguage::of(&words);
                language.reranker = models.small_picker().filter(|_| i > 1).map(|p| Box::new(p) as _);
                language
            });
            let mut session = run.session(language, None);
            session.apply(&Action::Context(Context::of(before.clone())));
            let shown = code.iter().map(|&c| session.apply(&Action::key(c))).last();
            first += shown.is_some_and(|s| s.candidates.first() == Some(word)) as usize;
        }
        println!("  {label:<24} first {:.1}%", 100.0 * first as f64 / all.len().max(1) as f64);
    }
    Ok(0)
}

/// How a word went: as meant, another text, or nothing (the code dropped).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Went {
    Right,
    Wrong,
    Nothing,
}

const WENT: [(Went, &str); 3] = [(Went::Right, "right"), (Went::Wrong, "wrong"), (Went::Nothing, "none")];

impl Went {
    fn name(self) -> &'static str {
        WENT[self as usize].1
    }
}

/// One word's typing, its code's keys as tapped and where, and the next key's place.
struct Tapped {
    planned: Planned,
    input: Text,
    touches: Vec<Option<Touch>>,
    next_touch: Option<Touch>,
}

struct SlipRun<'r> {
    run: TableRun<'r>,
    slips: SlipCosts,
}

impl SlipRun<'_> {
    /// [planned] tapped with [hand], [slip] or clean, by [seed].
    fn units(&self, planned: &[Planned], hand: &str, slip: bool, seed: u64) -> Result<Vec<Tapped>> {
        // each word its own sample, told apart by its place: the simulation picks a slip by the expected text
        let sample = |(i, (word, input)): (usize, (&Text, Text))| Sample {
            input: lossy(&input),
            expected: format!("{}#{i}", lossy(word)),
            ..Sample::default()
        };
        let tap = |inputs: Vec<(&Text, Text)>, kind: &str, seed: u64| -> Result<HashMap<String, Sample>> {
            let samples: Vec<Sample> = inputs.into_iter().enumerate().map(sample).collect();
            let sim = TouchSim::parse(&format!("qwerty:{hand}:{kind}:{seed}"))?;
            Ok(sim.convert(&samples).into_iter().map(|s| (s.expected.clone(), s)).collect())
        };
        let codes = planned.iter().map(|p| (&p.word, p.code.clone())).collect();
        let nexts = planned.iter().map(|p| (&p.word, vec![p.follow.unwrap_or(b'a' as u16)])).collect();
        let mut tapped = tap(codes, if slip { "slip" } else { "clean" }, seed)?;
        let mut next = tap(nexts, "clean", seed + 1)?;
        let unit = |(i, p): (usize, &Planned)| {
            let key = format!("{}#{i}", lossy(&p.word));
            let t = tapped.remove(&key)?;
            let next_touch = next.remove(&key).and_then(|n| n.touches?.into_iter().next()?);
            Some(Tapped {
                planned: p.clone(),
                input: u16s(&t.input),
                touches: t.touches.unwrap_or_default(),
                next_touch,
            })
        };
        Ok(planned.iter().enumerate().filter_map(unit).collect())
    }

    /// [planned] typed by the shortest part of a code that shows each word first, those with none left out.
    fn by_parts(&self, planned: Vec<Planned>) -> Vec<Planned> {
        let mut parts: HashMap<Text, Option<Text>> = HashMap::new();
        let part = |p: Planned| {
            let code = parts.entry(p.word.clone()).or_insert_with(|| self.shortest_part(&p.word)).clone()?;
            let next = p.follow.filter(|&n| self.tops(&code, &p.word, n));
            let keys = code.len() + next.is_none() as usize;
            Some(Planned { code, typed: Typed { keys, first: true, auto: false }, next, ..p })
        };
        planned.into_iter().filter_map(part).collect()
    }

    // None where none shows it first before one commits itself
    fn shortest_part(&self, word: &[u16]) -> Option<Text> {
        let mut tried: Vec<&[u16]> = Vec::new();
        for part in self.run.codes.get(word)?.iter().flat_map(|code| (1..=code.len()).map(|n| &code[..n])) {
            if !tried.contains(&part) {
                tried.push(part);
            }
        }
        tried.sort_by_key(|p| p.len());
        for part in tried {
            let mut session = self.run.session(self.run.weighed(), None);
            let shown: Vec<Snapshot> = part.iter().map(|&c| session.apply(&Action::key(c))).collect();
            let committed: Text = shown.iter().flat_map(|s| s.commit.iter().copied()).collect();
            if committed == word {
                return None;
            }
            if committed.is_empty() && shown.last().and_then(|s| s.candidates.first()).is_some_and(|c| c == word) {
                return Some(part.to_vec());
            }
        }
        None
    }

    // whether [part] typed, then [next], commits [word] with [next] the next code's (顶字)
    fn tops(&self, part: &[u16], word: &[u16], next: u16) -> bool {
        let mut session = self.run.session(self.run.weighed(), None);
        part.iter().for_each(|&c| drop(session.apply(&Action::key(c))));
        let shown = session.apply(&Action::key(next));
        shown.commit == word && shown.preedit == self.run.options.shown(&[next])
    }

    /// What typing [unit] commits, with the slips read or not.
    fn type_(&self, unit: &Tapped, reading: bool) -> Text {
        let p = &unit.planned;
        let mut session = self.run.session(self.run.weighed(), reading.then_some(self.slips));
        let mut committed = Text::new();
        let mut shown = nothing_shown();
        let mut act = |session: &mut TableSession, action: Action, shown: &mut Snapshot| {
            *shown = session.apply(&action);
            committed.extend_from_slice(&shown.commit);
        };
        let key = |c, touch| Action::Key { char: c, glided: false, at: f32::NAN, touch, caps_lock: false };
        for (k, &c) in unit.input.iter().enumerate() {
            act(&mut session, key(c, unit.touches.get(k).cloned().flatten()), &mut shown);
        }
        let mut left: &[u16] = &[];
        // meant to commit itself but did not: the next word's first key comes, as typed without looking
        let follow = p.follow.as_ref().filter(|_| p.typed.auto && !shown.preedit.is_empty());
        if let Some(next) = p.next.as_ref().or(follow) {
            act(&mut session, key(*next, unit.next_touch.clone()), &mut shown);
            left = std::slice::from_ref(next);
        } else if p.typed.auto {
        } else if p.typed.first {
            act(&mut session, Action::Select(0), &mut shown);
        } else {
            let at = session.candidates(0, 50).iter().position(|c| c.text == p.word);
            act(&mut session, at.map_or(Action::Select(0), |at| Action::Pick(at as i32)), &mut shown);
        }
        // what is left but the next code's key: a space commits it (or drops it), then the next key's own code
        if !shown.preedit.is_empty() && shown.preedit != self.run.options.shown(left) {
            act(&mut session, Action::Select(0), &mut shown);
        }
        committed
    }

    // where [input] first leads to no code (空码), past its first key: its length so far
    fn dead(&self, input: &[u16]) -> Option<usize> {
        (2..=input.len()).find(|&n| !self.run.dictionary.has_match(&input[..n], self.run.options.matching_key))
    }
}

type Moves = BTreeMap<(Went, Went), usize>;

/// `table-slips <table.data> <set.tsv>`: a table's codes tapped with a place, on the same taps with slips read and without.
pub fn slips(operands: &[String], o: &Options) -> Result<i32> {
    let (name, options) = preset(o)?;
    let by_parts = o.one_of("plan", &["whole", "prefix"])? == Some("prefix");
    let mut costs = SLIPS;
    costs.cost.floor = o.float("floor", costs.cost.floor)?;
    costs.topping_floor = o.float("topping-floor", costs.topping_floor)?;
    let words = o.get("words").map(engine::data).transpose()?.map(|d| text_words(d, engine::index(d)));
    let texts = texts(of_half(sets::parse(&read(&operands[1])?)?, o.get("half")));
    let mut run = TableRun::new(dictionary(&operands[0])?, options, words.as_ref());
    let mut planned: Vec<Planned> = texts.iter().flat_map(|t| run.plan(&u16s(t)).0).collect();
    let s = SlipRun { run, slips: costs };
    if by_parts {
        planned = s.by_parts(planned);
    }
    let hand = o.get("hand").unwrap_or("s0.2");
    let seed = o.of("seed", |_: &u64| true)?.unwrap_or(1);
    let [clean, slipped] = [s.units(&planned, hand, false, seed)?, s.units(&planned, hand, true, seed)?];

    let mut misses = Vec::new();
    let mut changed = 0;
    for u in &clean {
        let (off, on) = (s.type_(u, false), s.type_(u, true));
        if off != on {
            changed += 1;
            let p = &u.planned;
            let cells = [&p.word, &p.code, &u.input, &off, &on].map(|t| lossy(t)).join("\t");
            misses.push(format!("clean\t{cells}"));
        }
    }
    let [mut all, mut empty, mut after_whole] = [Moves::new(), Moves::new(), Moves::new()];
    for u in &slipped {
        let p = &u.planned;
        let on = s.type_(u, true);
        let went = |typed: &Text| match typed {
            t if *t == p.word => Went::Right,
            t if t.is_empty() => Went::Nothing,
            _ => Went::Wrong,
        };
        let way = (went(&s.type_(u, false)), went(&on));
        *all.entry(way).or_insert(0) += 1;
        let Some(dead) = s.dead(&u.input) else { continue };
        *empty.entry(way).or_insert(0) += 1;
        // the key that led nowhere came after a whole code, which the tables that top (顶字) commit
        let before = &u.input[..dead - 1];
        if s.run.dictionary.first_of(before).is_some_and(|i| s.run.dictionary.code_length(i) == before.len()) {
            *after_whole.entry(way).or_insert(0) += 1;
        }
        if way.1 == Went::Wrong {
            let cells = [&p.word, &p.code, &u.input, &on].map(|t| lossy(t)).join("\t");
            misses.push(format!("wrong\t{cells}"));
        }
    }

    let sum =
        |m: &Moves, keep: &dyn Fn(&(Went, Went)) -> bool| m.iter().filter(|e| keep(e.0)).map(|e| e.1).sum::<usize>();
    let (n, dead) = (sum(&all, &|_| true), sum(&empty, &|_| true));
    let row = |m: &Moves, of: usize, on: bool| {
        let one = |(w, name): (Went, &str)| {
            let k = sum(m, &|way| w == if on { way.1 } else { way.0 });
            format!("{name} {k} ({})", percent(k, of, 1))
        };
        WENT.map(one).join(" / ")
    };
    let moves = |m: &Moves| {
        m.iter().map(|((a, b), n)| format!("{}->{} {n}", a.name(), b.name())).collect::<Vec<_>>().join(", ")
    };
    let recovered = sum(&all, &|w| w.0 != Went::Right && w.1 == Went::Right);
    let broken = sum(&all, &|w| w.0 == Went::Right && w.1 != Went::Right);
    let plan = if by_parts {
        let whole = |u: &&Tapped| !s.run.codes.get(&u.planned.word).is_some_and(|c| c.contains(&u.planned.code));
        let partial = clean.iter().filter(whole).count();
        format!("parts that show the word first ({partial} of {} no whole code)", clean.len())
    } else {
        "whole codes".into()
    };
    let (floor, topping) = (costs.cost.floor, costs.topping_floor);
    let half = o.get("half").unwrap_or("all");
    println!("{name}, {plan}, floor {floor:?}, topping {topping:?}, {hand}, {half}: {} texts", texts.len());
    println!("  clean: {} words, changed by reading slips (exact -> other) {changed}", clean.len());
    println!("  slipped: {n} words; still a code {}, made an empty code {dead}", n - dead);
    println!("    all   off: {}", row(&all, n, false));
    println!("          on:  {}", row(&all, n, true));
    println!("    empty off: {}", row(&empty, dead, false));
    println!("          on:  {}", row(&empty, dead, true));
    println!("    empty, off -> on: {}", moves(&empty));
    println!("      of them after a whole code ({}): {}", sum(&after_whole, &|_| true), moves(&after_whole));
    let (of_slips, of_empty) = (percent(recovered, n, 1), percent(recovered, dead, 1));
    println!("    recovered {recovered} ({of_slips} of slips, {of_empty} of empty codes), broken {broken}");
    if let Some(path) = o.get("misses") {
        write_lines(path, misses)?;
    }
    if let Some(path) = o.get("touched") {
        write_lines(path, touched(&clean).into_iter().chain(touched(&slipped)))?;
    }
    Ok(0)
}

/// [units] as a set the device runner types (EngineEvalRunner): the keys of each word and how it ends, about as many a
/// line as a pinyin sample's, with their touches.
fn touched(units: &[Tapped]) -> Vec<String> {
    const KEYS: usize = 60;
    let mut lines = Vec::new();
    let mut line = Sample { expected: "-".into(), tag: "slips".into(), touches: Some(Vec::new()), ..Sample::default() };
    for (i, u) in units.iter().enumerate() {
        line.input += &lossy(&u.input);
        let touches = line.touches.get_or_insert_default();
        touches.extend((0..u.input.len()).map(|k| u.touches.get(k).cloned().flatten()));
        if u.planned.next.is_none() && !u.planned.typed.auto {
            // a space: the runner times keys, which candidate it commits is no matter
            line.input.push(' ');
            touches.push(None);
        }
        if touches.len() >= KEYS || i + 1 == units.len() {
            lines.push(sets::line(&line));
            line.input.clear();
            line.touches = Some(Vec::new());
        }
    }
    lines
}

/// `table-offers <pinyin.data> <set.tsv> <x.data>`: how often a table offers a word to remember when every character of a
/// sentence is typed alone, a pause after each, and after its last alone; and how many names are offered whole.
pub fn offers(operands: &[String], o: &Options) -> Result<i32> {
    let data = engine::data(&operands[0])?;
    let words = text_words(data, engine::index(data));
    let boundaries = |text: &[u16]| words.boundaries(text);
    let dictionary = dictionary(&operands[2])?;
    let options = TableOptions::wubi();
    let saved = SavedPhrases::new(dictionary.clone(), Text::new(), None);
    let offer = |offers: &mut TableWordOffers| {
        offers.offer(Some(&boundaries), &mut |text| table_code(&dictionary, &options, &saved, &|_, _| false, text))
    };
    let characters = |text: &str| text.chars().map(|c| u16s(c.encode_utf8(&mut [0; 4]))).collect::<Vec<Text>>();
    let samples = sets::parse(&read(&operands[1])?)?;
    let (mut positions, mut offered, mut at_end, mut offered_words) = (0, 0, 0, 0);
    for sample in &samples {
        let mut offers = TableWordOffers::new();
        let mut han = 0;
        let mut last = false;
        for (c, text) in sample.expected.chars().zip(characters(&sample.expected)) {
            offers.committed(&text);
            if !is_han_script(c as u32) {
                continue;
            }
            let made = offer(&mut offers);
            positions += (han > 0) as usize;
            han += 1;
            last = made.is_some();
            offered += last as usize;
            offered_words += made.map_or(0, |m| m.words.len());
        }
        at_end += last as usize;
    }
    println!(
        "offered after a character   {offered} of {positions} ({}), {offered_words} words",
        percent(offered, positions.max(1), 1)
    );
    println!(
        "offered at a sentence's end {at_end} of {} ({})",
        samples.len(),
        percent(at_end, samples.len().max(1), 1)
    );
    let names = o.get("names").map(read).transpose()?.unwrap_or_default();
    let names: Vec<&str> = names.lines().map(str::trim).filter(|n| !n.is_empty()).collect();
    if !names.is_empty() {
        let whole = |name: &&&str| {
            let mut offers = TableWordOffers::new();
            characters(name).iter().for_each(|c| offers.committed(c));
            offer(&mut offers).is_some_and(|o| o.words.iter().any(|w| lossy(&w.text) == ***name))
        };
        let n = names.iter().filter(whole).count();
        println!("names offered whole         {n} of {} ({})", names.len(), percent(n, names.len(), 1));
    }
    Ok(0)
}
