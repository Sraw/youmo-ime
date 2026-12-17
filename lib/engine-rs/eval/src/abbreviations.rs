// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `sp-abbreviations`: 双拼 typed in whole syllables reads with 简拼 in the middle as without (uat/07-shuangpin.md SP-31), for
//! a user who typed the likeliest words, as a key alone reads only what was typed. CI runs it beside the uat cases.

use crate::args::Options;
use crate::engine::{self, Data, Models};
use crate::learner::{EvalUser, likeliest};
use crate::pinyin::{Setup, with_run};
use crate::sets::{self, Sample};
use crate::typed::{SHUANGPIN, SHUANGPIN_KEYS, in_shuangpin, not_offered, shuangpin, shuangpin_keys};
use crate::{Result, ensure, fail, read};
use youmo_engine::learn::record::kinds;
use youmo_engine::pinyin::{GroupedShuangpinSegmenter, NineKeyLetters, ShuangpinScheme, ShuangpinSegmenter, syllables};
use youmo_engine::runtime::settings::DEFAULT_PAGE_SIZE;
use youmo_engine::session::{Action, Context, Keys, PinyinSession, Session};
use youmo_engine::text::{lossy, u16s};

const HISTORY: usize = 3000;
/// The chat samples a learning session types a key at a time.
const CHAT_IN_SESSION: usize = 150;
/// A keyboard's chat samples, at the least: fewer, and the set is another.
const CHAT: usize = 1500;

/// 紫光, 智能ABC and 国标, which 0.5 offered: libime's tables.
const DROPPED: [(&str, &str, &str); 3] = [
    (
        "ziguang",
        "zh=u ch=a sh=i ai=p an=r ang=s ao=q ei=k en=w eng=t er=j ia=x ian=f iang=g iao=b ie=d in=y ing=; iong=h iu=j \
         ong=h ou=z ua=x uai=y uan=l uang=g ue=n ui=n un=m uo=o ve=n v=v",
        "o",
    ),
    (
        "abc",
        "zh=a ch=e sh=v ai=l an=j ang=h ao=k ei=q en=f eng=g er=r ia=d ian=w iang=t iao=z ie=x in=c ing=y iong=s iu=r \
         ong=s ou=b ua=d uai=c uan=p uang=t ue=m ui=m un=n uo=o ve=m v=v",
        "o",
    ),
    (
        "gb",
        "zh=v ch=i sh=u ai=k an=f ang=g ao=c ei=b en=r eng=h er=l ia=q ian=d iang=n iao=m ie=t in=l ing=j iong=s iu=y \
         ong=s ou=p ua=q uai=y uan=w uang=n ue=x ui=v un=z uo=o ve=x v=v",
        "a",
    ),
];

type Letters = Option<&'static NineKeyLetters>;

/// A scheme on one of the keyboards the app types it on.
struct Board {
    name: &'static str,
    keys: &'static str,
    scheme: &'static ShuangpinScheme,
    letters: Letters,
}

impl std::fmt::Display for Board {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {}", self.name, self.keys)
    }
}

impl Board {
    fn segmenter(&self, abbreviations: bool) -> Keys<'static> {
        match self.letters {
            None => Keys::Plain(Box::new(ShuangpinSegmenter::new(self.scheme, &[], true, abbreviations))),
            Some(l) => Keys::Keyed(Box::new(GroupedShuangpinSegmenter::new(self.scheme, l, &[], abbreviations))),
        }
    }

    /// Each syllable's two keys, once each.
    fn codes(&self) -> Vec<Sample> {
        let mut codes: Vec<String> = Vec::new();
        for code in (0..syllables().count() as i32).filter_map(|s| self.scheme.encode(s)) {
            let on = |l: &NineKeyLetters| code.encode_utf16().map(|c| l.key(c)).collect::<Vec<u16>>();
            let code = self.letters.map_or(code.clone(), |l| lossy(&on(l)));
            if !codes.contains(&code) {
                codes.push(code);
            }
        }
        codes.into_iter().map(|input| Sample { input, ..Sample::default() }).collect()
    }
}

fn boards() -> Vec<Board> {
    let of = |name: &'static str| {
        let scheme = shuangpin(name).expect("one of SHUANGPIN");
        let full = Board { name, keys: "full", scheme, letters: None };
        let grouped = SHUANGPIN_KEYS.into_iter().filter(move |k| not_offered(name, k).is_none());
        std::iter::once(full).chain(grouped.map(move |keys| Board {
            name,
            keys,
            scheme,
            letters: shuangpin_keys(keys),
        }))
    };
    SHUANGPIN.into_iter().flat_map(|(name, _)| of(name)).collect()
}

/// What each of [samples] shows without 简拼 in the middle, and with it.
fn both(data: Data, board: &Board, samples: &[Sample], setup: &Setup) -> Result<Vec<[Vec<String>; 2]>> {
    let of = |abbreviations| {
        with_run(data, &board.segmenter(abbreviations), None, setup, |run| {
            samples.iter().map(|s| run.whole(s)).collect::<Vec<_>>()
        })
    };
    Ok(of(false)?.into_iter().zip(of(true)?).map(|(off, on)| [off, on]).collect())
}

/// A learning session's first page after each of [samples], typed a key at a time.
fn pages(data: Data, board: &Board, typed: &str, samples: &[Sample], abbreviations: bool) -> Vec<Vec<String>> {
    let index = engine::index(data);
    let mut user = EvalUser::new(data, index);
    user.history(data, typed);
    let mut parts = engine::pinyin_parts(data, index, board.segmenter(abbreviations));
    parts.prediction = false;
    parts.learn_to = user.learn_to(kinds::shuangpin(&u16s(board.name)));
    let mut session = PinyinSession::new(parts, user.side);
    let mut page = |s: &Sample| {
        let context = u16s(&s.context);
        session.apply(&if context.is_empty() { Action::Reset } else { Action::Context(Context::of(context)) });
        let shown = u16s(&s.input).into_iter().map(|c| session.apply(&Action::key(c))).last();
        session.apply(&Action::Reset);
        shown.map_or(Vec::new(), |s| s.candidates.iter().take(PAGE).map(|c| lossy(c)).collect())
    };
    samples.iter().map(&mut page).collect()
}

const PAGE: usize = DEFAULT_PAGE_SIZE as usize;

/// What a board's runs say, and what of it is wrong.
#[derive(Default)]
struct Found {
    said: Vec<String>,
    wrong: Vec<String>,
}

impl Found {
    /// Whole chat sentences: one a keyboard may move, never one read right.
    fn sentences(&mut self, data: Data, board: &Board, chat: &[Sample], setup: &Setup) -> Result<()> {
        let samples = in_shuangpin(chat, board.scheme, board.letters);
        ensure!(samples.len() > CHAT, "{board}: {} samples", samples.len());
        let shown = both(data, board, &samples, setup)?;
        let changed: Vec<_> = samples.iter().zip(&shown).filter(|(_, [off, on])| off.first() != on.first()).collect();
        self.said.push(format!("{board}: {} of {} sentences with another first", changed.len(), samples.len()));
        if changed.len() > 1 || changed.iter().any(|(s, [off, _])| off.first() == Some(&s.expected)) {
            let each = |(s, [off, on]): &(&Sample, &[Vec<String>; 2])| {
                format!("{board}: {} {:?}, was {:?}", s.expected, on.first(), off.first())
            };
            self.wrong.extend(changed.iter().map(each));
        }
        Ok(())
    }

    /// Each syllable's two keys alone: the first stays, and the first page's but for a few.
    fn syllables(&mut self, data: Data, board: &Board, setup: &Setup) -> Result<()> {
        let codes = board.codes();
        let mut moved = Vec::new();
        for (code, [off, on]) in codes.iter().zip(both(data, board, &codes, setup)?) {
            if off.first() != on.first() {
                self.wrong.push(format!("{board}: {} {:?}, was {:?}", code.input, on.first(), off.first()));
            }
            if !on.starts_with(&off[..off.len().min(PAGE)]) {
                moved.push(&code.input);
            }
        }
        self.said.push(format!("{board}: {} of {} syllables with a first page pushed down", moved.len(), codes.len()));
        if moved.len() * 100 > codes.len() {
            self.wrong.push(format!("{board}: the first pages of {moved:?}, over 1% of {}", codes.len()));
        }
        Ok(())
    }

    /// Both in a session that learns, where the words typed are ranked by habit.
    fn learning(&mut self, data: Data, board: &Board, chat: &[Sample], typed: &str) {
        let mut samples = board.codes();
        samples.extend(in_shuangpin(chat, board.scheme, board.letters).into_iter().take(CHAT_IN_SESSION));
        let [off, on] = [false, true].map(|a| pages(data, board, typed, &samples, a));
        let mut paged = 0;
        for (s, (off, on)) in samples.iter().zip(off.iter().zip(&on)) {
            if off.first() != on.first() {
                self.wrong.push(format!("{board}, learning: {} {on:?}, was {off:?}", s.input));
            }
            paged += usize::from(off != on);
        }
        // the words read by keys alone are there: the order made over them was asked
        self.said.push(format!("{board}, learning: {paged} of {} pages with a word read by keys alone", samples.len()));
        if paged == 0 {
            self.wrong.push(format!("{board}, learning: no page changed"));
        }
    }
}

/// `sp-abbreviations <pinyin.data> <pinyin-chat.tsv>`.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let chat = sets::parse(&read(&operands[1])?)?;
    let models = Models::new(o);
    models.check()?;
    let typed = likeliest(engine::data(&operands[0])?, HISTORY).join("\n");
    let setup = Setup { typed: Some(typed.clone()), models: Some(&models), ..Setup::default() };
    let mut boards = boards();
    for (name, keys, zero) in DROPPED {
        let scheme = ShuangpinScheme::new(keys, zero, "").or_else(fail)?;
        boards.push(Board { name, keys: "full", scheme: Box::leak(Box::new(scheme)), letters: None });
    }
    let found = engine::dealt(&boards, o.threads()?, |hand| {
        let data = engine::data(&operands[0])?;
        let of = |board: &&Board| -> Result<Found> {
            let mut found = Found::default();
            if !DROPPED.iter().any(|d| d.0 == board.name) {
                found.sentences(data, board, &chat, &setup)?;
                found.learning(data, board, &chat, &typed);
            }
            if board.letters.is_none() {
                found.syllables(data, board, &setup)?;
            }
            Ok(found)
        };
        hand.iter().map(of).collect()
    })?;
    found.iter().flat_map(|f| &f.said).for_each(|s| println!("{s}"));
    found.iter().flat_map(|f| &f.wrong).for_each(|w| eprintln!("{w}"));
    Ok(if found.iter().all(|f| f.wrong.is_empty()) { 0 } else { 1 })
}
