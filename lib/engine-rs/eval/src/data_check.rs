// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `data-check`: what the app's compiled data must hold, each line a uat case's or a floor's. CI runs it beside the uat cases.

use crate::args::Options;
use crate::engine::{self, Data, map, strokes};
use crate::typed::shuangpin;
use crate::{Result, fail};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::Instant;
use youmo_engine::data::{CharInfo, CharLevels, Level};
use youmo_engine::phrase::{Chaizi, KeyedParts, PartsLookup, ShuangpinParts};
use youmo_engine::pinyin::{NineKeyLetters, ShuangpinScheme, syllables};
use youmo_engine::reading::{CandidateReadings, ReadingStyle, ReadingTable, ToneMark};
use youmo_engine::runtime::assets::files;
use youmo_engine::stroke::{StrokeIndex, StrokeShape, Strokes};
use youmo_engine::text::{Text, lossy, u16s};

/// What was checked, and what does not hold.
#[derive(Default)]
struct Checks {
    run: usize,
    wrong: Vec<String>,
}

impl Checks {
    fn is<T: PartialEq + std::fmt::Debug>(&mut self, what: &str, expected: T, got: T) {
        self.holds(expected == got, || format!("{what}: {got:?}, not {expected:?}"));
    }

    fn holds(&mut self, right: bool, why: impl FnOnce() -> String) {
        self.run += 1;
        if !right {
            self.wrong.push(why());
        }
    }
}

/// The groups of 生僻字屏蔽 (uat/13-words.md WD-50).
fn char_levels(levels: &CharLevels, c: &mut Checks) {
    let of = |l: Level| (0..0x40000).filter(|&cp| levels.of(cp) == Some(l)).count();
    c.is("the levels' sizes", [3500, 3000, 1605, 2947], [Level::L1, Level::L2, Level::L3, Level::Trad].map(of));
    for (what, cp, level) in [
        ("U+3447 (扩展 A) is 三级, not 其它表外字", 0x3447, Some(Level::L3)),
        ("a U+2xxxx 三级字 is 三级, not 扩展区", 0x20164, Some(Level::L3)),
        ("扩展 A unlisted is 其它表外字", 0x3400, Some(Level::Out)),
        ("扩展 B unlisted is 扩展区", 0x24770, Some(Level::Ext)),
        ("〇 is no group's", 0x3007, None),
    ] {
        c.is(what, level, levels.of(cp));
    }
}

/// One order a character, its card's where it has one: the filter, 笔画 and the card agree (PY-342).
fn one_order(strokes: &Strokes, card: &CharInfo, c: &mut Checks) {
    let all: HashSet<i32> = strokes.code_points().collect();
    let mut compared = 0;
    for &cp in &all {
        let orders = strokes.orders_of(cp);
        c.is(&format!("U+{cp:04X}'s orders"), 1, orders.len());
        if let (Some(shapes), Some(order)) = (card.of(cp).and_then(|e| e.order), orders.first()) {
            c.is(&format!("U+{cp:04X}'s order"), &StrokeShape::keys(&shapes), order);
            compared += 1;
        }
    }
    c.holds(compared > 7_800, || format!("{compared} orders compared with the cards'"));
}

/// Every one of the 8,105 at every prefix of its order, and every stroke off it: what 筛选 keeps a character by (the table's
/// `starts_with`) is what 笔画's index lists for those strokes (PY-342).
fn filter_as_index(strokes: &Strokes, levels: &CharLevels, c: &mut Checks) {
    let index = StrokeIndex::new(strokes);
    let standard = [Level::L1, Level::L2, Level::L3];
    let all: Vec<i32> = (0..levels.size())
        .filter(|&i| standard.contains(&levels.level_at(i)))
        .map(|i| levels.code_point_at(i))
        .collect();
    c.is("the standard characters", 8_105, all.len());
    let mut listed: HashMap<Text, HashSet<Text>> = HashMap::new();
    let mut checked = 0;
    for cp in all {
        let text = u16s(&char::from_u32(cp as u32).map(String::from).unwrap_or_default());
        let Some(order) = strokes.orders_of(cp).into_iter().next() else { continue };
        for n in 0..order.len() {
            for key in Strokes::KEYS {
                let prefix = [&order[..n], &[key]].concat();
                let shown = listed.entry(prefix).or_insert_with_key(|p| index.chars(p).collect());
                let kept = strokes.starts_with(cp, &[&order[..n], &[key]].concat());
                c.holds(kept == shown.contains(&text), || format!("{} after {n} strokes and {key}", lossy(&text)));
                checked += 1;
            }
        }
    }
    c.holds(checked > 400_000, || format!("{checked} prefixes checked"));
}

/// Readings in their characters' own tones: 轻声 typed is read, and shown nowhere but on the card (PY-110, HW-27).
fn neutral_tones(data: Data, c: &mut Checks) {
    let id = |s: &str| syllables().id(s);
    for (ch, syllable, own) in
        [('子', "zi", Some(3)), ('西', "xi", Some(1)), ('儿', "er", None), ('嚷', "rang", None), ('姥', "lao", None)]
    {
        for tone in [Some(ToneMark::NEUTRAL), own].into_iter().flatten() {
            c.is(&format!("{ch} {syllable}{tone}"), true, data.tones.allows(ch as i32, id(syllable), tone));
        }
    }
    let readings = CandidateReadings::new(data, engine::index(data), &data.tones, Box::new(str::to_string));
    let ordered = |ch: char| readings.ordered(ch as i32, "", false).iter().map(|r| r.pinyin()).collect::<Vec<_>>();
    c.is("头's readings", vec!["tóu".to_string()], ordered('头'));
    let he = ordered('和');
    c.holds(he.first().is_some_and(|r| r == "hé") && !he.contains(&"huo".into()) && he.len() >= 2, || {
        format!("和's readings: {he:?}")
    });
    for (text, style, all) in [
        ("头", ReadingStyle::Pinyin, "tóu"),
        ("和", ReadingStyle::Pinyin, "hé/hè…"),
        ("头", ReadingStyle::Zhuyin, "ㄊㄡˊ"),
    ] {
        c.is(&format!("{text}, every reading"), vec![all.to_string()], readings.all_of(text, style, ""));
    }
    for (text, one) in [("头", "tóu"), ("和", "hé")] {
        c.is(&format!("{text}, one reading"), vec![one.to_string()], readings.of(text, ReadingStyle::Pinyin, None));
    }
}

/// How often a character of 拆字 spelled is offered: the commonest of its spelling first, or among the first three.
#[derive(Default)]
struct Spelled {
    spellings: usize,
    first: usize,
    top3: usize,
    nanos: u128,
}

/// 拆字 typed on each keyboard, its floors those measured less a point: what the order of a key's characters must keep.
fn chaizi(path: &str, data: Data, c: &mut Checks) -> Result<()> {
    let text = crate::read(path)?;
    let lines = text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t'));
    let table: BTreeMap<String, Vec<String>> =
        lines.map(|(k, v)| (k.into(), v.split(' ').map(Into::into).collect())).collect();
    let chaizi = Chaizi::read(&Chaizi::format(&table, ""));
    let weights = KeyedParts::weights(data);
    // the taught keys: whole syllables longest first (xian, not xi an), two to four; None where a spelling does not cut so
    let cut = |spelling: &str| KeyedParts::cuts(spelling).into_iter().next();
    let in_scheme = |scheme: &ShuangpinScheme, spelling: &str| -> Option<String> {
        cut(spelling)?.iter().map(|s| scheme.encode(syllables().id(s))).collect()
    };
    let on = |letters: &NineKeyLetters, typed: &str| letters.typings(&u16s(typed)).into_iter().next();
    let mut measure = |name: &str,
                       floors: (f64, f64),
                       keys: &dyn Fn(&str) -> Option<Text>,
                       lookup: &dyn Fn(&[u16]) -> Vec<String>| {
        let mut s = Spelled::default();
        for (spelling, own) in &table {
            let Some(typed) = cut(spelling).and_then(|_| keys(spelling)) else { continue };
            let from = Instant::now();
            let got = lookup(&typed);
            s.nanos += from.elapsed().as_nanos();
            let at = got.iter().position(|g| *g == own[0]);
            s.spellings += 1;
            s.first += (at == Some(0)) as usize;
            s.top3 += at.is_some_and(|i| i < 3) as usize;
        }
        let of = |n: usize| 100.0 * n as f64 / s.spellings.max(1) as f64;
        let (first, top3) = (of(s.first), of(s.top3));
        let each = s.nanos as f64 / 1000.0 / s.spellings.max(1) as f64;
        let line = format!("拆字 {name}: first {first:.1} top3 {top3:.1} (n={}), {each:.2} µs a lookup", s.spellings);
        println!("{line}");
        c.holds(first >= floors.0 && top3 >= floors.1, || line);
    };
    let (nine, g14, g18, sp9) =
        (NineKeyLetters::standard(), NineKeyLetters::g14(), NineKeyLetters::g18(), NineKeyLetters::nine_sp());
    for (name, letters, floors) in
        [("全拼 九键", nine, (70.6, 94.1)), ("全拼 14 键", g14, (79.2, 97.1)), ("全拼 18 键", g18, (88.2, 98.6))]
    {
        let parts = KeyedParts::of(&chaizi, letters, None, &|t| weights.of(t));
        measure(name, floors, &|s| on(letters, s), &|typed| parts.of_typed(typed));
    }
    for (name, scheme, letters, floors) in [
        ("自然码 18 键", "ziranma", g18, (82.4, 98.2)),
        ("自然码 14 键", "ziranma", g14, (65.8, 93.4)),
        ("自然码 九键", "ziranma", sp9, (36.9, 65.4)),
        ("微软 18 键", "ms", g18, (81.0, 98.1)),
        ("微软 九键", "ms", sp9, (40.5, 69.2)),
        ("小鹤 18 键", "xiaohe", g18, (84.6, 98.7)),
        ("小鹤 14 键", "xiaohe", g14, (66.1, 94.0)),
        ("小鹤 九键", "xiaohe", sp9, (38.5, 68.4)),
        ("首道 18 键", "shoudao", g18, (83.2, 98.3)),
        ("首道 14 键", "shoudao", g14, (65.7, 92.8)),
        ("首道 九键", "shoudao", sp9, (37.5, 67.2)),
    ] {
        let Some(scheme) = shuangpin(scheme) else { return fail(format!("no scheme {scheme}")) };
        let parts = KeyedParts::of(&chaizi, letters, Some(scheme), &|t| weights.of(t));
        measure(name, floors, &|s| on(letters, &in_scheme(scheme, s)?), &|typed| parts.of_typed(typed));
    }
    // 26 keys' 双拼 reads the taught keys alone, so its first is always first
    for (name, scheme, floors) in [
        ("乱序17", "luan17", (92.1, 98.9)),
        ("自然码 26 键", "ziranma", (100.0, 100.0)),
        ("小鹤 26 键", "xiaohe", (100.0, 100.0)),
    ] {
        let Some(scheme) = shuangpin(scheme) else { return fail(format!("no scheme {scheme}")) };
        let parts = ShuangpinParts::new(scheme, Letters(&chaizi));
        let lookup = |typed: &[u16]| parts.of(&lossy(typed)).into_iter().map(|p| p.0).collect();
        measure(name, floors, &|s| in_scheme(scheme, s).map(|t| u16s(&t)), &lookup);
    }
    Ok(())
}

/// 拆字's table by full pinyin, with no reading hints.
struct Letters<'c>(&'c Chaizi);

impl PartsLookup for Letters<'_> {
    fn of(&self, letters: &str) -> Vec<(String, String)> {
        self.0.of(letters).into_iter().map(|c| (c, String::new())).collect()
    }
}

/// `data-check <dir>...`, the app's asset directories.
pub fn command(operands: &[String], _: &Options) -> Result<i32> {
    let find = |name: &str| {
        let path = operands.iter().map(|d| format!("{d}/{name}")).find(|p| Path::new(p).is_file());
        path.map_or_else(|| fail(format!("data-check: no {name}")), Ok)
    };
    let data = engine::data(&find(files::PINYIN_DATA)?)?;
    let levels = CharLevels::open(map(&find(files::CHAR_LEVELS_DATA)?)?, true).or_else(|e| fail(format!("{e}")))?;
    let card = CharInfo::open(map(&find(files::CHAR_INFO_DATA)?)?, true).or_else(|e| fail(format!("{e}")))?;
    let strokes = strokes(&find(files::STROKE_DATA)?, data, engine::index(data))?;
    let mut c = Checks::default();
    char_levels(&levels, &mut c);
    one_order(&strokes, &card, &mut c);
    filter_as_index(&strokes, &levels, &mut c);
    neutral_tones(data, &mut c);
    chaizi(&find(files::CHAIZI_DATA)?, data, &mut c)?;
    println!("{} checks, {} wrong", c.run, c.wrong.len());
    c.wrong.iter().take(20).for_each(|w| eprintln!("data-check: {w}"));
    Ok(!c.wrong.is_empty() as i32)
}
