// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Each character's readings in card and candidate order, and each reading's commonest words.

use crate::container::{Writer, packed};
use crate::pinyin::OWN_TONES;
use std::collections::{BTreeMap, HashMap};
use youmo_engine::data::pinyin_sections as section;
use youmo_engine::reading::{CharReadings, ToneMark};

/// Unihan's reading fields, as mozillazg/pinyin-data names its files.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReadingSource {
    Mandarin,
    /// 《现代汉语频率词典》: readings by how often heard.
    Pinlu,
    /// 《通用规范汉字字典》: readings alphabetical.
    Tghz,
    /// 《现代汉语词典》: alphabetical.
    Xhc,
    /// 《汉语大字典》: includes old readings (行 xìng, 还 fú).
    HanyuPinyin,
}

impl ReadingSource {
    const FIELDS: [(ReadingSource, &'static str); 5] = [
        (ReadingSource::Mandarin, "kMandarin"),
        (ReadingSource::Pinlu, "kHanyuPinlu"),
        (ReadingSource::Tghz, "kTGHZ2013"),
        (ReadingSource::Xhc, "kXHC1983"),
        (ReadingSource::HanyuPinyin, "kHanyuPinyin"),
    ];

    /// The field [name]d, or the one a file of it is of.
    pub fn of(name: &str) -> Option<ReadingSource> {
        Self::FIELDS.iter().find(|(_, f)| name == *f || name.contains(&format!("{f}."))).map(|s| s.0)
    }
}

// a reading is syllable * TONES + tone
const TONES: i32 = 8;
// a reading's examples, each of two to MAX_EXAMPLE characters
const EXAMPLES: usize = 2;
const MAX_EXAMPLE: usize = 4;

#[derive(Default)]
struct Use {
    count: f64,
    words: Vec<(f64, i32)>,
}

type Lists = [Vec<i32>; 5];

/// 通用规范 and 现汉, else 频率词典, else kMandarin then 汉语大字典; ordered by 频率词典, else by how common the model's
/// words are. Candidates drop a neutral tone beside a full one (子 zi) unless kMandarin's (的 de); the card keeps those.
#[derive(Default)]
pub struct CharReadingsBuilder {
    listed: BTreeMap<i32, Lists>,
    uses: HashMap<(i32, i32), Use>,
}

fn distinct(of: impl Iterator<Item = i32>) -> Vec<i32> {
    let mut out = Vec::new();
    of.for_each(|r| {
        if !out.contains(&r) {
            out.push(r);
        }
    });
    out
}

impl CharReadingsBuilder {
    pub fn add(&mut self, source: ReadingSource, code_point: i32, syllable: i32, tone: i32) {
        let list = &mut self.listed.entry(code_point).or_default()[source as usize];
        let r = syllable * TONES + tone;
        if !list.contains(&r) {
            list.push(r);
        }
    }

    /// Word [id] reads [cps] as [syllables] in [tones]; only a [listed] word of 2-4 characters may be an example (some
    /// model words are two run together: 荣和).
    pub fn word(&mut self, id: i32, cps: &[i32], syllables: &[i32], tones: &[i32], p: f64, listed: bool) {
        if cps.len() < 2 {
            return;
        }
        for i in 0..cps.len() {
            let used = self.uses.entry((cps[i], syllables[i] * TONES + tones[i])).or_default();
            used.count += p;
            if !listed || cps.len() > MAX_EXAMPLE || used.words.iter().any(|w| w.1 == id) {
                continue;
            }
            used.words.push((p, id));
            used.words.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            used.words.truncate(EXAMPLES);
        }
    }

    /// A character's readings, and those only its card lists (子 zi), which come after.
    fn ordered(&self, code_point: i32, lists: &Lists) -> (Vec<i32>, Vec<i32>) {
        let [mandarin, heard, tghz, xhc, hanyu] = lists;
        let mut all = distinct(tghz.iter().chain(xhc).copied());
        if all.is_empty() {
            all = heard.clone();
        }
        if all.is_empty() {
            all = distinct(mandarin.iter().chain(hanyu).copied());
        }
        // 一 and 不 keep only their own tones; what 频率词典 heard (好 hāo) is no reading
        if let Some(own) = OWN_TONES.iter().find(|o| o.0 == code_point) {
            all.retain(|r| r / TONES != own.1 || r % TONES == own.2);
        }
        let only_card = |r: &i32| {
            r % TONES == ToneMark::NEUTRAL
                && !mandarin.contains(r)
                && all.iter().any(|a| a / TONES == r / TONES && a % TONES != ToneMark::NEUTRAL)
        };
        let (card, mut kept): (Vec<i32>, Vec<i32>) = all.iter().partition(|r| only_card(r));
        if !(tghz.is_empty() && xhc.is_empty() && heard.is_empty()) {
            let at = |list: &[i32], r: i32| list.iter().position(|&l| l == r).unwrap_or(usize::MAX);
            let count = |r: i32| self.uses.get(&(code_point, r)).map_or(0.0, |u| u.count);
            kept.sort_by(|&a, &b| {
                at(heard, a)
                    .cmp(&at(heard, b))
                    .then_with(|| count(b).total_cmp(&count(a)))
                    .then_with(|| at(tghz, a).cmp(&at(tghz, b)))
                    .then_with(|| at(xhc, a).cmp(&at(xhc, b)))
            });
        }
        (kept, card)
    }

    /// Examples only for characters with more than one reading.
    pub fn write(&self, out: &mut Writer) {
        let (mut keys, mut starts) = (Vec::new(), vec![0]);
        let (mut syllables, mut tones) = (Vec::new(), Vec::new());
        let (mut example_starts, mut examples) = (vec![0], Vec::new());
        for (&cp, lists) in &self.listed {
            let (ordered, card) = self.ordered(cp, lists);
            let count = ordered.len() + card.len();
            if count == 0 {
                continue;
            }
            keys.push(cp);
            for (i, &r) in ordered.iter().chain(&card).enumerate() {
                syllables.push(r / TONES);
                let flag = if i < ordered.len() { 0 } else { CharReadings::CARD_ONLY };
                tones.push((flag | (r % TONES)) as u8);
                if count > 1 {
                    examples.extend(self.uses.get(&(cp, r)).iter().flat_map(|u| u.words.iter().map(|w| w.1)));
                }
                example_starts.push(examples.len() as i32);
            }
            starts.push(syllables.len() as i32);
        }
        out.add(section::READING_CHARS, packed(&keys));
        out.add(section::READING_START, packed(&starts));
        out.add(section::READING_SYLLABLES, packed(&syllables));
        out.add(section::READING_TONES, tones);
        out.add(section::READING_EXAMPLE_START, packed(&example_starts));
        out.add(section::READING_EXAMPLES, packed(&examples));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_is_known_by_its_file() {
        assert_eq!(ReadingSource::of("kXHC1983"), Some(ReadingSource::Xhc));
        assert_eq!(ReadingSource::of("/a/kHanyuPinyin.txt"), Some(ReadingSource::HanyuPinyin));
        assert_eq!(ReadingSource::of("zdic.txt"), None);
    }

    #[test]
    fn a_neutral_tone_beside_a_full_one_is_the_cards_only() {
        let (zi3, zi5) = (3, 5);
        let mut b = CharReadingsBuilder::default();
        for r in [zi5, zi3] {
            b.add(ReadingSource::Tghz, '子' as i32, 0, r);
        }
        let lists = b.listed[&('子' as i32)].clone();
        assert_eq!(b.ordered('子' as i32, &lists), (vec![zi3], vec![zi5]));
        // kMandarin's own (的 de) is a reading like any
        b.add(ReadingSource::Mandarin, '子' as i32, 0, zi5);
        let lists = b.listed[&('子' as i32)].clone();
        assert_eq!(b.ordered('子' as i32, &lists).0.len(), 2);
    }
}
