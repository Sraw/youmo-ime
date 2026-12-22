// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `pinyin.data`, compiled from a dictionary, a language model and readings.

use crate::char_readings::CharReadingsBuilder;
use crate::container::{Writer, packed};
use crate::ngram::{Ngrams, Quantizer};
use crate::text::{Ordered, Result, ensure, hash_order, ints_hash, units};
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;
use youmo_engine::PinyinData;
use youmo_engine::data::ToneTable;
use youmo_engine::data::pinyin_sections as section;
use youmo_engine::pinyin::syllables;
use youmo_engine::reading::ToneMark;

/// The unigram words the model does not have score as.
pub const UNKNOWN: &str = "<unk>";

/// 一 and 不 as dictionaries list them, not as sandhi says them (yí bù): character, syllable, tone.
pub static OWN_TONES: LazyLock<[(i32, i32, i32); 2]> =
    LazyLock::new(|| [('一' as i32, syllables().id("yi"), 1), ('不' as i32, syllables().id("bu"), 4)]);

struct Entry {
    syllables: Vec<i32>,
    word: String,
    weight: f32,
    layer: usize,
}

struct Node {
    syllable: i32,
    children: BTreeMap<i32, usize>,
    words: HashMap<i32, f32>,
}

/// A reading and its tones.
type Toned<'e> = (&'e [i32], Vec<i32>);

type Readings = Ordered<Vec<i32>, Vec<i32>>;

pub struct PinyinBuilder {
    pub model: Ngrams,
    entries: Vec<Entry>,
    /// The weights the dictionaries list, as they list them: [`listed`](PinyinBuilder::listed).
    listed: Vec<f32>,
    layers: Vec<String>,
    char_tones: HashMap<i32, i32>,
    word_tones: HashMap<String, Readings>,
    pub readings: CharReadingsBuilder,
}

fn code_points(word: &str) -> Vec<i32> {
    word.chars().map(|c| c as i32).collect()
}

fn is_reading(code_point: i32, syllable: i32, tone: i32) -> bool {
    code_point < ToneTable::MAX_CODE_POINT
        && (0..syllables().count() as i32).contains(&syllable)
        && (1..=ToneMark::NEUTRAL).contains(&tone)
}

impl PinyinBuilder {
    pub fn new(layers: &[String]) -> Result<PinyinBuilder> {
        ensure!(
            !layers.is_empty() && layers.iter().all(|n| !n.is_empty() && !n.contains(',')),
            "layer names {layers:?}"
        );
        ensure!(layers.iter().enumerate().all(|(i, n)| !layers[..i].contains(n)), "a layer named twice in {layers:?}");
        Ok(PinyinBuilder {
            model: Ngrams::default(),
            entries: Vec::new(),
            listed: Vec::new(),
            layers: layers.to_vec(),
            char_tones: HashMap::new(),
            word_tones: HashMap::new(),
            readings: CharReadingsBuilder::default(),
        })
    }

    /// [weight]: log10 adjustment for this reading (libime has a few positive ones, so not a probability).
    pub fn entry(&mut self, word: &str, reading: Vec<i32>, weight: f32, layer: usize) -> Result<()> {
        ensure!(!reading.is_empty(), "\"{word}\" has no syllables");
        ensure!(weight.is_finite(), "\"{word}\": weight {weight}");
        self.entries.push(Entry { syllables: reading, word: word.into(), weight, layer });
        Ok(())
    }

    /// A weight as a dictionary lists it, corrected or not. The codebook is fitted to these, where there are any: fitted
    /// to what the corrections leave, it would move every other word's weight a little with each of them.
    pub fn listed(&mut self, weight: f32) {
        self.listed.push(weight);
    }

    /// The entries so far: word, reading, weight.
    #[cfg(test)]
    pub fn read(&self) -> impl Iterator<Item = (&str, &[i32], f32)> {
        self.entries.iter().map(|e| (e.word.as_str(), e.syllables.as_slice(), e.weight))
    }

    /// In order of likelihood: the first tone given for a character and syllable is its usual one.
    pub fn char_tone(&mut self, code_point: i32, syllable: i32, tone: i32) -> Result<()> {
        ensure!(is_reading(code_point, syllable, tone), "tone {tone} of U+{code_point:x} as syllable {syllable}");
        let bits = self.char_tones.entry(code_point * ToneTable::KEY_SPAN + syllable).or_insert(tone);
        *bits |= 1 << (tone - 1 + ToneTable::MASK_SHIFT);
        Ok(())
    }

    /// A later call for the same reading replaces it, so feed least trusted first.
    pub fn word_tones(&mut self, word: &str, reading: Vec<i32>, tones: Vec<i32>) -> Result<()> {
        let cps = code_points(word);
        ensure!(
            cps.len() == reading.len() && tones.len() == reading.len(),
            "\"{word}\": {} syllables, {} tones",
            reading.len(),
            tones.len()
        );
        ensure!(tones.iter().all(|t| (1..=ToneMark::NEUTRAL).contains(t)), "\"{word}\": tones {tones:?}");
        let own = (0..tones.len())
            .map(|i| OWN_TONES.iter().find(|o| (o.0, o.1) == (cps[i], reading[i])).map_or(tones[i], |o| o.2))
            .collect();
        self.word_tones.entry(word.into()).or_insert_with(Ordered::new).put(reading, own);
        Ok(())
    }

    /// The file's bytes; [meta] before its own.
    pub fn build(mut self, meta: &[(String, String)]) -> Result<Vec<u8>> {
        let model_words = self.model.size();
        let unknown = self.model.id(UNKNOWN).ok_or_else(|| format!("the model has no {UNKNOWN}"))?;
        let ids: Vec<i32> = self.entries.iter().map(|e| self.model.add(&e.word)).collect();
        let mut out = Writer::new(youmo_engine::data::DataFile::KIND_PINYIN, PinyinData::VERSION);
        let mut all = meta.to_vec();
        for (key, value) in [
            ("syllables.count", syllables().count().to_string()),
            ("syllables.checksum", syllables().checksum(syllables().count()).to_string()),
            ("lm.vocabulary", model_words.to_string()),
            ("lm.unknown", unknown.to_string()),
            ("layers", self.layers.join(",")),
        ] {
            all.push((key.into(), value));
        }
        out.meta(section::META, &all)?;
        out.strings(section::VOCAB_OFFSETS, section::VOCAB_CHARS, self.model.words.iter().map(String::as_str));
        self.dictionary(&ids, &mut out, |id| self.model.prob(if (id as usize) < model_words { id } else { unknown }));
        self.word_layers(&ids, &mut out);
        let mut readings = std::mem::take(&mut self.readings);
        self.tones(&ids, &mut out, &mut readings);
        readings.write(&mut out);
        self.model.write(&mut out)?;
        Ok(out.bytes())
    }

    fn word_layers(&self, ids: &[i32], out: &mut Writer) {
        if self.layers.len() == 1 {
            return;
        }
        let mut layer: Vec<Option<usize>> = vec![None; self.model.words.len()];
        for (e, &id) in self.entries.iter().zip(ids) {
            let l = &mut layer[id as usize];
            *l = Some(l.map_or(e.layer, |l| l.min(e.layer)));
        }
        out.add(section::WORD_LAYER, packed(&layer.iter().map(|l| l.unwrap_or(0) as i32).collect::<Vec<_>>()));
    }

    /// Character tones first (what words compare with and neutral tones become), then words whose tones differ.
    fn tones(&self, ids: &[i32], out: &mut Writer, readings: &mut CharReadingsBuilder) {
        let chars = self.char_tone_bits();
        let mut sorted: Vec<(i32, i32)> = chars.iter().map(|(&k, &v)| (k, v)).collect();
        sorted.sort_unstable();
        out.add(section::TONE_CHAR_KEYS, packed(&sorted.iter().map(|c| c.0).collect::<Vec<_>>()));
        out.add(section::TONE_CHAR, sorted.iter().map(|c| c.1 as u8).collect());

        let mut likeliest: HashMap<i32, &Entry> = HashMap::new();
        for (e, &id) in self.entries.iter().zip(ids) {
            let best = likeliest.entry(id).or_insert(e);
            if e.weight > best.weight {
                *best = e;
            }
        }
        let mut exceptions: BTreeMap<i32, Vec<Toned>> = BTreeMap::new();
        let mut seen: std::collections::HashSet<(i32, &[i32])> = Default::default();
        for (e, &id) in self.entries.iter().zip(ids) {
            if !seen.insert((id, &e.syllables)) {
                continue;
            }
            let own = self.word_tones.get(&e.word).and_then(|r| r.get(&e.syllables));
            let cps = code_points(&e.word);
            // a Latin word's letters (iPhone) are not a syllable each
            if cps.len() != e.syllables.len() {
                continue;
            }
            let usual = usual(&chars, &cps, &e.syllables);
            if own.is_none() && usual.contains(&0) {
                continue;
            }
            let ruled = own.cloned().unwrap_or_else(|| self.ruled(&e.word, &cps, &e.syllables, &usual));
            let tones = full(&ruled, &usual);
            if (id as usize) < self.model.size() && likeliest[&id].syllables == e.syllables {
                let p = 10f64.powf(self.model.prob(id) as f64);
                readings.word(id, &cps, &e.syllables, &tones, p, own.is_some());
            }
            if usual != tones {
                exceptions.entry(id).or_default().push((&e.syllables, tones));
            }
        }
        let runs: Vec<(i32, &Toned)> =
            exceptions.iter().flat_map(|(&id, list)| list.iter().map(move |r| (id, r))).collect();
        let mut starts = vec![0i32];
        for r in &runs {
            starts.push(starts.last().unwrap() + r.1.0.len() as i32);
        }
        out.add(section::TONE_WORDS, packed(&runs.iter().map(|r| r.0).collect::<Vec<_>>()));
        out.add(section::TONE_WORD_START, packed(&starts));
        out.add(section::TONE_SYLLABLES, packed(&runs.iter().flat_map(|r| r.1.0.iter().copied()).collect::<Vec<_>>()));
        out.add(section::TONE_TONES, runs.iter().flat_map(|r| r.1.1.iter().map(|&t| t as u8)).collect());
    }

    fn char_tone_bits(&self) -> HashMap<i32, i32> {
        let mut chars = self.char_tones.clone();
        let mut words: Vec<(&String, &Readings)> = self.word_tones.iter().collect();
        words.sort_by_cached_key(|(w, _)| (w.chars().nth(1).is_some(), units(w)));
        for (word, readings) in words {
            let cps = code_points(word);
            for at in hash_order((0..readings.entries.len()).collect(), |&i| ints_hash(&readings.entries[i].0)) {
                let (reading, listed) = &readings.entries[at];
                let tones = if cps.len() == 1 { listed.clone() } else { full(listed, &usual(&chars, &cps, reading)) };
                for i in 0..cps.len() {
                    let key = cps[i] * ToneTable::KEY_SPAN + reading[i];
                    let old = chars.get(&key).copied();
                    // a character listed alone (谁 shéi) is its usual tone, whatever Unihan listed first
                    let usual = if cps.len() == 1 { tones[i] } else { old.unwrap_or(tones[i]) & ToneTable::USUAL_MASK };
                    let typed = [tones[i], listed[i]]
                        .iter()
                        .filter(|&&t| t > 0)
                        .fold(0, |m, t| m | 1 << (t - 1 + ToneTable::MASK_SHIFT));
                    chars.insert(key, (old.unwrap_or(0) & !ToneTable::USUAL_MASK) | usual | typed);
                }
            }
        }
        chars
    }

    /// Tones by rule for a word no curated source reads, from its characters' [usual] ones: those of the longest
    /// listed word it ends with (个人爱好 as 爱好) and of the longest it begins with (更改为 as 更改); where the two
    /// share a character, the likelier split's (its end too, if they read it alike) (多少|年, not 多|少年); and 为 as wéi at
    /// the end but after 因.
    fn ruled(&self, word: &str, cps: &[i32], reading: &[i32], usual: &[i32]) -> Vec<i32> {
        let mut out = usual.to_vec();
        let n = cps.len();
        if n < 2 {
            return out;
        }
        let at: Vec<usize> = word.char_indices().map(|(at, _)| at).chain([word.len()]).collect();
        let listed = |from: usize, to: usize| {
            let r = self.word_tones.get(&word[at[from]..at[to]])?;
            r.get(&reading[from..to].to_vec())
        };
        let mut end = (1..n - 1).find_map(|i| listed(i, n).map(|t| (i, t)));
        let mut start = (2..n).rev().find_map(|i| listed(0, i).map(|t| (i, t)));
        if let (Some((from, e)), Some((to, s))) = (end, start)
            && from < to
        {
            let split = |i: usize| self.log_prob(&word[..at[i]]) + self.log_prob(&word[at[i]..]);
            if split(to) <= split(from) {
                start = None;
            } else if s[from..] != e[..to - from] {
                end = None;
            }
        }
        if let Some((to, tones)) = start {
            out[..to].copy_from_slice(tones);
        }
        if let Some((from, tones)) = end {
            out[from..].copy_from_slice(tones);
        }
        if word.ends_with('为') && reading[n - 1] == syllables().id("wei") && !word.ends_with("因为") {
            out[n - 1] = 2;
        }
        out
    }

    fn log_prob(&self, word: &str) -> f32 {
        let known = |w: &str| self.model.id(w).filter(|&id| (id as usize) < self.model.size());
        known(word).or_else(|| known("<unk>")).map_or(0.0, |id| self.model.prob(id))
    }

    fn dictionary(&self, ids: &[i32], out: &mut Writer, score: impl Fn(i32) -> f32) {
        let node = |syllable| Node { syllable, children: BTreeMap::new(), words: HashMap::new() };
        let mut nodes = vec![node(0)];
        for (e, &id) in self.entries.iter().zip(ids) {
            let mut at = 0;
            for &s in &e.syllables {
                at = match nodes[at].children.get(&s) {
                    Some(&child) => child,
                    None => {
                        nodes.push(node(s));
                        let child = nodes.len() - 1;
                        nodes[at].children.insert(s, child);
                        child
                    }
                };
            }
            // the same reading listed twice (two source files) keeps its likelier weight
            let weight = nodes[at].words.entry(id).or_insert(e.weight);
            *weight = weight.max(e.weight);
        }
        let mut order = vec![0];
        let mut i = 0;
        while i < order.len() {
            order.extend(nodes[order[i]].children.values());
            i += 1;
        }
        let (mut child_start, mut word_start) = (vec![1i32], vec![0i32]);
        let mut words: Vec<(i32, f32)> = Vec::new();
        for &n in &order {
            let node = &nodes[n];
            child_start.push(child_start.last().unwrap() + node.children.len() as i32);
            // most probable first, so a caller wanting the top few can stop early
            let mut own: Vec<(f32, i32, f32)> = node.words.iter().map(|(&id, &w)| (score(id) + w, id, w)).collect();
            own.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            words.extend(own.iter().map(|w| (w.1, w.2)));
            word_start.push(words.len() as i32);
        }
        let weights = if self.listed.is_empty() {
            Quantizer::new(&words.iter().map(|w| w.1).collect::<Vec<_>>(), true)
        } else {
            Quantizer::new(&self.listed, true)
        };
        out.add(section::DICT_SYLLABLE, packed(&order.iter().map(|&n| nodes[n].syllable).collect::<Vec<_>>()));
        out.add(section::DICT_CHILD_START, packed(&child_start));
        out.add(section::DICT_WORD_START, packed(&word_start));
        out.add(section::DICT_WORDS, packed(&words.iter().map(|w| w.0).collect::<Vec<_>>()));
        out.add(section::DICT_WEIGHT, words.iter().map(|w| weights.encode(w.1)).collect());
        out.add(section::DICT_WEIGHT_CODEBOOK, weights.codebook());
    }
}

fn usual(chars: &HashMap<i32, i32>, cps: &[i32], reading: &[i32]) -> Vec<i32> {
    cps.iter()
        .zip(reading)
        .map(|(c, s)| chars.get(&(c * ToneTable::KEY_SPAN + s)).map_or(0, |b| b & ToneTable::USUAL_MASK))
        .collect()
}

/// A neutral syllable takes its character's [usual] tone (桌子 zhuō zǐ) unless that is neutral too (的, 吗).
fn full(tones: &[i32], usual: &[i32]) -> Vec<i32> {
    tones
        .iter()
        .zip(usual)
        .map(|(&t, &u)| if t == ToneMark::NEUTRAL && (1..ToneMark::NEUTRAL).contains(&u) { u } else { t })
        .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::char_readings::ReadingSource;
    use youmo_engine::data::PinyinDictionary;
    use youmo_engine::reading::ReadingTable;

    pub fn ids(pinyin: &str) -> Vec<i32> {
        pinyin.split(' ').map(|s| syllables().id(s)).collect()
    }

    fn builder() -> PinyinBuilder {
        let mut b = PinyinBuilder::new(&["base".into(), "new".into()]).unwrap();
        for (word, prob) in [(UNKNOWN, -6.0), ("银行", -3.0), ("行走", -4.0), ("桌子", -4.0), ("爱好", -4.0)] {
            b.model.unigram(word, prob, 0.0).unwrap();
        }
        b
    }

    fn read<R>(b: PinyinBuilder, meta: &[(String, String)], see: impl FnOnce(&PinyinData) -> R) -> R {
        let bytes = b.build(meta).unwrap();
        see(&PinyinData::open(&bytes, true).unwrap())
    }

    #[test]
    fn the_engine_reads_the_dictionary_back() {
        let mut b = builder();
        b.entry("行走", ids("xing zou"), 0.0, 0).unwrap();
        b.entry("银行", ids("yin hang"), -0.5, 0).unwrap();
        b.entry("银行", ids("yin hang"), -0.25, 1).unwrap();
        b.entry("引航", ids("yin hang"), 0.0, 1).unwrap();
        read(b, &[("source".into(), "t".into())], |d| {
            let p = &d.dictionary;
            let yin = p.child(PinyinDictionary::ROOT, syllables().id("yin"));
            let node = p.child(yin, syllables().id("hang"));
            let words: Vec<(String, f32, usize)> = (0..p.word_count(node))
                .map(|i| {
                    let w = p.word(node, i);
                    (d.vocabulary.word(w as usize), p.weight(node, i), d.layers.layer(w))
                })
                .collect();
            assert_eq!(words, [("银行".into(), -0.25, 0), ("引航".into(), 0.0, 1)]);
            assert_eq!(d.model.vocabulary_size, 5);
        });
    }

    // @Uat("PY-368")
    #[test]
    fn a_word_has_the_tones_of_the_listed_words_it_is_made_of() {
        let mut b = builder();
        let usual = [
            ("多", "duo", 1),
            ("少", "shao", 3),
            ("年", "nian", 2),
            ("更", "geng", 4),
            ("改", "gai", 3),
            ("为", "wei", 4),
            ("好", "hao", 3),
            ("奇", "qi", 2),
            ("怪", "guai", 4),
            ("正", "zheng", 4),
            ("因", "yin", 1),
        ];
        for (c, s, t) in usual {
            b.char_tone(code_points(c)[0], syllables().id(s), t).unwrap();
            b.model.unigram(c, -4.0, 0.0).unwrap();
        }
        let listed = [
            ("多少", "duo shao", [1, 3], -3.0),
            ("少年", "shao nian", [4, 2], -4.0),
            ("更改", "geng gai", [1, 3], -4.0),
            ("改为", "gai wei", [3, 2], -5.0),
            ("好奇", "hao qi", [4, 2], -5.0),
            ("奇怪", "qi guai", [2, 4], -3.0),
            ("因为", "yin wei", [1, 4], -2.0),
        ];
        for (w, p, t, prob) in listed {
            b.word_tones(w, ids(p), t.to_vec()).unwrap();
            b.model.unigram(w, prob, 0.0).unwrap();
        }
        let words = [
            // 多少|年, not 多|少年
            ("多少年", "duo shao nian", [1, 3, 2]),
            ("更改为", "geng gai wei", [1, 3, 2]),
            // 好|奇怪, not 好奇|怪
            ("好奇怪", "hao qi guai", [3, 2, 4]),
            ("正因为", "zheng yin wei", [4, 1, 4]),
        ];
        for (w, p, _) in words {
            b.entry(w, ids(p), 0.0, 0).unwrap();
        }
        read(b, &[], |d| {
            for (w, p, tones) in words {
                let id = (0..d.vocabulary.size()).position(|i| d.vocabulary.word(i) == w).unwrap() as i32;
                assert_eq!(d.tones.tones(w, &ids(p), id).unwrap(), tones, "{w}");
            }
        });
    }

    #[test]
    fn tones_come_from_the_lists_then_the_characters_then_the_rules() {
        let mut b = builder();
        let tone = |b: &mut PinyinBuilder, c: char, s: &str, t| b.char_tone(c as i32, syllables().id(s), t).unwrap();
        for (c, s, t) in [('桌', "zhuo", 1), ('子', "zi", 3), ('爱', "ai", 4), ('好', "hao", 3), ('个', "ge", 4)] {
            tone(&mut b, c, s, t);
        }
        for (c, s, t) in [('人', "ren", 2), ('认', "ren", 4), ('为', "wei", 4), ('因', "yin", 1)] {
            tone(&mut b, c, s, t);
        }
        b.word_tones("爱好", ids("ai hao"), vec![4, 4]).unwrap();
        b.word_tones("桌子", ids("zhuo zi"), vec![1, 5]).unwrap();
        for (w, p) in [
            ("爱好", "ai hao"),
            ("个人爱好", "ge ren ai hao"),
            ("桌子", "zhuo zi"),
            ("认为", "ren wei"),
            ("因为", "yin wei"),
        ] {
            b.entry(w, ids(p), 0.0, 0).unwrap();
        }
        read(b, &[], |d| {
            let vocabulary: Vec<String> = (0..d.vocabulary.size()).map(|i| d.vocabulary.word(i)).collect();
            let tones = |w: &str, p: &str| {
                let id = vocabulary.iter().position(|v| v == w).unwrap() as i32;
                d.tones.tones(w, &ids(p), id).unwrap()
            };
            assert_eq!(tones("爱好", "ai hao"), [4, 4]);
            assert_eq!(tones("个人爱好", "ge ren ai hao"), [4, 2, 4, 4]);
            assert_eq!(tones("桌子", "zhuo zi"), [1, 3]);
            assert_eq!(tones("认为", "ren wei"), [4, 2]);
            assert_eq!(tones("因为", "yin wei"), [1, 4]);
            assert_eq!(d.tones.exceptions(), 3);
        });
    }

    #[test]
    fn readings_are_ordered_by_use_with_their_commonest_words() {
        let mut b = builder();
        let (xing, hang) = (syllables().id("xing"), syllables().id("hang"));
        for source in [ReadingSource::Tghz, ReadingSource::Xhc] {
            b.readings.add(source, '行' as i32, xing, 2);
            b.readings.add(source, '行' as i32, hang, 2);
        }
        b.word_tones("银行", ids("yin hang"), vec![2, 2]).unwrap();
        b.word_tones("行走", ids("xing zou"), vec![2, 3]).unwrap();
        b.entry("银行", ids("yin hang"), 0.0, 0).unwrap();
        b.entry("行走", ids("xing zou"), 0.0, 0).unwrap();
        read(b, &[], |d| {
            let r = &d.char_readings;
            let of: Vec<String> = r.of('行' as i32, true).iter().map(|r| r.pinyin()).collect();
            assert_eq!(of, ["háng", "xíng"]);
            assert_eq!(r.examples(&d.vocabulary, '行' as i32, 0), ["银行"]);
        });
    }

    #[test]
    fn a_model_without_the_unknown_word_or_a_bad_entry_is_refused() {
        let b = PinyinBuilder::new(&["base".into()]).unwrap();
        assert_eq!(b.build(&[]).unwrap_err().0, "the model has no <unk>");
        assert!(PinyinBuilder::new(&["a".into(), "a".into()]).is_err());
        let mut b = builder();
        assert!(b.entry("行", vec![], 0.0, 0).is_err());
        assert!(b.char_tone('行' as i32, 0, 6).is_err());
        assert!(b.word_tones("行走", ids("xing"), vec![2]).is_err());
    }
}
