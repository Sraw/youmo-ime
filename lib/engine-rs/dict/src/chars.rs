// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What is known of each character: `charinfo.data` (radical, strokes, parts and stroke order, for its card) and
//! `charlevels.data` (its 生僻字屏蔽 group).

use crate::container::{Writer, packed};
use crate::text::{Result, before, each_line, ensure, fail, fixed, hex, one_char, units};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use youmo_engine::PinyinData;
use youmo_engine::data::{CharInfo, CharLevels, Level, char_info_sections};
use youmo_engine::stroke::{StrokeShape, Strokes};
use youmo_engine::user::source_text::{is_blank, trim};
use youmo_engine::voice::is_han_script;

/// Kangxi radicals by number with their mainland side or top forms (人 亻, 水 氵, 艸 艹, 辵 辶, 邑 and 阜 阝).
const VARIANTS: [(i32, &str); 21] = [
    (9, "亻"),
    (18, "刂"),
    (61, "忄"),
    (64, "扌"),
    (66, "攵"),
    (85, "氵"),
    (86, "灬"),
    (87, "爫"),
    (93, "牜"),
    (94, "犭"),
    (96, "王"),
    (113, "礻"),
    (122, "罒罓"),
    (125, "耂"),
    (130, "月"),
    (140, "艹"),
    (145, "衤"),
    (146, "覀"),
    (162, "辶"),
    (163, "阝"),
    (170, "阝"),
];

struct Order {
    shapes: Vec<StrokeShape>,
    line: usize,
    explained: bool,
}

impl Order {
    fn keys(&self) -> String {
        String::from_utf16_lossy(&StrokeShape::keys(&self.shapes))
    }
}

struct Entry {
    char: i32,
    radical: char,
    strokes: i32,
    parts: Option<Vec<char>>,
    order: Option<Vec<i32>>,
}

/// Radicals are written as the mainland does where the parts show it (江 氵: [VARIANTS]), else as CJKRadicals has them;
/// the first decomposition using that form is chosen.
#[derive(Default)]
pub struct Info {
    // character to radical (kRSUnicode's number and marks: 149')
    radical_of: BTreeMap<i32, String>,
    total_strokes: HashMap<i32, i32>,
    // rime-stroke's orders, the first first: they count the strokes Unihan lacks and check the orders
    rime: HashMap<i32, Vec<String>>,
    orders: HashMap<i32, Order>,
    orders_source: String,
    radicals: HashMap<String, char>,
    ways: HashMap<char, Vec<Vec<char>>>,
}

fn code_point(field: &str) -> Option<i32> {
    field.strip_prefix("U+").and_then(hex).filter(|&cp| (0..=0x10FFFF).contains(&cp))
}

impl Info {
    /// Unihan_IRGSources.txt's `U+6C5F<TAB>kRSUnicode<TAB>85.3` lines; other fields skipped.
    pub fn unihan(&mut self, text: &str, source: &str) -> Result<()> {
        each_line(text, source, |line, _| {
            let f: Vec<&str> = line.split('\t').collect();
            if line.starts_with('#') || f.len() < 3 || !matches!(f[1], "kRSUnicode" | "kTotalStrokes") {
                return Ok(());
            }
            let cp = code_point(f[0]).ok_or_else(|| format!("not a code point: {}", f[0]))?;
            let first = before(trim(f[2]), ' ');
            if f[1] == "kRSUnicode" {
                let radical = before(first, '.');
                ensure!(radical.trim_end_matches('\'').parse::<i32>().is_ok(), "not a radical: {first}");
                self.radical_of.insert(cp, radical.into());
            } else {
                let count = first.parse().ok().filter(|&n| n > 0).ok_or_else(|| format!("not a count: {first}"))?;
                self.total_strokes.insert(cp, count);
            }
            Ok(())
        })
    }

    /// CJKRadicals.txt's `149'; 2EC8; 8BA0` lines: radical, radical sign, character.
    pub fn radicals(&mut self, text: &str, source: &str) -> Result<()> {
        each_line(text, source, |line, _| {
            let body = trim(before(line, '#'));
            if body.is_empty() {
                return Ok(());
            }
            let f: Vec<&str> = body.split(';').map(trim).collect();
            let c = f.get(2).filter(|_| f.len() == 3).and_then(|c| char::from_u32(hex(c)? as u32));
            self.radicals.insert(f[0].into(), c.ok_or_else(|| format!("not a radical line: {line}"))?);
            Ok(())
        })
    }

    /// 汉语拆字字典's `江<TAB>水 工<TAB>氵 工` lines; a part that is not one character, or the character itself, is skipped.
    pub fn chaizi(&mut self, text: &str) {
        for line in text.lines() {
            let mut f = line.split('\t');
            let Some(c) = one_char(trim(f.next().unwrap_or_default())) else { continue };
            for way in f {
                let parts: Vec<&str> = trim(way).split(' ').filter(|p| !p.is_empty()).collect();
                let Some(parts) = parts.iter().map(|p| one_char(p)).collect::<Option<Vec<char>>>() else { continue };
                if parts.len() < 2 || parts.contains(&c) {
                    continue;
                }
                let known = self.ways.entry(c).or_default();
                if !known.contains(&parts) {
                    known.push(parts);
                }
            }
        }
    }

    /// rime-stroke's dictionary: each character's orders in [Strokes::KEYS] letters.
    pub fn rime_strokes(&mut self, text: &str) {
        for line in text.lines().skip_while(|l| *l != "...") {
            let f: Vec<&str> = line.split('\t').collect();
            let (Some(c), Some(order)) = (one_char(f[0]), f.get(1)) else { continue };
            if !order.is_empty() && order.encode_utf16().all(|k| Strokes::KEYS.contains(&k)) {
                let orders = self.rime.entry(c as i32).or_default();
                if !orders.iter().any(|o| o == order) {
                    orders.push(order.to_string());
                }
            }
        }
    }

    /// `lexicon/stroke-order.tsv`'s `行<TAB>P P S H H SG[<TAB>why]` lines: strokes per 《现代汉语通用字笔顺规范》 by
    /// [StrokeShape]'s codes, and why, where [build](Self::build) would otherwise fail on it.
    pub fn orders(&mut self, text: &str, source: &str) -> Result<()> {
        self.orders_source = source.into();
        each_line(text, source, |line, n| {
            if is_blank(line) || line.starts_with('#') {
                return Ok(());
            }
            let f: Vec<&str> = line.split('\t').collect();
            let c = one_char(f[0]).ok_or_else(|| format!("not one character: {}", f[0]))?;
            let shapes = StrokeShape::parse(f.get(1).unwrap_or(&""))?;
            ensure!(!shapes.is_empty(), "{c} with no strokes");
            let explained = f.get(2).is_some_and(|why| !is_blank(why));
            ensure!(self.orders.insert(c as i32, Order { shapes, line: n, explained }).is_none(), "{c} twice");
            Ok(())
        })
    }

    /// None for a character without a Unihan radical.
    fn entry(&self, cp: i32) -> Option<Entry> {
        let radical = self.radical_of.get(&cp)?;
        let number = radical.trim_end_matches('\'');
        let own = *self.radicals.get(radical).or_else(|| self.radicals.get(number))?;
        // a simplified radical is written as CJKRadicals has it (说 讠 兑, not 言 兑)
        let is_form = |c: &char| match radical.ends_with('\'') {
            true => *c == own,
            false => VARIANTS.iter().any(|(n, forms)| number.parse() == Ok(*n) && forms.contains(*c)),
        };
        let ways = char::from_u32(cp as u32).and_then(|c| self.ways.get(&c));
        let way = ways.map(|all| all.iter().find(|w| w.iter().any(is_form)).unwrap_or(&all[0]));
        let order = self.orders.get(&cp);
        let strokes = order
            .map(|o| o.shapes.len() as i32)
            .or_else(|| self.total_strokes.get(&cp).copied())
            .or_else(|| self.rime.get(&cp).map(|o| o[0].len() as i32));
        Some(Entry {
            char: cp,
            radical: way.and_then(|w| w.iter().copied().find(is_form)).unwrap_or(own),
            strokes: strokes.unwrap_or(0),
            parts: way.cloned(),
            order: order.map(|o| o.shapes.iter().map(|&s| s as i32).collect()),
        })
    }

    // an order whose count differs from Unihan's or whose kinds match none of rime-stroke's fails, unless its line
    // says why; a note with nothing to explain fails too
    fn check(&self) -> Result<()> {
        let mut orders: Vec<(&i32, &Order)> = self.orders.iter().collect();
        orders.sort_by_key(|o| o.1.line);
        let mut odd = Vec::new();
        for (cp, order) in orders {
            let c = char::from_u32(*cp as u32).unwrap_or_default();
            let (count, rime) = (self.total_strokes.get(cp), self.rime.get(cp));
            let shown = |keys: &String| Strokes::shown(&units(keys));
            let why = if let Some(n) = count.filter(|&&n| n as usize != order.shapes.len()) {
                Some(format!("{c} {} strokes, Unihan {n}", order.shapes.len()))
            } else {
                rime.filter(|r| !r.contains(&order.keys())).map(|r| {
                    let theirs: Vec<String> = r.iter().map(shown).collect();
                    format!("{c} {}, rime-stroke {}", shown(&order.keys()), theirs.join("/"))
                })
            };
            match why {
                Some(why) if !order.explained => odd.push((order.line, format!("{why}, with no note why"))),
                None if order.explained && count.is_none() && rime.is_none() => {
                    let what = "a note, but neither Unihan nor rime-stroke has the character to differ from";
                    odd.push((order.line, format!("{c} {what}")));
                }
                None if order.explained => odd.push((
                    order.line,
                    format!("{c} a note, but its order is as Unihan counts and rime-stroke writes"),
                )),
                _ => {}
            }
        }
        let Some(first) = odd.first() else { return Ok(()) };
        let list: Vec<&str> = odd.iter().map(|o| o.1.as_str()).collect();
        fail(
            &self.orders_source,
            first.0,
            format!(
                "{} stroke orders unlike Unihan's count or rime-stroke's with no note why, or noted with nothing to excuse: {}",
                odd.len(),
                list.join("; ")
            ),
        )
    }

    pub fn build(&self) -> Result<Vec<u8>> {
        use char_info_sections as section;
        self.check()?;
        let all: Vec<Entry> = self.radical_of.keys().filter_map(|&cp| self.entry(cp)).collect();
        let radicals: BTreeSet<i32> = all.iter().map(|e| e.radical as i32).collect();
        let radicals: Vec<i32> = radicals.into_iter().collect();
        let mut out = Writer::new(CharInfo::KIND, CharInfo::VERSION);
        let mut each =
            |id, value: &dyn Fn(&Entry) -> i32| out.add(id, packed(&all.iter().map(value).collect::<Vec<_>>()));
        each(section::CHARS, &|e| e.char);
        each(section::RADICAL, &|e| radicals.binary_search(&(e.radical as i32)).unwrap_or_default() as i32);
        each(section::STROKES, &|e| e.strokes);
        out.add(section::RADICALS, packed(&radicals));
        // the characters that have a list, where each one's starts, and the lists
        let mut lists = |ids: [i32; 3], of: &dyn Fn(&Entry) -> Option<Vec<i32>>| {
            let (mut chars, mut starts, mut items) = (Vec::new(), vec![0], Vec::new());
            for (e, list) in all.iter().filter_map(|e| Some((e, of(e)?))) {
                chars.push(e.char);
                items.extend(list);
                starts.push(items.len() as i32);
            }
            for (id, values) in ids.into_iter().zip([chars, starts, items]) {
                out.add(id, packed(&values));
            }
        };
        lists([section::PART_CHARS, section::PART_START, section::PARTS], &|e| {
            e.parts.as_ref().map(|p| p.iter().map(|&c| c as i32).collect())
        });
        lists([section::ORDER_CHARS, section::ORDER_START, section::ORDERS], &|e| e.order.clone());
        Ok(out.bytes())
    }
}

// of the characters handwriting knows, at least this share must be taken apart and have the mainland's order: a little
// under what they have, since chaizi lacks the parts and stroke-order.tsv the orders of some 三级 characters; and at
// most this many without: a share of 8,397 would let a few points of the older characters slip unseen
const PARTS_FLOOR: (f64, usize) = (0.94, 470);
const ORDER_FLOOR: (f64, usize) = (0.92, 650);

/// That the characters of [cover], which handwriting knows, have each part of the record, and that none of [table]'s
/// is missing from it; what each share is.
pub fn check_cover(cover: (&str, &str), table: &[i32], info: &CharInfo, readings: &PinyinData) -> Result<String> {
    let (text, source) = cover;
    let mut seen = HashSet::new();
    let chars: Vec<char> = text.chars().filter(|&c| is_han_script(c as u32) && seen.insert(c)).collect();
    // no characters to cover: every share would be 0/0 and pass
    if chars.is_empty() {
        return fail(source, 0, "no Han characters to check");
    }
    let name = source.rsplit('/').next().unwrap_or(source);
    let some = |missing: &[char]| missing.iter().take(20).collect::<String>();
    let mut out = String::new();
    type Has<'h> = &'h dyn Fn(i32) -> bool;
    let parts: [(&str, (f64, usize), Has); 5] = [
        ("readings", (1.0, 0), &|cp| !readings.char_readings.of(cp, false).is_empty()),
        ("radical", (1.0, 0), &|cp| info.of(cp).is_some()),
        ("strokes", (1.0, 0), &|cp| info.of(cp).is_some_and(|e| e.strokes > 0)),
        ("parts", PARTS_FLOOR, &|cp| info.of(cp).is_some_and(|e| e.parts.is_some())),
        ("the mainland's stroke order", ORDER_FLOOR, &|cp| info.of(cp).is_some_and(|e| e.order.is_some())),
    ];
    for (what, (floor, most), has) in parts {
        let missing: Vec<char> = chars.iter().copied().filter(|&c| !has(c as i32)).collect();
        let (n, all) = (missing.len(), chars.len());
        let share = 1.0 - n as f64 / all as f64;
        out.push_str(&format!("  of {name}'s {all}: {what} {} ({}%)\n", all - n, fixed(share * 100.0, 1)));
        if share < floor || n > most {
            let floor = floor * 100.0;
            return fail(
                source,
                0,
                format!("{n} characters without {what}, below {floor}% or over {most}: {}", some(&missing)),
            );
        }
    }
    let absent: Vec<char> =
        table.iter().filter_map(|&cp| char::from_u32(cp as u32)).filter(|c| !seen.contains(c)).collect();
    out.push_str(&format!("  of the 通用规范汉字表's {}: {} in {name}\n", table.len(), table.len() - absent.len()));
    if !absent.is_empty() {
        let what =
            format!("{} characters of the 通用规范汉字表 (Unihan kTGH) missing: {}", absent.len(), some(&absent));
        return fail(source, 0, what);
    }
    Ok(out)
}

/// The 通用规范汉字表's size.
pub const TABLE: usize = 8105;
const LEVEL_1: i32 = 3500;
const LEVEL_2: i32 = 6500;

/// The 通用规范汉字表's characters by Unihan_OtherMappings.txt's kTGH lines, each with its rank; [size] of them, ranked 1
/// to that once each.
pub fn ranked(text: &str, source: &str, size: usize) -> Result<BTreeMap<i32, i32>> {
    let mut ranks = BTreeMap::new();
    each_line(text, source, |line, _| {
        let f: Vec<&str> = line.split('\t').collect();
        if line.starts_with('#') || f.len() < 3 || f[1] != "kTGH" {
            return Ok(());
        }
        let rank = f[2].strip_prefix("2013:").and_then(|r| r.parse().ok());
        let (cp, rank) = code_point(f[0]).zip(rank).ok_or_else(|| format!("not a kTGH line: {line}"))?;
        ensure!(ranks.insert(cp, rank).is_none(), "{} twice", f[0]);
        Ok(())
    })?;
    let mut sorted: Vec<i32> = ranks.values().copied().collect();
    sorted.sort_unstable();
    ensure!(
        sorted.iter().copied().eq(1..=size as i32),
        "kTGH: {} characters, not the table's {size} ranked 1 to {size} once each",
        sorted.len()
    );
    Ok(ranks)
}

/// `charlevels.data` of [ranks] and the traditional characters OpenCC's TSCharacters.txt makes one of them.
pub fn levels(ranks: &BTreeMap<i32, i32>, traditional: &str) -> Vec<u8> {
    let mut all: BTreeMap<i32, Level> = ranks
        .iter()
        .map(|(&cp, &r)| {
            (
                cp,
                if r <= LEVEL_1 {
                    Level::L1
                } else if r <= LEVEL_2 {
                    Level::L2
                } else {
                    Level::L3
                },
            )
        })
        .collect();
    for line in traditional.lines().filter(|l| !l.starts_with('#')) {
        let Some((c, simplified)) = line.split_once('\t') else { continue };
        let Some(c) = one_char(c) else { continue };
        let mut simplified = before(simplified, '\t').split(' ').filter_map(one_char);
        if simplified.any(|s| ranks.contains_key(&(s as i32))) {
            all.entry(c as i32).or_insert(Level::Trad);
        }
    }
    let mut out = Writer::new(CharLevels::KIND, CharLevels::VERSION);
    out.add(CharLevels::CHARS, packed(&all.keys().copied().collect::<Vec<_>>()));
    out.add(CharLevels::LEVELS, packed(&all.values().map(|l| l.ordinal() as i32).collect::<Vec<_>>()));
    out.bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIHAN: &str = "U+6C5F\tkRSUnicode\t85.3\nU+6C5F\tkTotalStrokes\t6\nU+8BF4\tkRSUnicode\t149'.7\nU+5341\tkRSUnicode\t24.0\nU+5341\tkTotalStrokes\t2\n";

    fn info() -> Info {
        let mut i = Info::default();
        i.unihan(UNIHAN, "u").unwrap();
        i.radicals("85; 2F54; 6C34 # x\n149; 2F94; 8A00\n149'; 2EC8; 8BA0\n24; 2F17; 5341\n", "r").unwrap();
        i.chaizi("江\t水 工\t氵 工\n说\t言 兑\t讠 兑\n十\t一\n");
        i.rime_strokes("十\tzz\n...\n十\ths\n说\tnzpnszhpz\n");
        i
    }

    #[test]
    fn a_character_is_taken_apart_by_the_form_its_radical_has_in_it() {
        let mut i = info();
        i.orders("十\tH S\n", "o").unwrap();
        let bytes = i.build().unwrap();
        let read = CharInfo::open(&bytes, true).unwrap();
        let of = |c: char| read.of(c as i32).unwrap();
        assert_eq!((of('江').radical, of('江').parts.unwrap()), ("氵".into(), vec!["氵".to_string(), "工".into()]));
        assert_eq!((of('说').radical, of('说').strokes), ("讠".into(), 9));
        assert!(of('十').parts.is_none());
        assert_eq!(read.order_keys('十' as i32), Some(units("hs")));
    }

    // as Unicode 17.0's files have them
    const RADICAL_STROKES: &str = "\
        # Unihan_IRGSources.txt\n\
        U+4E7E\tkRSUnicode\t5.10\nU+4E7E\tkTotalStrokes\t11\n\
        U+548C\tkIRG_GSource\tG0-3A4D\nU+548C\tkRSUnicode\t30.5\nU+548C\tkTotalStrokes\t8\n\
        U+6253\tkRSUnicode\t64.2\nU+6253\tkTotalStrokes\t5\n\
        U+6C5F\tkRSUnicode\t85.3\nU+6C5F\tkTotalStrokes\t6\n\
        U+884C\tkRSUnicode\t144.0\nU+884C\tkTotalStrokes\t6\n\
        U+8BF4\tkRSUnicode\t149'.7\nU+8BF4\tkTotalStrokes\t9\n\
        U+8D62\tkRSUnicode\t154'.13\nU+8D62\tkTotalStrokes\t17\n\
        U+8349\tkRSUnicode\t140.6\nU+8349\tkTotalStrokes\t9 10\n\
        U+6155\tkRSUnicode\t61.11\nU+6155\tkTotalStrokes\t14\n\
        U+20000\tkRSUnicode\t1.2 1.3\n";
    const RADICALS: &str = "\
        # CJKRadicals.txt\n1; 2F00; 4E00\n5; 2F04; 4E59\n30; 2F1D; 53E3\n61; 2F3C; 5FC3\n64; 2F3F; 624B\n\
        85; 2F54; 6C34\n140; 2F8B; 8278\n144; 2F8F; 884C\n149; 2F94; 8A00\n149'; 2EC8; 8BA0\n154'; 2EC9; 8D1D\n";
    const CHAIZI: &str = "江\t水 工\t氵 工\n打\t手 丁\t扌 丁\t才 丁\n行\t彳 亍\n和\t禾 口\n说\t言 兑\t讠 兑\n\
        赢\t亡 口 月 贝 凡\n草\t草 早\t艸 早\t艹 早\n慕\t莫 心\t莫 小 丶\n一\t一\nab\ta b\n";

    #[test]
    fn a_characters_card_is_as_the_mainland_writes_it() {
        let mut i = Info::default();
        i.unihan(RADICAL_STROKES, "u").unwrap();
        i.radicals(RADICALS, "r").unwrap();
        i.chaizi(CHAIZI);
        i.rime_strokes("...\n𠀀\thspn\n");
        i.orders("# 字  shapes\n江\tD D T H S H\r\n\n行\tP P S H H SG\r\n", "o").unwrap();
        let bytes = i.build().unwrap();
        let read = CharInfo::open(&bytes, true).unwrap();
        let orders = |codes: &str| Some(StrokeShape::parse(codes).unwrap());
        let cards = [
            ("江", "氵", 6, "氵 工", orders("D D T H S H")),
            ("打", "扌", 5, "扌 丁", None),
            ("草", "艹", 9, "艹 早", None),
            ("慕", "心", 14, "莫 心", None),
            ("说", "讠", 9, "讠 兑", None),
            ("赢", "贝", 17, "亡 口 月 贝 凡", None),
            ("和", "口", 8, "禾 口", None),
            ("行", "行", 6, "彳 亍", orders("P P S H H SG")),
            ("乾", "乙", 11, "", None),
            // Unihan has no count of it: the stroke order's
            ("𠀀", "一", 4, "", None),
        ];
        for (c, radical, strokes, parts, order) in &cards {
            let card = read.of(one_char(c).unwrap() as i32).unwrap_or_else(|| panic!("no {c}"));
            let shown = card.parts.unwrap_or_default().join(" ");
            assert_eq!((card.radical.as_str(), card.strokes, shown.as_str()), (*radical, *strokes, *parts), "{c}");
            assert_eq!(card.order, *order, "{c}");
        }
        assert_eq!(read.size(), cards.len());
        // 行 ends 竖钩, the kind 竖 as the standard counts it
        assert_eq!(read.order_keys('行' as i32), Some(units("ppshhs")));
        assert_eq!(read.order_keys('打' as i32), None);
        for none in ['a', '一'] {
            assert!(read.of(none as i32).is_none());
        }
    }

    #[test]
    fn a_bad_line_says_where() {
        let unihan = |text: &str| Info::default().unihan(text, "u").unwrap_err().0;
        assert!(unihan("U+6C5F\tkRSUnicode\t85.3\nU+XYZ\tkRSUnicode\t1.0").starts_with("u:2: "));
        assert!(unihan("U+6C5F\tkRSUnicode\tx.3").contains("not a radical"));
        assert!(unihan("U+6C5F\tkTotalStrokes\t0").contains("not a count"));
        assert!(Info::default().radicals("85; 2F54", "r").unwrap_err().0.contains("not a radical line"));
        let order = |text: &str| Info::default().orders(text, "o").unwrap_err().0;
        let shape = order("# a comment\n江\tD D T H S H\n行\tP P S H H Z");
        assert!(shape.starts_with("o:3: ") && shape.contains("not a stroke's shape: Z"), "{shape}");
        for text in ["江\t441121", "江河\tD", "江", "江\t "] {
            assert!(order(text).starts_with("o:1: "), "{text}");
        }
    }

    #[test]
    fn an_order_unlike_the_others_needs_a_note_and_a_note_needs_one() {
        let odd = |line: &str| {
            let mut i = info();
            i.orders(line, "o").unwrap();
            i.build().err().map(|e| e.0)
        };
        assert!(odd("十\tH S S").unwrap().contains("十 3 strokes, Unihan 2, with no note why"));
        assert!(odd("十\tS H").unwrap().contains("十 丨一, rime-stroke 一丨, with no note why"));
        assert!(odd("十\tH S\tsaid so").unwrap().contains("十 a note, but its order is as"));
        assert!(odd("龘\tH\tsaid so").unwrap().contains("龘 a note, but neither"));
        assert_eq!(odd("十\tS H\tsaid so"), None);
        assert_eq!(info().orders("十\tH\n十\tH", "o").unwrap_err().0, "o:2: 十 twice");
    }

    #[test]
    fn what_handwriting_knows_is_covered_or_the_build_fails() {
        use crate::pinyin::{PinyinBuilder, UNKNOWN};
        use youmo_engine::pinyin::syllables;
        // [n] characters from 一 on, all but the last [parts] of them taken apart, but the last [orders] with an order
        let check = |n: u32, parts: u32, orders: u32, cover: &str, table: &[i32]| {
            let chars: Vec<char> = (0..n).map(|i| char::from_u32(0x4E00 + i).unwrap()).collect();
            let mut i = Info::default();
            let lines =
                chars.iter().map(|&c| format!("U+{:X}\tkRSUnicode\t1.1\nU+{0:X}\tkTotalStrokes\t2\n", c as u32));
            i.unihan(&lines.collect::<String>(), "u").unwrap();
            i.radicals("1; 2F00; 4E00\n", "r").unwrap();
            let first = |missing: u32| chars.iter().take((n - missing) as usize);
            i.chaizi(&first(parts).map(|c| format!("{c}\t艹 龘\n")).collect::<String>());
            i.orders(&first(orders).map(|c| format!("{c}\tH S\n")).collect::<String>(), "o").unwrap();
            let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
            b.model.unigram(UNKNOWN, -9.0, 0.0).unwrap();
            let yi = syllables().id("yi");
            // 㐀 has a reading and no card, 㐁 neither
            for c in chars.iter().copied().chain(['㐀']) {
                b.readings.add(crate::char_readings::ReadingSource::Tghz, c as i32, yi, 1);
            }
            let (info, data) = (i.build().unwrap(), b.build(&[]).unwrap());
            let all: String = chars.iter().collect();
            let cover = cover.replace('*', &all);
            check_cover(
                (&cover, "dir/c.txt"),
                table,
                &CharInfo::open(&info, true).unwrap(),
                &PinyinData::open(&data, true).unwrap(),
            )
            .map_err(|e| e.0)
        };
        let said = check(100, 6, 8, "*，a\n", &[0x4E00, 0x4E01]).unwrap();
        assert!(said.contains("of c.txt's 100: parts 94 (94.0%)"), "{said}");
        assert!(said.contains("of c.txt's 100: the mainland's stroke order 92 (92.0%)"), "{said}");
        assert!(said.ends_with("of the 通用规范汉字表's 2: 2 in c.txt\n"), "{said}");
        assert!(check(8400, 470, 650, "*", &[]).is_ok());
        let rows = [
            (100, 7, 0, "*", &[][..], "7 characters without parts, below 94% or over 470: "),
            (100, 0, 9, "*", &[], "9 characters without the mainland's stroke order, below 92% or over 650: "),
            // the share alone would pass them
            (8400, 471, 0, "*", &[], "471 characters without parts, "),
            (8400, 0, 651, "*", &[], "651 characters without the mainland's stroke order, "),
            (100, 0, 0, "*㐀", &[], "1 characters without radical, below 100% or over 0: 㐀"),
            (100, 0, 0, "*㐁", &[], "1 characters without readings, below 100% or over 0: 㐁"),
            (100, 0, 0, "a，b", &[], "no Han characters to check"),
            (2, 0, 0, "*", &[0x4E01, 0x4E02], "1 characters of the 通用规范汉字表 (Unihan kTGH) missing: 丂"),
        ];
        // each said as far as [wrong] goes
        crate::text::agree(rows.map(|(n, parts, orders, cover, table, wrong)| {
            let wrong = format!("dir/c.txt:0: {wrong}");
            let failed = check(n, parts, orders, cover, table).err().unwrap_or_default();
            (format!("{n} {cover}"), failed.chars().take(wrong.chars().count()).collect(), wrong)
        }));
    }

    #[test]
    fn levels_are_by_rank_and_the_traditional_of_what_is_ranked() {
        let ranks = ranked("U+4E00\tkTGH\t2013:1\nU+4E1C\tkTGH\t2013:2\n", "u", 2).unwrap();
        let bytes = levels(&ranks, "# x\n東\t东\n龘\t龘\n");
        let read = CharLevels::open(&bytes, true).unwrap();
        assert_eq!(
            ['一', '東', '龘'].map(|c| read.of(c as i32)),
            [Some(Level::L1), Some(Level::Trad), Some(Level::Out)]
        );
        assert!(ranked("U+4E00\tkTGH\t2013:2\n", "u", 1).unwrap_err().0.contains("ranked 1 to 1 once each"));
        assert_eq!(ranked("U+4E00\tkTGH\t2013\n", "u", 1).unwrap_err().0, "u:1: not a kTGH line: U+4E00\tkTGH\t2013");
    }
}
