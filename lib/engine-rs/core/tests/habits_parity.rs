// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The habits sessions read and learn by (`parity/habits`, recorded by ime-eval's HabitsParityTest), held to the
//! Rust ones: sessions of acts through a `LogHabits` over an in-memory log (rows from `commit_rows` and `keyed_rows`,
//! `habit_ranker` asked) with every query after each act; `LastWord` over made-up texts; `Simplifier` over the app's
//! OpenCC tables.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use youmo_engine::learn::clock::{self, LearnClock};
use youmo_engine::learn::habit_ranker::{self, Item, Ranked};
use youmo_engine::learn::habits::rank_view;
use youmo_engine::learn::record::kinds;
use youmo_engine::learn::simplifier::in_gb2312;
use youmo_engine::learn::spelled_form::SpelledForm;
use youmo_engine::learn::{
    Code, Commit, Habits, LastWord, LearnLog, LearnRecord, LogHabits, LogOptions, Row, Simplifier, Take, Word, Words,
    commit_rows, keyed_rows,
};
use youmo_engine::store::crc32;
use youmo_engine::text::{Text, code_points, is_digit, is_letter_or_digit, is_whitespace};

const SESSIONS: usize = 3;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/habits").join(name)
}

fn asset(name: &str) -> Vec<u8> {
    std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../app/src/main/assets/learn").join(name))
        .unwrap()
}

fn lines(name: &str) -> Vec<String> {
    std::fs::read_to_string(parity(name)).unwrap().lines().filter(|l| !l.is_empty()).map(String::from).collect()
}

fn same(name: &str, expected: &str, actual: &str) {
    let (e, a): (Vec<&str>, Vec<&str>) = (expected.lines().collect(), actual.lines().collect());
    if let Some(at) = (0..e.len().max(a.len())).find(|&i| e.get(i) != a.get(i)) {
        panic!("{name} line {}:\nkotlin {:?}\nrust   {:?}", at + 1, e.get(at), a.get(at));
    }
}

/// HabitsParityTest's `esc`.
fn esc(s: &[u16]) -> String {
    if s.is_empty() {
        return "~".into();
    }
    let mut out = String::new();
    for &c in s {
        let special = "\\~|,/=".encode_utf16().any(|x| x == c)
            || c <= 0x20
            || (0x7F..=0xA0).contains(&c)
            || (0xD800..0xE000).contains(&c)
            || is_whitespace(c);
        if special {
            write!(out, "\\u{c:04x}").unwrap();
        } else {
            out.push(char::from_u32(c as u32).unwrap());
        }
    }
    out
}

fn unesc(s: &str) -> Text {
    if s == "~" {
        return Text::new();
    }
    let mut out = Text::new();
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        if c == '\\' {
            out.push(u16::from_str_radix(&s[i + 2..i + 6], 16).unwrap());
            for _ in 0..5 {
                chars.next();
            }
        } else {
            let mut buf = [0u16; 2];
            out.extend_from_slice(c.encode_utf16(&mut buf));
        }
    }
    out
}

fn string(t: &[u16]) -> String {
    String::from_utf16(t).unwrap()
}

fn bit(b: bool) -> &'static str {
    if b { "1" } else { "0" }
}

fn words(w: &Words) -> String {
    format!("{}/{}", esc(&w.text), esc(&w.reading))
}

fn origin(words: &Words) -> i32 {
    match words.text.iter().map(|&c| c as i32).sum::<i32>() % 7 {
        0 => Row::ADDED,
        1 => Row::NONE,
        2 => Row::IMPORTED,
        _ => Row::DICTIONARY,
    }
}

struct Clock {
    at: AtomicI64,
    zone: AtomicI32,
}

impl LearnClock for Clock {
    fn now(&self) -> i64 {
        self.at.load(Ordering::SeqCst)
    }

    fn offset(&self, _: i64) -> i32 {
        self.zone.load(Ordering::SeqCst)
    }
}

struct Runner {
    clock: Arc<Clock>,
    log: Arc<Mutex<LearnLog>>,
    errors: Arc<AtomicUsize>,
    habits: LogHabits,
    out: String,
    codes: Vec<(Code, Vec<Words>)>,
    words: Vec<Words>,
    prevs: Vec<Text>,
    froms: Vec<(Text, u16)>,
    kinds: Vec<Text>,
    bars: Vec<(Text, Text)>,
    commits: Vec<Commit>,
    step: usize,
}

impl Runner {
    fn new() -> Runner {
        let clock = Arc::new(Clock { at: AtomicI64::new(1_765_000_000_000), zone: AtomicI32::new(8 * 3_600_000) });
        let log = Arc::new(Mutex::new(LearnLog::new(None, clock.clone(), LogOptions::default())));
        log.lock().unwrap().open();
        let errors = Arc::new(AtomicUsize::new(0));
        let e = errors.clone();
        let habits = LogHabits::new(
            log.clone(),
            Arc::new(move |_| {
                e.fetch_add(1, Ordering::SeqCst);
            }),
        );
        Runner {
            clock,
            log,
            errors,
            habits,
            out: String::new(),
            codes: Vec::new(),
            words: Vec::new(),
            prevs: Vec::new(),
            froms: Vec::new(),
            kinds: Vec::new(),
            bars: Vec::new(),
            commits: Vec::new(),
            step: 0,
        }
    }

    fn run(mut self, script: &[String]) -> String {
        for line in script {
            let parts: Vec<Text> = line.split(' ').map(unesc).collect();
            match line.split(' ').next().unwrap() {
                "prevs" => self.prevs.extend(parts[1..].iter().cloned()),
                "code" => {
                    let candidates: Vec<Words> =
                        parts[3..].chunks(2).map(|p| Words::of(p[0].clone(), p[1].clone())).collect();
                    for w in &candidates {
                        if !self.words.contains(w) {
                            self.words.push(w.clone());
                        }
                    }
                    self.codes.push((Code::new(parts[1].clone(), parts[2].clone()), candidates));
                }
                "from" => self.froms.push((parts[1].clone(), parts[2][0])),
                "kind" => self.kinds.push(parts[1].clone()),
                "bar" => self.bars.push((parts[1].clone(), parts[2].clone())),
                _ => self.act(line),
            }
        }
        self.out
    }

    fn act(&mut self, line: &str) {
        let subs: Vec<Vec<Text>> = line.split(" | ").map(|s| s.split(' ').map(unesc).collect()).collect();
        let head = &subs[0];
        let name = string(&head[0]);
        let arg = |i: usize| string(&head[i]);
        let result = match name.as_str() {
            "clock" => {
                self.clock.at.fetch_add(arg(1).parse().unwrap(), Ordering::SeqCst);
                self.calendar()
            }
            "zone" => {
                self.clock.zone.store(arg(1).parse().unwrap(), Ordering::SeqCst);
                self.calendar()
            }
            "commit" => self.commit(head, &subs[1..]),
            "keyed" => self.keyed(head, &subs[1..]),
            "pin" => {
                let code = self.codes[arg(1).parse::<usize>().unwrap()].0.clone();
                self.habits.pin(&code, &head[2], &head[3], arg(4) == "true");
                "-".into()
            }
            "forget" => {
                self.habits.forget(&head[1]);
                "-".into()
            }
            "forget_phrase" => {
                self.habits.forget_phrase(&head[1]);
                "-".into()
            }
            "block" => {
                let code = self.codes[arg(1).parse::<usize>().unwrap()].0.clone();
                self.habits.block_under(&code, &head[2], arg(3) == "true");
                "-".into()
            }
            "reset" => {
                self.habits.reset_table_order(&head[1]);
                "-".into()
            }
            "forget_under" => {
                let code = self.codes[arg(1).parse::<usize>().unwrap()].0.clone();
                self.habits.forget_under(&code, &head[2]);
                "-".into()
            }
            "undo" => {
                let n: usize = arg(1).parse().unwrap();
                match self.commits.len().checked_sub(n) {
                    Some(i) => self.habits.undo(&self.commits[i]).to_string(),
                    None => "-".into(),
                }
            }
            "imports" => self.imports(head),
            "fail" => {
                self.habits.failed("a test");
                "-".into()
            }
            "rank" => self.rank(head, &subs[1..]),
            other => panic!("no act {other}"),
        };
        writeln!(self.out, "{}\t{name}\t{result}", self.step).unwrap();
        self.queries();
        self.step += 1;
    }

    fn calendar(&self) -> String {
        let c = clock::calendar(&*self.clock);
        format!("{},{},{},{},{},{},{}", c.year, c.month - 1, c.day_of_month, c.weekday + 1, c.hour, c.minute, c.second)
    }

    fn commit(&mut self, head: &[Text], subs: &[Vec<Text>]) -> String {
        let (prev, input, kind, continued) = (&head[1], &head[2], &head[3], &head[4]);
        let takes: Vec<Take> = subs
            .iter()
            .filter(|s| s[0] == "take".encode_utf16().collect::<Text>())
            .map(|s| Take { layout: s[1].clone(), digits: s[2].clone(), syllable: s[3].clone() })
            .collect();
        let mut picks: Vec<commit_rows::Pick> = Vec::new();
        for s in subs {
            match string(&s[0]).as_str() {
                "pick" => {
                    let ws: Vec<&[Text]> = s[5..].chunks(3).collect();
                    picks.push(commit_rows::Pick {
                        from: string(&s[1]).parse().unwrap(),
                        words: ws.iter().map(|w| Word::new(w[0].clone(), w[1].clone())).collect(),
                        ends: ws.iter().map(|w| string(&w[2]).parse().unwrap()).collect(),
                        how: s[2][0],
                        reference: s[3].clone(),
                        shown: None,
                        own: string(&s[4]) == "true",
                        slips: Default::default(),
                    });
                }
                "shown" => {
                    let cuts: Vec<&[Text]> = s[2..].chunks(2).collect();
                    picks.last_mut().unwrap().shown = Some(commit_rows::Shown {
                        from: string(&s[1]).parse().unwrap(),
                        texts: cuts.iter().map(|c| c[0].clone()).collect(),
                        ends: cuts.iter().map(|c| string(&c[1]).parse().unwrap()).collect(),
                    });
                }
                _ => {}
            }
        }
        let code = |from: usize, to: usize, _: &[Word]| Code::new(kind.clone(), input[from..to].to_vec());
        let rows = commit_rows::build(prev, &picks, &code, &origin);
        rows.iter().for_each(|r| self.row(r));
        let commit = if continued.is_empty() {
            self.habits.record(rows, &takes)
        } else {
            self.habits.record_continued(rows, continued)
        };
        let seq = commit.as_ref().map(|c| c.seq);
        self.commits.extend(commit);
        seq.map_or("-".into(), |s| s.to_string())
    }

    fn keyed(&mut self, head: &[Text], subs: &[Vec<Text>]) -> String {
        let picks: Vec<keyed_rows::Pick> = subs
            .iter()
            .filter(|s| string(&s[0]) == "pick")
            .map(|s| keyed_rows::Pick {
                keys: s[1].clone(),
                text: s[2].clone(),
                how: s[3][0],
                shown: s[4].clone(),
                own: string(&s[5]) == "true",
            })
            .collect();
        let whole: Vec<Word> = subs
            .iter()
            .filter(|s| string(&s[0]) == "whole")
            .flat_map(|s| s[1..].chunks(2).map(|p| Word::new(p[0].clone(), p[1].clone())).collect::<Vec<_>>())
            .collect();
        let rows = keyed_rows::of(&head[1], &picks, &whole, &head[2], string(&head[3]).parse().unwrap());
        rows.iter().for_each(|r| self.row(r));
        let commit = self.habits.record(rows, &[]);
        let seq = commit.as_ref().map(|c| c.seq);
        self.commits.extend(commit);
        seq.map_or("-".into(), |s| s.to_string())
    }

    fn imports(&mut self, head: &[Text]) -> String {
        let id: i32 = string(&head[1]).parse().unwrap();
        let ws: Vec<&[Text]> = head[2..].chunks(2).collect();
        let mut records = vec![LearnRecord::ImportBatch {
            id,
            file: format!("list-{id}.txt").encode_utf16().collect(),
            local_day: 20_000,
            count: ws.len() as i32,
        }];
        for (i, w) in ws.iter().enumerate() {
            records.push(LearnRecord::Imported {
                batch: id,
                order: i as i32,
                text: w[0].clone(),
                reading: w[1].clone(),
            });
        }
        self.log.lock().unwrap().imports(records);
        "-".into()
    }

    fn rank(&mut self, head: &[Text], subs: &[Vec<Text>]) -> String {
        let code = self.codes[string(&head[1]).parse::<usize>().unwrap()].0.clone();
        let flags: Vec<bool> = head[3..8].iter().map(|f| string(f) == "true").collect();
        let items: Vec<Item<usize>> = subs
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let f: Vec<bool> = s[2].iter().map(|&c| c == b'1' as u16).collect();
                Item {
                    single: f[0],
                    letters: f[1],
                    imported: f[2],
                    injected: f[3],
                    exact: f[4],
                    alone: f[5],
                    ..Item::new(i, Words::of(s[0].clone(), s[1].clone()))
                }
            })
            .collect();
        let view = rank_view(&self.habits, flags[2], flags[3], flags[4]);
        let ranked = habit_ranker::rank(&items, &code, &head[2], &view, flags[0], flags[1]);
        let rest = habit_ranker::rest(&items, &code, &view);
        let shown = |r: &Ranked<'_, usize>| {
            format!("{}/{}:{}:{}:{}", r.value(), esc(&r.item.words.text), r.tier.name(), r.uses, bit(r.original))
        };
        let line = |rs: &[Ranked<'_, usize>]| rs.iter().map(shown).collect::<Vec<_>>().join(" ");
        writeln!(self.out, "ranked\t{}", line(&ranked)).unwrap();
        writeln!(self.out, "rest\t{}", line(&rest)).unwrap();
        "-".into()
    }

    fn row(&mut self, r: &Row) {
        let ws: Vec<String> = r.words.list.iter().map(|w| format!("{}/{}", esc(&w.text), esc(&w.reading))).collect();
        writeln!(
            self.out,
            "row\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            r.flags,
            esc(&r.code.kind),
            esc(&r.code.keys),
            esc(&r.prev),
            ws.join(" "),
            char::from_u32(r.how as u32).unwrap(),
            r.origin,
            esc(&r.shown)
        )
        .unwrap();
    }

    fn queries(&mut self) {
        let h = &self.habits;
        writeln!(self.out, "state\t{}\t{}\t{}", h.learns(), h.today(), self.errors.load(Ordering::SeqCst)).unwrap();
        let all = &self.words;
        let step = self.step;
        for j in 0..2 {
            let c = (step * 7 + j * 11) % self.codes.len();
            let (code, own) = &self.codes[c];
            let mut ws = own.clone();
            ws.extend((0..3).map(|it| all[(step * 5 + it * 13 + j) % all.len()].clone()));
            let line = self.code_line(c, code, &ws);
            self.out.push_str(&line);
        }
        let h = &self.habits;
        let mut texts: Vec<Text> = Vec::new();
        for t in (0..6).map(|it| all[(step * 3 + it * 7) % all.len()].text.clone()).chain(self.prevs.iter().cloned()) {
            if !texts.contains(&t) {
                texts.push(t);
            }
        }
        let join = |f: &dyn Fn(&Text) -> String| texts.iter().map(f).collect::<Vec<_>>().join(",");
        writeln!(self.out, "mineOrder\t{}", join(&|t| h.mine_order(t).to_string())).unwrap();
        writeln!(self.out, "knows\t{}", join(&|t| bit(h.knows(t)).into())).unwrap();
        writeln!(self.out, "isWord\t{}", join(&|t| bit(h.is_word(t)).into())).unwrap();
        writeln!(self.out, "importOrder\t{}", join(&|t| h.import_order(t).to_string())).unwrap();
        writeln!(self.out, "pending\t{}", join(&|t| h.pending_reading(t).map_or("-".into(), |r| esc(&r)))).unwrap();
        for j in 0..2 {
            let (kind, first) = &self.froms[(step * 3 + j * 5) % self.froms.len()];
            let list: Vec<String> = h
                .spelled_from(kind, *first)
                .iter()
                .map(|w| {
                    format!(
                        "{}={}/{}/{}",
                        words(&w.words),
                        w.spelled.full_uses,
                        w.spelled.initials_corrections,
                        w.letters
                    )
                })
                .collect();
            writeln!(self.out, "from\t{}\t{}\t{}", esc(kind), esc(&[*first]), list.join(" ")).unwrap();
        }
        for (layout, digits) in &self.bars {
            let mut bar: Vec<(Text, i32)> = h.bar(layout, digits).into_iter().collect();
            bar.sort();
            let bar: Vec<String> = bar.iter().map(|(s, n)| format!("{}={n}", esc(s))).collect();
            writeln!(self.out, "bar\t{}\t{}", esc(digits), bar.join(" ")).unwrap();
        }
        let kind = &self.kinds[step % self.kinds.len()];
        let kept: Vec<String> = h
            .kept(kind)
            .iter()
            .map(|k| {
                format!("{}/{}/{}", esc(&k.code.keys), k.prev.as_ref().map_or("-".into(), |p| esc(p)), words(&k.words))
            })
            .collect();
        writeln!(self.out, "kept\t{}\t{}", esc(kind), kept.join(" ")).unwrap();
    }

    fn code_line(&self, c: usize, code: &Code, ws: &[Words]) -> String {
        let h = &self.habits;
        let join = |f: &dyn Fn(&Words) -> String| ws.iter().map(f).collect::<Vec<_>>().join(",");
        let first: Vec<String> =
            self.prevs.iter().map(|p| h.first(code, p).map_or("-".into(), |w| words(&w))).collect();
        let mut blocked: Vec<Text> = h.blocked_under(code).into_iter().collect();
        blocked.sort();
        let keyboard = kinds::keyboard(&code.kind);
        format!(
            "c{c}\tu={} k={} f={} n={} s={} sp={} first={} pin={} used={} blocked={}\n",
            join(&|w| h.uses(code, w).to_string()),
            join(&|w| h.corrections(code, w).to_string()),
            join(&|w| h.first_use(code, w).to_string()),
            join(&|w| bit(h.knows_under(code, &w.text)).into()),
            join(&|w| {
                let s = h.spelled(&code.kind, w);
                format!("{}/{}", s.full_uses, s.initials_corrections)
            }),
            join(&|w| bit(SpelledForm::spells(&keyboard, &code.keys, &w.reading)).into()),
            first.join(","),
            h.pinned(code).map_or("-".into(), |w| words(&w)),
            h.used(code).iter().map(words).collect::<Vec<_>>().join(","),
            blocked.iter().map(|b| esc(b)).collect::<Vec<_>>().join(","),
        )
    }
}

#[test]
fn habits_sessions_as_kotlin() {
    for n in 0..SESSIONS {
        let expected = std::fs::read_to_string(parity(&format!("session-{n}.tsv"))).unwrap();
        same(&format!("session-{n}"), &expected, &Runner::new().run(&lines(&format!("session-{n}.txt"))));
    }
}

fn crc_of(test: impl Fn(u32) -> bool, to: u32) -> String {
    let mut bits = vec![0u8; to as usize / 8];
    for c in 0..to {
        if test(c) {
            bits[c as usize / 8] |= 1 << (c % 8);
        }
    }
    format!("{:08x}", crc32(&bits))
}

// the test's greedy split: the longest of [dict] at each place, else one character
fn split(dict: &[Text], run: &[u16]) -> Vec<usize> {
    let mut ends = vec![0];
    let mut at = 0;
    while at < run.len() {
        let word = dict.iter().filter(|w| run[at..].starts_with(w)).max_by_key(|w| w.len());
        at += word.map_or_else(|| if code_points(&run[at..]).next().unwrap() >= 0x10000 { 2 } else { 1 }, |w| w.len());
        ends.push(at);
    }
    ends
}

#[test]
fn last_words_as_kotlin() {
    let simplifier = Simplifier::read(&asset("TSCharacters.txt"), &asset("STCharacters.txt"));
    let mut out = String::new();
    let spaces: Vec<String> = (0..=0xFFFFu32).filter(|&c| is_whitespace(c as u16)).map(|c| format!("{c:x}")).collect();
    writeln!(out, "whitespace\t{}", spaces.join(",")).unwrap();
    writeln!(out, "digits\t{}", crc_of(is_digit, 0x110000)).unwrap();
    writeln!(out, "letterOrDigit\t{}", crc_of(is_letter_or_digit, 0x110000)).unwrap();
    let mut sets: HashMap<String, Vec<Text>> = HashMap::new();
    for line in lines("last-word.txt") {
        let parts: Vec<&str> = line.split(' ').collect();
        if parts[0] != "of" {
            sets.insert(parts[0].into(), parts[1..].iter().map(|p| unesc(p)).collect());
            continue;
        }
        let how: u32 = parts[1].parse().unwrap();
        let text = unesc(parts[2]);
        let (dict, known, mine) = (&sets["dict"], &sets["words"], &sets["mine"]);
        let mut last = LastWord::new(|t: &[u16]| known.iter().any(|w| w == t));
        if how & 4 != 0 {
            last = last.simplify(|t| simplifier.simplify(t));
        }
        if how & 1 != 0 {
            last = last.split(|run| split(dict, run));
        }
        if how & 2 != 0 {
            last = last.is_mine(|t: &[u16]| mine.iter().any(|w| w == t));
        }
        writeln!(out, "{how}\t{}\t{}", esc(&text), esc(&last.of(&text))).unwrap();
    }
    same("last-word", &std::fs::read_to_string(parity("last-word.tsv")).unwrap(), &out);
}

// every character of the two tables, in order of first appearance
fn table_chars() -> Vec<u32> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for name in ["TSCharacters.txt", "STCharacters.txt"] {
        let text = String::from_utf8(asset(name)).unwrap();
        for line in text.split('\n') {
            if line.starts_with('#') {
                continue;
            }
            for c in line.chars().map(|c| c as u32).filter(|&c| c > 0x7F) {
                if seen.insert(c) {
                    out.push(c);
                }
            }
        }
    }
    out
}

fn hex_points(t: &[u16]) -> String {
    code_points(t).map(|c| format!("{c:x}")).collect::<Vec<_>>().join(",")
}

#[test]
fn simplified_as_kotlin() {
    let simplifier = Simplifier::read(&asset("TSCharacters.txt"), &asset("STCharacters.txt"));
    let mut out = String::new();
    writeln!(out, "gb2312\t{}", crc_of(|c| !(0xD800..0xE000).contains(&c) && in_gb2312(c), 0x10000)).unwrap();
    let chars = table_chars();
    writeln!(out, "chars\t{}", chars.len()).unwrap();
    for &c in &chars {
        let s: Text = char::from_u32(c).unwrap().encode_utf16(&mut [0; 2]).to_vec();
        let t = simplifier.simplify(&s);
        if t != s {
            writeln!(out, "{c:x}\t{}", hex_points(&t)).unwrap();
        }
    }
    let mut by_char: HashMap<u32, Vec<i32>> = HashMap::new();
    for line in lines("simplifier.txt") {
        let parts: Vec<&str> = line.split(' ').collect();
        match parts[0] {
            "text" => {
                let text = unesc(parts[1]);
                writeln!(out, "text\t{}\t{}", esc(&text), esc(&simplifier.simplify(&text))).unwrap();
            }
            "reading" => {
                by_char.insert(
                    u32::from_str_radix(parts[1], 16).unwrap(),
                    parts[2].split(',').map(|i| i.parse().unwrap()).collect(),
                );
            }
            _ => {}
        }
    }
    let mut with: Vec<(u32, Vec<i32>)> = simplifier.with_traditional(&by_char).into_iter().collect();
    with.sort();
    for (c, ids) in with {
        writeln!(out, "with\t{c:x}\t{}", ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")).unwrap();
    }
    same("simplifier", &std::fs::read_to_string(parity("simplifier.tsv")).unwrap(), &out);
}
