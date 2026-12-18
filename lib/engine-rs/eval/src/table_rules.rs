// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Rules for learning a table's words with no tap, tried on what a typist puts in a character at a time, with the
//! models as gates (`table-rules`). The engine has none of them yet: this reads the typing, not the engine, and says
//! what each rule would learn.

use crate::args::Options;
use crate::engine::dealt;
use crate::typist::{
    self, As, Dice, Files, Keyboard, Order, Script, Table, Unit, World, columns, labels, scripts, yet,
};
use crate::{Result, metrics, write_lines};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Instant;
use youmo_engine::data::NO_WORD;
use youmo_engine::rerank::SentenceModel;
use youmo_engine::runtime::settings::ModelLevel;
use youmo_engine::session::table_word_offers::is_han_script;
use youmo_engine::text::{Text, code_point_count, lossy};

/// Characters a typing day.
const DAY: usize = 1000;
const LOOKED: i32 = 60;
/// The longest run learned, in characters, as 笔画's words.
const LONGEST: usize = 12;
/// Times a word is seen at a stop before it is learned, with two characters before it and two after it among them: one
/// the dictionary has, one it has not (each time on a day of its own).
const KNOWN_TIMES: usize = 2;
const NEW_TIMES: usize = 3;

/// What judges a run: the word model's split, or a sentence model's links between characters.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Gate {
    None,
    Ngram,
    Small,
    Large,
}

/// A rule: the repeats, a gate on each of them, or a gate alone at the first sight.
#[derive(Clone, Copy)]
struct Rule {
    name: &'static str,
    gate: Gate,
    repeats: bool,
}

const RULES: [Rule; 7] = [
    Rule { name: "repeats", gate: Gate::None, repeats: true },
    Rule { name: "repeats, n-gram veto", gate: Gate::Ngram, repeats: true },
    Rule { name: "repeats, 4M veto", gate: Gate::Small, repeats: true },
    Rule { name: "repeats, 25M veto", gate: Gate::Large, repeats: true },
    Rule { name: "n-gram alone", gate: Gate::Ngram, repeats: false },
    Rule { name: "4M alone", gate: Gate::Small, repeats: false },
    Rule { name: "25M alone", gate: Gate::Large, repeats: false },
];

/// A word offered to remember where the typist stopped.
struct Run {
    text: Text,
    line: usize,
    /// Where it is in its line, in UTF-16 units.
    start: usize,
    end: usize,
    day: usize,
    /// Where its line ends in all that was typed, for what is typed after it.
    after: usize,
}

#[derive(Clone, Copy)]
struct Hand {
    spell: f64,
    pause: f64,
}

/// What the engine offers to remember where the typist stops (a pause, a word, punctuation, a line's end) after
/// characters typed one at a time, as `table-words` types [lines] with the same dice; and the text typed.
fn runs(
    w: &World,
    order: &Order,
    k: &mut Keyboard,
    lines: &[String],
    hand: Hand,
    chars: usize,
    seed: i64,
) -> (Vec<Run>, Vec<Text>) {
    let mut dice = Dice::new(seed);
    let (mut out, mut typed, mut count) = (Vec::new(), Vec::new(), 0);
    'typing: for (n, line) in lines.iter().enumerate() {
        let text: Text = line.encode_utf16().collect();
        typed.push(text.clone());
        k.context(true);
        let mut at = 0;
        // the offer after the last character typed alone, till it is known whether the typist stops there
        let mut pending: Vec<Text> = Vec::new();
        let close = |out: &mut Vec<Run>, pending: &mut Vec<Text>, at: usize, count: usize| {
            for word in pending.drain(..) {
                let Some(start) = (0..=at.saturating_sub(word.len())).rev().find(|&s| text[s..].starts_with(&word))
                else {
                    continue;
                };
                let end = start + word.len();
                out.push(Run { text: word, line: n, start, end, day: count / DAY, after: 0 });
            }
        };
        for unit in w.units(line, order, &mut dice, hand.spell) {
            let word = match unit {
                Unit::Word(word) => word,
                Unit::Other(other) => {
                    close(&mut out, &mut pending, at, count);
                    k.other(&other);
                    at += other.encode_utf16().count();
                    continue;
                }
            };
            let alone = code_point_count(&word) == 1;
            if !alone {
                close(&mut out, &mut pending, at, count);
            }
            pending.clear();
            let known = order.known(&word).expect("a unit of the table's");
            if k.code(&known.code).is_empty() {
                match k.at(&word, LOOKED) {
                    Some(at) => drop(k.pick(at)),
                    None => k.drop_code(),
                }
            }
            at += word.len();
            count += code_point_count(&word);
            if alone {
                let offered = k.offer.take().map(|o| o.words).unwrap_or_default();
                pending.extend(offered.into_iter().map(|o| o.text).filter(|t| code_point_count(t) <= LONGEST));
                if dice.under(hand.pause) {
                    close(&mut out, &mut pending, at, count);
                }
            }
            if count >= chars {
                close(&mut out, &mut pending, at, count);
                typed.last_mut().expect("a line").truncate(at);
                break 'typing;
            }
        }
        close(&mut out, &mut pending, at, count);
    }
    let mut ends = Vec::with_capacity(typed.len());
    let mut sum = 0;
    for t in &typed {
        sum += t.len() + 1;
        ends.push(sum);
    }
    out.iter_mut().for_each(|r| r.after = ends[r.line]);
    (out, typed)
}

/// Each gate's verdict on each run, and the time each took.
struct Verdicts {
    pass: HashMap<Gate, Vec<bool>>,
    micros: HashMap<Gate, Vec<f64>>,
}

fn han(c: Option<&u16>) -> bool {
    c.is_some_and(|&c| is_han_script(c as u32))
}

/// Whether each run's edges are where the word model splits its line: a model word across one makes it a piece.
fn by_ngram(w: &World, typed: &[Text], runs: &[Run], micros: &mut Vec<f64>) -> Vec<bool> {
    runs.iter()
        .map(|r| {
            let from = Instant::now();
            let line = &typed[r.line];
            let mut edges = BTreeSet::from([0]);
            let mut at = 0;
            for word in w.words(line) {
                at += word.len();
                edges.insert(at);
            }
            let pass = edges.contains(&r.start) && (edges.contains(&r.end) || r.end >= line.len());
            micros.push(from.elapsed().as_secs_f64() * 1e6);
            pass
        })
        .collect()
}

/// Whether each run holds together for [model]: no link across an edge to a Han character stronger than the
/// weakest link inside, a link being the log-probability of a character after the text before it.
fn by_model(model: &SentenceModel, typed: &[Text], runs: &[Run], micros: &mut Vec<f64>) -> Vec<bool> {
    let mut scorer = model.scorer(false);
    runs.iter()
        .map(|r| {
            let from = Instant::now();
            let line = &typed[r.line];
            let right = han(line.get(r.end));
            let to = if right { r.end + 1 } else { r.end };
            let readings: Vec<&[u16]> = (r.start + 1..=to).map(|e| &line[r.start..e]).collect();
            let s = scorer.score(&line[..r.start], &readings, false);
            let run = r.end - r.start;
            let inner = (1..run).map(|i| s[i] - s[i - 1]).fold(f32::INFINITY, f32::min);
            let left = if r.start > 0 && han(line.get(r.start - 1)) { s[0] } else { f32::NEG_INFINITY };
            let right = if right { s[run] - s[run - 1] } else { f32::NEG_INFINITY };
            micros.push(from.elapsed().as_secs_f64() * 1e6);
            left.max(right) <= inner
        })
        .collect()
}

fn verdicts(w: &World, typed: &[Text], runs: &[Run]) -> Verdicts {
    let mut v = Verdicts { pass: HashMap::new(), micros: HashMap::new() };
    let mut micros = Vec::new();
    v.pass.insert(Gate::Ngram, by_ngram(w, typed, runs, &mut micros));
    v.micros.insert(Gate::Ngram, micros);
    for (gate, model) in [(Gate::Small, w.models()[0]), (Gate::Large, w.models()[1])] {
        let mut micros = Vec::new();
        let pass = match model {
            Some(m) => by_model(m, typed, runs, &mut micros),
            None => vec![false; runs.len()],
        };
        v.pass.insert(gate, pass);
        v.micros.insert(gate, micros);
    }
    v.pass.insert(Gate::None, vec![true; runs.len()]);
    v
}

/// A run's sightings so far, apart by their neighbours.
#[derive(Default)]
struct Seen {
    times: usize,
    lefts: Vec<u16>,
    rights: Vec<u16>,
    days: Vec<usize>,
}

/// What [rule] learns of [runs], by the index of the run that taught each.
fn learned(rule: Rule, w: &World, order: &Order, typed: &[Text], runs: &[Run], v: &Verdicts) -> BTreeMap<Text, usize> {
    let mut seen: HashMap<&[u16], Seen> = HashMap::new();
    let mut out = BTreeMap::new();
    for (i, r) in runs.iter().enumerate() {
        // a run the table has is only placed anew
        if out.contains_key(&r.text) || order.has(&r.text) || !v.pass[&rule.gate][i] {
            continue;
        }
        if !rule.repeats {
            out.insert(r.text.clone(), i);
            continue;
        }
        let line = &typed[r.line];
        let known = w.index.find(&r.text) != NO_WORD;
        let s = seen.entry(&r.text).or_default();
        s.times += 1;
        // a line's edge is a neighbour like no other
        let edge = u16::MAX - s.times as u16;
        let left = if r.start > 0 { line[r.start - 1] } else { edge };
        let right = line.get(r.end).copied().unwrap_or(edge);
        for (all, one) in [(&mut s.lefts, left), (&mut s.rights, right)] {
            if !all.contains(&one) {
                all.push(one);
            }
        }
        if !s.days.contains(&r.day) {
            s.days.push(r.day);
        }
        let apart = s.lefts.len() >= 2 && s.rights.len() >= 2;
        let enough = if known { s.times >= KNOWN_TIMES } else { s.times >= NEW_TIMES && s.days.len() >= NEW_TIMES };
        if apart && enough {
            out.insert(r.text.clone(), i);
        }
    }
    out
}

/// The numbers of one rule on one typing.
#[derive(Default, Clone)]
struct Tally {
    chars: usize,
    learned: BTreeSet<Text>,
    /// Typed again after it was learned: by its own code, which ends its trial.
    promoted: BTreeSet<Text>,
    /// Of the codes the promoted come under, those that put their one entry in by themselves.
    stopped: BTreeSet<Text>,
}

struct Job<'s> {
    table: Table,
    script: &'s Script,
    hand: Hand,
}

struct Done {
    tallies: Vec<Tally>,
    /// Labelled W, not in the dictionary, seen at a stop at all.
    new_seen: BTreeSet<Text>,
    micros: HashMap<Gate, Vec<f64>>,
    runs: usize,
}

/// `table-rules <data dir> <text>...`.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let tables = typist::tables(o, "wubi")?;
    let pauses = o.list("pauses", "0.05,0.2", |p| (0.0..=1.0).contains(p))?;
    let spells = o.list("spell", "0,1", |p| (0.0..=1.0).contains(p))?;
    let (chars, seed) = (o.count("chars", 20_000)?, o.count("seed", 1)? as i64);
    let labels = o.get("labels").map(labels).transpose()?.unwrap_or_default();
    let scripts = scripts(&operands[1..])?;
    // without the sentence models (--models off) their gates are left out
    let models = o.on("models", true)?;
    let files = Files::read(&operands[0], &[if models { ModelLevel::High } else { ModelLevel::Low }])?;
    let rules: Vec<Rule> = RULES.into_iter().filter(|r| models || matches!(r.gate, Gate::None | Gate::Ngram)).collect();
    let mut jobs = Vec::new();
    for &table in &tables {
        for script in &scripts {
            for &spell in &spells {
                jobs.extend(pauses.iter().map(|&pause| Job { table, script, hand: Hand { spell, pause } }));
            }
        }
    }
    let done = dealt(&jobs, o.threads()?, |mine| {
        let world = World::new(&files)?;
        let mut orders: BTreeMap<&str, Order> = BTreeMap::new();
        let mut out = Vec::new();
        for j in mine {
            if !orders.contains_key(j.table.name) {
                orders.insert(j.table.name, Order::new(&files, j.table)?);
            }
            let order = &orders[j.table.name];
            let set = As { level: ModelLevel::Low, order_by_use: yet::ORDERS[1].1, as_typed: false };
            let mut k = world.keyboard(j.table.listed, j.table.own, &set);
            let (runs, typed) = runs(&world, order, &mut k, &j.script.lines, j.hand, chars, seed);
            let all: Text = typed.join(&u16::from(b'\n'));
            let typed_chars = typed.iter().map(|t| t.iter().filter(|&&c| is_han_script(c as u32)).count()).sum();
            let v = verdicts(&world, &typed, &runs);
            let tallies = rules
                .iter()
                .map(|&rule| {
                    let learned = learned(rule, &world, order, &typed, &runs, &v);
                    let promoted: BTreeSet<Text> = learned
                        .iter()
                        .filter(|&(t, &i)| {
                            all[runs[i].after.min(all.len())..].windows(t.len()).any(|w| w == t.as_slice())
                        })
                        .map(|(t, _)| t.clone())
                        .collect();
                    let codes = promoted.iter().filter_map(|t| order.dictionary.encode(t));
                    let stopped = codes.filter(|c| order.commits_itself(c)).collect();
                    Tally { chars: typed_chars, learned: learned.into_keys().collect(), promoted, stopped }
                })
                .collect();
            let new_seen = runs
                .iter()
                .filter(|r| labels.get(&r.text) == Some(&'W') && world.index.find(&r.text) == NO_WORD)
                .map(|r| r.text.clone())
                .collect();
            out.push(Done { tallies, new_seen, micros: v.micros, runs: runs.len() });
        }
        Ok(out)
    })?;
    print!("{}", report(&jobs, &done, &rules, &tables, &spells, &pauses, &labels, chars));
    if let Some(out) = o.get("out") {
        let mut lines = vec!["table\ttext\tspell\tpause\trule\tword\tpromoted\tlabel".to_string()];
        for (j, d) in jobs.iter().zip(&done) {
            for (rule, t) in rules.iter().zip(&d.tallies) {
                lines.extend(t.learned.iter().map(|w| {
                    let label = labels.get(w).map_or("?".into(), char::to_string);
                    let Hand { spell, pause } = j.hand;
                    let promoted = t.promoted.contains(w);
                    let head = format!("{}\t{}\t{spell}\t{pause}\t{}", j.table.name, j.script.name, rule.name);
                    format!("{head}\t{}\t{promoted}\t{label}", lossy(w))
                }));
            }
        }
        write_lines(out, lines)?;
    }
    Ok(0)
}

#[allow(clippy::too_many_arguments)]
fn report(
    jobs: &[Job],
    done: &[Done],
    rules: &[Rule],
    tables: &[Table],
    spells: &[f64],
    pauses: &[f64],
    labels: &BTreeMap<Text, char>,
    chars: usize,
) -> String {
    let share = |p: f64| format!("{}%", (p * 100.0).round());
    let head = "table,a character at a time,stops,rule,learned,not words,unlabelled,new words kept,promoted,not words,codes stopped";
    let mut rows = vec![head.split(',').map(String::from).collect::<Vec<_>>()];
    for table in tables {
        for &spell in spells {
            for &pause in pauses {
                let here: Vec<&Done> = jobs
                    .iter()
                    .zip(done)
                    .filter(|(j, _)| j.table.name == table.name && j.hand.spell == spell && j.hand.pause == pause)
                    .map(|(_, d)| d)
                    .collect();
                let seen: usize = here.iter().map(|d| d.new_seen.len()).sum();
                for (k, rule) in rules.iter().enumerate() {
                    // the texts apart: a word learned in two is two
                    let sum = |of: &dyn Fn(&Tally) -> usize| here.iter().map(|d| of(&d.tallies[k])).sum::<usize>();
                    let mut x = (0, 0, 0, 0, 0, 0);
                    for d in &here {
                        let t = &d.tallies[k];
                        let count = |w: &BTreeSet<Text>| {
                            let of: Vec<char> = w.iter().filter_map(|w| labels.get(w).copied()).collect();
                            (of.iter().filter(|&&l| l == 'X').count(), of.len())
                        };
                        let (a, b) = count(&t.learned);
                        let (c, e) = count(&t.promoted);
                        x.0 += a;
                        x.1 += b;
                        x.2 += c;
                        x.3 += e;
                        x.4 += t.learned.intersection(&d.new_seen).count();
                        x.5 += t.learned.len() - b;
                    }
                    let kept = format!("{} of {seen}", x.4);
                    rows.push(vec![
                        table.name.into(),
                        share(spell),
                        share(pause),
                        rule.name.into(),
                        sum(&|t| t.learned.len()).to_string(),
                        metrics::percent(x.0, x.1, 0),
                        x.5.to_string(),
                        kept,
                        sum(&|t| t.promoted.len()).to_string(),
                        metrics::percent(x.2, x.3, 0),
                        sum(&|t| t.stopped.len()).to_string(),
                    ]);
                }
            }
        }
    }
    let mut out = format!(
        "learned with no tap, after {chars} characters a text (a text may be shorter), the texts added; not words: of those \
         labelled; new words kept: labelled words the dictionary has not, of those seen at a stop; promoted: typed again \
         after (by its own code, ending its trial); codes stopped: the promoted ones' codes that put their one entry in \
         by themselves\n"
    );
    out += &columns(&rows);
    let mut times = vec![["gate", "runs judged", "median µs", "p95 µs", "max µs"].map(String::from).to_vec()];
    for (gate, name) in [(Gate::Ngram, "n-gram"), (Gate::Small, "4M"), (Gate::Large, "25M")] {
        if !rules.iter().any(|r| r.gate == gate) {
            continue;
        }
        let mut all: Vec<i64> = done.iter().flat_map(|d| d.micros[&gate].iter().map(|&m| (m * 10.0) as i64)).collect();
        all.sort_unstable();
        let at = |p| metrics::percentile(&all, p).map_or("-".into(), |m| format!("{:.1}", m as f64 / 10.0));
        times.push(vec![name.into(), all.len().to_string(), at(50), at(95), at(100)]);
    }
    let runs: usize = done.iter().map(|d| d.runs).sum();
    let typed: usize = done.iter().map(|d| d.tallies[0].chars).sum();
    let rate = 1000.0 * runs as f64 / typed.max(1) as f64;
    out += &format!(
        "\na gate's time, once a run ends ({runs} runs, {rate:.1} per 1,000 characters; --threads 1 to time)\n"
    );
    out + &columns(&times)
}
