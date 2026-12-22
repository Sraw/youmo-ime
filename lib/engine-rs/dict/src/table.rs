// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Code tables (`engine/table/*.data`) and the stroke table: entries sorted by code, ties in their source's order.

use crate::container::Writer;
use crate::text::{Ordered, Result, all_lines, each_line, ensure, fail, units};
use std::collections::{HashMap, HashSet};
use youmo_engine::PinyinData;
use youmo_engine::data::code_table_sections as section;
use youmo_engine::data::{CodeTable, WordIndex};
use youmo_engine::stroke::{StrokeShape, Strokes};
use youmo_engine::table::TableDictionary;
use youmo_engine::text::{is_ideographic, is_whitespace, u16s};
use youmo_engine::user::source_text::{is_blank, is_separator};
use youmo_host::ini::unescape_for_value;

#[derive(Default)]
pub struct Table {
    header: Vec<(String, String)>,
    rules: Vec<(String, String)>,
    pub entries: Vec<(String, String)>,
    /// Phrases listed without a code.
    pub phrases: Vec<String>,
    /// Unmarked entries using a character that is no 键码. Marked ones are not checked: pinyin may need a key the table
    /// lacks (五笔 has no z).
    pub stray: Vec<String>,
}

fn put(list: &mut Vec<(String, String)>, key: &str, value: &str) {
    match list.iter_mut().find(|e| e.0 == key) {
        Some(e) => e.1 = value.into(),
        None => list.push((key.into(), value.into())),
    }
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Part {
    Header,
    Rules,
    Data,
    Phrases,
}

// libime's English names of the header's keys
const ENGLISH: [(&str, &str); 7] = [
    ("KeyCode", "键码"),
    ("Length", "码长"),
    ("InvalidChar", "规避字符"),
    ("Pinyin", "拼音"),
    ("PinyinLength", "拼音长度"),
    ("Prompt", "提示"),
    ("ConstructPhrase", "构词"),
];

fn unescaped(value: &str) -> String {
    unescape_for_value(value).unwrap_or_else(|| value.into())
}

impl Table {
    fn entry(&mut self, code: &str, text: &str) -> Result<()> {
        ensure!(!code.is_empty() && !text.is_empty(), "empty code or text: \"{code}\" \"{text}\"");
        self.entries.push((code.into(), text.into()));
        Ok(())
    }

    /// A fcitx code table's text (what `libime_tabledict` compiles): header lines (`键码=`, `码长=`, `拼音=@`), then
    /// `[组词规则]`, `[数据]` (`a 工`, `@a 阿`) and `[词组]` (codeless phrases); libime's English names too. A marker prefix
    /// (`@`) stays in the code, never a 键码. Comments only before `[数据]`: some tables key `;`.
    pub fn read(text: &str, source: &str) -> Result<Table> {
        let mut table = Table::default();
        let mut part = Part::Header;
        let (mut keys, mut markers) = (HashSet::new(), Vec::new());
        each_line(text, source, |raw, _| {
            let line = raw.trim_matches(is_separator);
            let begins = match line {
                "[组词规则]" | "[Rule]" => Some(Part::Rules),
                "[数据]" | "[Data]" => Some(Part::Data),
                "[词组]" | "[Phrase]" => Some(Part::Phrases),
                _ => None,
            };
            match begins {
                _ if line.is_empty() || part < Part::Data && line.starts_with([';', '#']) => {}
                Some(Part::Rules) if part == Part::Header => part = Part::Rules,
                Some(Part::Phrases) if part == Part::Data => part = Part::Phrases,
                Some(Part::Data) if part < Part::Data => {
                    part = Part::Data;
                    let header = |key: &str| table.header.iter().find(|h| h.0 == key).map_or("", |h| h.1.as_str());
                    keys = header("键码").chars().collect();
                    markers =
                        ["拼音", "构词", "提示"].iter().filter_map(|k| crate::text::one_char(header(k))).collect();
                }
                _ if part == Part::Data => {
                    let split = line.find(is_separator).filter(|&at| at > 0);
                    let split = split.ok_or_else(|| format!("expected \"code text\", got \"{line}\""))?;
                    let code = &line[..split];
                    table.entry(code, &unescaped(line[split..].trim_matches(is_separator)))?;
                    if !code.starts_with(&markers[..]) && code.chars().any(|c| !keys.contains(&c)) {
                        table.stray.push(line.into());
                    }
                }
                _ if part == Part::Phrases => table.phrases.push(unescaped(line)),
                _ => {
                    let (key, value) = line
                        .split_once('=')
                        .filter(|(k, _)| !k.is_empty())
                        .ok_or_else(|| format!("expected key=value, got \"{line}\""))?;
                    let (key, value) = (key.trim_matches(is_separator), value.trim_matches(is_separator));
                    if part == Part::Header {
                        put(&mut table.header, ENGLISH.iter().find(|e| e.0 == key).map_or(key, |e| e.1), value);
                    } else {
                        put(&mut table.rules, key, value);
                    }
                }
            }
            Ok(())
        })?;
        if part < Part::Data {
            return fail(source, 0, "no [数据] section");
        }
        Ok(table)
    }

    pub fn bytes(&self) -> Result<Vec<u8>> {
        let mut sorted: Vec<&(String, String)> = self.entries.iter().collect();
        sorted.sort_by_cached_key(|e| units(&e.0));
        let mut out = Writer::new(CodeTable::KIND, CodeTable::VERSION);
        let named = |prefix: &'static str, list: &[(String, String)]| -> Vec<(String, String)> {
            list.iter().map(|(k, v)| (format!("{prefix}{k}"), v.clone())).collect()
        };
        out.meta(section::META, &[named("header.", &self.header), named("rule.", &self.rules)].concat())?;
        out.strings(section::CODE_OFFSETS, section::CODE_CHARS, sorted.iter().map(|e| e.0.as_str()));
        out.strings(section::TEXT_OFFSETS, section::TEXT_CHARS, sorted.iter().map(|e| e.1.as_str()));
        Ok(out.bytes())
    }

    /// Leaves out the table's own entries and phrases of [removed] (`lexicon/remove.tsv`), whatever their code or marker;
    /// how many entries went. A character never goes.
    pub fn leave_out(&mut self, removed: &HashSet<String>) -> usize {
        let before = self.entries.len();
        let stays = |text: &String| !removed.contains(text) || text.chars().count() == 1;
        self.entries.retain(|e| stays(&e.1));
        self.phrases.retain(stays);
        before - self.entries.len()
    }

    /// Codes the codeless phrases by the 组词规则, as libime does; how many the rules cannot code, left out.
    pub fn code_phrases(&mut self) -> Result<usize> {
        if self.phrases.is_empty() {
            return Ok(0);
        }
        // the table so far, only to look the characters' codes up
        let bytes = self.bytes()?;
        let dictionary = TableDictionary::new(CodeTable::open(&bytes, false)?)?;
        let mut uncoded = 0;
        for phrase in &self.phrases {
            match dictionary.encode(&u16s(phrase)) {
                Some(code) => self.entries.push((String::from_utf16_lossy(&code), phrase.clone())),
                None => uncoded += 1,
            }
        }
        Ok(uncoded)
    }

    /// Adds [words] to the table, each coded by its 组词规则 (so 五笔 types 内卷 as the rules spell it), and orders each
    /// longest-length code by use ([score], log10): the commonest first, a lone candidate committing itself. The table's
    /// own entries only move; an added word goes if under a tenth as common as the code's commonest other, unless
    /// [fresh] (the new-word pack, boosted by [FRESH_BOOST]). 简码 stay as they were. A word goes in only where each
    /// shorter code it starts with led somewhere already (else a 顶屏 key would lead on), and not under a pinyin entry's
    /// spelling. A table without rules gets none.
    pub fn add_words(
        &mut self,
        words: &[String],
        score: impl Fn(&str) -> f32,
        fresh: impl Fn(&str) -> bool,
    ) -> Result<Added> {
        let bytes = self.bytes()?;
        let dictionary = TableDictionary::new(CodeTable::open(&bytes, false)?)?;
        if dictionary.rules.is_empty() {
            return Ok(Added::default());
        }
        let table = dictionary.table();
        let mut texts: HashSet<Vec<u16>> = (0..table.size()).map(|i| table.text(i)).collect();
        let marker = dictionary.pinyin_marker;
        let fits = |code: &[u16]| {
            code.len() == dictionary.max_length
                && marker.is_none_or(|m| table.prefix_range(&[&[m], code].concat()).is_empty())
                // ranked with no picks, an entry is after one of a code no longer and earlier in the table
                && (1..code.len()).all(|n| {
                    let shorter = table.prefix_range(&code[..n]);
                    !shorter.is_empty() && table.code(shorter.start).as_slice() <= code
                })
        };
        let (mut added, mut new) = (Vec::new(), HashSet::new());
        for word in words {
            let text = u16s(word);
            if text.len() < 2 || texts.contains(&text) {
                continue;
            }
            if let Some(code) = dictionary.encode(&text).filter(|c| fits(c)) {
                texts.insert(text);
                new.insert(word.clone());
                added.push((String::from_utf16_lossy(&code), word.clone()));
            }
        }
        let marker = marker.and_then(|m| char::from_u32(m.into()));
        let (full, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.entries).into_iter().partition(|(code, _)| {
            units(code).len() == dictionary.max_length && !marker.is_some_and(|m| code.starts_with(m))
        });
        self.entries = kept;
        let mut by_code: Ordered<String, Vec<String>> = Ordered::new();
        for (code, text) in full.into_iter().chain(added) {
            by_code.entry(code, Vec::new).push(text);
        }
        let mut out = Added::default();
        for (code, list) in by_code.entries {
            let (stay, gone) = arrange(list, &score, &|t| is_word(t) && fresh(t), &|t| new.contains(t));
            out.dropped += gone;
            for text in stay {
                if new.contains(&text) {
                    *(if fresh(&text) { &mut out.fresh } else { &mut out.others }) += 1;
                }
                self.entries.push((code.clone(), text));
            }
        }
        Ok(out)
    }
}

/// How many words [Table::add_words] put in, from the new-word pack and from elsewhere, and left out as rare.
#[derive(Debug, Default, PartialEq)]
pub struct Added {
    pub fresh: usize,
    pub others: usize,
    pub dropped: usize,
}

const FRESH_BOOST: f32 = 1.0;
const KEEP_WITHIN: f32 = 1.0;

/// [texts] of one code kept, commonest first (unseen last), and how many of the added go: see [Table::add_words].
fn arrange(
    texts: Vec<String>,
    score: &impl Fn(&str) -> f32,
    fresh: &impl Fn(&str) -> bool,
    added: &impl Fn(&str) -> bool,
) -> (Vec<String>, usize) {
    let others: Vec<&String> = texts.iter().filter(|t| !fresh(t)).collect();
    let top = others.iter().map(|t| score(t)).fold(f32::NEG_INFINITY, f32::max);
    let common = |t: &str| !added(t) || !is_word(t) || (score(t) > f32::NEG_INFINITY && score(t) >= top - KEEP_WITHIN);
    // never all of them for a few never seen: the first stays
    let first = others.first().filter(|_| !others.iter().any(|t| common(t))).map(|t| t.to_string());
    let count = texts.len();
    let mut stay: Vec<String> =
        texts.into_iter().filter(|t| fresh(t) || common(t) || first.as_ref() == Some(t)).collect();
    let gone = count - stay.len();
    let rank = |t: &str| if fresh(t) { score(t) + FRESH_BOOST } else { score(t) };
    stay.sort_by(|a, b| rank(b).total_cmp(&rank(a)));
    (stay, gone)
}

/// Han words of two or more characters, which the model scores; not a character, punctuation or a saying with a comma.
fn is_word(text: &str) -> bool {
    text.chars().nth(1).is_some() && text.chars().all(|c| is_ideographic(c as u32))
}

/// Words of two or more Han characters, commonest first by the pack's and the model's scores, then the dictionary's
/// unscored.
pub fn words_by_use(pack: &[(String, f32)], data: Option<&PinyinData>) -> Vec<String> {
    // a character past U+FFFF is no word of two
    let han = |text: &str| {
        text.encode_utf16().count() >= 2 && text.encode_utf16().all(|c| youmo_engine::voice::is_han_script(c.into()))
    };
    let mut score: Ordered<String, f32> = Ordered::new();
    let mut unscored: Ordered<String, ()> = Ordered::new();
    let mut see = |text: String, s: f32| {
        let best = score.entry(text, || s);
        *best = best.max(s);
    };
    for (text, s) in pack.iter().filter(|w| han(&w.0)) {
        see(text.clone(), *s);
    }
    if let Some(data) = data {
        for id in 0..data.vocabulary.size() {
            let text = data.vocabulary.word(id);
            if !han(&text) {
                continue;
            }
            if (id as i32) < data.model.vocabulary_size {
                see(text, data.model.score1(id as i32));
            } else {
                unscored.put(text, ());
            }
        }
    }
    let scores: HashMap<String, f32> = score.entries.iter().cloned().collect();
    let keys = score.entries.into_iter().map(|e| e.0).collect();
    let mut words = crate::text::hash_order(keys, |k| crate::text::string_hash(k));
    words.sort_by(|a, b| scores[b].total_cmp(&scores[a]));
    words.extend(unscored.entries.into_iter().map(|e| e.0).filter(|w| !scores.contains_key(w)));
    words
}

/// A word's log10 score by the pack and the model, the greater; -∞ for one neither has.
pub fn scorer<'d>(pack: &[(String, f32)], data: Option<&'d PinyinData<'d>>) -> impl Fn(&str) -> f32 + use<'d> {
    let index = data.map(|d| (d, WordIndex::new(&d.vocabulary, d.model.vocabulary_size as usize)));
    let mut packed: HashMap<String, f32> = HashMap::new();
    for (text, s) in pack {
        let best = packed.entry(text.clone()).or_insert(*s);
        *best = best.max(*s);
    }
    move |text| {
        let model = index.as_ref().map_or(f32::NEG_INFINITY, |(d, index)| match index.find(&u16s(text)) {
            id if id < 0 => f32::NEG_INFINITY,
            id => d.model.score1(id),
        });
        packed.get(text).map_or(model, |&s| model.max(s))
    }
}

/// The stroke table, one order a character: `lexicon/stroke-order.tsv`'s (`字<TAB>shapes`, [StrokeShape] codes) and
/// `lexicon/stroke-kinds.tsv`'s (`字<TAB>strokes`, [Strokes::KEYS] letters) for every other character.
pub fn strokes(orders: (&str, &str), kinds: (&str, &str)) -> Result<Table> {
    let mut table = Table::default();
    let mut seen = HashSet::new();
    let mut longest = 0;
    let keys: String = Strokes::KEYS.iter().map(|&k| k as u8 as char).collect();
    let mut take = |(text, source): (&str, &str), read: &dyn Fn(&str) -> Option<String>| -> Result<()> {
        each_line(text, source, |line, _| {
            if is_blank(line) || line.starts_with('#') {
                return Ok(());
            }
            let mut f = line.split('\t');
            let c = f.next().unwrap_or_default();
            let order = f.next().and_then(read).filter(|o| !o.is_empty() && crate::text::one_char(c).is_some());
            let order = order.ok_or_else(|| format!("expected \"字<TAB>strokes\": {line}"))?;
            ensure!(seen.insert(c.to_string()), "{c} twice");
            longest = longest.max(order.len());
            table.entry(&order, c)
        })
    };
    take(orders, &|shapes| StrokeShape::parse(shapes).ok().map(|s| String::from_utf16_lossy(&StrokeShape::keys(&s))))?;
    take(kinds, &|order| order.chars().all(|c| keys.contains(c)).then(|| order.to_string()))?;
    put(&mut table.header, "键码", &keys);
    put(&mut table.header, "码长", &longest.to_string());
    Ok(table)
}

const WUBI_KEYS: &str = "abcdefghijklmnopqrstuvwxy";
const WUBI_LENGTH: usize = 4;
// wbpy.txt's
const WUBI_PINYIN_LENGTH: usize = 12;

/// 98五笔小组's table (98wubi-tables' `98五笔含词表-【单义】.txt`: UTF-16 with a BOM, `text<TAB>code` a line) as the fcitx
/// text table `table` compiles, in its order, and how many entries it has. The header is libime's wbx.txt's: 98 keeps
/// 86's keys, length and 组词规则 (fcitx5-table-extra's wubi98.txt has them alike). [pinyin]: libime's wbpy.txt, whose `@`
/// entries make 五笔拼音.
pub fn wubi98(table: &[u8], source: &str, pinyin: Option<&str>) -> Result<(String, usize)> {
    let order: fn([u8; 2]) -> u16 = match table {
        [0xff, 0xfe, ..] => u16::from_le_bytes,
        [0xfe, 0xff, ..] => u16::from_be_bytes,
        // the byte order would be a guess
        _ => return fail(source, 1, "not UTF-16 with a byte order mark"),
    };
    let text: Vec<u16> = table[2..].chunks_exact(2).map(|b| order([b[0], b[1]])).collect();
    let length = if pinyin.is_some() { WUBI_PINYIN_LENGTH } else { WUBI_LENGTH };
    let mut out = format!(
        ";fcitx 版本 0x03 码表文件\n键码={WUBI_KEYS}\n码长={WUBI_LENGTH}\n拼音=@\n拼音长度={length}\n\
         [组词规则]\ne2=p11+p12+p21+p22\ne3=p11+p21+p31+p32\na4=p11+p21+p31+n11\n[数据]\n"
    );
    let mut entries = 0;
    each_line(&String::from_utf16_lossy(&text), source, |line, _| {
        if line.is_empty() {
            return Ok(());
        }
        let (text, code) = line
            .split_once('\t')
            .filter(|f| !f.1.contains('\t'))
            .ok_or_else(|| format!("not text<TAB>code: {line}"))?;
        ensure!(!text.is_empty() && !text.encode_utf16().any(is_whitespace), "no text or a space in it: {line}");
        ensure!(
            (1..=WUBI_LENGTH).contains(&code.len()) && code.chars().all(|c| WUBI_KEYS.contains(c)),
            "not a code of {WUBI_KEYS}: {line}"
        );
        out.push_str(&format!("{code} {text}\n"));
        entries += 1;
        Ok(())
    })?;
    for line in all_lines(pinyin.unwrap_or_default()).filter(|l| l.starts_with('@')) {
        out.push_str(line);
        out.push('\n');
    }
    Ok((out, entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "\u{FEFF}; a comment\nKeyCode=abcd\n码长=4\n拼音=@\n[组词规则]\ne2=p11+p12+p21+p22\n[数据]\naa 甲\nbb 乙\ncc 丙\n@ad 阿\naabb 旧\naxyz 串\n[词组]\n甲丙\n甲丁\n";

    fn opened<R>(t: &Table, see: impl FnOnce(&CodeTable) -> R) -> R {
        let bytes = t.bytes().unwrap();
        see(&CodeTable::open(&bytes, true).unwrap())
    }

    fn found(t: &Table, code: &str) -> Vec<String> {
        opened(t, |t| t.exact_range(&u16s(code)).map(|i| String::from_utf16_lossy(&t.text(i))).collect())
    }

    #[test]
    fn a_table_is_read_and_its_phrases_coded_by_the_rules() {
        let mut t = Table::read(TEXT, "t").unwrap();
        assert_eq!((t.entries.len(), t.phrases.len(), t.stray.clone()), (6, 2, vec!["axyz 串".to_string()]));
        assert_eq!(t.code_phrases().unwrap(), 1);
        assert_eq!(found(&t, "aacc"), ["甲丙"]);
        opened(&t, |t| assert_eq!((t.header("键码"), t.rules.len()), (Some("abcd"), 1)));
    }

    #[test]
    fn what_is_no_table_is_refused_with_where() {
        for (text, wrong) in [
            ("键码=a\n", "t:0: no [数据] section"),
            ("键码\n[数据]\n", "t:1: expected key=value, got \"键码\""),
            ("键码=a\n[数据]\na\n", "t:3: expected \"code text\", got \"a\""),
        ] {
            assert_eq!(Table::read(text, "t").err().unwrap().0, wrong);
        }
    }

    #[test]
    fn a_wrong_word_of_the_tables_own_is_left_out_under_every_code() {
        let mut t = Table::read(
            "键码=abcd\n码长=4\n拼音=@\n[组词规则]\ne2=p11+p12+p21+p22\n[数据]\naa 甲\nbb 乙\ncc 丙\naabb 甲乙\naabb 甲丙\nab 甲乙\n@jiayi 甲乙\n[词组]\n乙甲\n乙丙\n",
            "t",
        )
        .unwrap();
        assert_eq!(t.leave_out(&["甲乙", "乙甲", "丙", "丁丁"].map(String::from).into()), 3);
        t.code_phrases().unwrap();
        assert_eq!(found(&t, "aabb"), ["甲丙"], "the others of its code stay");
        assert_eq!(found(&t, "cc"), ["丙"], "a character");
        assert_eq!(found(&t, "bbcc"), ["乙丙"]);
        for code in ["ab", "@jiayi", "bbaa"] {
            assert!(found(&t, code).is_empty(), "{code}");
        }
    }

    #[test]
    fn added_words_are_ordered_by_use_and_the_rare_left_out() {
        let mut t = Table::read(TEXT, "t").unwrap();
        let words: Vec<String> = ["甲乙", "乙丙", "甲", "丙丁"].map(Into::into).to_vec();
        let score = |w: &str| if w == "甲乙" { -2.0 } else { -4.0 };
        assert_eq!(t.add_words(&words, score, |_| false).unwrap(), Added { fresh: 0, others: 1, dropped: 0 });
        assert_eq!(found(&t, "aabb"), ["甲乙", "旧"]);
        // nothing leads on from bbc
        assert!(found(&t, "bbcc").is_empty());

        // under a tenth as common as the code's commonest, but a new word stays
        let mut t = Table::read(TEXT, "t").unwrap();
        let score = |w: &str| if w == "甲乙" { -5.5 } else { -4.0 };
        assert_eq!(t.add_words(&words[..1], score, |_| false).unwrap(), Added { fresh: 0, others: 0, dropped: 1 });
        let mut t = Table::read(TEXT, "t").unwrap();
        assert_eq!(t.add_words(&words[..1], score, |_| true).unwrap().fresh, 1);
        assert_eq!(found(&t, "aabb"), ["旧", "甲乙"]);
    }

    #[test]
    fn words_come_by_their_greater_score() {
        let pack = [("甲乙", -3.0), ("丙丁", -2.0), ("甲乙", -1.0), ("A股", -1.0), ("甲", 0.0)];
        assert_eq!(words_by_use(&pack.map(|(w, s)| (w.to_string(), s)), None), ["甲乙", "丙丁"]);
    }

    #[test]
    fn strokes_are_one_order_a_character() {
        let t = strokes(("# x\n十\tH S\n", "o"), ("八\tpn\n", "k")).unwrap();
        assert_eq!(found(&t, "hs"), ["十"]);
        assert_eq!(found(&t, "pn"), ["八"]);
        opened(&t, |t| assert_eq!(t.header("码长"), Some("2")));
        let wrong = |o: &str, k: &str| strokes((o, "o"), (k, "k")).err().unwrap().0;
        assert_eq!(wrong("十\tH Q", ""), "o:1: expected \"字<TAB>strokes\": 十\tH Q");
        assert_eq!(wrong("十\tH S", "\n十\ths"), "k:2: 十 twice");
        assert_eq!(wrong("", "十\thx"), "k:1: expected \"字<TAB>strokes\": 十\thx");
    }

    #[test]
    fn wubi98_is_the_table_table_compiles() {
        let utf16 =
            |t: &str| [&[0xff, 0xfe][..], &t.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()].concat();
        let (text, n) = wubi98(&utf16("工\taaaa\r\n式\taa\r\n"), "w", Some("a 工\n@a 阿\n")).unwrap();
        assert_eq!(n, 2);
        let t = Table::read(&text, "t").unwrap();
        assert_eq!(t.entries, [("aaaa", "工"), ("aa", "式"), ("@a", "阿")].map(|(c, t)| (c.into(), t.into())));
        assert_eq!(wubi98(b"abc", "w", None).unwrap_err().0, "w:1: not UTF-16 with a byte order mark");
        assert!(wubi98(&utf16("工\tzz"), "w", None).unwrap_err().0.starts_with("w:1: not a code"));
    }
}
