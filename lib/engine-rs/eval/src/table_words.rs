// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The words a table's user gets by typing characters one at a time, and the codes they stop from putting a word in by
//! themselves (`table-words`).

use crate::args::Options;
use crate::engine::dealt;
use crate::typist::{
    self, As, Dice, Files, Keyboard, Order, Script, Table, Unit, World, columns, labels, scripts, yet,
};
use crate::{Result, ensure, fail, metrics, write_lines};
use std::collections::{BTreeMap, BTreeSet};
use youmo_engine::runtime::settings::ModelLevel;
use youmo_engine::text::{Text, code_point_count, lossy};

const LOOKED: i32 = 60;

#[derive(Clone, Copy)]
struct Hand {
    /// How many of the table's words are typed a character at a time.
    spell: f64,
    /// How often it stops after a character, long enough to read an offer.
    pause: f64,
    taps: bool,
}

#[derive(Default)]
struct Learned {
    chars: usize,
    /// Put in as another than meant.
    wrong: usize,
    words: BTreeSet<Text>,
    /// Of them, those the table has not: a word it has is only placed anew.
    new: BTreeSet<Text>,
    /// Codes that put their one entry in by themselves till these words came.
    stopped: BTreeSet<Text>,
    /// The same once each word was typed by its own code: a word on trial stops none before.
    tried: BTreeSet<Text>,
}

fn typed(w: &World, order: &Order, k: &mut Keyboard, lines: &[String], hand: Hand, chars: usize, seed: i64) -> Learned {
    const DAY: usize = 1000;
    let mut dice = Dice::new(seed);
    let mut out = Learned::default();
    'typing: for line in lines {
        k.context(true);
        for unit in w.units(line, order, &mut dice, hand.spell) {
            let text = match unit {
                Unit::Word(word) => word,
                Unit::Other(other) => {
                    k.other(&other);
                    continue;
                }
            };
            let known = order.known(&text).expect("a unit of the table's");
            let mut put = k.code(&known.code);
            if put.is_empty() {
                match k.at(&text, LOOKED) {
                    Some(at) => put = k.pick(at).commit,
                    None => k.drop_code(),
                }
            }
            out.wrong += (put != text) as usize;
            if code_point_count(&text) == 1 && dice.under(hand.pause) {
                k.stops(hand.taps);
            }
            out.chars += code_point_count(&text);
            k.on_day(out.chars / DAY);
            if out.chars >= chars {
                break 'typing;
            }
        }
    }
    // the last run ends as any other
    k.context(true);
    out.words = k.own_words();
    out.new = out.words.iter().filter(|w| !order.has(w)).cloned().collect();
    out.stopped = stopped(order, k, &out.words);
    k.learning = true;
    for word in &out.words {
        let Some(code) = order.dictionary.encode(word) else { continue };
        k.context(true);
        if k.code(&code).is_empty() {
            match k.at(word, LOOKED) {
                Some(at) => drop(k.pick(at)),
                None => k.drop_code(),
            }
        }
    }
    k.context(true);
    out.tried = stopped(order, k, &out.words);
    out
}

/// The codes [words] come under that put their one entry in by themselves in the table alone, and on [k] no more.
fn stopped(order: &Order, k: &mut Keyboard, words: &BTreeSet<Text>) -> BTreeSet<Text> {
    let codes: BTreeSet<Text> = words.iter().filter_map(|w| order.dictionary.encode(w)).collect();
    k.learning = false;
    let waits = |code: &Text| {
        k.context(true);
        let put = k.code(code);
        k.drop_code();
        put.is_empty()
    };
    codes.into_iter().filter(|c| order.commits_itself(c)).filter(waits).collect()
}

struct Job<'s> {
    table: Table,
    script: &'s Script,
    hand: Hand,
}

/// `table-words <data dir> <text>...`.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let tables = typist::tables(o, "wubi")?;
    let pauses = o.list("pauses", "0.05,0.2", |p| (0.0..=1.0).contains(p))?;
    let spells = o.list("spell", "0,1", |p| (0.0..=1.0).contains(p))?;
    let own = o.list("own", "5000,50000", |n| *n > 0)?;
    let (chars, seed) = (o.count("chars", 20_000)?, o.count("seed", 1)? as i64);
    let labels = o.get("labels").map(labels).transpose()?.unwrap_or_default();
    let scripts = scripts(&operands[1..])?;
    let levels = [ModelLevel::Low];
    let files = Files::read(&operands[0], &levels)?;
    let keyboard = |w: &World, t: Table| {
        w.keyboard(t.listed, t.own, &As { level: ModelLevel::Low, order_by_use: yet::ORDERS[1].1, as_typed: false })
    };
    let mut jobs = Vec::new();
    for &table in &tables {
        for script in &scripts {
            for &spell in &spells {
                for &pause in &pauses {
                    jobs.extend([false, true].map(|taps| Job { table, script, hand: Hand { spell, pause, taps } }));
                }
            }
        }
    }
    let threads = o.threads()?;
    let done = dealt(&jobs, threads, |mine| {
        let world = World::new(&files)?;
        let mut orders: BTreeMap<&str, Order> = BTreeMap::new();
        let run = |j: &Job| -> Result<Learned> {
            if !orders.contains_key(j.table.name) {
                orders.insert(j.table.name, Order::new(&files, j.table)?);
            }
            let mut k = keyboard(&world, j.table);
            let l = typed(&world, &orders[j.table.name], &mut k, &j.script.lines, j.hand, chars, seed);
            // or the numbers would go on saying it is not there
            let untapped = !j.hand.taps && !l.words.is_empty();
            if untapped && !yet::MAKES_WORDS_UNTAPPED {
                return fail("the engine makes words with no tap: yet::MAKES_WORDS_UNTAPPED is to say so".into());
            }
            Ok(l)
        };
        mine.into_iter().map(run).collect()
    })?;

    let head = "table,text,a character at a time,stops,learned,words,in the table,not words,of the new labelled,unlabelled,codes stopped,typed by their code once,the split's (A),A not words,A labelled,typed wrong";
    // the word model's own words are what the split learns; the rest came through the stage
    let split = World::new(&files)?;
    let mut rows = vec![head.split(',').map(String::from).collect::<Vec<_>>()];
    let mut listed = vec!["table\ttext\tspell\tpause\ttapped\tword\tlabel\tsplit".to_string()];
    for (j, l) in jobs.iter().zip(&done) {
        let Hand { spell, pause, taps } = j.hand;
        let share = |p: f64| format!("{}%", (p * 100.0).round());
        let tapped = if taps { "offers tapped" } else { "by itself" };
        let mut row = vec![j.table.name.into(), j.script.name.clone(), share(spell), share(pause), tapped.into()];
        if !taps && !yet::MAKES_WORDS_UNTAPPED {
            row.extend([yet::NOT_YET.to_string()].into_iter().chain((0..9).map(|_| "-".into())));
        } else {
            let sorted = Sorted::of(&l.new, &labels);
            let pieces = metrics::percent(sorted.pieces, sorted.labelled, 0);
            let counts = [l.words.len(), l.words.len() - l.new.len(), sorted.pieces].map(|n| n.to_string());
            let rest = [sorted.unlabelled, l.stopped.len(), l.tried.len()].map(|n| n.to_string());
            let a: BTreeSet<Text> = l.new.iter().filter(|w| split.words(w).len() == 1).cloned().collect();
            let by_a = Sorted::of(&a, &labels);
            let a_cols = [a.len().to_string(), by_a.pieces.to_string(), by_a.labelled.to_string()];
            row.extend(counts.into_iter().chain([pieces]).chain(rest).chain(a_cols));
            listed.extend(l.words.iter().map(|w| {
                let label = labels.get(w).map_or("?".into(), char::to_string);
                let how = if split.words(w).len() == 1 { "A" } else { "B" };
                format!("{}\t{}\t{spell}\t{pause}\t{tapped}\t{}\t{label}\t{how}", j.table.name, j.script.name, lossy(w))
            }));
        }
        row.push(l.wrong.to_string());
        rows.push(row);
    }
    println!("words of the user's after {chars} characters (a text may be shorter); one with no label is in no share");
    print!("{}", columns(&rows));
    if let Some(out) = o.get("out") {
        write_lines(out, listed)?;
    }

    let world = World::new(&files)?;
    let most = own.iter().copied().max().unwrap_or(0);
    let words = world.made_up(most, seed);
    ensure!(words.len() == most, "only {} words to be made of this data", words.len());
    let mut rows = vec![["table", "own words", "codes they come under", "codes stopped"].map(String::from).to_vec()];
    for &table in &tables {
        let order = Order::new(&files, table)?;
        for &n in &own {
            let mut k = keyboard(&world, table);
            k.own(&words[..n]);
            let own: BTreeSet<Text> = words[..n].iter().map(|w| w.0.clone()).collect();
            let codes: BTreeSet<Text> = own.iter().filter_map(|w| order.dictionary.encode(w)).collect();
            let stopped = stopped(&order, &mut k, &own).len();
            rows.push(vec![table.name.into(), n.to_string(), codes.len().to_string(), stopped.to_string()]);
        }
    }
    println!("\nwords made up, the user's before anything is typed");
    print!("{}", columns(&rows));
    Ok(0)
}

#[derive(Debug, PartialEq)]
struct Sorted {
    labelled: usize,
    pieces: usize,
    unlabelled: usize,
}

impl Sorted {
    fn of(words: &BTreeSet<Text>, labels: &BTreeMap<Text, char>) -> Sorted {
        let of: Vec<char> = words.iter().filter_map(|w| labels.get(w).copied()).collect();
        Sorted {
            labelled: of.len(),
            pieces: of.iter().filter(|&&l| l == 'X').count(),
            unlabelled: words.len() - of.len(),
        }
    }
}
