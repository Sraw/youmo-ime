// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 生僻字屏蔽 as the Kotlin engine holds it (`parity/user/rare.tsv`, recorded by ime-eval's UserRareParityTest from
//! `rare-in.txt` over `rare-pinyin.data` and `rare-levels.data`): levels, grids, choices parsed, changed and
//! written, and their gates, held to the Rust ones byte for byte.

use std::fmt::Write;
use std::path::PathBuf;
use youmo_engine::PinyinData;
use youmo_engine::data::{CharLevels, Level};
use youmo_engine::pinyin::syllables;
use youmo_engine::user::rare_choice::Change;
use youmo_engine::user::{RareChoice, RareGrid};

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/user").join(name)
}

fn cps(s: &str) -> Vec<i32> {
    s.split(' ').filter(|c| !c.is_empty()).map(|c| i32::from_str_radix(c, 16).unwrap()).collect()
}

fn level_name(l: Option<Level>) -> &'static str {
    l.map_or("-", Level::name)
}

fn joined<T: ToString>(items: impl IntoIterator<Item = T>, sep: &str) -> String {
    items.into_iter().map(|i| i.to_string()).collect::<Vec<_>>().join(sep)
}

fn grid(data: &PinyinData, levels: &CharLevels, m: i32, others: &[i32], finds: &[&str], out: &mut String) {
    let grid = RareGrid::copy(levels, &data.char_readings, others.iter().copied(), |cp| cp % m != 0);
    let counts = joined(Level::ALL.iter().map(|&l| grid.count(l)), " ");
    writeln!(out, "G\t{}\t{}\t{counts}", grid.size(), joined(grid.unread, " ")).unwrap();
    for i in 0..grid.size() {
        let rs =
            joined(grid.readings(i).iter().map(|r| format!("{}{}", syllables().spelling(r.syllable), r.tone)), " ");
        writeln!(out, "g\t{:x}\t{}\t{}\t{rs}", grid.chars[i], grid.level(i).name(), grid.spelling(i)).unwrap();
    }
    let sorted = grid.sorted();
    for (level, cells) in &sorted {
        writeln!(out, "s\t{}\t{}", level.name(), joined(cells, " ")).unwrap();
    }
    for s in finds {
        writeln!(out, "f\t{s}\t{}", joined(grid.find(s, &sorted), " ")).unwrap();
    }
    for cp in others.iter().take(8) {
        writeln!(out, "i\t{cp:x}\t{}", grid.index_of(*cp)).unwrap();
    }
}

fn change(s: &str) -> Change {
    let held = s.ends_with('+');
    if s == "reset" {
        Change::Reset
    } else if let Some(on) = s.strip_prefix("on") {
        Change::On(on == "1")
    } else if let Some(g) = s.strip_prefix('g') {
        Change::Group(Level::named(&g[..g.len() - 1]).unwrap(), held)
    } else {
        Change::One(i32::from_str_radix(&s[1..s.len() - 1], 16).unwrap(), held)
    }
}

fn shown(s: &str) -> String {
    s.replace('\n', "¶").replace('\t', "→")
}

fn holds(choice: &RareChoice, levels: &CharLevels, probes: &[i32], out: &mut String) {
    let bits = joined(probes.iter().map(|&p| u8::from(choice.holds(p, levels.of(p)))), "");
    let groups = joined(Level::ALL.iter().map(|&l| u8::from(choice.holds_group(l))), "");
    writeln!(out, "h\t{bits}\t{groups}").unwrap();
    let gate = choice.gate(Some(levels));
    let mut map = vec![0u8; 0x10000 / 8];
    let mut held = 0;
    for cp in 0..0x10000u32 {
        if gate.holds_code_point(cp) {
            held += 1;
            map[cp as usize / 8] |= 1 << (cp % 8);
        }
    }
    let crc = youmo_engine::store::crc32(&map);
    let probed = joined(probes.iter().map(|&p| u8::from(gate.holds_code_point(p as u32))), "");
    writeln!(out, "x\t{}\t{held}\t{crc:x}\t{probed}", gate.none).unwrap();
}

fn choice(levels: &CharLevels, text: &str, changes: &str, probes: &[i32], out: &mut String) {
    let read = RareChoice::parse(text);
    writeln!(out, "C\t{}\t{}", shown(&read.to_string()), read == RareChoice::parse(&read.format())).unwrap();
    holds(&read, levels, probes, out);
    let list: Vec<Change> = changes.split(',').filter(|c| !c.is_empty()).map(change).collect();
    match read.with(&list, levels) {
        Err(e) => writeln!(out, "w\t!{e}").unwrap(),
        Ok(next) => {
            writeln!(out, "w\t{}\t{}", shown(&next.format()), next == read).unwrap();
            holds(&next, levels, probes, out);
        }
    }
}

#[test]
fn rust_holds_rare_characters_as_kotlin_does() {
    let pinyin = std::fs::read(parity("rare-pinyin.data")).expect("parity/user/rare-pinyin.data");
    let data = PinyinData::open(&pinyin, true).expect("the data opens");
    let level_bytes = std::fs::read(parity("rare-levels.data")).expect("parity/user/rare-levels.data");
    let levels = CharLevels::open(&level_bytes, true).expect("the levels open");
    let input = std::fs::read_to_string(parity("rare-in.txt")).expect("parity/user/rare-in.txt");
    let expected = std::fs::read_to_string(parity("rare.tsv")).expect("parity/user/rare.tsv");
    let mut actual = String::new();
    for line in input.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "O" => {
                for cp in cps(f[1]) {
                    writeln!(actual, "o\t{cp:x}\t{}", level_name(levels.of(cp))).unwrap();
                }
            }
            "G" => grid(&data, &levels, f[1].parse().unwrap(), &cps(f[2]), &f[3..], &mut actual),
            "C" => choice(&levels, &f[1].replace('¶', "\n").replace('→', "\t"), f[2], &cps(f[3]), &mut actual),
            _ => {}
        }
    }
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "rare.tsv line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "rare.tsv: lines");
}
