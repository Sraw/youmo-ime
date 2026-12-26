// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the app asks of the words outside typing (`LexiconFacade.kt`, `EnglishLexicon.kt` and `EngineAssets`' readers):
//! how the dictionary reads a text, its word splits and likelihood, characters' readings, 生僻字屏蔽's answers and
//! grid, English's words; and removing the user's words.

use super::assets::EngineAssets;
use super::engines::Engines;
use super::lexicon::entry_of;
use super::{UserWord, UserWordKind};
use crate::lattice::{ModelScores, TextWords};
use crate::learn::imported::spelled;
use crate::text::{Text, code_points, lossy, u16s};
use crate::user::RareGrid;
use crate::user::imports::word_text;
use std::collections::{BTreeSet, HashMap, HashSet};

/// `EngineAssets.MAX_WORD_CHARS`: longer texts are no word.
pub const MAX_WORD_CHARS: usize = 32;
/// `EngineAssets.MAX_PIECE_CHARS`: no dictionary word is longer.
pub const MAX_PIECE_CHARS: usize = 8;

/// `EngineAssets.pinyinsOf`: how the dictionary reads each of [texts], fewest words, space-separated; None if a
/// character is in none. [stray_first] walks the unread pieces again from every root child (了 liao in 了解).
pub fn pinyins_of(assets: &EngineAssets, texts: &[Text], stray_first: bool) -> HashMap<Text, Option<Text>> {
    let offsets: Vec<(Text, Option<Vec<usize>>)> = texts.iter().map(|t| (t.clone(), offsets_of(t))).collect();
    let (dictionary, vocabulary) = (&assets.pinyin.dictionary, &assets.pinyin.vocabulary);
    let mut readings = word_text::readings(dictionary, vocabulary, &pieces_of(offsets.iter(), 1), false);
    if stray_first {
        let unread = offsets.iter().filter(|(t, _)| !readings.contains_key(t));
        let missed: BTreeSet<Text> = pieces_of(unread, 2).into_iter().filter(|p| !readings.contains_key(p)).collect();
        if !missed.is_empty() {
            readings.extend(word_text::readings(dictionary, vocabulary, &missed, true));
        }
    }
    offsets.into_iter().map(|(t, at)| (t.clone(), at.and_then(|at| reading(&t, &at, &readings)))).collect()
}

// each character's start, and the end; None for no text or one too long
fn offsets_of(text: &[u16]) -> Option<Vec<usize>> {
    let mut at: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < text.len() {
        at.push(i);
        let pair = (0xD800..0xDC00).contains(&text[i]) && i + 1 < text.len() && (0xDC00..0xE000).contains(&text[i + 1]);
        i += if pair { 2 } else { 1 };
    }
    if at.is_empty() || at.len() > MAX_WORD_CHARS {
        return None;
    }
    at.push(text.len());
    Some(at)
}

// `piecesOf`: every piece of [least] to [MAX_PIECE_CHARS] characters of each text
fn pieces_of<'a>(offsets: impl Iterator<Item = &'a (Text, Option<Vec<usize>>)>, least: usize) -> BTreeSet<Text> {
    let mut pieces = BTreeSet::new();
    for (text, at) in offsets {
        let Some(at) = at else { continue };
        for i in 0..at.len().saturating_sub(least) {
            for j in i + least..=(at.len() - 1).min(i + MAX_PIECE_CHARS) {
                pieces.insert(text[at[i]..at[j]].to_vec());
            }
        }
    }
    pieces
}

// `reading`: as few dictionary words as make [text] up
fn reading(text: &[u16], at: &[usize], readings: &std::collections::BTreeMap<Text, Vec<i32>>) -> Option<Text> {
    let chars = at.len() - 1;
    let mut fewest = vec![i32::MAX; chars + 1];
    let mut from = vec![0; chars + 1];
    fewest[0] = 0;
    for j in 1..=chars {
        for i in 0..j {
            if fewest[i] == i32::MAX || !readings.contains_key(&text[at[i]..at[j]]) {
                continue;
            }
            if fewest[i] + 1 < fewest[j] {
                fewest[j] = fewest[i] + 1;
                from[j] = i;
            }
        }
    }
    if fewest[chars] == i32::MAX {
        return None;
    }
    let mut syllables: Vec<i32> = Vec::new();
    let mut j = chars;
    while j > 0 {
        let i = from[j];
        let mut piece = readings[&text[at[i]..at[j]]].clone();
        piece.extend(syllables);
        syllables = piece;
        j = i;
    }
    Some(spelled(&syllables))
}

fn text_words<'d>(assets: &EngineAssets<'d>) -> TextWords<'d, 'd, ModelScores<'d, 'd>> {
    let model = &assets.pinyin.model;
    TextWords::new(model, assets.index, ModelScores(model))
}

// `beyondBasic`: the beyond-BMP code points of [text]
pub(super) fn beyond_basic(text: &[u16], into: &mut HashSet<i32>) {
    into.extend(code_points(text).filter(|&c| c >= 0x10000).map(|c| c as i32));
}

impl<'d> Engines<'d> {
    /// `pinyinOf`: how the dictionary reads [text], a first character read as a word keeping that reading.
    pub fn pinyin_of(&mut self, text: &[u16]) -> Option<Text> {
        self.pinyins_of(&[text.to_vec()]).remove(text).flatten()
    }

    /// `pinyinsOf`: one dictionary walk for all, plus one for the misses.
    pub fn pinyins_of(&mut self, texts: &[Text]) -> HashMap<Text, Option<Text>> {
        pinyins_of(&self.parts.assets, texts, true)
    }

    /// `wordBoundaries`: likeliest word splits, long words split again.
    pub fn word_boundaries(&mut self, texts: &[Text]) -> HashMap<Text, Vec<usize>> {
        let words = text_words(&self.parts.assets);
        texts.iter().map(|t| (t.clone(), words.boundaries_split_long(t))).collect()
    }

    /// `logProbs`: log10 P under the pinyin model, for ranking what voice heard.
    pub fn log_probs(&mut self, texts: &[Text]) -> Vec<f32> {
        let words = text_words(&self.parts.assets);
        texts.iter().map(|t| words.log_prob_after(t, &[])).collect()
    }

    /// `charSyllables`: each character's readings, a traditional one read through its simplified.
    pub fn char_syllables(&mut self) -> HashMap<u32, Vec<i32>> {
        let assets = &self.parts.assets;
        let data = assets.pinyin;
        let by_char = assets
            .shelf()
            .map(|s| s.char_readings())
            .unwrap_or_else(|| std::rc::Rc::new(crate::lattice::char_readings_of(&data.dictionary, &data.vocabulary)));
        assets.simplified.get().with_traditional(&by_char.to_map())
    }

    /// `charReading`: likeliest first, `zhang/chang`; empty for none.
    pub fn char_reading(&mut self, c: &str) -> String {
        self.parts.assets.char_reading(c)
    }

    /// `withheld`: [text] blocked or held back by 生僻字屏蔽, what traditional output does not write.
    pub fn withheld(&mut self, text: &[u16]) -> bool {
        self.parts.lexicon.borrow_mut().withheld(text)
    }

    /// Whether 生僻字屏蔽 holds nothing back: [rare_held](Self::rare_held) then answers none, so a host need not send
    /// its texts.
    pub fn rare_holds_none(&mut self) -> bool {
        self.parts.lexicon.borrow_mut().gate().none
    }

    /// `rareHeld`: which of [texts] have a character 生僻字屏蔽 holds back now, in their order.
    pub fn rare_held(&mut self, texts: &[Text]) -> Vec<Text> {
        let gate = self.parts.lexicon.borrow_mut().gate();
        if gate.none {
            return Vec::new();
        }
        texts.iter().filter(|t| gate.holds(t)).cloned().collect()
    }

    /// `rareGrid`: 生僻字屏蔽's grid of characters the readings know, beyond-BMP ones only where dictionary, tables,
    /// parts or the user's words have them; None without levels.
    pub fn rare_grid(&mut self) -> Option<RareGrid> {
        let assets = self.parts.assets.clone();
        let levels = assets.char_levels()?;
        let home = {
            let mut learner = self.parts.learner.borrow_mut();
            self.parts.lexicon.borrow_mut().user(&mut learner)
        };
        let vocabulary = &assets.pinyin.vocabulary;
        let mut single: Vec<i32> = Vec::new();
        let mut typed: HashSet<i32> = HashSet::new();
        for id in 0..vocabulary.size() {
            let word: Text = (0..vocabulary.length(id)).map(|i| vocabulary.char_at(id, i)).collect();
            let pair = word.len() == 2 && (0xD800..0xDC00).contains(&word[0]) && (0xDC00..0xE000).contains(&word[1]);
            if word.len() == 1 || pair {
                single.push(code_points(&word).next().expect("a character") as i32);
            }
            beyond_basic(&word, &mut typed);
        }
        if let Some(shelf) = assets.shelf() {
            shelf.beyond_basic(&mut typed, &|e| assets.tell(e));
        }
        for c in assets.chaizi_chars() {
            beyond_basic(&u16s(&c), &mut typed);
        }
        if let Some(side) = home.borrow().as_ref() {
            // merged dictionaries are not listed, only as the user picks or blocks their words
            if let Some(file) = side.model.dictionary_file() {
                for place in 0..file.size {
                    beyond_basic(&file.text(place), &mut typed);
                }
            }
            for t in side.model.listed_texts().iter().chain(&side.model.own_texts()) {
                beyond_basic(t, &mut typed);
            }
        }
        let strokes: Vec<i32> = assets.strokes().map(|s| s.code_points().collect()).unwrap_or_default();
        let readings = &assets.pinyin.char_readings;
        Some(RareGrid::copy(&levels, readings, single.into_iter().chain(strokes), |c| typed.contains(&c)))
    }

    /// `removeWords`: each list written once; sessions remade. What the disk refuses stays
    /// ([only_kept](Self::only_kept)).
    pub fn remove_words(&mut self, words: &[UserWord]) {
        self.only_kept(|e| {
            let mut learner = e.parts.learner.borrow_mut();
            e.parts.lexicon.borrow_mut().remove_words(words, &mut learner);
        });
        self.drop_sessions();
        self.forgotten();
    }

    /// The user's words as the lines [import_words](Self::import_words) reads back (no app exports them so): added `幽默 you'mo`, learned with `~` and a count, blocked with `!`.
    pub fn export_words(&mut self) -> Vec<String> {
        let mut learner = self.parts.learner.borrow_mut();
        self.parts.lexicon.borrow_mut().export_words(&mut learner)
    }

    /// `EnglishLexicon.words`: typed lately or kept, most typed first; added ones [UserWordKind::Added].
    pub fn english_words(&mut self) -> Vec<UserWord> {
        let user = self.parts.learner.borrow_mut().english_user();
        let kept = user.never_corrected_words();
        let added = user.added_words();
        let mut words: Vec<UserWord> = user
            .words()
            .into_iter()
            .chain(kept.iter().cloned())
            .map(|w| {
                let kind = if added.contains(&w) { UserWordKind::Added } else { UserWordKind::Learned };
                let mut u = UserWord::new(w.clone(), Text::new(), kind);
                u.count = user.count(&w);
                u.never_corrected = kept.contains(&w);
                u
            })
            .collect();
        words.sort_by(|a, b| crate::util::java_compare(b.count, a.count).then_with(|| a.text.cmp(&b.text)));
        // a set's union in Kotlin: a word counted and kept is listed once
        words.dedup_by(|a, b| a.text == b.text);
        words
    }

    /// `EnglishLexicon.add`: false for what English cannot type.
    pub fn add_english_word(&mut self, text: &[u16]) -> bool {
        if !crate::english::text::is_word(text) {
            return false;
        }
        self.parts.learner.borrow_mut().english_user().add(text);
        true
    }

    /// `EnglishLexicon.forget`: counts, pairs and the never-corrected mark.
    pub fn forget_english_words(&mut self, texts: &[Text]) {
        self.only_kept(|e| e.parts.learner.borrow_mut().english_user().forget_all(texts));
    }

    /// [remove] with what the disk refuses of it left undone: gone from memory alone, a word is back at the next start,
    /// off the list meanwhile. Whether it took all.
    pub(super) fn only_kept<T>(&mut self, remove: impl FnOnce(&mut Self) -> T) -> (T, bool) {
        let set = |e: &mut Self, on| {
            e.parts.lexicon.borrow_mut().set_only_kept(on);
            let log = e.parts.learner.borrow_mut().log();
            super::learner::locked(&log).only_kept = on;
        };
        let refused = self.refused();
        set(self, true);
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| remove(self)));
        set(self, false);
        match done {
            Ok(done) => (done, self.refused() == refused),
            Err(e) => std::panic::resume_unwind(e),
        }
    }

    /// Changes to the user's words the disk did not take, so far.
    pub(super) fn refused(&mut self) -> usize {
        let log = self.parts.learner.borrow_mut().log();
        let learned = super::learner::locked(&log).refused();
        learned + self.parts.lexicon.borrow_mut().refused()
    }

    /// `EnglishLexicon.restoreCorrection`: corrected again, counts and pairs kept.
    pub fn restore_english_correction(&mut self, texts: &[Text]) {
        self.parts.learner.borrow_mut().english_user().restore_correction(texts);
    }
}

/// The entries of [words] of [kind] as their lists keep them.
pub fn entries_of(words: &[UserWord], kind: UserWordKind) -> Vec<crate::user::Entry> {
    words.iter().filter(|w| w.kind == kind).filter_map(entry_of).collect()
}

/// A text for a dump line.
pub fn shown(t: &[u16]) -> String {
    lossy(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    // an import's thousands of long lines with no pinyin: not every piece of each is looked up
    #[test]
    fn a_long_texts_pieces_are_no_longer_than_the_longest_word() {
        let text: Text = (0x4E00..0x4E00 + 30).collect();
        let of = [(text.clone(), offsets_of(&text))];
        for (least, count) in [(1, 8 * 30 - 28), (2, 7 * 30 - 28)] {
            let pieces = pieces_of(of.iter(), least);
            assert!(pieces.iter().all(|p| (least..=MAX_PIECE_CHARS).contains(&p.len())));
            assert_eq!(pieces.len(), count);
        }
    }
}
