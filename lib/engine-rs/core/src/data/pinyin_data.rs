// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{BitPacked, DataError, DataFile, NgramModel, Result, ToneTable, ensure, rdf32};
use crate::pinyin::syllables;
use crate::reading::CharReadings;
use std::collections::HashMap;

/// 256 floats a byte picks from: `Quantizer.decodeTable`.
pub fn decode_table(b: &[u8]) -> Result<[f32; 256]> {
    ensure!(b.len() == 1024, "codebook of {} bytes", b.len());
    let mut t = [0f32; 256];
    for (i, v) in t.iter_mut().enumerate() {
        *v = rdf32(b, i * 4);
        ensure!(v.is_finite(), "codebook holds a non-finite value");
    }
    Ok(t)
}

/// The words by id, UTF-16 as the Kotlin `StringTable` keeps them.
pub struct Vocabulary<'a> {
    offsets: BitPacked<'a>,
    chars: &'a [u8],
}

impl<'a> Vocabulary<'a> {
    pub fn new(offsets: BitPacked<'a>, chars: &'a [u8]) -> Result<Self> {
        ensure!(chars.len() % 2 == 0, "string table of {} bytes", chars.len());
        offsets.check_runs("string offsets", 0, (chars.len() / 2) as i32)?;
        Ok(Vocabulary { offsets, chars })
    }

    pub fn size(&self) -> usize {
        self.offsets.size - 1
    }

    /// In UTF-16 units.
    #[inline]
    pub fn length(&self, id: usize) -> usize {
        (self.offsets.get(id + 1) - self.offsets.get(id)) as usize
    }

    #[inline]
    pub fn char_at(&self, id: usize, at: usize) -> u16 {
        let o = (self.offsets.get(id) as usize + at) * 2;
        u16::from_le_bytes([self.chars[o], self.chars[o + 1]])
    }

    /// The word's UTF-16, little-endian, as stored.
    #[inline]
    pub fn utf16_bytes(&self, id: usize) -> &'a [u8] {
        let (start, end) = (self.offsets.get(id) as usize, self.offsets.get(id + 1) as usize);
        &self.chars[start * 2..end * 2]
    }

    pub fn utf16(&self, id: usize) -> Vec<u16> {
        let mut out = Vec::with_capacity(self.length(id));
        self.push_utf16(id, &mut out);
        out
    }

    pub fn push_utf16(&self, id: usize, out: &mut Vec<u16>) {
        let (start, end) = (self.offsets.get(id) as usize, self.offsets.get(id + 1) as usize);
        out.extend(self.chars[start * 2..end * 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])));
    }

    pub fn word(&self, id: usize) -> String {
        String::from_utf16_lossy(&self.utf16(id))
    }

    /// Whether the word's UTF-16 starts with [prefix].
    pub fn starts_with(&self, id: usize, prefix: &[u16]) -> bool {
        self.length(id) >= prefix.len() && prefix.iter().enumerate().all(|(k, &c)| self.char_at(id, k) == c)
    }
}

/// The dictionary: a trie by syllable id, nodes breadth-first, each node's words most likely first with a
/// quantized weight per reading (`PinyinDictionary` of `engine/data/PinyinData.kt`).
pub struct PinyinDictionary<'a> {
    syllables: BitPacked<'a>,
    child_start: BitPacked<'a>,
    word_start: BitPacked<'a>,
    words: BitPacked<'a>,
    weights: &'a [u8],
    weight_table: [f32; 256],
}

impl<'a> PinyinDictionary<'a> {
    pub const ROOT: i32 = 0;

    pub fn new(
        vocabulary_size: usize,
        syllables: BitPacked<'a>,
        child_start: BitPacked<'a>,
        word_start: BitPacked<'a>,
        words: BitPacked<'a>,
        weights: &'a [u8],
        weight_table: [f32; 256],
        syllable_count: usize,
    ) -> Result<Self> {
        let nodes = syllables.size;
        ensure!(
            nodes >= 1 && child_start.size == nodes + 1 && word_start.size == nodes + 1,
            "dictionary arrays disagree on their sizes"
        );
        ensure!(weights.len() == words.size, "dictionary weights disagree with its words");
        child_start.check_runs("dictionary children", 1, nodes as i32)?;
        for node in 0..nodes {
            ensure!(child_start.get(node) as usize > node, "dictionary node {node} precedes its parent");
        }
        word_start.check_runs("dictionary words", 0, words.size as i32)?;
        words.check_below("dictionary words", vocabulary_size as i32)?;
        syllables.check_below("dictionary syllables", syllable_count as i32)?;
        Ok(PinyinDictionary { syllables, child_start, word_start, words, weights, weight_table })
    }

    pub fn node_count(&self) -> usize {
        self.syllables.size
    }

    #[inline]
    pub fn syllable(&self, node: i32) -> i32 {
        self.syllables.get(node as usize)
    }

    #[inline]
    pub fn first_child(&self, node: i32) -> i32 {
        self.child_start.get(node as usize)
    }

    #[inline]
    pub fn child_count(&self, node: i32) -> i32 {
        self.child_start.get(node as usize + 1) - self.child_start.get(node as usize)
    }

    /// The first child from [next] (before [end]) whose syllable is not below [syllable]: a walk, for children
    /// read in syllable order.
    #[inline]
    pub fn child_from(&self, next: i32, end: i32, syllable: i32) -> i32 {
        let mut at = next;
        while at < end && self.syllables.get(at as usize) < syllable {
            at += 1;
        }
        at
    }

    /// [node]'s child by [syllable], or -1.
    #[inline]
    pub fn child(&self, node: i32, syllable: i32) -> i32 {
        let from = self.child_start.get(node as usize) as usize;
        let to = self.child_start.get(node as usize + 1) as usize;
        let at = self.syllables.lower_bound(from, to, syllable);
        if at < to && self.syllables.get(at) == syllable { at as i32 } else { -1 }
    }

    #[inline]
    pub fn word_count(&self, node: i32) -> i32 {
        self.word_start.get(node as usize + 1) - self.word_start.get(node as usize)
    }

    #[inline]
    pub fn word(&self, node: i32, index: i32) -> i32 {
        self.words.get((self.word_start.get(node as usize) + index) as usize)
    }

    #[inline]
    pub fn weight(&self, node: i32, index: i32) -> f32 {
        self.weight_at(self.word_start.get(node as usize) + index)
    }

    /// Where [node]'s words start in the flat word list.
    #[inline]
    pub fn words_of(&self, node: i32) -> i32 {
        self.word_start.get(node as usize)
    }

    #[inline]
    pub fn word_at(&self, at: i32) -> i32 {
        self.words.get(at as usize)
    }

    #[inline]
    pub fn weight_at(&self, at: i32) -> f32 {
        self.weight_table[self.weights[at as usize] as usize]
    }
}

pub mod section {
    pub const META: i32 = 1;
    pub const VOCAB_OFFSETS: i32 = 2;
    pub const VOCAB_CHARS: i32 = 3;
    pub const DICT_SYLLABLE: i32 = 4;
    pub const DICT_CHILD_START: i32 = 5;
    pub const DICT_WORD_START: i32 = 6;
    pub const DICT_WORDS: i32 = 7;
    pub const DICT_WEIGHT: i32 = 20;
    pub const DICT_WEIGHT_CODEBOOK: i32 = 21;
    pub const WORD_LAYER: i32 = 22;
    pub const TONE_CHAR_KEYS: i32 = 23;
    pub const TONE_CHAR: i32 = 24;
    pub const TONE_WORDS: i32 = 25;
    pub const TONE_WORD_START: i32 = 26;
    pub const TONE_SYLLABLES: i32 = 27;
    pub const TONE_TONES: i32 = 28;
    pub const READING_CHARS: i32 = 29;
    pub const READING_START: i32 = 30;
    pub const READING_SYLLABLES: i32 = 31;
    pub const READING_TONES: i32 = 32;
    pub const READING_EXAMPLE_START: i32 = 33;
    pub const READING_EXAMPLES: i32 = 34;
}

/// The dictionary's layers by [names] and each word's, for [`LayerPrior`](crate::lattice::LayerPrior). A word in
/// several is of the first.
pub struct WordLayers<'a> {
    pub names: Vec<String>,
    packed: Option<BitPacked<'a>>,
    pub words: usize,
}

impl<'a> WordLayers<'a> {
    pub const BASE: &'static str = "base";
    pub const NEW: &'static str = "new";

    pub fn new(names: Vec<String>, packed: Option<BitPacked<'a>>, words: usize) -> Result<Self> {
        ensure!(!names.is_empty() && names.iter().all(|n| !n.is_empty()), "layer names {}", names.join(","));
        if let Some(p) = &packed {
            ensure!(p.size == words, "layers for {} of {words} words", p.size);
            // here, not in layer(): that runs for every word scored and must not fail on a key press
            p.check_below("word layers", names.len() as i32)?;
        }
        Ok(WordLayers { names, packed, words })
    }

    pub fn count(&self) -> usize {
        self.names.len()
    }

    #[inline]
    pub fn layer(&self, word: i32) -> usize {
        match &self.packed {
            Some(p) if word >= 0 && (word as usize) < p.size => p.get(word as usize) as usize,
            _ => 0,
        }
    }
}

/// `pinyin.data`'s parts: the vocabulary, the dictionary, the language model and the word layers that decoding
/// reads, and the tones and each character's readings.
pub struct PinyinData<'a> {
    pub vocabulary: Vocabulary<'a>,
    pub dictionary: PinyinDictionary<'a>,
    pub model: NgramModel<'a>,
    pub layers: WordLayers<'a>,
    pub tones: ToneTable<'a>,
    pub char_readings: CharReadings<'a>,
    /// `misreadings`: words often misread, by text (meta `misread.<word>`).
    pub misreadings: HashMap<String, Misreading>,
    /// What tells its file from any other.
    pub identity: u32,
}

/// `Misreadings`: a word often misread, its true [reading] (toned, syllables apart by spaces) and the toneless
/// [misread] ones it may be typed by.
#[derive(Clone, Debug, PartialEq)]
pub struct Misreading {
    pub word: String,
    pub reading: String,
    pub misread: Vec<String>,
}

impl Misreading {
    pub const META_PREFIX: &'static str = "misread.";

    /// `Misreadings.fromMeta`.
    pub fn from_meta(word: &str, value: &str) -> Option<Misreading> {
        let parts: Vec<&str> = value.split('\t').collect();
        let [reading, misread] = parts[..] else { return None };
        Some(Misreading {
            word: word.to_string(),
            reading: reading.to_string(),
            misread: misread.split(',').map(str::to_string).collect(),
        })
    }
}

impl<'a> PinyinData<'a> {
    /// `PinyinData.VERSION`: bumped on any layout change.
    pub const VERSION: u32 = 4;

    /// [verify]: check every section's checksum first. The app opens it without (`EngineAssets.pinyinData`): the
    /// pack is signed and checked as it is imported.
    pub fn open(buf: &'a [u8], verify: bool) -> Result<Self> {
        use section::*;
        let file = DataFile::open(buf, DataFile::KIND_PINYIN, Self::VERSION, verify)?;
        let meta = file.meta(META)?;
        // Kotlin's toIntOrNull: a value past an Int is missing, not wrapped
        let int = |key: &str| -> Result<i32> {
            meta.get(key).and_then(|v| v.parse::<i32>().ok()).ok_or_else(|| DataError(format!("meta {key} missing")))
        };
        let long = |key: &str| meta.get(key).and_then(|v| v.parse::<i64>().ok());
        let (count, checksum) =
            (i64::from(int("syllables.count").unwrap_or(-1)), long("syllables.checksum").unwrap_or(-1));
        ensure!(
            syllables().matches(count, checksum),
            "built for a different syllable table ({count} syllables, checksum {checksum})"
        );
        let vocabulary = Vocabulary::new(file.bit_packed(VOCAB_OFFSETS)?, file.section(VOCAB_CHARS)?)?;
        let dictionary = PinyinDictionary::new(
            vocabulary.size(),
            file.bit_packed(DICT_SYLLABLE)?,
            file.bit_packed(DICT_CHILD_START)?,
            file.bit_packed(DICT_WORD_START)?,
            file.bit_packed(DICT_WORDS)?,
            file.section(DICT_WEIGHT)?,
            decode_table(file.section(DICT_WEIGHT_CODEBOOK)?)?,
            syllables().count(),
        )?;
        let model = NgramModel::new(&file, int("lm.vocabulary")?, int("lm.unknown")?, verify)?;
        ensure!(model.vocabulary_size as usize <= vocabulary.size(), "the model has more words than the vocabulary");
        let names: Vec<String> = match meta.get("layers") {
            Some(l) => l.split(',').map(str::to_string).collect(),
            None => vec![WordLayers::BASE.to_string()],
        };
        // asked for, not has(): a damaged section table loses a section and still passes its checksums
        let packed = if names.len() > 1 { Some(file.bit_packed(WORD_LAYER)?) } else { None };
        let layers = WordLayers::new(names, packed, vocabulary.size())?;
        let tones = ToneTable::new(
            file.bit_packed(TONE_CHAR_KEYS)?,
            file.section(TONE_CHAR)?,
            file.bit_packed(TONE_WORDS)?,
            file.bit_packed(TONE_WORD_START)?,
            file.bit_packed(TONE_SYLLABLES)?,
            file.section(TONE_TONES)?,
        )?;
        let char_readings = CharReadings::new(
            file.bit_packed(READING_CHARS)?,
            file.bit_packed(READING_START)?,
            file.bit_packed(READING_SYLLABLES)?,
            file.section(READING_TONES)?,
            file.bit_packed(READING_EXAMPLE_START)?,
            file.bit_packed(READING_EXAMPLES)?,
            vocabulary.size(),
        )?;
        let misreadings = meta
            .iter()
            .filter_map(|(key, value)| {
                let word = key.strip_prefix(Misreading::META_PREFIX)?;
                Some((word.to_string(), Misreading::from_meta(word, value)?))
            })
            .collect();
        Ok(PinyinData {
            vocabulary,
            dictionary,
            model,
            layers,
            tones,
            char_readings,
            misreadings,
            identity: DataFile::identity(buf),
        })
    }
}
