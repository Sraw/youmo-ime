// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `key-work`: what a key takes of the decoder on the app's data, counted and not timed, under ceilings; and what a decoder kept
//! from key to key reads, the same as one made afresh. CI runs it beside the uat cases.

use crate::args::Options;
use crate::engine::{self, Data};
use crate::learner::{EvalUser, likeliest};
use crate::sets::{self, Sample};
use crate::touch::TouchSim;
use crate::typed::{in_zhuyin, press, shuangpin};
use crate::{Result, ensure, fail, read};
use std::cell::RefCell;
use std::rc::Rc;
use youmo_engine::data::{ModelScorer, NO_WORD};
use youmo_engine::lattice::{Decoder, DecoderParts, Extensions, ExtensionsSource, ToneAllows, UserWords, Work};
use youmo_engine::pinyin::{
    Corrections, GroupedShuangpinSegmenter, NineKeyLetters, PinyinSegmenter, ShuangpinSegmenter, T9Segmenter, Typed,
    ZhuyinKeys,
};
use youmo_engine::reading::ReadingTable;
use youmo_engine::session::Keys;
use youmo_engine::text::u16s;
use youmo_engine::user::UserModel;

const KEYS: usize = 40;
const LINES: usize = 8;
/// How many of the dictionary's likeliest words the user typed: with none a key takes little.
const HISTORY: usize = 3000;

/// What a key takes on the average.
#[derive(Clone, Copy, Default)]
struct Taken {
    arcs: f64,
    steps: f64,
    scored: f64,
    first: f64,
}

impl Taken {
    fn all(&self) -> [f64; 4] {
        [self.arcs, self.steps, self.scored, self.first]
    }
}

impl std::fmt::Display for Taken {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Taken { arcs, steps, scored, first } = self;
        write!(f, "a key: {arcs:.0} arcs, {steps:.0} steps, {scored:.0} scored, {first:.0} first words scored")
    }
}

/// The nodes' likelier words, for every decoder: one a key would work them out again.
struct Shared(Rc<RefCell<Extensions>>);

impl ExtensionsSource for Shared {
    fn extensions(&self) -> Rc<RefCell<Extensions>> {
        self.0.clone()
    }
}

/// How a line is typed: over its keys' middles, or tapped on a keyboard at a place in each.
#[derive(Clone, Copy)]
enum Tapped {
    No,
    /// Where it was tapped not read.
    Unread(&'static str),
    Read(&'static str),
}

struct Bench<'t> {
    data: Data,
    shared: Shared,
    tones: ToneAllows<'t>,
    over: Vec<String>,
}

impl Bench<'_> {
    /// Types [lines] a key at a time on one decoder, each key read as a decoder made afresh reads it.
    fn type_(&mut self, lines: &[String], keys: &Keys, user: Option<&UserModel>, tapped: Tapped) -> Result<Taken> {
        let scorer = ModelScorer(&self.data.model);
        let decoder = || {
            let mut parts = DecoderParts::new(&self.data.dictionary, &self.data.vocabulary, &scorer);
            parts.user = user.map(|u| u as &dyn UserWords);
            parts.extensions = Some(&self.shared);
            parts.tone_allows = matches!(tapped, Tapped::Read("zy") | Tapped::Unread("zy")).then_some(self.tones);
            Decoder::new(parts)
        };
        let samples: Vec<Sample> =
            lines.iter().map(|l| Sample { input: l.clone(), expected: l.clone(), ..Sample::default() }).collect();
        let typed = match tapped {
            Tapped::No => samples,
            Tapped::Unread(board) | Tapped::Read(board) => {
                TouchSim::parse(&format!("{board}:s0.2:clean"))?.convert(&samples)
            }
        };
        // an average over no key is under any ceiling
        ensure!(lines.len() == LINES, "{} lines to type, not {LINES}", lines.len());
        ensure!(lines.iter().all(|l| !l.is_empty()), "an empty line to type");
        ensure!(typed.len() == lines.len(), "a line that could not be tapped");
        let mut kept = decoder();
        let (mut sum, mut count) = (Work::default(), 0);
        let mut other = Vec::new();
        for (line, sample) in lines.iter().zip(&typed) {
            ensure!(*line == sample.input, "{line} tapped as {}", sample.input);
            kept.reset();
            let input = u16s(line);
            let by_hand = vec![true; input.len()];
            for n in 1..=input.len() {
                let touches = sample.touches.as_ref().filter(|_| matches!(tapped, Tapped::Read(_))).map(|t| &t[..n]);
                let typed = Typed { touches, by_hand: Some(&by_hand[..n]), ..Typed::default() };
                let graph = keys.segment(&input[..n], &typed);
                let read = kept.decode(&graph, NO_WORD, NO_WORD);
                let work = kept.work();
                sum.arcs += work.arcs;
                sum.steps += work.steps;
                sum.scored += work.scored;
                sum.first_scored += work.first_scored;
                count += 1;
                // the words between the last positions too, where a key changes them, in their order
                let between = |d: &mut Decoder| {
                    let words = (n.saturating_sub(6)..n).map(|at| d.arcs_between(&graph, at, n, false, false));
                    words.collect::<Vec<_>>()
                };
                let mut fresh = decoder();
                let same = fresh.decode(&graph, NO_WORD, NO_WORD) == read && between(&mut fresh) == between(&mut kept);
                if !same {
                    other.push(format!("{}: read otherwise than afresh", line.chars().take(n).collect::<String>()));
                }
            }
        }
        self.over.extend(other);
        let of = |n: usize| n as f64 / count as f64;
        Ok(Taken { arcs: of(sum.arcs), steps: of(sum.steps), scored: of(sum.scored), first: of(sum.first_scored) })
    }

    /// Says what [taken] was; over [caps] (arcs, steps, scored, first words) it fails the run.
    fn held(&mut self, what: &str, taken: Taken, caps: [f64; 4]) {
        println!("{what}, {taken}");
        if taken.all().iter().zip(caps).any(|(t, cap)| *t > cap) {
            self.over.push(format!("{what}: {taken}, over {caps:?}"));
        }
    }

    /// Tapped on [board], the slips of neighbouring keys read by [on] take at most a tenth more than [off] without: 1.5 ms
    /// of a 双拼 key's 14.1 on the 6T.
    fn slips(
        &mut self,
        what: &str,
        lines: &[String],
        board: &'static str,
        [on, off]: [Keys; 2],
        user: Option<&UserModel>,
    ) -> Result<()> {
        const AT_MOST: f64 = 1.10;
        let read = self.type_(lines, &on, user, Tapped::Read(board))?;
        let plain = self.type_(lines, &off, user, Tapped::Unread(board))?;
        println!(
            "{what}: {:.0} arcs, {:.0} scored with the slips read; {:.0}, {:.0} without",
            read.arcs, read.scored, plain.arcs, plain.scored
        );
        if read.arcs > plain.arcs * AT_MOST || read.scored > plain.scored * AT_MOST {
            self.over.push(format!("{what}: over a tenth more"));
        }
        Ok(())
    }
}

fn capped(arcs: f64, steps: f64) -> [f64; 4] {
    [arcs, steps, f64::INFINITY, f64::INFINITY]
}

/// `key-work <pinyin.data> <sets dir>`.
pub fn command(operands: &[String], _: &Options) -> Result<i32> {
    let data = engine::data(&operands[0])?;
    let index = engine::index(data);
    let set = |name: &str| sets::parse(&read(&format!("{}/{name}", operands[1]))?);
    // 小鹤 sentences, their syllables on end: KEYS keys a line, whole or the first whole and the rest by initials
    let sentences = set("shuangpin-xiaohe.tsv")?;
    let chars = |s: &str| s.chars().collect::<Vec<char>>();
    let whole: Vec<String> = sentences
        .iter()
        .filter(|s| s.input.chars().count() == 2 * s.expected.chars().count())
        .flat_map(|s| chars(&s.input).chunks(2).map(|c| c.iter().collect()).collect::<Vec<String>>())
        .collect();
    let xiaohe = |initials: bool| -> Vec<String> {
        let each = if initials { KEYS - 1 } else { KEYS / 2 };
        let line = |line: &[String]| match initials {
            true => line[0].clone() + &line[1..].iter().filter_map(|p| p.chars().next()).collect::<String>(),
            false => line.concat(),
        };
        whole.chunks(each).take(LINES).map(line).collect()
    };
    let chat = set("pinyin-chat.tsv")?;
    let length = KEYS / 2..=KEYS;
    let pinyin = |s: &&Sample| length.contains(&s.input.len()) && s.input.bytes().all(|c| c.is_ascii_lowercase());
    let pinyin: Vec<String> = chat.iter().filter(pinyin).take(LINES).map(|s| s.input.clone()).collect();
    let on = |lines: &[String], letters: &NineKeyLetters| -> Result<Vec<String>> {
        let press = |l: &String| press(l, false, letters).map_or_else(|| fail(format!("{l}: no keys for it")), Ok);
        lines.iter().map(press).collect()
    };

    let mut user = EvalUser::new(data, index);
    user.history(data, &likeliest(data, HISTORY).join("\n"));
    let Some(typed) = user.side.take().map(|s| s.model) else { return Ok(2) };
    let typed = Some(&typed);
    let nothing = UserModel::new(&data.dictionary, &data.vocabulary, Some(index), None, false);
    let tones = |c: u32, syllable: i32, tone: i32| data.tones.allows(c as i32, syllable, tone);
    let mut bench = Bench { data, shared: Shared(Rc::default()), tones: &tones, over: Vec::new() };
    let Some(scheme) = shuangpin("xiaohe") else { return Ok(2) };
    let full = |abbreviations, neighbours| {
        Keys::Plain(Box::new(ShuangpinSegmenter::new(scheme, &[], true, abbreviations).with_neighbours(neighbours)))
    };
    let grouped = |letters: &NineKeyLetters, neighbours| {
        Keys::Keyed(Box::new(GroupedShuangpinSegmenter::new(scheme, letters, &[], true).with_neighbours(neighbours)))
    };
    let nine = |letters: &NineKeyLetters| {
        [true, false].map(|on| Keys::Keyed(Box::new(T9Segmenter::new(&[], false, letters, on))))
    };

    // a quarter over what each was when measured, tapped a tenth (specs/engine.md, Performance)
    for (initials, what, caps, tapped) in [
        (false, "whole syllables", [2930.0, 115.0, 4550.0, 68.0], [2790.0, 107.0, 4170.0, f64::INFINITY]),
        (true, "initials", [4690.0, 185.0, 8440.0, 79.0], [4430.0, 173.0, 7680.0, f64::INFINITY]),
    ] {
        let lines = xiaohe(initials);
        let taken = bench.type_(&lines, &full(true, false), typed, Tapped::No)?;
        bench.held(&format!("双拼 {what}, {HISTORY} words typed"), taken, caps);
        // both other readings at once, as a phone types
        let taken = bench.type_(&lines, &full(true, true), typed, Tapped::Read("qwerty"))?;
        bench.held(&format!("双拼 {what}, {HISTORY} words typed, tapped"), taken, tapped);
    }
    let lines = xiaohe(false);
    let taken = bench.type_(&lines, &full(true, false), Some(&nothing), Tapped::No)?;
    bench.held("双拼 whole syllables, nothing typed", taken, [2030.0, 72.0, 3600.0, 68.0]);
    let taken = bench.type_(&lines, &full(false, false), None, Tapped::No)?;
    bench.held("双拼 whole syllables, no key read alone", taken, [680.0, 22.0, 3600.0, 68.0]);
    let (g18, g14, sp9) = (NineKeyLetters::g18(), NineKeyLetters::g14(), NineKeyLetters::nine_sp());
    for (letters, name, caps) in [
        (g18, "18", [capped(3920.0, 174.0), capped(4830.0, 216.0)]),
        (g14, "14", [capped(5430.0, 269.0), capped(5830.0, 276.0)]),
        (sp9, "nine", [capped(10530.0, 619.0), capped(10210.0, 641.0)]),
    ] {
        for (initials, cap) in [false, true].into_iter().zip(caps) {
            let taken = bench.type_(&on(&xiaohe(initials), letters)?, &grouped(letters, false), typed, Tapped::No)?;
            let what = if initials { "initials" } else { "whole syllables" };
            bench.held(&format!("双拼 {name} keys, {what}, {HISTORY} words typed"), taken, cap);
        }
    }

    let both = [true, false].map(|on| Keys::Plain(Box::new(PinyinSegmenter::with(&[], true, on))));
    bench.slips("full pinyin", &pinyin, "qwerty", both, None)?;
    for (letters, board) in [(NineKeyLetters::standard(), "nine"), (g14, "k14"), (g18, "k18")] {
        bench.slips(board, &on(&pinyin, letters)?, board, nine(letters), None)?;
    }
    for initials in [false, true] {
        let what = if initials { " initials" } else { "" };
        bench.slips(
            &format!("小鹤{what}"),
            &xiaohe(initials),
            "qwerty",
            [full(true, true), full(true, false)],
            typed,
        )?;
        for (letters, board) in [(g18, "k18"), (g14, "k14"), (sp9, "nine-sp")] {
            let keys = [true, false].map(|on| grouped(letters, on));
            bench.slips(&format!("小鹤 {board}{what}"), &on(&xiaohe(initials), letters)?, board, keys, typed)?;
        }
    }
    // with nothing typed a 小鹤 key takes little, so the slips are held by how many arcs they add
    let read = bench.type_(&lines, &full(true, true), None, Tapped::Read("qwerty"))?;
    let plain = bench.type_(&lines, &full(true, false), None, Tapped::Unread("qwerty"))?;
    bench.held(
        "小鹤, nothing typed, tapped",
        read,
        [plain.arcs + 250.0, f64::INFINITY, plain.scored * 1.10, f64::INFINITY],
    );
    // 大千 with no tones
    let dachen = ZhuyinKeys::dachen();
    let zhuyin = in_zhuyin(&chat, dachen, None).into_iter().map(|s| s.input);
    let zhuyin: Vec<String> = zhuyin.filter(|i| length.contains(&i.chars().count())).take(LINES).collect();
    bench.slips("大千", &zhuyin, "zy", nine(dachen), None)?;

    // keys pressed twice, left out and swapped read too, no slips; a quarter over what each was when measured
    let all = Corrections { twice: true, missed: true, swapped: true };
    let t9 = |letters| Box::new(T9Segmenter::new(&[], false, letters, false).with_corrections(all));
    let grouped = |letters| Box::new(GroupedShuangpinSegmenter::new(scheme, letters, &[], true).with_corrections(all));
    let letters = NineKeyLetters::standard();
    let zhuyin_nine = in_zhuyin(&chat, ZhuyinKeys::nine(), None).into_iter().map(|s| s.input);
    let zhuyin_nine: Vec<String> = zhuyin_nine.filter(|i| length.contains(&i.chars().count())).take(LINES).collect();
    let whole = xiaohe(false);
    let full = Box::new(PinyinSegmenter::with(&[], true, false).with_corrections(all));
    let shuangpin = Box::new(ShuangpinSegmenter::new(scheme, &[], true, true).with_corrections(all));
    for (name, lines, keys, user, caps) in [
        ("full pinyin", pinyin.clone(), Keys::Plain(full), None, [3770.0, 305.0, 6510.0, f64::INFINITY]),
        (
            "the nine keys",
            on(&pinyin, letters)?,
            Keys::Keyed(t9(letters)),
            None,
            [22000.0, 4140.0, 20790.0, f64::INFINITY],
        ),
        ("the 14 keys", on(&pinyin, g14)?, Keys::Keyed(t9(g14)), None, [10210.0, 1630.0, 12500.0, f64::INFINITY]),
        ("注音九键", zhuyin_nine, Keys::Keyed(t9(ZhuyinKeys::nine())), None, [9540.0, 1140.0, 12830.0, f64::INFINITY]),
        ("小鹤", whole.clone(), Keys::Plain(shuangpin), typed, [16650.0, 710.0, 8970.0, f64::INFINITY]),
        ("小鹤 14 keys", on(&whole, g14)?, Keys::Keyed(grouped(g14)), typed, [33000.0, 2200.0, 19520.0, f64::INFINITY]),
        (
            "小鹤 nine keys",
            on(&whole, sp9)?,
            Keys::Keyed(grouped(sp9)),
            typed,
            [67500.0, 6030.0, 43130.0, f64::INFINITY],
        ),
    ] {
        let taken = bench.type_(&lines, &keys, user, Tapped::No)?;
        bench.held(&format!("{name}, corrected"), taken, caps);
    }

    bench.over.iter().for_each(|o| eprintln!("key-work: {o}"));
    Ok(!bench.over.is_empty() as i32)
}
