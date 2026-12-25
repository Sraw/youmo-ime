// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::text::Text;

/// `PreeditPlaces`: where in the input each place of a preedit is.
#[derive(Clone, Debug)]
pub struct PreeditPlaces {
    rest_at: usize,
    in_input: Vec<usize>,
    // where a tap goes: as [in_input], but within what one key shows to the nearer end
    tapped: Vec<usize>,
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
        PreeditPlaces { rest_at: 0, in_input: vec![0], tapped: vec![0], pieces: Vec::new(), syllables: Vec::new() }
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
        if at <= self.rest_at { read_from } else { self.tapped[(at - self.rest_at).min(self.tapped.len() - 1)] }
    }

    /// `shows`: whether some place of the preedit is input place [place], and not the start, drawn there already.
    pub fn shows(&self, place: usize) -> bool {
        self.in_input.contains(&place) && self.in_input[0] != place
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
    tapped: Vec<usize>,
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
        self.show(shown, marked);
        for j in 0..shown.len() {
            let place = if whole { from } else { from + (to - from) * j / shown.len() };
            self.places.push(place);
            self.tapped.push(place);
        }
        self
    }

    /// `add_marked` for a 双拼 syllable from [from]: its first [cut] letters are its initial's, the rest those of the
    /// keys at [last]..[to].
    pub fn add_cut(
        &mut self,
        shown: &[u16],
        from: usize,
        last: usize,
        to: usize,
        cut: usize,
        marked: bool,
    ) -> &mut Self {
        self.show(shown, marked);
        // an initial taken off the bar stands in the input as its letters and a separator
        let letters = last - from - 1;
        for j in 0..shown.len() {
            let (start, length, before, after) =
                if j < cut { (0, cut, from, last) } else { (cut, shown.len() - cut, last, to) };
            let own = j < cut && letters > 1;
            let place = if own { from + j * letters / cut } else { before };
            self.places.push(place);
            self.tapped.push(match j {
                // before the syllable, not after a first key that shows nothing
                0 => from,
                _ if own || 2 * (j - start) <= length => place,
                _ => after,
            });
        }
        self
    }

    fn show(&mut self, shown: &[u16], marked: bool) {
        if marked && !shown.is_empty() {
            self.marks.push((self.text.len(), self.text.len() + shown.len() - 1));
        }
        self.text.extend_from_slice(shown);
    }

    pub fn places(mut self, picked: usize, end: usize) -> (Text, PreeditPlaces) {
        self.places.push(end);
        self.tapped.push(end);
        let syllables = self.syllables.iter().map(|&(a, b, at)| (a + picked, b + picked, at)).collect();
        let (in_input, tapped) = (self.places, self.tapped);
        (self.text, PreeditPlaces { rest_at: picked, in_input, tapped, pieces: Vec::new(), syllables })
    }
}
