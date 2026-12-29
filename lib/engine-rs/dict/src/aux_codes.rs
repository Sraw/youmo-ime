// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 辅助码 tables from what their authors publish, as the engine reads them (`字=码`, two letters a code).

use crate::table::Table;
use crate::text::{Fail, Result, ensure};
use std::collections::HashMap;
use youmo_engine::stroke::aux_code::{AuxTable, KEPT_LETTERS};

/// The codes read, and how many of the source's were none of two letters and are left out.
pub struct Read {
    pub table: AuxTable,
    pub left_out: usize,
}

/// `字<tab>码<tab>…`, `#` lines aside: 墨奇码's `moqima_gb18030.txt`, 魔然's `moran_chai.txt`.
pub fn tabbed(text: &str, source: &str) -> Result<Read> {
    let rows = text.lines().filter(|l| !l.is_empty() && !l.starts_with('#'));
    of(rows.filter_map(|l| l.split_once('\t')).map(|(c, rest)| (c, rest.split('\t').next().unwrap_or(""))), source)
}

/// One [column] of 万象's `aux_code.csv`: the parts, then the code (`钅真jv`, `口可 kk`), several apart by `｜`, or by a comma in
/// a quoted cell (`" ek,wk"`).
pub fn column(text: &str, source: &str, column: &str) -> Result<Read> {
    let mut rows = text.lines().map(cells);
    let head = rows.next().unwrap_or_default();
    let at = head.iter().position(|h| h == column).ok_or_else(|| Fail(format!("{source}: no column {column}")))?;
    let rows: Vec<Vec<String>> = rows.collect();
    let codes = rows.iter().filter_map(|r| Some((r[0].as_str(), r.get(at)?))).flat_map(|(c, cell)| {
        cell.split(['｜', ',']).map(str::trim).filter(|s| !s.is_empty()).map(move |s| (c, code_after_parts(s)))
    });
    of(codes, source)
}

/// The first letters of each character's full codes in a 五笔 [table]: its longest, a 简码 being shorter.
pub fn full_codes(table: &Table, source: &str) -> Result<Read> {
    let mut full: HashMap<&str, Vec<&str>> = HashMap::new();
    // `^` and `@` mark 构词 codes and pinyin
    let plain = table.entries.iter().filter(|(code, _)| code.bytes().all(|b| b.is_ascii_lowercase()));
    for (code, text) in plain.filter(|(_, t)| t.chars().count() == 1) {
        let kept = full.entry(text).or_default();
        let longest = kept.first().map_or(0, |c| c.len());
        if code.len() > longest {
            kept.clear();
        }
        if code.len() >= longest {
            kept.push(code);
        }
    }
    of(full.iter().flat_map(|(c, codes)| codes.iter().map(|code| (*c, &code[..code.len().min(KEPT_LETTERS)]))), source)
}

// a line's cells, a comma between quotes no end of one; no cell here has a quote in it
fn cells(line: &str) -> Vec<String> {
    let (mut out, mut quoted) = (vec![String::new()], false);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            c => out.last_mut().expect("a cell").push(c),
        }
    }
    out
}

// what follows the parts, which may be letters too (`E干 eg`): all of it where a space parts them, else its letters
fn code_after_parts(s: &str) -> &str {
    match s.rsplit_once(' ') {
        Some((_, code)) => code,
        None => &s[s.trim_end_matches(|c: char| c.is_ascii_lowercase()).len()..],
    }
}

fn of<'a>(codes: impl Iterator<Item = (&'a str, &'a str)>, source: &str) -> Result<Read> {
    let (mut text, mut left_out) = (String::new(), 0);
    for (c, code) in codes {
        // a table of 五笔 codes `#` and a wide space too, no line of the format
        let kept = c.chars().count() == 1 && c != "#" && !c.trim().is_empty();
        if kept && code.len() == KEPT_LETTERS && code.bytes().all(|b| b.is_ascii_lowercase()) {
            text += &format!("{c}={code}\n");
        } else {
            left_out += 1;
        }
    }
    let read = AuxTable::parse(text.as_bytes()).map_err(|e| Fail(format!("{source}: {e:?}")))?;
    ensure!(read.skipped == 0, "{source}: {} lines the engine does not read", read.skipped);
    Ok(Read { table: read.table, left_out })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(r: Result<Read>) -> (String, usize) {
        let r = r.unwrap();
        (r.table.normalized(), r.left_out)
    }

    #[test]
    fn a_tabbed_table_gives_its_first_two_columns() {
        let text = "# 魔然\n\n你\tre\t亻尔\t\n行\txi\t彳亍\t\n行\txd\t彳丁\t\n朩\temm\t朩\t\n";
        assert_eq!(said(tabbed(text, "t")), ("你=re\n行=xd\n行=xi\n".into(), 1));
    }

    // 虎码首末 has rows of a `;` and a longer code after it (`b;xubn`): not two letters, no codes
    #[test]
    fn a_column_gives_each_code_after_its_parts() {
        let text = "#,自然码,野鹤,虎码首末\n愛,爫夊vw｜心夊xw, pw,爫夂 yh\n𨲊,镸岸ia,E干 eg,镸干 pe\n峇,\"山合uh,山合ek\",\" ek,wk\",山口 ed\n𩱫,,,弓鬲 b;xubn\n朩,,,朩 emm\n";
        assert_eq!(said(column(text, "t", "自然码")), ("峇=ek\n峇=uh\n愛=vw\n愛=xw\n𨲊=ia\n".into(), 0));
        assert_eq!(said(column(text, "t", "野鹤")), ("峇=ek\n峇=wk\n愛=pw\n𨲊=eg\n".into(), 0));
        assert_eq!(said(column(text, "t", "虎码首末")), ("峇=ed\n愛=yh\n𨲊=pe\n".into(), 2));
        assert!(column(text, "t", "仓颉").is_err());
    }

    #[test]
    fn wubis_are_its_full_codes_first_two_letters() {
        let text = "键码=abcdefghijklmnopqrstuvwxy\n码长=4\n拼音=@\n构词=^\n[数据]\na 工\naaaa 工\naa 式\naaya 式\nwq 你\nwqiy 你\nwqvb 你好\n@ni 你\n^qe 你\n";
        let t = Table::read(text, "t").unwrap();
        assert_eq!(said(full_codes(&t, "t")), ("你=wq\n工=aa\n式=aa\n".into(), 0));
    }
}
