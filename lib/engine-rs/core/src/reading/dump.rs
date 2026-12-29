// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The readings' answers for a script, line for line as ime-eval's `reading-dump` (`ReadingDump.kt`) writes
//! them: what the golden files and the real-data comparison hold the port to.

use super::{
    CandidateReadings, CardReading, CharCard, Reading, ReadingStyle, ReadingTable, ToneMark, WordCard, WordReading,
    Words, Zhuyin,
};
use crate::data::{CharInfo, PinyinData, WordIndex};
use crate::phrase::{kt_lines, kt_trim};
use crate::pinyin::syllables;
use crate::stroke::{StrokeShape, Strokes};

// made-up traditional forms; 麼 to two characters, which a simplification must not change the length by
const SIMPLE: [(char, &str); 9] = [
    ('說', "说"),
    ('還', "还"),
    ('銀', "银"),
    ('們', "们"),
    ('長', "长"),
    ('進', "进"),
    ('樹', "树"),
    ('麼', "么么"),
    ('龍', "龙"),
];

/// `ReadingDump.simplify`.
pub fn simplify(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match SIMPLE.iter().find(|(t, _)| *t == c) {
            Some((_, s)) => out.push_str(s),
            None => out.push(c),
        }
    }
    out
}

fn spelt(r: &Reading) -> String {
    format!("{}{}", syllables().spelling(r.syllable), r.tone)
}

fn card(r: &CardReading) -> String {
    format!("{}:{}", syllables().spelling(r.syllable), r.tone.map_or("?".to_string(), |t| t.to_string()))
}

fn joined(r: &[Reading]) -> String {
    r.iter().map(spelt).collect::<Vec<_>>().join(" ")
}

fn list(out: &mut String, list: &[String]) {
    out.push_str(&format!("O\t{}\t{}\n", list.len(), list.join("|")));
}

fn ordinal(s: StrokeShape) -> usize {
    StrokeShape::ALL.iter().position(|&a| a == s).expect("a stroke")
}

fn first_char(text: &str) -> i32 {
    text.chars().next().expect("a character") as i32
}

/// Runs a script (`ReadingDump.kt`'s): `@style` and `@before` set what follows, other lines are verbs.
pub struct ReadingDump<'d> {
    data: &'d PinyinData<'d>,
    index: &'d WordIndex<'d, 'd>,
    info: &'d CharInfo<'d>,
    strokes: Option<&'d Strokes<'d>>,
    readings: CandidateReadings<'d>,
    style: ReadingStyle,
    before: String,
}

impl<'d> ReadingDump<'d> {
    pub fn new(
        data: &'d PinyinData<'d>,
        index: &'d WordIndex<'d, 'd>,
        info: &'d CharInfo<'d>,
        strokes: Option<&'d Strokes<'d>>,
    ) -> Self {
        let readings = CandidateReadings::new(data, index, &data.tones, Box::new(simplify));
        ReadingDump { data, index, info, strokes, readings, style: ReadingStyle::Pinyin, before: String::new() }
    }

    pub fn run(&mut self, script: &str, out: &mut String) {
        for line in kt_lines(script).into_iter().map(kt_trim).filter(|l| !l.is_empty()) {
            if line.starts_with('@') {
                out.push_str(line);
                out.push('\n');
                let arg = line.split_once(' ').map_or("", |(_, a)| a);
                if line.starts_with("@style") {
                    self.style = match arg.to_ascii_uppercase().as_str() {
                        "OFF" => ReadingStyle::Off,
                        "PINYIN" => ReadingStyle::Pinyin,
                        "ZHUYIN" => ReadingStyle::Zhuyin,
                        other => panic!("no style {other}"),
                    };
                } else {
                    self.before = if arg == "-" { String::new() } else { arg.to_string() };
                }
                continue;
            }
            out.push('#');
            out.push_str(line);
            out.push('\n');
            let f: Vec<&str> = line.split('\t').collect();
            match f[0] {
                "C" | "K" => self.cards(&f, out),
                _ => self.verb(&f, out),
            }
        }
    }

    fn verb(&self, f: &[&str], out: &mut String) {
        let text = f.get(1).copied().unwrap_or("");
        let arg = f.get(2).copied().unwrap_or("");
        let (r, style, before) = (&self.readings, self.style, self.before.as_str());
        match f[0] {
            "O" => list(out, &r.of(text, style, None)),
            "W" => list(out, &r.of(text, style, Some(&self.words(arg)))),
            "A" => list(out, &r.all_of(text, style, before)),
            "L" => out.push_str(&format!("L\t{}\n", r.line_of(text, arg, style))),
            "H" => list(out, &r.of_hint(text, arg, style, before)),
            "N" => out.push_str(&format!(
                "N\t{}\n",
                r.one_of(text, before, f.get(2).copied()).map_or("-".into(), |o| spelt(&o))
            )),
            "R" => {
                let cp = first_char(text);
                let from = char::from_u32(r.read_from(cp) as u32).expect("a character");
                out.push_str(&format!(
                    "R\t{from}\t{}\t{}\n",
                    joined(&r.ordered(cp, before, false)),
                    joined(&r.ordered(cp, before, true))
                ));
            }
            "F" => {
                let n: usize = arg.parse().expect("a count");
                out.push_str(&format!("F\t{}\t{}\n", WordCard::first_han(text, n), WordCard::han_count(text)));
            }
            "M" => out
                .push_str(&format!("M\t{}\n", ToneMark::parse(text).map_or("-".into(), |(s, t)| format!("{s}\t{t}")))),
            "G" => out.push_str(&format!("G\t{}\n", WordCard::reading_of(text, arg).map_or("-".into(), |c| card(&c)))),
            "T" => {
                let tone: i32 = arg.parse().expect("a tone");
                let z = Zhuyin::of_spelling(text)
                    .map_or("-".into(), |z| ToneMark::zhuyin(&String::from_utf16_lossy(z), tone));
                out.push_str(&format!("T\t{}\t{z}\n", ToneMark::pinyin(text, tone)));
            }
            "Y" => {
                let z: Vec<u16> = text.encode_utf16().collect();
                let s = Zhuyin::syllable(&z);
                out.push_str(&format!("Y\t{}\n", if s >= 0 { syllables().spelling(s) } else { "-" }));
            }
            _ => self.data_verb(f, out),
        }
    }

    fn data_verb(&self, f: &[&str], out: &mut String) {
        let text = f.get(1).copied().unwrap_or("");
        let cr = &self.data.char_readings;
        match f[0] {
            "E" => {
                let cp = first_char(text);
                out.push_str(&format!("E\t{}\n", joined(&cr.of(cp, false))));
                for (i, r) in cr.of(cp, true).iter().enumerate() {
                    let ex = cr.examples(&self.data.vocabulary, cp, i);
                    out.push_str(&format!("e\t{}\t{}\n", spelt(r), ex.join(" ")));
                }
            }
            "V" => {
                let (cp, s) = (first_char(text), syllables().id(f[2]));
                let t = &self.data.tones;
                let allows: String = (0..=6).map(|k| if t.allows(cp, s, k) { '1' } else { '0' }).collect();
                out.push_str(&format!("V\t{}\t{allows}\n", t.usual(cp, s)));
            }
            _ => {
                let ids: Vec<i32> = f
                    .get(2)
                    .copied()
                    .unwrap_or("")
                    .split('.')
                    .filter(|p| !p.is_empty())
                    .map(|p| syllables().id(p))
                    .collect();
                let word = if f.get(3) == Some(&"word") {
                    self.index.find(&text.encode_utf16().collect::<Vec<_>>())
                } else {
                    -1
                };
                let tones = self.data.tones.tones(text, &ids, word);
                let shown = tones.map_or("-".into(), |t| t.iter().map(i32::to_string).collect::<Vec<_>>().join(" "));
                out.push_str(&format!("U\t{shown}\n"));
            }
        }
    }

    fn cards(&self, f: &[&str], out: &mut String) {
        let text = f.get(1).copied().unwrap_or("");
        if f[0] == "K" {
            let pinyin = self.readings.of(text, ReadingStyle::Pinyin, None);
            let zhuyin = self.readings.of(text, ReadingStyle::Zhuyin, None);
            let strokes = self.strokes;
            word_card_lines(&WordCard::of(text, &pinyin, &zhuyin, Some(self.info), || strokes), out);
            return;
        }
        let first = f.get(2).map(|s| card_reading(s));
        let strokes = self.strokes;
        let c = CharCard::of(
            text,
            &self.before,
            &self.readings,
            &self.data.char_readings,
            &self.data.vocabulary,
            Some(self.info),
            || strokes,
            first,
        );
        char_card_lines(c.as_ref(), out);
    }

    // `word=syl.syl`, `!` first for a word without an id
    fn words(&self, spec: &str) -> Vec<WordReading> {
        spec.split(' ')
            .filter(|w| !w.is_empty())
            .map(|w| {
                let bare = w.strip_prefix('!').unwrap_or(w);
                let (text, read) = bare.split_once('=').unwrap_or((bare, ""));
                let ids = read.split('.').filter(|p| !p.is_empty()).map(|p| syllables().id(p)).collect();
                let id =
                    if w.starts_with('!') { -1 } else { self.index.find(&text.encode_utf16().collect::<Vec<_>>()) };
                WordReading { text: text.to_string(), word: id, syllables: ids }
            })
            .collect()
    }
}

/// `syl` and a tone digit (`hang2`), anything else for a tone not known (`chun?`).
pub fn card_reading(s: &str) -> CardReading {
    let last = s.chars().last().expect("a reading");
    let spelling = &s[..s.len() - last.len_utf8()];
    CardReading { syllable: syllables().id(spelling), tone: last.to_digit(10).map(|t| t as i32) }
}

fn spoken_words<R>(f: impl FnOnce(&Words) -> R) -> R {
    let strokes_named = |n: i32| format!("{n} 画");
    let stroke_named = |s: StrokeShape| s.shown().to_string();
    f(&Words {
        readings: "读音 ".into(),
        radical: "部首 ".into(),
        parts: "拆字 ".into(),
        order: "笔顺 ".into(),
        between: "、".into(),
        comma: "，".into(),
        strokes: &strokes_named,
        stroke: &stroke_named,
    })
}

/// A word card as the dumps write it: `K` its lines and spoken form, a `k` line per character.
pub fn word_card_lines(c: &WordCard, out: &mut String) {
    spoken_words(|words| {
        out.push_str(&format!(
            "K\t{}\t{}\t{}\n",
            c.line(ReadingStyle::Pinyin),
            c.line(ReadingStyle::Zhuyin),
            c.spoken(words)
        ));
        for r in &c.rows {
            out.push_str(&format!(
                "k\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                r.text,
                r.pinyin,
                r.zhuyin,
                r.radical.as_deref().unwrap_or("-"),
                r.strokes.map_or("-".into(), |s| s.to_string()),
                r.reading.map_or("-".into(), |c| card(&c)),
                r.spoken(words)
            ));
        }
    });
}

/// A character card as the dumps write it: `C`, a `c` line per reading, `s` spoken, `o` order and parts; `C -` for
/// none.
pub fn char_card_lines(c: Option<&CharCard>, out: &mut String) {
    let Some(c) = c else {
        out.push_str("C\t-\n");
        return;
    };
    let parts = c.parts.as_ref().map_or("-".into(), |p| {
        p.iter().map(|p| format!("{}:{}", p.text, p.pinyin.as_deref().unwrap_or("-"))).collect::<Vec<_>>().join(" ")
    });
    let order = c
        .stroke_order
        .as_ref()
        .map_or("-".into(), |o| o.iter().map(|&s| ordinal(s).to_string()).collect::<Vec<_>>().join(" "));
    out.push_str(&format!(
        "C\t{}\t{}\t{}\t{parts}\t{order}\n",
        c.text,
        c.radical.as_deref().unwrap_or("-"),
        c.strokes.map_or("-".into(), |s| s.to_string())
    ));
    for (i, r) in c.readings.iter().enumerate() {
        out.push_str(&format!(
            "c\t{i}\t{}\t{}\t{}\t{}\n",
            r.pinyin,
            r.zhuyin,
            r.examples.join(" "),
            u8::from(r.in_word)
        ));
    }
    spoken_words(|words| out.push_str(&format!("s\t{}\n", c.spoken(words))));
    out.push_str(&format!(
        "o\t{}\tp\t{}\n",
        c.order_shown().unwrap_or_else(|| "-".into()),
        c.parts_shown().unwrap_or_else(|| "-".into())
    ));
}
