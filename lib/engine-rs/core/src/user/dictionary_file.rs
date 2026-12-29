// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::Entry;
use crate::data::{BitPacked, DataError, DataFile, EliasFano, Result, rd32};
use crate::pinyin::syllables;
use crate::text::Text;

pub const ROOT: i32 = 0;
pub const VERSION: u32 = 2;
pub const KIND_USER_DICTIONARY: u32 = 4;
pub const META: i32 = 0;
pub(crate) const TEXT_START: i32 = 1;
pub(crate) const CHARS: i32 = 2;
pub(crate) const SYL_START: i32 = 3;
pub(crate) const SYLLABLES: i32 = 4;
pub(crate) const SCORES: i32 = 5;
pub(crate) const TEXT_PLACES: i32 = 6;
pub(crate) const TEXT_BUCKETS: i32 = 7;
pub(crate) const FIRST_CHILD: i32 = 8;
pub(crate) const NODE_SYLLABLE: i32 = 9;
pub(crate) const WORD_START: i32 = 10;
pub(crate) const SCORE_BOOK: i32 = 11;
pub(crate) const SCORES_BOOK: &str = "book";
pub(crate) const SCORES_LINEAR: &str = "linear";
pub(crate) const CODE_MASK: i32 = 0xffff;
/// `DictionaryCompiler.MAX_SYLLABLES`.
pub const MAX_SYLLABLES: usize = 32;

/// Java's `String.hashCode` over UTF-16.
pub fn java_hash(text: &[u16]) -> i32 {
    text.iter().fold(0i32, |h, &c| h.wrapping_mul(31).wrapping_add(c as i32))
}

/// `DictionaryCompiler.slot`: a text's hash bucket.
pub fn slot(hash: i32, hash_size: i32) -> i32 {
    let mut h = hash.wrapping_mul(-0x61c8_8647);
    h ^= ((h as u32) >> 16) as i32;
    h & (hash_size - 1)
}

/// The user's merged dictionaries, compiled once (`DictionaryFile`): a word is a place, its text, syllables and score
/// (log10, 0 for its source's best). Places below [trie_words] are in a breadth-first trie (a node's words a run, best
/// first); those above are words the [base] has, found by text only.
#[derive(Clone)]
pub struct DictionaryFile<'a> {
    pub size: i32,
    pub trie_words: i32,
    pub nodes: i32,
    pub stamp: String,
    pub base: String,
    text_start: BitPacked<'a>,
    chars: &'a [u8],
    syl_start: BitPacked<'a>,
    syllable_ids: &'a [u8],
    scores: &'a [u8],
    book: &'a [u8],
    linear: bool,
    floor: f32,
    text_places: BitPacked<'a>,
    text_buckets: EliasFano<'a>,
    first_child: BitPacked<'a>,
    node_syl: BitPacked<'a>,
    word_start: BitPacked<'a>,
    hash_size: i32,
}

fn fail<T>(what: impl std::fmt::Display) -> Result<T> {
    Err(DataError(format!("dictionary file: {what}")))
}

impl<'a> DictionaryFile<'a> {
    /// [verify] reads it through for every section's checksum and bound.
    pub fn open(buf: &'a [u8], verify: bool) -> Result<Self> {
        Self::read(buf, verify).map_err(|e| {
            if e.0.starts_with("dictionary file: ") { e } else { DataError(format!("dictionary file: {}", e.0)) }
        })
    }

    fn read(buf: &'a [u8], verify: bool) -> Result<Self> {
        let file = DataFile::open(buf, KIND_USER_DICTIONARY, VERSION, verify)?;
        let meta = file.meta(META)?;
        let int = |key: &str| -> Result<i32> {
            match meta.get(key).and_then(|v| v.parse::<i32>().ok()) {
                Some(v) => Ok(v),
                None => fail(format!("no {key}")),
            }
        };
        let checksum = meta.get("syllableChecksum").and_then(|v| v.parse::<i64>().ok()).unwrap_or(-1);
        if !syllables().matches(int("syllableCount")? as i64, checksum) {
            return fail("of other syllables");
        }
        let size = int("words")?;
        let trie_words = int("trieWords")?;
        let nodes = int("nodes")?;
        let hash_size = int("hashSize")?;
        let power_of_two = hash_size > 0 && hash_size & (hash_size - 1) == 0;
        // size + 1 and nodes + 1 below must not overflow
        if !(0..=size).contains(&trie_words) || !(1..i32::MAX).contains(&nodes) || size == i32::MAX || !power_of_two {
            return fail("bad counts");
        }
        let section = |id: i32, bytes: i64| -> Result<&'a [u8]> {
            let s = file.section(id)?;
            if s.len() as i64 != bytes {
                return fail(format!("section {id} of {} bytes, not {bytes}", s.len()));
            }
            Ok(s)
        };
        let packed = |id: i32, count: i32| -> Result<BitPacked<'a>> {
            let p = file.bit_packed(id)?;
            if p.size as i64 != count as i64 {
                return fail(format!("section {id} of {} values, not {count}", p.size));
            }
            Ok(p)
        };
        let text_start = packed(TEXT_START, size + 1)?;
        let chars = section(CHARS, 2 * int("chars")? as i64)?;
        let syl_start = packed(SYL_START, size - trie_words + 1)?;
        let syllable_ids = section(SYLLABLES, 2 * int("syllables")? as i64)?;
        let scores = section(SCORES, 2 * size as i64)?;
        let linear = match meta.get("scores").map(String::as_str) {
            Some(SCORES_BOOK) => false,
            Some(SCORES_LINEAR) => true,
            other => return fail(format!("scores {}", other.unwrap_or("null"))),
        };
        let book = section(SCORE_BOOK, 4 * if linear { 1 } else { int("scoreCodes")? as i64 })?;
        let floor = if linear { f32::from_bits(rd32(book, 0)) } else { 0.0 };
        let text_places = packed(TEXT_PLACES, size)?;
        let text_buckets = file.elias_fano(TEXT_BUCKETS)?;
        if text_buckets.size as i64 != hash_size as i64 + 1 {
            return fail(format!("text buckets of {}, not {}", text_buckets.size, hash_size + 1));
        }
        let first_child = packed(FIRST_CHILD, nodes + 1)?;
        let node_syl = packed(NODE_SYLLABLE, nodes)?;
        let word_start = packed(WORD_START, nodes + 1)?;
        let f = DictionaryFile {
            size,
            trie_words,
            nodes,
            stamp: meta.get("stamp").cloned().unwrap_or_default(),
            base: meta.get("base").cloned().unwrap_or_default(),
            text_start,
            chars,
            syl_start,
            syllable_ids,
            scores,
            book,
            linear,
            floor,
            text_places,
            text_buckets,
            first_child,
            node_syl,
            word_start,
            hash_size,
        };
        if verify {
            f.check_structure()?;
        }
        Ok(f)
    }

    // every index the reads follow checked in bounds: a compiler bug refuses the file, not a panic per key
    fn check_structure(&self) -> Result<()> {
        let count = syllables().count() as i32;
        let bad = |name: &str| fail::<()>(format!("bad structure: {name}"));
        self.text_start.check_runs("text starts", 0, (self.chars.len() / 2) as i32)?;
        self.syl_start.check_runs("syllable starts", 0, (self.syllable_ids.len() / 2) as i32)?;
        if !(0..self.syllable_ids.len() / 2)
            .all(|i| (0..count).contains(&(self.u16_at(self.syllable_ids, i) as i16 as i32)))
        {
            return bad("syllables");
        }
        if !(1..self.nodes).all(|n| self.node_syl.get(n as usize) < count) {
            return bad("node syllables");
        }
        let codes = (self.book.len() / 4) as i32;
        if !self.linear && !(0..self.size).all(|p| (self.u16_at(self.scores, p as usize) as i32) < codes) {
            return bad("score codes");
        }
        self.text_places.check_below("text places", self.size)?;
        self.text_buckets.check_runs("text buckets", 0, self.size)?;
        // breadth first: a node's children after it, so a walk up ends at the root
        let fc = |i: i32| self.first_child.get(i as usize);
        if !(fc(0) == 1.min(self.nodes)
            && fc(self.nodes) == self.nodes
            && (0..self.nodes).all(|n| (n + 1..=fc(n + 1)).contains(&fc(n))))
        {
            return bad("children");
        }
        self.word_start.check_runs("node words", 0, self.trie_words)?;
        // Entry::new panics on an empty text or reading: the root's words would have none
        let ts = |p: i32| self.text_start.get(p as usize);
        let ss = |p: i32| self.syl_start.get(p as usize);
        if !(0..self.size).all(|p| ts(p + 1) > ts(p)) {
            return bad("empty text");
        }
        if !(0..self.size - self.trie_words).all(|p| ss(p + 1) > ss(p))
            || self.word_start.get(1) != self.word_start.get(0)
        {
            return bad("empty reading");
        }
        Ok(())
    }

    fn u16_at(&self, b: &[u8], i: usize) -> u16 {
        u16::from_le_bytes([b[2 * i], b[2 * i + 1]])
    }

    /// How many UTF-16 units [place]'s text has.
    pub fn units(&self, place: i32) -> usize {
        (self.text_start.get(place as usize + 1) - self.text_start.get(place as usize)) as usize
    }

    pub fn unit(&self, place: i32, at: usize) -> u16 {
        self.u16_at(self.chars, self.text_start.get(place as usize) as usize + at)
    }

    pub fn text(&self, place: i32) -> Text {
        let from = self.text_start.get(place as usize) as usize;
        let to = self.text_start.get(place as usize + 1) as usize;
        (from..to).map(|i| self.u16_at(self.chars, i)).collect()
    }

    pub fn length(&self, place: i32) -> i32 {
        if place >= self.trie_words {
            let at = (place - self.trie_words) as usize;
            self.syl_start.get(at + 1) - self.syl_start.get(at)
        } else {
            self.depth(self.node_of(place))
        }
    }

    /// Stored for a word apart; a trie word's walked up its path.
    pub fn syllables(&self, place: i32) -> Vec<i32> {
        if place >= self.trie_words {
            let at = (place - self.trie_words) as usize;
            let from = self.syl_start.get(at) as usize;
            let to = self.syl_start.get(at + 1) as usize;
            return (from..to).map(|i| self.u16_at(self.syllable_ids, i) as i16 as i32).collect();
        }
        let mut path = Vec::with_capacity(MAX_SYLLABLES);
        let mut node = self.node_of(place);
        // a node below ROOT, possible only in a file read unverified, ends the walk too
        while node > ROOT {
            path.push(self.node_syl.get(node as usize));
            node = self.parent_of(node);
        }
        path.reverse();
        path
    }

    pub fn entry(&self, place: i32) -> Entry {
        Entry::new(self.text(place), self.syllables(place))
    }

    /// log10 of the word's weight against its source's best (so ≤ 0); never NaN.
    pub fn score(&self, place: i32) -> f32 {
        let code = self.u16_at(self.scores, place as usize) as i32 & CODE_MASK;
        if !self.linear {
            f32::from_bits(rd32(self.book, code as usize * 4))
        } else if code == CODE_MASK {
            // the best word's code is 0 exactly, not floor * 0 = -0
            0.0
        } else {
            self.floor * (1.0 - code as f32 / CODE_MASK as f32)
        }
    }

    pub fn find(&self, text: &[u16], syllables: &[i32]) -> i32 {
        let mut node = ROOT;
        for &s in syllables {
            node = self.child(node, s);
            if node < 0 {
                break;
            }
        }
        if node >= 0 {
            for p in self.word_start.get(node as usize)..self.word_start.get(node as usize + 1) {
                if self.same_text(p, text) {
                    return p;
                }
            }
        }
        let mut found = -1;
        self.for_each_of_text(text, |p| {
            if found < 0 && p >= self.trie_words && self.same_syllables(p, syllables) {
                found = p;
            }
        });
        found
    }

    pub fn find_entry(&self, entry: &Entry) -> i32 {
        self.find(&entry.text, &entry.syllables)
    }

    pub fn for_each_of_text(&self, text: &[u16], mut visit: impl FnMut(i32)) {
        let (start, end) = self.text_buckets.run(slot(java_hash(text), self.hash_size) as usize);
        for i in start..end {
            let p = self.text_places.get(i as usize);
            if self.same_text(p, text) {
                visit(p);
            }
        }
    }

    pub fn places_of(&self, text: &[u16]) -> Vec<i32> {
        let mut out = Vec::new();
        self.for_each_of_text(text, |p| out.push(p));
        out
    }

    pub fn has_text(&self, text: &[u16]) -> bool {
        let mut found = false;
        self.for_each_of_text(text, |_| found = true);
        found
    }

    pub fn child(&self, node: i32, syllable: i32) -> i32 {
        let mut low = self.first_child.get(node as usize);
        let mut high = self.first_child.get(node as usize + 1) - 1;
        while low <= high {
            let mid = ((low + high) as u32 >> 1) as i32;
            let s = self.node_syl.get(mid as usize);
            if s < syllable {
                low = mid + 1;
            } else if s > syllable {
                high = mid - 1;
            } else {
                return mid;
            }
        }
        -1
    }

    pub fn child_count(&self, node: i32) -> i32 {
        self.first_child.get(node as usize + 1) - self.first_child.get(node as usize)
    }

    pub fn first_child(&self, node: i32) -> i32 {
        self.first_child.get(node as usize)
    }

    pub fn node_syllable(&self, node: i32) -> i32 {
        self.node_syl.get(node as usize)
    }

    pub fn word_count(&self, node: i32) -> i32 {
        self.word_start.get(node as usize + 1) - self.word_start.get(node as usize)
    }

    pub fn word(&self, node: i32, index: i32) -> i32 {
        self.word_start.get(node as usize) + index
    }

    fn node_of(&self, place: i32) -> i32 {
        last_at_or_below(&self.word_start, self.nodes, place)
    }

    fn parent_of(&self, node: i32) -> i32 {
        last_at_or_below(&self.first_child, node, node)
    }

    fn depth(&self, node: i32) -> i32 {
        let mut n = node;
        let mut d = 0;
        // parentOf is below its node, so this ends even in a damaged unverified file
        while n > ROOT {
            n = self.parent_of(n);
            d += 1;
        }
        d
    }

    fn same_text(&self, p: i32, text: &[u16]) -> bool {
        let from = self.text_start.get(p as usize) as usize;
        if self.text_start.get(p as usize + 1) as usize - from != text.len() {
            return false;
        }
        text.iter().enumerate().all(|(i, &c)| self.u16_at(self.chars, from + i) == c)
    }

    fn same_syllables(&self, p: i32, syllables: &[i32]) -> bool {
        let at = (p - self.trie_words) as usize;
        let from = self.syl_start.get(at) as usize;
        if self.syl_start.get(at + 1) as usize - from != syllables.len() {
            return false;
        }
        syllables.iter().enumerate().all(|(i, &s)| self.u16_at(self.syllable_ids, from + i) as i16 as i32 == s)
    }
}

fn last_at_or_below(starts: &BitPacked, end: i32, key: i32) -> i32 {
    let mut low = 0;
    let mut high = end;
    while low < high {
        let mid = ((low + high) as u32 >> 1) as i32;
        if starts.get(mid as usize) <= key {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    low - 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::write::{container, elias_fano, meta_bytes, packed};

    // one trie word under a root of one child: [word_start] says whose it is, [text] what it reads
    fn file(word_start: &[i32], text: &[u16]) -> Vec<u8> {
        let all = syllables();
        let meta: Vec<(String, String)> = [
            ("words", "1".to_string()),
            ("trieWords", "1".to_string()),
            ("nodes", "2".to_string()),
            ("hashSize", "1".to_string()),
            ("chars", text.len().to_string()),
            ("syllables", "0".to_string()),
            ("scores", SCORES_LINEAR.to_string()),
            ("syllableCount", all.count().to_string()),
            ("syllableChecksum", all.checksum(all.count()).to_string()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let sections = vec![
            (META, meta_bytes(&meta).unwrap()),
            (TEXT_START, packed(&[0, text.len() as i32])),
            (CHARS, text.iter().flat_map(|c| c.to_le_bytes()).collect()),
            (SYL_START, packed(&[0])),
            (SYLLABLES, Vec::new()),
            (SCORES, vec![0, 0]),
            (SCORE_BOOK, (-5.0f32).to_bits().to_le_bytes().to_vec()),
            (TEXT_PLACES, packed(&[0])),
            (TEXT_BUCKETS, elias_fano(&[0, 1])),
            (FIRST_CHILD, packed(&[1, 2, 2])),
            (NODE_SYLLABLE, packed(&[0, 1])),
            (WORD_START, packed(word_start)),
        ];
        container(KIND_USER_DICTIONARY, VERSION, &sections)
    }

    #[test]
    fn a_word_at_the_root_or_of_no_text_is_refused() {
        let good = file(&[0, 0, 1], &[0x4e00]);
        let f = DictionaryFile::open(&good, true).expect("a well-formed file");
        assert_eq!(f.entry(0), Entry::new(vec![0x4e00], vec![1]));
        let at_root = file(&[0, 1, 1], &[0x4e00]);
        let refused = |b: &[u8]| DictionaryFile::open(b, true).err().map(|e| e.0).unwrap_or_default();
        assert!(refused(&at_root).contains("empty reading"));
        let no_text = file(&[0, 0, 1], &[]);
        assert!(refused(&no_text).contains("empty text"));
    }

    // [bytes]' sections written again, one [change]d, the checksums right: what only the checks past them can refuse
    fn rewritten(bytes: &[u8], change: &dyn Fn(i32, &mut Vec<u8>)) -> Vec<u8> {
        let file = DataFile::open(bytes, KIND_USER_DICTIONARY, VERSION, true).expect("a golden file");
        let sections: Vec<(i32, Vec<u8>)> = (META..=SCORE_BOOK)
            .map(|id| {
                let mut section = file.section(id).unwrap().to_vec();
                change(id, &mut section);
                (id, section)
            })
            .collect();
        container(KIND_USER_DICTIONARY, VERSION, &sections)
    }

    // a packed section's [index]th value: the width and the count first, then the values low bits first
    fn put(b: &mut [u8], index: usize, value: i32) {
        let width = rd32(b, 0) as usize;
        assert!((value as u64) < 1 << width && (index + 1) * width <= 64, "{value} in {width} bits");
        let word = u64::from_le_bytes(b[8..16].try_into().unwrap());
        let mask = ((1u64 << width) - 1) << (index * width);
        b[8..16].copy_from_slice(&(word & !mask | (value as u64) << (index * width)).to_le_bytes());
    }

    // words in the trie and words the base has, the scores in a book
    fn merged() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/user/merged.ymd");
        let bytes = std::fs::read(path).expect("parity/user/merged.ymd");
        let f = DictionaryFile::open(&bytes, true).expect("a golden file");
        assert!(0 < f.trie_words && f.trie_words < f.size && !f.linear);
        bytes
    }

    fn refused(b: &[u8]) -> String {
        DictionaryFile::open(b, true).err().map(|e| e.0).unwrap_or_default()
    }

    #[test]
    fn a_file_whose_checksums_hold_but_whose_indexes_do_not_is_refused() {
        let bytes = merged();
        assert_eq!(refused(&rewritten(&bytes, &|_, _| {})), "");
        type Change = fn(&mut Vec<u8>);
        let rows: [(&str, i32, Change); 8] = [
            ("of other syllables", META, |b| {
                let meta = String::from_utf8(std::mem::take(b)).unwrap();
                *b = meta.replace("\nsyllableChecksum=", "\nsyllableChecksum=1").into_bytes();
            }),
            ("text buckets", TEXT_BUCKETS, |b| {
                let low = (rd32(b, 0) as usize * rd32(b, 4) as usize).div_ceil(64);
                b[16 + 8 * low..24 + 8 * low].fill(0);
            }),
            // a place past the words, the index every read of a text follows
            ("text places", TEXT_PLACES, |b| {
                let widest = (1 << rd32(b, 0)) - 1;
                put(b, 0, widest);
            }),
            // node 1's, as the root has none
            ("node syllables", NODE_SYLLABLE, |b| put(b, 1, syllables().count() as i32)),
            ("node words", WORD_START, |b| b[8..16].fill(0xff)),
            ("children", FIRST_CHILD, |b| b[8..16].fill(0)),
            ("syllables", SYLLABLES, |b| b[..2].copy_from_slice(&i16::MAX.to_le_bytes())),
            ("score codes", SCORES, |b| b[..2].copy_from_slice(&i16::MAX.to_le_bytes())),
        ];
        for (why, section, change) in rows {
            let bad = rewritten(&bytes, &|id, b| {
                if id == section {
                    change(b);
                }
            });
            let said = refused(&bad);
            assert!(said.ends_with(why) || said.contains(&format!(": {why}: ")), "{why}: {said}");
        }
    }

    #[test]
    fn a_file_cut_short_damaged_of_another_kind_or_of_the_version_before_is_refused() {
        let bytes = merged();
        assert!(!refused(&bytes[..bytes.len() - 4]).is_empty());
        let mut bad = bytes.clone();
        let at = bad.len() - 3;
        bad[at] = bad[at].wrapping_add(1);
        assert!(!refused(&bad).is_empty());
        assert!(!refused("幽默 you'mo\n".repeat(20).as_bytes()).is_empty());
        let former = container(KIND_USER_DICTIONARY, VERSION - 1, &[]);
        assert!(refused(&former).contains("version 1"), "{}", refused(&former));
    }

    // opened unchecked, as a file this build compiled is: a word before the root's or a root whose parent is none
    #[test]
    fn a_reading_walked_up_in_an_unchecked_damaged_file_ends() {
        let bytes = merged();
        for (section, value) in [(WORD_START, 1), (FIRST_CHILD, 2)] {
            let bad = rewritten(&bytes, &|id, b| {
                if id == section {
                    put(b, 0, value);
                }
            });
            let f = DictionaryFile::open(&bad, false).expect("not checked");
            for p in 0..f.size {
                assert_eq!(f.syllables(p).len() as i32, f.length(p), "{section} {p}");
            }
        }
    }
}
