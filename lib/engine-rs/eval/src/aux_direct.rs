// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `aux-direct`: 双拼直接接着打 measured through the app's session, on and off: what it does to one who types no codes,
//! and where it puts what one who does means.

use crate::args::Options;
use crate::engine::{self, Data, Models};
use crate::sets::{self, Sample};
use crate::touch::TouchSim;
use crate::{Result, ensure, fail, read, typed};
use std::rc::Rc;
use std::time::Instant;
use youmo_engine::pinyin::Touch;
use youmo_engine::rerank::SentencePicker;
use youmo_engine::session::{Action, Context, DirectParts, PinyinSession, Session, Snapshot};
use youmo_engine::stroke::aux_code::AuxTable;
use youmo_engine::text::{lossy, u16s};

// what a user may lose to it: points of keys changing what is shown already, and of sentences right at their end
const MORE_CHANGES: f64 = 3.5;
const FEWER_RIGHT: f64 = 1.0;
const DEEP: i32 = 400;

struct Board<'m> {
    session: PinyinSession<'m>,
}

impl<'m> Board<'m> {
    fn new(o: &Options, data: Data, models: &'m Models, table: Option<Rc<AuxTable>>) -> Board<'m> {
        let mut parts = engine::pinyin_parts(data, engine::index(data), engine::segmenter(o, data));
        parts.prediction = false;
        parts.spell = true;
        let picker = || models.picker(false).map(|p| Box::new(p) as Box<dyn SentencePicker + 'm>);
        parts.reranker = picker();
        parts.direct = table.map(|t| DirectParts { table: Box::new(move || Some(t.clone())), reranker: picker() });
        Board { session: PinyinSession::new(parts, None) }
    }

    fn after(&mut self, context: &str) {
        self.session.apply(&Action::Reset);
        self.session.apply(&match context {
            "" => Action::Reset,
            c => Action::Context(Context::of(u16s(c))),
        });
    }

    fn key(&mut self, c: u16) -> Snapshot {
        self.tap(c, None)
    }

    fn tap(&mut self, c: u16, touch: Option<Touch>) -> Snapshot {
        self.session.apply(&Action::Key { char: c, glided: false, at: f32::NAN, touch, caps_lock: false })
    }

    fn typed(&mut self, context: &str, keys: &[u16], count: i32) -> Vec<Vec<char>> {
        self.after(context);
        keys.iter().for_each(|&c| {
            self.key(c);
        });
        self.session.candidates(0, count).iter().map(|c| lossy(&c.text).chars().collect()).collect()
    }
}

#[derive(Clone, Copy, Default)]
struct Plain {
    keys: usize,
    leads: usize,
    // from the third key on: keys that change a character a whole syllable was shown as
    counted: usize,
    changes: usize,
    right: usize,
}

struct Key {
    n: usize,
    us: [u32; 2],
}

struct Target {
    kind: usize,
    // places without a code, by 形 (first character's letter, both letters of the last), and typed on
    bare: usize,
    by_key: [usize; 2],
    direct: [usize; 2],
    // no code meant: a two-character word with one key left, and what is typed whole, each off and on
    half: Option<[usize; 2]>,
    whole: [usize; 2],
}

const NEVER: usize = usize::MAX;

fn place(list: &[Vec<char>], text: &[char]) -> usize {
    list.iter().position(|c| c == text).unwrap_or(NEVER)
}

fn percent(part: usize, all: usize) -> f64 {
    if all == 0 { 0.0 } else { part as f64 * 100.0 / all as f64 }
}

fn plain<'m>(off: &mut Board<'m>, on: &mut Board<'m>, s: &Sample, keys: &[u16]) -> ([Plain; 2], Vec<Key>) {
    let expected: Vec<char> = s.expected.chars().collect();
    let mut out = [Plain::default(); 2];
    let mut times: Vec<Key> = keys.iter().enumerate().map(|(n, _)| Key { n: n + 1, us: [0; 2] }).collect();
    let mut firsts: Vec<Vec<char>> = Vec::new();
    for (which, board) in [off, on].into_iter().enumerate() {
        board.after(&s.context);
        let mut last: Vec<char> = Vec::new();
        for (i, &c) in keys.iter().enumerate() {
            let start = Instant::now();
            let shown = board.tap(c, s.touches.as_ref().and_then(|t| t.get(i).cloned().flatten()));
            times[i].us[which] = start.elapsed().as_micros() as u32;
            let first: Vec<char> = shown.candidates.first().map(|c| lossy(c).chars().collect()).unwrap_or_default();
            let p = &mut out[which];
            p.keys += 1;
            if i >= 2 {
                let whole = (i / 2).min(last.len()).min(first.len());
                p.counted += 1;
                p.changes += usize::from(last[..whole] != first[..whole]);
            }
            match which {
                0 => firsts.push(first.clone()),
                _ => p.leads += usize::from(firsts[i] != first),
            }
            last = first;
        }
        out[which].right += usize::from(last == expected);
    }
    (out, times)
}

// characters and two-character words each after what is before them in the sentence, and the sentence so far
fn targets<'m>(
    off: &mut Board<'m>,
    on: &mut Board<'m>,
    s: &Sample,
    keys: &[u16],
    table: &AuxTable,
    data: Data,
) -> Vec<Target> {
    let index = engine::index(data);
    let text: Vec<char> = s.expected.chars().collect();
    let mut spans: Vec<(usize, usize, usize)> = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let is_word = |l: usize| l == 1 || index.find(&u16s(&text[at..at + l].iter().collect::<String>())) >= 0;
        let len = (1..=4.min(text.len() - at)).rev().find(|&l| is_word(l)).unwrap_or(1);
        if len == 2 {
            spans.push((1, at, at + 2));
        }
        spans.push((0, at, at + 1));
        at += len;
    }
    spans.extend((3..=text.len()).map(|to| (2, 0, to)));
    let code = |c: char, n: usize| -> Option<Vec<u16>> {
        let code = table.codes(c as u32).find(|c| c.len() >= n)?;
        Some(code[..n].iter().map(|&l| l.into()).collect())
    };
    let mut out = Vec::new();
    for (kind, from, to) in spans {
        let context: String = s.context.chars().chain(text[..from].iter().copied()).collect();
        let (t, k) = (&text[from..to], &keys[from * 2..to * 2]);
        let codes = (code(t[0], 1), code(t[t.len() - 1], 1), code(t[t.len() - 1], 2));
        let (Some(head), Some(one), Some(two)) = codes else { continue };
        let bare = off.typed(&context, k, DEEP);
        let fits = |c: char, code: &[u16]| table.fits(c as u32, &code.iter().map(|&l| vec![l]).collect::<Vec<_>>());
        let kept =
            |keeps: &dyn Fn(&[char]) -> bool| place(&bare.iter().filter(|c| keeps(c)).cloned().collect::<Vec<_>>(), t);
        let by_key = [kept(&|c| fits(c[0], &head)), kept(&|c| c.iter().any(|&c| fits(c, &two)))];
        let direct = [&one, &two].map(|code| place(&on.typed(&context, &[k, code].concat(), 64), t));
        let half = (kind == 1).then(|| [&mut *off, &mut *on].map(|b| place(&b.typed(&context, &k[..3], 64), t)));
        let whole = [place(&bare, t), place(&on.typed(&context, k, 64), t)];
        out.push(Target { kind, bare: place(&bare, t), by_key, direct, half, whole });
    }
    out
}

pub fn command(op: &[String], o: &Options) -> Result<i32> {
    let name = o.get("scheme").unwrap_or("xiaohe");
    let Some(scheme) = typed::shuangpin(name) else { return fail(format!("no 双拼 {name}")) };
    let table = std::fs::read(&op[2]).or_else(|e| fail(format!("{}: {e}", op[2])))?;
    let Ok(table) = AuxTable::parse(&table).map(|t| t.table) else { return fail(format!("{}: no table", op[2])) };
    let han = |s: &Sample| {
        s.expected.chars().all(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
            && s.input.chars().count() == 2 * s.expected.chars().count()
    };
    let mut all = typed::in_shuangpin(&sets::parse(&read(&op[1])?)?, scheme, None);
    all.retain(han);
    let limit = o.count("limit", 400)?;
    let step = (all.len() / limit).max(1);
    let samples: Vec<Sample> = all.into_iter().step_by(step).take(limit).collect();
    // one key of each wrong, as a hand taps it
    let samples = match o.get("touch") {
        Some(spec) => TouchSim::parse(spec)?.convert(&samples),
        None => samples,
    };
    let models = Models::new(o);
    models.check()?;
    let codes = o.get("codes") == Some("on");
    ensure!(!codes || o.get("touch").is_none(), "--codes types each key as meant: no --touch");
    let got = engine::dealt(&samples, o.threads()?, |hand| {
        let data = engine::data(&op[0])?;
        let shared = Rc::new(AuxTable::clone(&table));
        let mut off = Board::new(o, data, &models, None);
        let mut on = Board::new(o, data, &models, Some(shared));
        let of = |s: &&Sample| {
            let keys = u16s(&s.input);
            let plain = plain(&mut off, &mut on, s, &keys);
            let meant = if codes { targets(&mut off, &mut on, s, &keys, &table, data) } else { Vec::new() };
            (plain, meant)
        };
        Ok(hand.iter().map(of).collect())
    })?;
    println!("{name}, {} sentences, {}, {}", samples.len(), models.tier(), op[2]);
    let mut sums = [Plain::default(); 2];
    for ((p, _), _) in &got {
        for (sum, p) in sums.iter_mut().zip(p) {
            sum.keys += p.keys;
            sum.leads += p.leads;
            sum.counted += p.counted;
            sum.changes += p.changes;
            sum.right += p.right;
        }
    }
    let [changes, right] = [sums.map(|p| percent(p.changes, p.counted)), sums.map(|p| percent(p.right, samples.len()))];
    println!("typing no codes: another first at {:.1}% of keys", percent(sums[1].leads, sums[1].keys));
    println!("  keys changing characters shown: {:.1}% -> {:.1}%", changes[0], changes[1]);
    println!("  sentences right at their end: {:.1}% -> {:.1}%", right[0], right[1]);
    for (what, odd) in [("odd", 1), ("even", 0)] {
        let keys = || got.iter().flat_map(|((_, k), _)| k).filter(|k| k.n > 2 && k.n % 2 == odd);
        let times = [0, 1].map(|which| {
            let mut us: Vec<u32> = keys().map(|k| k.us[which]).collect();
            us.sort_unstable();
            let at = |q: usize| us.get(us.len() * q / 100).copied().unwrap_or(0);
            format!("{}/{}/{}", at(50), at(95), at(99))
        });
        println!("  us a key, {what} from the third, 50/95/99%: {} -> {}", times[0], times[1]);
    }
    let meant: Vec<&Target> = got.iter().flat_map(|(_, t)| t).collect();
    for (kind, what) in ["characters", "two-character words", "sentences so far, 3 characters on"].iter().enumerate() {
        for needed in [false, true] {
            let of: Vec<&&Target> = meant.iter().filter(|t| t.kind == kind && (!needed || t.bare > 0)).collect();
            if of.is_empty() {
                continue;
            }
            let places = |at: &dyn Fn(&Target) -> usize| {
                let within = |n: usize| percent(of.iter().filter(|t| at(t) < n).count(), of.len());
                format!("{:.1}/{:.1}/{:.1}/{:.1}", within(1), within(2), within(3), within(5))
            };
            println!("{what}{}: {}, in 1/2/3/5 %", if needed { ", not first alone" } else { "" }, of.len());
            println!("  no code meant: {} -> {}", places(&|t| t.whole[0]), places(&|t| t.whole[1]));
            println!("  one letter: 形 {}, typed on {}", places(&|t| t.by_key[0]), places(&|t| t.direct[0]));
            println!("  two letters: 形 {}, typed on {}", places(&|t| t.by_key[1]), places(&|t| t.direct[1]));
            if kind == 1 && !needed {
                let half = |which: usize| places(&move |t: &Target| t.half.map_or(NEVER, |h| h[which]));
                println!("  a key left: {} -> {}", half(0), half(1));
            }
        }
    }
    let (more, fewer) = (changes[1] - changes[0], right[0] - right[1]);
    ensure!(
        more <= MORE_CHANGES && fewer <= FEWER_RIGHT,
        "one who types no codes: {more:.1} points more keys change what is shown, {fewer:.1} points fewer sentences right"
    );
    Ok(0)
}
