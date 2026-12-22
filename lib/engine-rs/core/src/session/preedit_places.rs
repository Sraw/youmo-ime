// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::text::Text;

/// `PreeditPlaces`: where in the input each place of a preedit is.
#[derive(Clone, Debug)]
pub struct PreeditPlaces {
    rest_at: usize,
    in_input: Vec<usize>,
    /// Each piece picked: where its text ends in the preedit.
    pub pieces: Vec<usize>,
    /// The syllables shown, each its first and last place and where it starts in the input.
    pub syllables: Vec<(usize, usize, usize)>,
}

impl PreeditPlaces {
    /// Where the syllable a tap at [at] falls in, or right after, starts in the input.
    pub fn syllable_at(&self, at: usize) -> Option<usize> {
        let within = |after: usize| self.syllables.iter().find(|&&(a, b, _)| a <= at && at <= b + after);
        within(0).or_else(|| within(1)).map(|&(_, _, start)| start)
    }

    pub fn none() -> Self {
        PreeditPlaces { rest_at: 0, in_input: vec![0], pieces: Vec::new(), syllables: Vec::new() }
    }

    /// The piece picked whose text place [at] is on, its end taken as its own: a tap anywhere on a word picked is
    /// after it.
    pub fn piece_at(&self, at: usize) -> Option<usize> {
        if at > self.rest_at {
            return None;
        }
        self.pieces.iter().position(|&end| at <= end)
    }

    pub fn input_at(&self, at: usize, read_from: usize) -> usize {
        if at <= self.rest_at { read_from } else { self.in_input[(at - self.rest_at).min(self.in_input.len() - 1)] }
    }

    /// `shows`: whether some place of the preedit is input place [place].
    pub fn shows(&self, place: usize) -> bool {
        self.in_input.contains(&place)
    }

    /// `preeditAt`.
    pub fn preedit_at(&self, place: usize) -> usize {
        let first = self.in_input.iter().position(|&p| p >= place);
        self.rest_at + first.unwrap_or(self.in_input.len() - 1)
    }
}

/// `PreeditPlaces.Builder`.
#[derive(Default)]
pub struct PlacesBuilder {
    pub text: Text,
    pub syllables: Vec<(usize, usize, usize)>,
    places: Vec<usize>,
    /// The pieces added marked, first and last place in [text].
    pub marks: Vec<(usize, usize)>,
}

impl PlacesBuilder {
    /// `add`: [shown] for keys [from]..[to], a character a key spread evenly; [whole] every character at [from].
    pub fn add(&mut self, shown: &[u16], from: usize, to: usize, whole: bool) -> &mut Self {
        self.add_marked(shown, from, to, whole, false)
    }

    /// `add` with [marked]: read other than as typed (a slip, a misspelling), drawn so.
    pub fn add_marked(&mut self, shown: &[u16], from: usize, to: usize, whole: bool, marked: bool) -> &mut Self {
        if marked && !shown.is_empty() {
            self.marks.push((self.text.len(), self.text.len() + shown.len() - 1));
        }
        self.text.extend_from_slice(shown);
        for j in 0..shown.len() {
            self.places.push(if whole { from } else { from + (to - from) * j / shown.len() });
        }
        self
    }

    pub fn places(mut self, picked: usize, end: usize) -> (Text, PreeditPlaces) {
        self.places.push(end);
        let syllables = self.syllables.iter().map(|&(a, b, at)| (a + picked, b + picked, at)).collect();
        (self.text, PreeditPlaces { rest_at: picked, in_input: self.places, pieces: Vec::new(), syllables })
    }
}
