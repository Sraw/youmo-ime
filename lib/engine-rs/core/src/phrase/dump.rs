// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The phrase lookups' answers for a script, line for line as ime-eval's `phrase-dump` (`PhraseDump.kt`) writes
//! them: what the golden files and the real-data comparison hold the port to.

use super::{
    AsideCandidates, Chaizi, CharWeights, CommonWordBook, CommonWords, CustomPhrases, EmojiCandidates, EmojiData,
    KeyedParts, PartsLookup, PhraseBook, ShuangpinParts, Spelling, TextVariables, kt_lines, kt_trim,
};
use crate::data::{CharInfo, PinyinData};
use crate::dump::keyboard;
use crate::pinyin::{NineKeyLetters, ShuangpinScheme, ZhuyinKeys, syllables};
use crate::stroke::StrokeShape;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

/// The texts a phrase dump reads (empty where absent): chaizi.txt, emoji.txt, phrases.txt, common.txt, guesses.tsv.
pub struct PhraseTexts {
    pub chaizi: String,
    pub emoji: String,
    pub phrases: String,
    pub common: String,
    /// `word<TAB>pinyin` lines: the dictionary's reading for a common word written without one.
    pub guesses: String,
}

/// What the lookups are made of, read once.
pub struct PhraseData {
    pub chaizi: Chaizi,
    pub emoji: EmojiData,
    phrases: CustomPhrases,
    common_text: String,
    guesses: HashMap<String, String>,
}

impl PhraseData {
    pub fn read(texts: &PhraseTexts) -> Self {
        let mut guesses = HashMap::new();
        for l in kt_lines(&texts.guesses) {
            if let Some((word, pinyin)) = l.split_once('\t') {
                guesses.insert(word.to_string(), pinyin.to_string());
            }
        }
        PhraseData {
            chaizi: Chaizi::read(&texts.chaizi),
            emoji: EmojiData::read(&texts.emoji),
            phrases: CustomPhrases::parse(&texts.phrases),
            common_text: texts.common.clone(),
            guesses,
        }
    }

    fn guess(&self, words: &[String]) -> HashMap<String, Option<String>> {
        words.iter().map(|w| (w.clone(), self.guesses.get(w).cloned())).collect()
    }
}

#[derive(Clone, Copy)]
struct Base<'a> {
    chaizi: &'a Chaizi,
}

// the 拆字 lookup of full pinyin, each character hinted by its letters
impl PartsLookup for Base<'_> {
    fn of(&self, letters: &str) -> Vec<(String, String)> {
        self.chaizi.of(letters).into_iter().map(|c| (c, letters.to_string())).collect()
    }
}

/// Runs a script (`PhraseDump.kt`'s): `@` lines set what follows, other lines are inputs, each echoed.
pub struct PhraseDump<'a> {
    data: &'a PhraseData,
    char_info: Option<&'a CharInfo<'a>>,
    // None: every character weighs the same
    weights: Option<CharWeights>,
    refuse: Rc<Cell<bool>>,
    book: PhraseBook,
    common: CommonWordBook,
    mode: String,
    now: super::Now,
    letters: Option<NineKeyLetters>,
    scheme: Option<(&'static str, &'static ShuangpinScheme)>,
    built_ins: bool,
    parts: Option<Box<dyn PartsLookup + 'a>>,
    keyed: Option<KeyedParts<'static>>,
}

#[derive(Clone)]
struct Cand {
    text: String,
    whole: bool,
    lifted: bool,
    made: bool,
}

fn cands(text: &str) -> Vec<Cand> {
    text.split(' ')
        .filter(|t| !t.is_empty())
        .map(|t| Cand {
            text: t.trim_end_matches(['~', '^']).to_string(),
            whole: !t.contains('~'),
            lifted: t.contains('^'),
            made: false,
        })
        .collect()
}

fn made(text: &str) -> Cand {
    Cand { text: text.to_string(), whole: true, lifted: false, made: true }
}

fn placed(out: &mut String, tag: &str, list: &[Cand]) {
    for (i, c) in list.iter().enumerate() {
        out.push_str(&format!("{tag}\t{i}\t{}\t{}\n", c.text, u8::from(c.made)));
    }
}

fn list(out: &mut String, tag: &str, texts: &[String]) {
    for (i, t) in texts.iter().enumerate() {
        out.push_str(&format!("{tag}\t{i}\t{t}\n"));
    }
    out.push_str(&format!("N\t{}\n", texts.len()));
}

fn spelt(s: Option<Vec<(String, usize)>>) -> String {
    s.map_or("-".to_string(), |s| s.iter().map(|(y, end)| format!("{y}:{end}")).collect::<Vec<_>>().join(" "))
}

fn unescape(text: &str) -> String {
    text.replace("\\n", "\n")
}

// a phrase of several lines kept on one
fn esc(text: &str) -> String {
    text.replace('\n', "\\n")
}

fn scheme(name: &str) -> (&'static str, &'static ShuangpinScheme) {
    let s = ShuangpinScheme::named(name).unwrap_or_else(|| panic!("no 双拼 scheme {name}"));
    (["ZIRANMA", "MICROSOFT", "XIAOHE", "SHOUDAO", "LUAN17"].into_iter().find(|n| *n == name).expect("a name"), s)
}

// zhuyin's tone keys skipped, as pinyin on the zhuyin keys does
fn ways(c: u16) -> Option<Vec<String>> {
    if ZhuyinKeys::tone_of(c) > 0 { Some(Vec::new()) } else { None }
}

fn taken(s: &str) -> Vec<String> {
    vec![s.to_string()]
}

fn one(b: bool) -> u8 {
    u8::from(b)
}

/// `PhraseDump.calendar`'s text: `y-m-d h:m:s`.
pub fn now_of(date: &str, time: &str) -> super::Now {
    let d: Vec<i32> = date.split('-').map(|p| p.parse().expect("a date")).collect();
    let t: Vec<i32> = time.split(':').map(|p| p.parse().expect("a time")).collect();
    super::Now::new(d[0], d[1], d[2], t[0], t[1], t[2])
}

impl<'a> PhraseDump<'a> {
    pub fn new(data: &'a PhraseData, char_info: Option<&'a CharInfo<'a>>, pinyin: Option<&PinyinData>) -> Self {
        let refuse = Rc::new(Cell::new(false));
        let (r1, r2) = (refuse.clone(), refuse.clone());
        let book = PhraseBook::new(
            data.phrases.clone(),
            CustomPhrases::built_in(),
            Box::new(move |_| if r1.get() { Err(std::io::Error::other("refused")) } else { Ok(()) }),
        );
        let words = CommonWords::parse(&data.common_text, &|w| data.guess(w)).words;
        let common = CommonWordBook::new(
            words,
            Box::new(move |_| if r2.get() { Err(std::io::Error::other("refused")) } else { Ok(()) }),
        );
        PhraseDump {
            data,
            char_info,
            weights: pinyin.map(KeyedParts::weights),
            refuse,
            book,
            common,
            mode: "chaizi".to_string(),
            now: now_of("2026-12-02", "13:05:09"),
            letters: None,
            scheme: None,
            built_ins: true,
            parts: None,
            keyed: None,
        }
    }

    pub fn run(&mut self, script: &str, out: &mut String) {
        for line in kt_lines(script).into_iter().map(kt_trim).filter(|l| !l.is_empty()) {
            if let Some(directive) = line.strip_prefix('@') {
                out.push_str(line);
                out.push('\n');
                self.set(&directive.split(' ').collect::<Vec<_>>(), out);
                continue;
            }
            out.push('#');
            out.push_str(line);
            out.push('\n');
            let f: Vec<&str> = line.split('\t').collect();
            match self.mode.as_str() {
                "charinfo" => self.char_info(line, out),
                "chaizi" => list(out, "C", &self.data.chaizi.of(line)),
                "sp" => self.sp(line, out),
                "keyed" => self.keyed(line, out),
                "phrases" => self.phrase(&f, out),
                "common" => self.common(&f, out),
                _ => self.emoji(&f, out),
            }
        }
    }

    fn set(&mut self, args: &[&str], out: &mut String) {
        match args[0] {
            "mode" => self.mode(args, out),
            "now" => self.now = now_of(args[1], args[2]),
            "letters" => self.letters = (args[1] != "-").then(|| keyboard(args[1])),
            "spelling" => self.scheme = (args[1] != "-").then(|| scheme(args[1])),
            "refuse" => self.refuse.set(args[1] == "on"),
            "builtins" => self.built_ins = args[1] == "on",
            other => panic!("no setting @{other}"),
        }
    }

    fn mode(&mut self, args: &[&str], out: &mut String) {
        self.mode = args[1].to_string();
        let base = Base { chaizi: &self.data.chaizi };
        match args[1] {
            "sp" => self.parts = Some(Box::new(ShuangpinParts::new(scheme(args[2]).1, base))),
            "keyed" => {
                let weights = self.weights.as_ref();
                let weight = |c: &str| weights.map_or(0.0, |w| w.of(c));
                let sp = (args[3] != "-").then(|| scheme(args[3]).1);
                let k = KeyedParts::of(&self.data.chaizi, &keyboard(args[2]), sp, &weight);
                out.push_str(&format!("T\t{}\t{}\n", k.truncated, k.size()));
                self.keyed = Some(k);
            }
            "emoji" => {
                self.parts = match args.get(2).copied().unwrap_or("none") {
                    "none" => None,
                    "chaizi" => Some(Box::new(base)),
                    p => Some(Box::new(ShuangpinParts::new(scheme(p).1, base))),
                }
            }
            _ => {}
        }
    }

    fn char_info(&self, text: &str, out: &mut String) {
        let Some(info) = self.char_info else { return };
        for c in text.chars() {
            let cp = c as i32;
            let Some(e) = info.of(cp) else {
                out.push_str(&format!("E\t{c}\t-\n"));
                continue;
            };
            let parts = e.parts.map_or("-".to_string(), |p| p.join(" "));
            let order = e.order.map_or("-".to_string(), |o| {
                o.iter()
                    .map(|s| StrokeShape::ALL.iter().position(|a| a == s).expect("a stroke").to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            });
            let keys = info.order_keys(cp).map_or("-".to_string(), |k| String::from_utf16_lossy(&k));
            out.push_str(&format!("E\t{c}\t{}\t{}\t{parts}\t{order}\t{keys}\n", e.radical, e.strokes));
        }
    }

    fn sp(&self, letters: &str, out: &mut String) {
        let Some(p) = self.parts.as_deref() else { return };
        let found = p.of(letters);
        for (i, (t, hint)) in found.iter().enumerate() {
            out.push_str(&format!("C\t{i}\t{t}\t{hint}\n"));
        }
        out.push_str(&format!("N\t{}\n", found.len()));
        out.push_str(&format!("S\t{}\n", p.spelling(letters).map_or("-".to_string(), |s| s.join(" "))));
        let first = found.first().map_or("", |f| f.0.as_str());
        out.push_str(&format!("P\t{}\n", spelt(p.spelt(letters, first))));
    }

    fn keyed(&self, typed: &str, out: &mut String) {
        let Some(k) = &self.keyed else { return };
        let typed16: Vec<u16> = typed.encode_utf16().collect();
        let found = k.of_typed(&typed16);
        list(out, "C", &found);
        out.push_str(&format!("S\t{}\n", spelt(found.first().and_then(|t| k.spelling(&typed16, t)))));
        out.push_str(&format!("S\t{}\n", spelt(found.last().and_then(|t| k.spelling(&typed16, t)))));
    }

    fn built_ins(&self, word: &str) -> Vec<String> {
        let now = self.now;
        self.book.built_ins_of(word, || now).into_iter().map(|o| o.text).collect()
    }

    fn phrase(&mut self, f: &[&str], out: &mut String) {
        let arg = |i: usize| f.get(i).copied().unwrap_or("");
        let now = self.now;
        match f[0] {
            "O" => {
                let keys: Vec<String> = f[1].split(',').map(str::to_string).collect();
                for (i, o) in self.book.phrases().offered(&keys, &now).iter().enumerate() {
                    out.push_str(&format!("O\t{i}\t{}\t{}\t{}\n", o.index, esc(&o.text), esc(&o.phrase.to_string())));
                }
            }
            "L" => out.push_str(&format!("L\t{}\n", one(self.book.phrases().leads_to(arg(1))))),
            "K" => {
                let typed: Vec<u16> = f[1].encode_utf16().collect();
                let (_, keys) = self.book.typed(&typed, self.built_ins, self.letters.as_ref(), &ways, &taken);
                list(out, "K", &keys);
            }
            "P" => {
                let keys: Vec<String> = f[1].split(',').map(str::to_string).collect();
                let from: usize = f[2].parse().expect("a place");
                let list = self.book.phrases().place(
                    &keys,
                    || now,
                    cands(arg(3)),
                    |c: &Cand| c.text.as_str(),
                    |c| c.whole,
                    from,
                    made,
                );
                placed(out, "P", &list);
            }
            "A" => {
                for p in self.book.offered(true).all() {
                    out.push_str(&format!("A\t{}\n", esc(&p.to_string())));
                }
                for p in self.book.offered(false).all() {
                    out.push_str(&format!("U\t{}\n", esc(&p.to_string())));
                }
            }
            "F" => {
                for l in kt_lines(&CustomPhrases::format(&self.book.phrases().all())) {
                    if !l.is_empty() {
                        out.push_str(&format!("F\t{l}\n"));
                    }
                }
            }
            "pin" => self.book.pin(f[1], f[2]),
            "remove" => self.book.remove(f[1], f[2]),
            "B" => list(out, "B", &self.built_ins(f[1])),
            "X" => {
                let template = arg(1);
                out.push_str(&format!("X\t{}\n", TextVariables::expand(template, &now)));
                for p in TextVariables::problems(template) {
                    out.push_str(&format!("Q\t{}\t{}\n", p.written, one(p.dropped)));
                }
                out.push_str(&format!("Y\t{}\n", one(TextVariables::fills_in(template))));
            }
            _ => {
                for p in CustomPhrases::parse(&unescape(f[1])).all() {
                    out.push_str(&format!("R\t{}\n", esc(&p.to_string())));
                }
            }
        }
    }

    fn common(&mut self, f: &[&str], out: &mut String) {
        let scheme = self.scheme;
        let spell = move |s: i32| match scheme {
            None => Some(syllables().spelling(s).to_string()),
            Some((_, sp)) => sp.encode(s),
        };
        match f[0] {
            "T" => {
                let spelling = scheme.map_or(Spelling::FullPinyin, |(n, _)| Spelling::Scheme(n.to_string()));
                let typed: Vec<u16> = f[1].encode_utf16().collect();
                let found = self.common.typed(&typed, &spelling, &spell, self.letters.as_ref(), &ways, &taken, true);
                for (i, x) in found.iter().enumerate() {
                    out.push_str(&format!("T\t{i}\t{}\t{}\t{}\n", x.text, x.word, x.words.join(" ")));
                }
            }
            "R" => {
                let words: Vec<String> = f[1].split(' ').map(str::to_string).collect();
                self.common.remove(&words, f[2]);
            }
            "Y" => {
                let full = scheme.is_none() && self.letters.is_none();
                let also = |s: &str| if full { CommonWords::full_pinyin_also(s) } else { None };
                for w in self.common.words().words.iter().filter(|w| w.text == f[1]) {
                    for (kind, key) in CommonWords::keys(w, &spell, full, &also) {
                        out.push_str(&format!("Y\t{}\t{key}\n", kind as usize));
                    }
                }
            }
            "F" => format_words(&self.common.words(), out),
            _ => self.read(&unescape(f.get(1).copied().unwrap_or("")), out),
        }
    }

    fn read(&self, text: &str, out: &mut String) {
        let read = CommonWords::parse(text, &|w| self.data.guess(w));
        for s in &read.skipped {
            out.push_str(&format!("K\t{}\t{}\t{}\n", s.line, s.problem as usize, s.text));
        }
        format_words(&read.words, out);
        let texts = |w: &[super::Word]| w.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
        let merged = CommonWords::merged(&CommonWords::default(), &self.common.words(), &read.words);
        out.push_str(&format!("M\t{}\n", texts(&merged.words)));
        let imported = self.common.words().importing(&read.words);
        out.push_str(&format!(
            "I\t{}\t{}\t{}\t{}\n",
            imported.added,
            imported.updated,
            texts(&imported.full),
            texts(&imported.words.words)
        ));
    }

    fn emoji(&self, f: &[&str], out: &mut String) {
        let arg = |i: usize| f.get(i).copied().unwrap_or("");
        let data = self.data;
        let emoji = |w: &str| data.emoji.of(w);
        let phrases = |w: &str| self.built_ins(w);
        let symbols = |_: &str| Vec::new();
        match f[0] {
            "S" => list(out, "S", &data.emoji.search(arg(1), EmojiData::SEARCH_LIMIT)),
            "E" => list(out, "E", &data.emoji.of(f[1])),
            "P" => {
                let read = cands(arg(1));
                let (list, added) = EmojiCandidates::placed(
                    &read,
                    &read,
                    &emoji,
                    |c: &Cand| c.text.as_str(),
                    |c| c.whole,
                    &phrases,
                    &symbols,
                    |c| c.lifted,
                    made,
                );
                placed(out, "P", &list);
                out.push_str(&format!("D\t{}\n", added.join(" ")));
            }
            _ => {
                let read = cands(arg(2));
                let p = AsideCandidates::place(
                    &read,
                    f[1],
                    &emoji,
                    &symbols,
                    self.parts.as_deref(),
                    |c: &Cand| c.text.as_str(),
                    |c| c.whole,
                    made,
                    &phrases,
                    None,
                    |c| c.lifted,
                );
                placed(out, "A", &p.candidates);
                for (t, hint) in &p.aside {
                    out.push_str(&format!("H\t{t}\t{hint}\n"));
                }
            }
        }
    }
}

fn format_words(words: &CommonWords, out: &mut String) {
    if words.newer {
        out.push_str("W\tnewer\n");
        return;
    }
    for l in kt_lines(&words.format()) {
        if !l.is_empty() {
            out.push_str(&format!("W\t{l}\n"));
        }
    }
}
