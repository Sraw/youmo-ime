// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A table's candidates as lines, the format ime-eval's `table-dump` writes for the Kotlin table session: the two
//! engines' outputs compare byte for byte (`parity/table/`, specs/rust-engine.md).
//!
//! A line is a code typed afresh: `#code`, then `C <i> <text> <hint>` per candidate up to the limit (with a word
//! model, the text's log10 weight after the words before as float bits too), then `N <count> <more>`; `!` for a
//! code the session would not take as typed (a key that is no code key, or a first key leading nowhere). A line
//! with a tab and a touch per key (`Touch` text, `-` for none, space-separated) is typed with slips read: `=` the
//! code as read and whether a key was read as another. A line starting with `@` sets what follows, and is echoed:
//! `@preset` a `TableOptions` preset's name or `DEFAULT`; `@opt name=value` one option (`autoSelect`,
//! `sortByCodeLength`, `orderByUse`, `hint` `on`/`off`; `autoSelectLength`, `noMatchAutoSelectLength`,
//! `noSortInputLength` a number; `matchingKey`, `pinyinKey` a key or `-`; `endKeys`, `selectionKeys` keys or `-`);
//! `@language on|off` the word model for 调频 and slips; `@before` the text before, or `-`; `@shared` and
//! `@merged` comma-separated texts the user's lexicon shares (`*` first: the user's own; `!`: blocked) and the
//! merged dictionaries' longer-code words, or `-`; `@hidden code:text,...` blocked under a code and `@held
//! text,...`, read with a word model only, or `-`; `@slips -` (`TableSlips.SLIPS`) or `<floor>,<toppingFloor>`;
//! `@limit` the candidates written per code. Candidates are ranked as the session ranks with autoSelect off (a
//! lone code shows, not commits); slips read as with the preset's, 顶字 committing the first candidate.

use crate::lattice::{TextWords, WordScorer, previous};
use crate::pinyin::{SlipCost, Touch};
use crate::table::{
    CodedWords, SLIPS, SlipCosts, SlipHooks, TableDictionary, TableLookup, TableOptions, TableSlips, UserState,
    Weighing, code_point_count,
};
use std::fmt::Write;

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text(s: &[u16]) -> String {
    String::from_utf16_lossy(s)
}

/// The dumps' stand-in for a user's lexicon (`SharedWords`), the same as ime-eval's `TableDump.Shared`: [CodedWords]
/// of the shared texts, the merged texts under their codes in the script's order.
struct Shared {
    coded: CodedWords,
    mine: Vec<Vec<u16>>,
    blocked: Vec<Vec<u16>>,
    merged: Vec<(Vec<u16>, Vec<u16>)>,
    // with a word model only, as the Kotlin side has them through TableLanguage
    hidden: Vec<(Vec<u16>, Vec<u16>)>,
    held: Vec<Vec<u16>>,
}

impl Shared {
    fn new(table: &TableDictionary, c: &Config, language: bool) -> Self {
        let (shared, merged) = (&c.shared, &c.merged);
        let mut texts = Vec::new();
        let (mut mine, mut blocked) = (Vec::new(), Vec::new());
        for s in shared {
            let (t, list) = match s.strip_prefix('*') {
                Some(t) => (t, Some(&mut mine)),
                None => match s.strip_prefix('!') {
                    Some(t) => (t, Some(&mut blocked)),
                    None => (s.as_str(), None),
                },
            };
            let t = utf16(t);
            if let Some(list) = list {
                list.push(t.clone());
            }
            texts.push(t);
        }
        let coded = CodedWords::new(table, texts.iter().map(Vec::as_slice));
        let mut coded_merged: Vec<(Vec<u16>, Vec<u16>)> = Vec::new();
        for m in merged {
            let t = utf16(m);
            if code_point_count(&t) < 2 {
                continue;
            }
            if let Some(code) = table.encode(&t).filter(|c| !table.contains(c, &t))
                && !coded_merged.iter().any(|(c, x)| *c == code && *x == t)
            {
                coded_merged.push((code, t));
            }
        }
        let hidden = c.hidden.iter().filter(|_| language).map(|h| {
            let (code, text) = h.split_once(':').unwrap_or((h, h));
            (utf16(code), utf16(text))
        });
        let held = c.held.iter().filter(|_| language).map(|h| utf16(h)).collect();
        Shared { coded, mine, blocked, merged: coded_merged, hidden: hidden.collect(), held }
    }
}

impl UserState for Shared {
    fn hidden(&self, code: &[u16], text: &[u16]) -> bool {
        self.hidden.iter().any(|(c, t)| c == code && t == text) || self.held.iter().any(|t| t == text)
    }

    fn words(&self, prefix: &[u16]) -> Vec<(Vec<u16>, Vec<u16>)> {
        self.coded.words(prefix)
    }

    fn mine(&self, code: &[u16]) -> Vec<(Vec<u16>, Vec<u16>)> {
        self.coded.words(code).into_iter().filter(|(c, t)| c == code && self.mine.contains(t)).collect()
    }

    fn longer<'s>(&'s self, prefix: &[u16], by_length: bool) -> Box<dyn Iterator<Item = (Vec<u16>, Vec<u16>)> + 's> {
        let mut list: Vec<(Vec<u16>, Vec<u16>)> =
            self.merged.iter().filter(|(c, _)| c.len() > prefix.len() && c.starts_with(prefix)).cloned().collect();
        if by_length {
            list.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| a.0.cmp(&b.0)));
        } else {
            list.sort_by(|a, b| a.0.cmp(&b.0));
        }
        Box::new(list.into_iter())
    }

    fn shared_leads_anywhere(&self, prefix: &[u16]) -> bool {
        self.coded.leads_anywhere(prefix)
            || (!prefix.is_empty() && self.merged.iter().any(|(c, _)| c.starts_with(prefix)))
    }

    fn shared_blocked(&self, text: &[u16]) -> bool {
        self.blocked.iter().any(|b| b == text)
    }
}

struct Config {
    options: TableOptions,
    language: bool,
    before: Vec<u16>,
    shared: Vec<String>,
    merged: Vec<String>,
    hidden: Vec<String>,
    held: Vec<String>,
    slips: SlipCosts,
    limit: usize,
}

impl Config {
    fn set(&mut self, directive: &str) {
        let (name, arg) = directive.split_once(' ').unwrap_or((directive, ""));
        let list = |a: &str| -> Vec<String> {
            if a == "-" || a.is_empty() { Vec::new() } else { a.split(',').map(String::from).collect() }
        };
        match name {
            "preset" => self.options = TableOptions::preset(arg).expect("a preset"),
            "opt" => set_option(&mut self.options, arg),
            "language" => self.language = arg == "on",
            "before" => self.before = if arg == "-" { Vec::new() } else { utf16(arg) },
            "shared" => self.shared = list(arg),
            "merged" => self.merged = list(arg),
            "hidden" => self.hidden = list(arg),
            "held" => self.held = list(arg),
            "slips" => {
                self.slips = match arg.split_once(',') {
                    None => SLIPS,
                    Some((f, t)) => SlipCosts {
                        cost: SlipCost { floor: f.parse().expect("a floor"), ..SLIPS.cost },
                        topping_floor: t.parse().expect("a floor"),
                    },
                }
            }
            "limit" => self.limit = arg.parse().expect("a limit"),
            _ => panic!("no setting @{name}"),
        }
    }
}

fn set_option(o: &mut TableOptions, arg: &str) {
    let (name, value) = arg.split_once('=').expect("name=value");
    let on = value == "on";
    let key = || if value == "-" { None } else { Some(utf16(value)[0]) };
    let keys = || if value == "-" { Vec::new() } else { utf16(value) };
    let int = || value.parse::<i32>().expect("a number");
    match name {
        "autoSelect" => o.auto_select = on,
        "sortByCodeLength" => o.sort_by_code_length = on,
        "orderByUse" => o.order_by_use = on,
        "hint" => o.hint = on,
        "autoSelectLength" => o.auto_select_length = int(),
        "noMatchAutoSelectLength" => o.no_match_auto_select_length = int(),
        "noSortInputLength" => o.no_sort_input_length = int(),
        "matchingKey" => o.matching_key = key(),
        "pinyinKey" => o.pinyin_key = key(),
        "endKeys" => o.end_keys = keys(),
        "selectionKeys" => o.selection_keys = keys(),
        _ => panic!("no option {name}"),
    }
}

/// ime-eval's `TableDump.run`: the script's codes looked up in [table] as its settings say; [words] the model
/// `@language on` weighs by.
pub fn run<S: WordScorer>(table: &TableDictionary, words: Option<&TextWords<S>>, script: &[&str], out: &mut String) {
    let mut c = Config {
        options: TableOptions::default(),
        language: false,
        before: Vec::new(),
        shared: Vec::new(),
        merged: Vec::new(),
        hidden: Vec::new(),
        held: Vec::new(),
        slips: SLIPS,
        limit: 20,
    };
    let mut shared = Shared::new(table, &c, false);
    for line in script.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        if let Some(directive) = line.strip_prefix('@') {
            c.set(directive);
            shared = Shared::new(table, &c, c.language && words.is_some());
            let _ = writeln!(out, "{line}");
            continue;
        }
        let _ = writeln!(out, "#{line}");
        let words = words.filter(|_| c.language);
        match line.split_once('\t') {
            None => candidates(table, &c, &shared, words, &utf16(line), out),
            Some((code, touches)) => slips(table, &c, &shared, words, &utf16(code), touches, out),
        }
    }
}

// the session's options for showing a code: nothing commits itself, nothing picks
fn shown_options(o: &TableOptions) -> TableOptions {
    TableOptions { auto_select: false, top_on_next: false, selection_keys: Vec::new(), ..o.clone() }
}

fn candidates<S: WordScorer>(
    table: &TableDictionary,
    c: &Config,
    user: &Shared,
    words: Option<&TextWords<S>>,
    code: &[u16],
    out: &mut String,
) {
    let lookup = TableLookup::new(table, shown_options(&c.options));
    if !code.iter().all(|&k| lookup.is_code(k)) || !lookup.leads_anywhere(&code[..1], user) {
        let _ = writeln!(out, "!");
        return;
    }
    let context = words.map(|w| previous(&w.last_two(&c.before)));
    let log_prob = |t: &[u16]| match (words, context) {
        (Some(w), Some((p2, p))) => w.log_prob(t, p2, p),
        _ => 0.0,
    };
    let weighing = Weighing { log_prob: &log_prob, pick: None };
    let mut ranking = lookup.rank(code, user, words.map(|_| &weighing));
    let shown = ranking.page(0, c.limit + 1);
    for (i, item) in shown.iter().take(c.limit).enumerate() {
        let hint = if c.options.hint { text(&lookup.hint(item, code)) } else { String::new() };
        let _ = write!(out, "C\t{i}\t{}\t{hint}", text(&item.text));
        if words.is_some() {
            let _ = write!(out, "\t{:08x}", log_prob(&item.text).to_bits());
        }
        out.push('\n');
    }
    let _ = writeln!(out, "N\t{}\t{}", shown.len().min(c.limit), u8::from(shown.len() > c.limit));
}

fn slips<S: WordScorer>(
    table: &TableDictionary,
    c: &Config,
    user: &Shared,
    words: Option<&TextWords<S>>,
    code: &[u16],
    touches: &str,
    out: &mut String,
) {
    let o = &c.options;
    let lookup = TableLookup::new(table, o.clone());
    let shown = TableLookup::new(table, shown_options(o));
    let touches: Vec<Option<Touch>> = touches.split(' ').map(Touch::parse).collect();
    let context = words.map(|w| previous(&w.last_two(&c.before)));
    let weigh = |t: &[u16]| match (words, context) {
        (Some(w), Some((p2, p))) => w.log_prob(t, p2, p),
        _ => 0.0,
    };
    let weighing = Weighing { log_prob: &weigh, pick: None };
    let score = |t: &[u16]| words.map_or(0.0, |w| w.log_prob_after(t, &[]));
    let mut reader = TableSlips::new(c.slips, o.clone());
    let mut input: Vec<u16> = Vec::new();
    for (k, &key) in code.iter().enumerate() {
        let touch = touches.get(k).and_then(Option::as_ref);
        let at_end = !input.is_empty()
            && !lookup.wild(&input)
            && input.len() < table.max_length
            && !o.end_keys.contains(input.last().unwrap());
        let read = match touch {
            Some(t) if at_end => {
                let typed = input.clone();
                let topped = || -> Option<Vec<u16>> {
                    if !o.auto_select || !TableOptions::reaches(o.no_match_auto_select_length, typed.len()) {
                        return None;
                    }
                    shown.rank(&typed, user, words.map(|_| &weighing)).get(0).map(|i| i.text.clone())
                };
                let is_code = |k: u16| lookup.is_code(k);
                let leads = |p: &[u16]| lookup.leads_anywhere(p, user);
                let hooks = SlipHooks {
                    is_code: &is_code,
                    leads_anywhere: &leads,
                    topped: &topped,
                    score: words.map(|_| &score as &dyn Fn(&[u16]) -> f32),
                };
                reader.read(table, key, t, &input, &hooks)
            }
            _ => key,
        };
        input.push(read);
    }
    let _ = writeln!(out, "=\t{}\t{}", text(&input), u8::from(reader.marks()));
}
