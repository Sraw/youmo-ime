// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::english::chars::lower;
use crate::pinyin::Touch;
use crate::pinyin::is_separator;
use crate::pinyin::{Meant, NineKeyLetters, Pin};
use crate::text::Text;

/// `PressedKeys.Run`: [length] places typed as [keys].
#[derive(Clone, Debug)]
pub struct Run {
    pub length: usize,
    pub keys: Text,
    pub glided: bool,
    pub multi_tap: bool,
    pub at: f32,
    pub touch: Option<Touch>,
    /// A letter taken off the bar.
    pub column: bool,
    /// A syllable or initial taken off the bar for these places, their keys left as typed ([`Pin`]). An edit within
    /// them splits the run, so takes it back.
    pub pin: Option<Text>,
}

impl Run {
    fn new(length: usize, keys: Text, glided: bool, multi_tap: bool) -> Self {
        Run { length, keys, glided, multi_tap, at: f32::NAN, touch: None, column: false, pin: None }
    }
}

/// `PressedKeys`: the keys pressed for each place of a pinyin session's input.
#[derive(Clone, Debug, Default)]
pub struct PressedKeys {
    runs: Vec<Run>,
}

/// `PressedKeys.keyOf`: separators are none, letters lower case.
pub fn key_of(c: u16) -> Text {
    if is_separator(c) { Text::new() } else { vec![lower(c)] }
}

fn a_to_z(c: u16) -> bool {
    (b'a' as u16..=b'z' as u16).contains(&c)
}

impl PressedKeys {
    pub fn clear(&mut self) {
        self.runs.clear();
    }

    pub fn runs(&self, from: usize, to: usize) -> Vec<Run> {
        let (i, j) = self.indices(from, to);
        self.runs[i..j].to_vec()
    }

    /// `insert`: [text] typed at [at], a key a place; a run of several there split first.
    pub fn insert(
        &mut self,
        at: usize,
        text: &[u16],
        glided: bool,
        tap_at: f32,
        input: Option<&[u16]>,
        letters: Option<&NineKeyLetters>,
        touch: Option<&Touch>,
    ) {
        if let Some(input) = input
            && let Some((i, start)) = self.run_at(at)
            && start < at
            && self.runs[i].length > 1
        {
            let run = self.runs.remove(i);
            let parts = split(&run, start, input, letters, |_| true);
            self.runs.splice(i..i, parts);
        }
        let first = self.index_at(at);
        let one = text.len() == 1;
        for (i, &c) in (first..).zip(text) {
            let mut run = Run::new(1, key_of(c), glided, false);
            if one {
                run.at = tap_at;
                run.touch = touch.cloned();
            }
            self.runs.insert(i, run);
        }
    }

    /// `delete`: place [at]; the rest of a run of several left a key each.
    pub fn delete(&mut self, at: usize, input: &[u16], letters: Option<&NineKeyLetters>) {
        let Some((i, start)) = self.run_at(at) else { return };
        let run = self.runs.remove(i);
        if run.length == 1 {
            return;
        }
        let parts = split(&run, start, input, letters, |p| p != at);
        self.runs.splice(i..i, parts);
    }

    pub fn set(&mut self, at: usize, keys: Text, multi_tap: bool) {
        let Some((i, _)) = self.run_at(at) else { return };
        let glided = self.runs[i].glided;
        self.runs[i] = Run::new(1, keys, glided, multi_tap);
    }

    /// `setColumn`: place [at] made the letter [keys] taken off the bar.
    pub fn set_column(&mut self, at: usize, keys: Text) {
        let Some((i, _)) = self.run_at(at) else { return };
        let glided = self.runs[i].glided;
        self.runs[i] = Run { column: true, ..Run::new(1, keys, glided, false) };
    }

    /// `column`: whether place [at] is a letter taken off the bar.
    pub fn column(&self, at: usize) -> bool {
        self.run_at(at).is_some_and(|(i, _)| self.runs[i].column)
    }

    /// `anyColumn`.
    pub fn any_column(&self, from: usize, to: usize) -> bool {
        let (i, j) = self.indices(from, to);
        self.runs[i..j].iter().any(|r| r.column)
    }

    /// [spelling] taken for places [from]..[to], for which [keys] were pressed.
    pub fn pin(&mut self, from: usize, to: usize, spelling: Text, keys: Text) {
        self.replace(from, to, to - from, keys, 0);
        if let Some((i, _)) = self.run_at(from) {
            self.runs[i].pin = Some(spelling);
        }
    }

    /// What is taken within [from]..[to], each from [from] on.
    pub fn pins(&self, from: usize, to: usize) -> Vec<Pin> {
        let mut place = 0;
        let mut out = Vec::new();
        for r in &self.runs {
            if let Some(spelling) = r.pin.as_ref().filter(|_| place >= from && place + r.length <= to) {
                out.push(Pin { at: place - from, keys: r.length, spelling: spelling.clone() });
            }
            place += r.length;
        }
        out
    }

    pub fn pinned(&self, at: usize) -> Option<&Run> {
        self.run_at(at).map(|(i, _)| &self.runs[i]).filter(|r| r.pin.is_some())
    }

    pub fn replace(&mut self, from: usize, to: usize, length: usize, keys: Text, added: usize) {
        let (i, j) = self.indices(from, to);
        let glided = self.runs[i..j].iter().any(|r| r.glided);
        let multi_tap = self.runs[i..j].iter().any(|r| r.multi_tap);
        self.runs.drain(i..j);
        self.runs.insert(i, Run::new(length, keys, glided, multi_tap));
        for _ in 0..added {
            self.runs.insert(i + 1, Run::new(1, Text::new(), false, false));
        }
    }

    pub fn put_back(&mut self, from: usize, to: usize, was: Vec<Run>) {
        let (i, j) = self.indices(from, to);
        self.runs.splice(i..j, was);
    }

    /// `keys`: the keys pressed for places [from]..[to], with those [meant] at a place in place of its own.
    pub fn keys(&self, from: usize, to: usize, meant: &Meant) -> Text {
        let (i, j) = self.indices(from, to);
        let mut out = Text::new();
        if meant.is_empty() {
            for r in &self.runs[i..j] {
                out.extend_from_slice(&r.keys);
            }
            return out;
        }
        let mut place: usize = self.runs[..i].iter().map(|r| r.length).sum();
        for run in &self.runs[i..j] {
            match meant.get(&place).filter(|_| run.length == 1) {
                Some(m) => out.extend(m.iter().flat_map(|&k| key_of(k))),
                None => out.extend_from_slice(&run.keys),
            }
            place += run.length;
        }
        out
    }

    /// `taps`: where each place in [from]..[to] was tapped across its key; None where none has one.
    pub fn taps(&self, from: usize, to: usize) -> Option<Vec<f32>> {
        let mut out = vec![f32::NAN; to.saturating_sub(from)];
        let mut place = 0;
        let mut any = false;
        for run in &self.runs {
            if place >= to {
                break;
            }
            if run.length == 1 && place >= from && !run.at.is_nan() {
                out[place - from] = run.at;
                any = true;
            }
            place += run.length;
        }
        any.then_some(out)
    }

    pub fn touches(&self, from: usize, to: usize) -> Option<Vec<Option<Touch>>> {
        let mut out: Option<Vec<Option<Touch>>> = None;
        let mut place = 0;
        for run in &self.runs {
            if place >= to {
                break;
            }
            if run.length == 1
                && place >= from
                && let Some(t) = &run.touch
            {
                let o = out.get_or_insert_with(|| vec![None; to - from]);
                o[place - from] = Some(t.clone());
            }
            place += run.length;
        }
        out
    }

    /// Whether each place in [from]..[to] was typed a key at a time ([`Typed::by_hand`](crate::pinyin::Typed)).
    pub fn by_hand(&self, from: usize, to: usize) -> Vec<bool> {
        let places = self.runs.iter().flat_map(|r| {
            let by_hand =
                r.length == 1 && !(r.keys.is_empty() || r.glided || r.multi_tap || r.column || r.pin.is_some());
            std::iter::repeat_n(by_hand, r.length)
        });
        places.take(to).skip(from).collect()
    }

    /// The keys of place [at] and the next, of a run each, the other way round.
    pub fn swap(&mut self, at: usize) {
        let i = self.index_at(at);
        self.runs.swap(i, i + 1);
    }

    pub fn glided(&self, from: usize, to: usize) -> bool {
        let (i, j) = self.indices(from, to);
        self.runs[i..j].iter().any(|r| r.glided)
    }

    pub fn multi_tap(&self, from: usize, to: usize) -> bool {
        let (i, j) = self.indices(from, to);
        self.runs[i..j].iter().any(|r| r.multi_tap)
    }

    /// The runs from place [at] on, taken off.
    pub fn split_off(&mut self, at: usize) -> PressedKeys {
        let i = self.index_at(at);
        // a pick ends on a syllable's edge, so on a run's: one across it would leave the keys and the input apart
        debug_assert_eq!(
            self.runs[..i].iter().map(|r| r.length).sum::<usize>(),
            at.min(self.length()),
            "a run across {at}"
        );
        PressedKeys { runs: self.runs.split_off(i) }
    }

    pub fn append(&mut self, other: PressedKeys) {
        self.runs.extend(other.runs);
    }

    pub fn length(&self) -> usize {
        self.runs.iter().map(|r| r.length).sum()
    }

    fn index_at(&self, at: usize) -> usize {
        let mut place = 0;
        for (i, r) in self.runs.iter().enumerate() {
            if place >= at {
                return i;
            }
            place += r.length;
        }
        self.runs.len()
    }

    fn run_at(&self, at: usize) -> Option<(usize, usize)> {
        let mut place = 0;
        for (i, r) in self.runs.iter().enumerate() {
            if at < place + r.length {
                return Some((i, place));
            }
            place += r.length;
        }
        None
    }

    fn indices(&self, from: usize, to: usize) -> (usize, usize) {
        let mut place = 0;
        let mut i = 0;
        while i < self.runs.len() && place < from {
            place += self.runs[i].length;
            i += 1;
        }
        let mut j = i;
        while j < self.runs.len() && place < to {
            place += self.runs[j].length;
            j += 1;
        }
        (i, j)
    }
}

fn split(
    run: &Run,
    start: usize,
    input: &[u16],
    letters: Option<&NineKeyLetters>,
    kept: impl Fn(usize) -> bool,
) -> Vec<Run> {
    (start..start + run.length)
        .filter(|&p| kept(p))
        .map(|place| {
            let c = input[place];
            let keys = match letters {
                Some(l) if a_to_z(c) => vec![l.key(c)],
                _ => key_of(c),
            };
            // the letters of a syllable taken were picked, not tapped
            Run::new(1, keys, run.glided, run.multi_tap)
        })
        .collect()
}
