// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A table typed by one who knows its fixed order by heart, against what the engine puts first (`table-blind`).

use crate::args::Options;
use crate::engine::dealt;
use crate::typist::{
    self, ALL_TABLES, As, Dice, Files, Keyboard, Known, Order, Script, Table, Unit, World, columns, scripts, tier, yet,
};
use crate::{Result, ensure, write_lines};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use youmo_engine::runtime::settings::ModelLevel;
use youmo_engine::session::table_word_offers::is_han_script;
use youmo_engine::text::{Text, code_point_count};

/// How far down the list the typist looks.
const LOOKED: i32 = 60;
const PAGE: i32 = 5;
/// A code this short is a 简码.
const SHORT: usize = 2;

/// Who types.
#[derive(Clone, Debug, PartialEq)]
struct Typist {
    name: String,
    /// How often a word first under its code is looked for all the same, key by key.
    sight: f64,
    learns: bool,
    /// The words of their own they begin with.
    own: usize,
}

/// Of one typist's words under codes of one length.
#[derive(Default, Clone, Debug, PartialEq)]
struct Codes {
    blind: usize,
    wrong: usize,
    /// Puts itself in by the table alone, and did not.
    stopped: usize,
    /// Not first in the fixed order, and of them first now.
    behind: usize,
    gained: usize,
    /// Found by looking, not in the first place.
    picked: usize,
}

#[derive(Default, Clone, Debug, PartialEq)]
struct Tally {
    chars: usize,
    /// Text the table cannot type.
    missing: usize,
    short: Codes,
    full: Codes,
}

/// What the hand does wrong or otherwise.
struct Habits {
    /// Looking, takes the one beside it.
    slip: f64,
    /// Types a word a character at a time.
    spell: f64,
    /// Takes 重码 by the place they have in the fixed order, not by looking.
    by_place: bool,
    chars: usize,
    /// Characters a day.
    day: usize,
    seed: i64,
}

fn typed(w: &World, order: &Order, mut k: Keyboard, lines: &[String], who: &Typist, h: &Habits) -> Tally {
    let mut dice = Dice::new(h.seed);
    let mut t = Tally::default();
    k.learning = who.learns;
    for line in lines {
        k.context(true);
        for unit in w.units(line, order, &mut dice, h.spell) {
            let text = match unit {
                Unit::Word(word) => word,
                Unit::Other(other) => {
                    t.missing += other.chars().filter(|&c| is_han_script(c as u32)).count();
                    k.other(&other);
                    continue;
                }
            };
            let known = order.known(&text).expect("a unit of the table's");
            let codes = if known.code.len() <= SHORT { &mut t.short } else { &mut t.full };
            codes.behind += (known.at > 0) as usize;
            if who.sight >= 1.0 || known.at == 0 && dice.under(who.sight) {
                by_eye(&mut k, order, &text, codes, || dice.under(h.slip));
            } else {
                by_heart(&mut k, &text, &known, codes, h.by_place, || dice.under(h.slip));
            }
            t.chars += code_point_count(&text);
            k.on_day(t.chars / h.day);
            if t.chars >= h.chars {
                return t;
            }
        }
    }
    t
}

// looks after every key of the whole code, and takes the word as soon as it is on the page
fn by_eye(k: &mut Keyboard, order: &Order, text: &Text, codes: &mut Codes, mut slips: impl FnMut() -> bool) {
    let code = order.full(text);
    for (i, &c) in code.iter().enumerate() {
        let shown = k.key(c);
        if !shown.commit.is_empty() {
            return;
        }
        let among = if i + 1 == code.len() { LOOKED } else { PAGE };
        if let Some(at) = k.at(text, among) {
            codes.picked += (at > 0) as usize;
            k.pick(if shown.candidates.len() > 1 && slips() { beside(at) } else { at });
            return;
        }
    }
    k.drop_code();
}

// the code and a space; a word that is not first there looked for, or taken by its place
fn by_heart(
    k: &mut Keyboard,
    text: &Text,
    known: &Known,
    codes: &mut Codes,
    by_place: bool,
    mut slips: impl FnMut() -> bool,
) {
    let unseen = known.at == 0 || by_place;
    let mut out = k.code(&known.code);
    codes.stopped += (known.auto && out.is_empty()) as usize;
    if out.is_empty() {
        let now = k.at(text, LOOKED);
        codes.gained += (known.at > 0 && now == Some(0)) as usize;
        let at = if unseen { known.at } else { now.unwrap_or(0) };
        out = k.pick(if !unseen && slips() { beside(at) } else { at }).commit;
    }
    if !unseen {
        return;
    }
    codes.blind += 1;
    if out != *text {
        codes.wrong += 1;
        // seen at once: deleted and typed again, looking
        (0..code_point_count(&out)).for_each(|_| k.backspace());
        if k.code(&known.code).is_empty() {
            match k.at(text, LOOKED) {
                Some(at) => drop(k.pick(at)),
                None => k.drop_code(),
            }
        }
    }
}

fn beside(at: i32) -> i32 {
    if at > 0 { at - 1 } else { 1 }
}

struct Job<'s> {
    table: Table,
    script: &'s Script,
    level: ModelLevel,
    order: (&'static str, Option<bool>),
    who: &'s Typist,
}

/// The typists: nothing learned, then learning as they type, then with words of their own.
fn typists(sight: &[f64], own: &[usize]) -> Vec<Typist> {
    let one = |name: String, sight, learns, own| Typist { name, sight, learns, own };
    let mut all = vec![one("learns nothing".into(), 0.0, false, 0), one("never looks".into(), 0.0, true, 0)];
    all.extend(sight.iter().map(|&s| one(format!("looks {}%", (s * 100.0).round()), s, true, 0)));
    all.extend(own.iter().map(|&n| one(format!("{n} own words"), 0.0, true, n)));
    all
}

/// `table-blind <data dir> <text>...`.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let (tables, levels) = (typist::tables(o, ALL_TABLES)?, typist::tiers(o, "low,medium,high")?);
    let sight = o.list("sight", "0.2,0.5,1", |s| *s > 0.0 && *s <= 1.0)?;
    let own = o.list("own", "5000,50000", |n| *n > 0)?;
    let h = Habits {
        slip: o.share("slip")?,
        spell: o.share("spell")?,
        by_place: o.on("by-place", false)?,
        chars: o.count("chars", 20_000)?,
        day: o.count("day", 1000)?,
        seed: o.count("seed", 1)? as i64,
    };
    let scripts = scripts(&operands[1..])?;
    ensure!(scripts.iter().all(|s| !s.lines.is_empty()), "a text with no line");
    let files = Files::read(&operands[0], &levels)?;
    let who = typists(&sight, &own);
    let mut jobs = Vec::new();
    for (i, &level) in levels.iter().enumerate() {
        // a table in its own order is weighed by no model, so one tier is all of them
        for &order in yet::ORDERS.iter().filter(|s| i == 0 || s.1 != Some(false)) {
            for &table in &tables {
                let each = scripts.iter().flat_map(|script| who.iter().map(move |who| (script, who)));
                jobs.extend(each.map(|(script, who)| Job { table, script, level, order, who }));
            }
        }
    }
    let most = own.iter().copied().max().unwrap_or(0);
    let done = dealt(&jobs, o.threads()?, |mine| {
        let world = World::new(&files)?;
        let words = world.made_up(most, h.seed);
        ensure!(words.len() == most, "only {} words to be made of this data", words.len());
        let orders: RefCell<HashMap<&str, Rc<Order>>> = RefCell::default();
        let run = |j: &Job| -> Result<Tally> {
            let held = orders.borrow().get(j.table.name).cloned();
            let order = match held {
                Some(order) => order,
                None => Rc::new(Order::new(&files, j.table)?),
            };
            orders.borrow_mut().insert(j.table.name, order.clone());
            let set = As { level: j.level, order_by_use: j.order.1, as_typed: false };
            let mut k = world.keyboard(j.table.listed, j.table.own, &set);
            if j.who.own > 0 {
                k.own(&words[..j.who.own]);
            }
            Ok(typed(&world, &order, k, &j.script.lines, j.who, &h))
        };
        mine.into_iter().map(run).collect()
    })?;
    if let Some(out) = o.get("out") {
        let head = "tier\torder\ttable\ttext\ttypist\tchars\tmissing\tshort blind\tshort wrong\tshort stopped\tshort behind\tshort gained\tshort picked\tfull blind\tfull wrong\tfull stopped\tfull behind\tfull gained\tfull picked";
        let row = |(j, t): (&Job, &Tally)| {
            let of = |c: &Codes| {
                [c.blind, c.wrong, c.stopped, c.behind, c.gained, c.picked].map(|n| n.to_string()).join("\t")
            };
            let (chars, missing) = (t.chars, t.missing);
            let head = [tier(j.level), j.order.0, j.table.name, &j.script.name, &j.who.name].join("\t");
            format!("{head}\t{chars}\t{missing}\t{}\t{}", of(&t.short), of(&t.full))
        };
        write_lines(out, std::iter::once(head.into()).chain(jobs.iter().zip(&done).map(row)))?;
    }
    print!("{}", report(&jobs, &done, &tables, &who));
    Ok(0)
}

/// What of a tally, and of which typists.
type Measure = (&'static str, fn(&Tally) -> usize, fn(&Typist) -> bool);

const MEASURES: [Measure; 6] = [
    ("简码 typed blind, wrong first", |t| t.short.wrong, types_blind),
    ("full codes typed blind, wrong first", |t| t.full.wrong, types_blind),
    ("简码 not first in the table, first now", |t| t.short.gained, types_blind),
    ("full codes not first in the table, first now", |t| t.full.gained, types_blind),
    ("codes that put themselves in, waiting for a key now", |t| t.short.stopped + t.full.stopped, types_blind),
    ("found by looking, not first", |t| t.short.picked + t.full.picked, |w| w.sight > 0.0),
];

fn types_blind(who: &Typist) -> bool {
    who.sight < 1.0
}

/// Every number per 1,000 characters, the texts together.
fn report(jobs: &[Job], done: &[Tally], tables: &[Table], who: &[Typist]) -> String {
    let row = |name: &str, of: &dyn Fn(&Table) -> String| -> Vec<String> {
        [name.to_string()].into_iter().chain(tables.iter().map(of)).collect()
    };
    let rate = |of: &dyn Fn(&Tally) -> usize, here: &dyn Fn(&Job) -> bool| {
        let all = jobs.iter().zip(done).filter(|(j, _)| here(j)).map(|(_, t)| (of(t), t.chars));
        let (n, chars) = all.fold((0, 0), |sum, t| (sum.0 + t.0, sum.1 + t.1));
        format!("{:.2}", 1000.0 * n as f64 / chars.max(1) as f64)
    };
    let mut out = String::from("per 1,000 characters typed; a 简码 is a code of one or two keys\n\n");
    let always = |of: fn(&Tally) -> usize| move |t: &Table| rate(&of, &|j| j.table.name == t.name);
    out += &columns(&[
        row("", &|t| t.name.into()),
        row("简码 not first in the table", &always(|t| t.short.behind)),
        row("full codes not first in the table", &always(|t| t.full.behind)),
    ]);
    let mut settings: Vec<(ModelLevel, &str)> = jobs.iter().map(|j| (j.level, j.order.0)).collect();
    settings.dedup();
    for (level, order) in settings {
        out += &format!("\n== tier {}, 调频 {order}\n", tier(level));
        let mut rows = vec![row("", &|t| t.name.into())];
        for (what, of, whose) in MEASURES {
            rows.push(vec![what.to_string()]);
            for w in who.iter().filter(|w| whose(w)) {
                let here =
                    |t: &Table, j: &Job| j.level == level && j.order.0 == order && j.table.name == t.name && j.who == w;
                rows.push(row(&format!("  {}", w.name), &|t| rate(&of, &|j| here(t, j))));
            }
        }
        out += &columns(&rows);
    }
    out
}
