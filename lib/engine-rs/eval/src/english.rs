// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `english`: sentences typed a word at a time with slips and tap places; a wrong commit is put right before the next.

use crate::args::Options;
use crate::engine::{dealt, map};
use crate::metrics::percent;
use crate::random::{Random, XorWow};
use crate::touch::{Board, Hand};
use crate::{Result, fail, read, usage, write_lines};
use std::rc::Rc;
use youmo_engine::data::NO_WORD;
use youmo_engine::english::{EnglishData, EnglishParts, EnglishSession, EnglishUser, MAX_CORRECTION, SUGGESTED};
use youmo_engine::pinyin::{NineKeyLetters, Touch, key_neighbours};
use youmo_engine::runtime::factory;
use youmo_engine::session::{Action, Context, Session, Snapshot};
use youmo_engine::text::{lossy, u16s};

pub const SEED: i64 = 20261011;
const PUNCTUATION: [char; 6] = [',', '.', '!', '?', ';', ':'];

/// The sentences of a set: a line each, `#` a comment.
pub fn lines(path: &str) -> Result<Vec<String>> {
    Ok(read(path)?.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(Into::into).collect())
}

/// [token]'s word and the punctuation after it.
pub fn word_of(token: &str) -> (&str, &str) {
    token.split_at(token.trim_end_matches(PUNCTUATION).len())
}

pub fn data(path: &str) -> Result<&'static EnglishData<'static>> {
    let data = EnglishData::open(map(path)?, true).or_else(|e| fail(format!("{path}: {e}")))?;
    data.warm_up();
    Ok(Box::leak(Box::new(data)))
}

#[derive(Default)]
struct Tally {
    words: usize,
    /// Committed as meant.
    right: usize,
    top3: usize,
    /// Among the first three offered before a key of it.
    predicted: usize,
    slipped: usize,
    /// Of those slipped, committed as meant.
    fixed: usize,
    /// Typed without a slip, committed otherwise.
    broken: usize,
    /// On the nine keys, not offered at all: its letters pinned by long press needed.
    absent: usize,
    /// Meant, typed, committed: each word committed otherwise.
    misses: Vec<String>,
}

impl Tally {
    fn add(&mut self, o: Tally) {
        self.words += o.words;
        self.right += o.right;
        self.top3 += o.top3;
        self.predicted += o.predicted;
        self.slipped += o.slipped;
        self.fixed += o.fixed;
        self.broken += o.broken;
        self.absent += o.absent;
        self.misses.extend(o.misses);
    }

    fn row(&self, name: &str, nine: bool) -> String {
        let of = |n: usize| percent(n, self.words, 1);
        let absent = if nine { format!(" {:>8}", of(self.absent)) } else { String::new() };
        format!(
            "{name:<6} {:>6} {:>7} {:>7} {:>9}{absent} {:>6} {:>7} {:>7}",
            self.words,
            of(self.right),
            of(self.top3),
            of(self.predicted),
            self.slipped,
            percent(self.fixed, self.slipped, 1),
            percent(self.broken, self.words - self.slipped, 1),
        )
    }
}

struct EnglishRun<'r> {
    /// The data's path: each thread opens its own.
    path: &'r str,
    max_correction: f32,
    /// Each word's letters as the nine keys' digits, Shift where a letter is a capital.
    nine_keys: bool,
    taps: Option<(&'r Board, &'r Hand)>,
    reads_touch: bool,
    noise: f64,
    one_slip: bool,
}

// each key typed with the key meant, then where it was tapped
type Aimed = Vec<(char, char)>;

impl EnglishRun<'_> {
    /// Each sentence's slips are of a seed of its own, the same on any count of threads.
    fn run(&self, sentences: &[String], threads: usize) -> Result<Tally> {
        let numbered: Vec<(usize, &String)> = sentences.iter().enumerate().collect();
        let each = dealt(&numbered, threads, |hand| {
            let data = data(self.path)?;
            let typed = |(i, sentence): &(usize, &String)| {
                let mut tally = Tally::default();
                self.type_(
                    data,
                    sentence,
                    XorWow::new(SEED + *i as i64),
                    Random::new(SEED * 1_000_003 + *i as i64),
                    &mut tally,
                );
                tally
            };
            Ok(hand.into_iter().map(typed).collect())
        })?;
        let mut all = Tally::default();
        each.into_iter().for_each(|t| all.add(t));
        Ok(all)
    }

    fn type_(
        &self,
        data: &EnglishData<'static>,
        sentence: &str,
        mut random: XorWow,
        mut taps: Random,
        tally: &mut Tally,
    ) {
        let mut parts = EnglishParts::new(Rc::new(EnglishUser::in_memory()));
        parts.page_size = 10;
        parts.coarse_words = factory::coarse_list().to_vec();
        parts.max_correction = self.max_correction;
        let mut session = EnglishSession::new(Some(data), parts);
        session.apply(&Action::Context(Context::of(Vec::new())));
        let mut meant = String::new();
        let mut offered: Vec<String> = Vec::new();
        for token in sentence.split(' ') {
            let (word, punctuation) = word_of(token);
            tally.predicted += offered.iter().take(3).any(|o| o == word) as usize;
            let keys = self.keys_of(data, word);
            // the nine keys are pressed as meant: no slip of a neighbour's letter but where they land
            let noise = if self.nine_keys || self.one_slip { 0.0 } else { self.noise };
            let aimed =
                if noise > 0.0 { slips(&keys, noise, &mut random) } else { keys.chars().map(|c| (c, c)).collect() };
            let tapped = self.tapped(&aimed, &mut taps);
            let typed: String = tapped.iter().map(|t| t.0).collect();
            let mut shown = None;
            for ((c, touch), (as_aimed, aim)) in tapped.into_iter().zip(&aimed) {
                let touch = touch.filter(|_| self.reads_touch);
                let action = if self.nine_keys {
                    // a digit put for a letter is a key slipped to; one the text has is typed as a digit
                    nine_key(c, touch, aim.is_uppercase(), c != *as_aimed)
                } else {
                    Action::Key { char: c as u32 as u16, glided: false, at: f32::NAN, touch, caps_lock: false }
                };
                shown = Some(session.apply(&action));
            }
            let has = |s: &Snapshot| s.candidates.iter().take(3).any(|c| lossy(c) == word);
            tally.top3 += shown.as_ref().is_some_and(has) as usize;
            if self.nine_keys && shown.is_some() {
                let all = session.candidates(0, SUGGESTED as i32 + 1);
                tally.absent += all.iter().all(|c| lossy(&c.text) != word) as usize;
            }
            let end = punctuation.chars().next().unwrap_or(' ');
            let after = session.apply(&Action::key(end as u32 as u16));
            let commit = lossy(&after.commit);
            let commit = commit.trim_end_matches(' ');
            let committed = commit.strip_suffix(end).filter(|_| !punctuation.is_empty()).unwrap_or(commit);
            let right = committed == word;
            tally.words += 1;
            tally.right += right as usize;
            if !right {
                tally.misses.push(format!("{word}\t{typed}\t{committed}"));
            }
            if typed != keys && self.on_keys(&typed) != self.on_keys(&keys) {
                tally.slipped += 1;
                tally.fixed += right as usize;
            } else {
                tally.broken += !right as usize;
            }
            meant += token;
            meant.push(' ');
            offered = if after.predicting { after.candidates.iter().map(|c| lossy(c)).collect() } else { Vec::new() };
            if !right {
                // a backspace first, as the user's: right after a correction it takes it back, and what was counted of it
                session.apply(&Action::Backspace);
                let text = u16s(&meant);
                let from = text.len().saturating_sub(Context::HOST_CHARS);
                session.apply(&Action::Context(Context::of(text[from..].to_vec())));
                offered.clear();
            }
        }
    }

    // an apostrophe left out where that is no word too (dont), not where it is (its, were); the nine keys type it
    fn keys_of(&self, data: &EnglishData<'static>, word: &str) -> String {
        let bare = word.replace('\'', "");
        let unknown = |w: &str| data.id_of(w) == NO_WORD;
        if !self.nine_keys && bare != word && unknown(&bare) && unknown(&bare.to_lowercase()) {
            bare
        } else {
            word.into()
        }
    }

    // [keys] as the nine keys' digits: a word slipped there is one whose digits differ
    fn on_keys(&self, keys: &str) -> String {
        keys.chars().map(|c| if self.nine_keys { digit_of(c).unwrap_or(c) } else { c }).collect()
    }

    /// The keys [aimed] tapped, with a place where taps have one; `one_slip` lands one key next to its own.
    fn tapped(&self, aimed: &Aimed, taps: &mut Random) -> Vec<(char, Option<Touch>)> {
        let Some((board, hand)) = self.taps else { return aimed.iter().map(|a| (a.0, None)).collect() };
        let key =
            |c: char| if self.nine_keys { digit_of(c) } else { Some(c.to_ascii_lowercase()) }.filter(|&c| board.has(c));
        let on: Vec<usize> = (0..aimed.len()).filter(|&i| key(aimed[i].1).is_some()).collect();
        let slip_at = (self.one_slip && !on.is_empty()).then(|| on[taps.int(on.len())]);
        let tap = |(i, &(typed, meant)): (usize, &(char, char))| {
            let Some((k, t)) = key(meant).zip(key(typed)) else { return (typed, None) };
            let onto = if slip_at == Some(i) { board.around(k) } else { vec![t] };
            let Some((hit, touch)) = board.tap(k, &onto, hand, taps) else { return (typed, None) };
            let hit = match hit {
                hit if hit == t => typed,
                hit if !self.nine_keys && typed.is_uppercase() => hit.to_ascii_uppercase(),
                hit => hit,
            };
            (hit, Some(touch))
        };
        aimed.iter().enumerate().map(tap).collect()
    }
}

// [c] as the nine keys type it: Shift for a capital, a key [slid] to its digit; anything else as itself
fn nine_key(c: char, touch: Option<Touch>, upper: bool, slid: bool) -> Action {
    match if slid { Some(c) } else { digit_of(c) } {
        None => Action::key(c as u32 as u16),
        Some(digit) => {
            Action::NineKey { digit: digit as u32 as u16, upper: if slid { upper } else { c.is_uppercase() }, touch }
        }
    }
}

fn digit_of(c: char) -> Option<char> {
    let c = c.to_ascii_lowercase() as u32;
    ('2'..='9').find(|&d| NineKeyLetters::standard().letters(d as u32 as u16).iter().any(|&l| l as u32 == c))
}

/// [keys] each slipping at the rate [noise], each with the key meant: half to a key beside it, the rest left out, hit
/// with one beside it or swapped; never all left out.
fn slips(keys: &str, noise: f64, random: &mut XorWow) -> Aimed {
    let keys: Vec<char> = keys.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < keys.len() {
        let c = keys[i];
        i += 1;
        if random.double() >= noise {
            out.push((c, c));
            continue;
        }
        let around = key_neighbours(c.to_ascii_lowercase() as u32 as u16);
        let beside = if around.is_empty() {
            random.int(c.len_utf16());
            c
        } else {
            around[random.int(around.len())] as char
        };
        let beside = if c.is_uppercase() { beside.to_ascii_uppercase() } else { beside };
        match random.double() {
            k if k < 0.5 => out.push((beside, c)),
            k if k < 0.7 => {}
            k if k < 0.85 => out.extend([(c, c), (beside, c)]),
            _ if i < keys.len() => {
                out.extend([(keys[i], keys[i]), (c, c)]);
                i += 1;
            }
            _ => out.push((c, c)),
        }
    }
    if out.is_empty() { keys.iter().map(|&c| (c, c)).collect() } else { out }
}

pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let nine = o.one_of("keys", &["nine"])?.is_some();
    let noise = o.of("noise", |n: &f64| (0.0..=1.0).contains(n))?.unwrap_or(0.04);
    let max_correction = o.weight("max-correction", MAX_CORRECTION)?;
    let hand = o.get("hand").map(Hand::parse).transpose().or_else(|e| usage(e.0))?;
    let board = Board::named(if nine { "nine" } else { "qwerty" })?;
    let sentences = lines(&operands[1])?;
    let mut misses = Vec::new();
    println!(
        "{}",
        if nine {
            "typing  words   first    top3  predicted  absent  slips   fixed  broken"
        } else {
            "typing  words   right    top3  predicted  slips   fixed  broken"
        }
    );
    // taps with a place: each set with the place ignored (`-0`) and read (`-t`), plus one slip a word (`slip1`)
    let readings: &[(&str, bool)] = if hand.is_some() { &[("-0", false), ("-t", true)] } else { &[("", true)] };
    for &(suffix, reads_touch) in readings {
        let mut sets = vec![("clean", 0.0, false)];
        if !nine {
            sets.push(("slips", noise, false));
        }
        if hand.is_some() {
            sets.push(("slip1", 0.0, true));
        }
        for (name, noise, one_slip) in sets {
            let taps = hand.as_ref().map(|h| (&board, h));
            let run =
                EnglishRun { path: &operands[0], max_correction, nine_keys: nine, taps, reads_touch, noise, one_slip };
            let tally = run.run(&sentences, o.threads()?)?;
            let label = if nine && hand.is_none() { "nine".into() } else { format!("{name}{suffix}") };
            println!("{}", tally.row(&label, nine));
            misses.extend(tally.misses.iter().map(|m| format!("{label}\t{m}")));
        }
    }
    if let Some(path) = o.get("misses") {
        write_lines(path, misses)?;
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slips_are_of_every_kind_and_never_leave_nothing() {
        let mut random = XorWow::new(7);
        let all: Vec<String> = (0..400).map(|_| slips("the", 0.5, &mut random).iter().map(|s| s.0).collect()).collect();
        assert!(all.iter().all(|s| !s.is_empty()));
        for wanted in ["the", "hte", "he", "th"] {
            assert!(all.iter().any(|s| s == wanted), "{wanted}");
        }
        assert!(
            all.iter().any(|s| s.len() == 4) && all.iter().any(|s| s.len() == 3 && !"the hte teh".contains(s.as_str()))
        );
    }

    #[test]
    fn a_word_is_cut_from_its_punctuation() {
        assert_eq!((word_of("end."), word_of("it's"), word_of("...")), (("end", "."), ("it's", ""), ("", "...")));
    }
}
