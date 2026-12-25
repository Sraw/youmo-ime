// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What `pinyin` reads beside the model: dictionaries, curated lists (lexicon/) and tones.

use crate::pinyin::PinyinBuilder;
use crate::text::{Ordered, Result, before, each_line, ensure, hex};
use std::collections::{BTreeMap, HashSet};
use youmo_engine::data::{Misreading, ToneTable};
use youmo_engine::pinyin::syllables;
use youmo_engine::reading::ToneMark;
use youmo_engine::user::source_text::{fields, is_blank, java_float, trim};

/// A list's words, the first field of each line.
pub fn words(text: &str) -> HashSet<String> {
    text.lines()
        .map(|l| trim(before(l, '\t')))
        .filter(|w| !w.is_empty() && !w.starts_with('#'))
        .map(Into::into)
        .collect()
}

/// The words that are to be nowhere, nor in the model: `remove.tsv`'s, and `reject.tsv`'s (rejected) no
/// dictionary holds (a pack or the model may still have one from before it was turned down).
pub fn gone<'t>(
    removed: &HashSet<String>,
    rejected: HashSet<String>,
    dictionaries: impl Iterator<Item = &'t str>,
) -> HashSet<String> {
    let mut gone = rejected;
    for word in dictionaries.flat_map(str::lines).filter_map(|line| fields(line).first().copied()) {
        gone.remove(word);
    }
    gone.extend(removed.iter().cloned());
    gone
}

/// `pin'yin` as syllable ids, None for one the engine does not know.
pub fn syllable_ids(pinyin: &str) -> Option<Vec<i32>> {
    pinyin.split('\'').map(|s| Some(syllables().id(s)).filter(|&id| id >= 0)).collect()
}

/// A curated list, `word<TAB>pin'yin[<TAB>...]` a line, `#` comments: each word's readings, in order.
pub fn curated(text: &str, source: &str) -> Result<Ordered<String, Vec<String>>> {
    let mut out = Ordered::new();
    each_line(text, source, |line, _| {
        if is_blank(line) || line.starts_with('#') {
            return Ok(());
        }
        let mut f = line.split('\t').map(trim);
        let (word, reading) = (f.next().unwrap_or_default(), f.next().unwrap_or_default());
        ensure!(
            syllable_ids(reading).is_some_and(|s| s.len() == word.chars().count()),
            "\"{reading}\" is no reading of {word}"
        );
        let readings = out.entry(word.to_string(), Vec::new);
        if !readings.iter().any(|r| r == reading) {
            readings.push(reading.to_string());
        }
        Ok(())
    })?;
    Ok(out)
}

/// Words often misread (般若 bō rě, not ban ruo) from `lexicon/misreadings.tsv`, each with its true reading as typed:
/// the dictionary has both readings, the misread ones lower, so the candidate shows the right one.
pub fn misreadings(text: &str, source: &str) -> Result<Vec<(Misreading, String)>> {
    let mut out = Vec::new();
    each_line(text, source, |line, _| {
        if is_blank(line) || line.starts_with('#') {
            return Ok(());
        }
        let f: Vec<&str> = line.split('\t').map(trim).collect();
        ensure!(f.len() >= 3 && f.iter().all(|f| !f.is_empty()), "expected \"word<TAB>reading<TAB>misreadings\"");
        let (word, reading) = (f[0], f[1]);
        let spelt = reading.split(' ').filter(|s| !s.is_empty()).map(|s| ToneMark::parse(s).map(|r| r.0));
        let typed = spelt.collect::<Option<Vec<_>>>().map(|s| s.join("'")).unwrap_or_default();
        let misread: Vec<String> = f[2].split(',').map(Into::into).collect();
        for r in std::iter::once(&typed).chain(&misread) {
            let ids = syllable_ids(r).ok_or_else(|| format!("\"{r}\" is no reading of {word}"))?;
            ensure!(ids.len() == word.chars().count(), "not a syllable a character: {line}");
        }
        ensure!(!misread.contains(&typed), "a misreading is the reading: {line}");
        out.push((Misreading { word: word.into(), reading: reading.into(), misread }, typed));
        Ok(())
    })?;
    Ok(out)
}

/// What [`char_edits`] does to one reading of a character: the others keep their weights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CharEdit {
    Remove,
    /// With this log10 weight, as the dictionary's third column.
    Add(f32),
    Weight(f32),
}

/// A character and one of its readings.
type CharReading = (String, String);

/// `lexicon/char-readings.tsv`: `character<TAB>reading<TAB>remove|add|weight<TAB>weight, or -` a line.
pub fn char_edits(text: &str, source: &str) -> Result<Ordered<CharReading, CharEdit>> {
    let mut out = Ordered::new();
    each_line(text, source, |line, _| {
        if is_blank(line) || line.starts_with('#') {
            return Ok(());
        }
        let f: Vec<&str> = line.split('\t').map(trim).collect();
        ensure!(f.len() >= 4, "expected \"character<TAB>reading<TAB>remove|add|weight<TAB>weight\"");
        let (character, reading) = (f[0], f[1]);
        ensure!(character.chars().count() == 1, "\"{character}\" is not one character");
        ensure!(syllable_ids(reading).is_some_and(|s| s.len() == 1), "\"{reading}\" is no reading of {character}");
        let weight = || java_float(f[3]).filter(|w| w.is_finite());
        let edit = match f[2] {
            "remove" => (f[3] == "-").then_some(CharEdit::Remove),
            "add" => weight().map(CharEdit::Add),
            "weight" => weight().map(CharEdit::Weight),
            kind => return Err(format!("no \"{kind}\": remove, add or weight").into()),
        };
        let edit = edit.ok_or_else(|| format!("bad weight \"{}\" for {}", f[3], f[2]))?;
        let key = (character.to_string(), reading.to_string());
        ensure!(out.get(&key).is_none(), "{character} {reading} twice");
        out.put(key, edit);
        Ok(())
    })?;
    Ok(out)
}

/// Reads libime's dictionary text with `lexicon/`'s corrections; an unknown syllable is skipped and counted.
pub struct Dictionary {
    pub removed: HashSet<String>,
    pub readings: Ordered<String, Vec<String>>,
    /// Each with its reading as typed first, then the misread ones.
    pub misread: Ordered<String, Vec<String>>,
    pub chars: Ordered<CharReading, CharEdit>,
    /// The readings of `chars` and of misread characters the dictionaries have.
    pub met: HashSet<CharReading>,
    pub entries: usize,
    /// Readings of the dictionaries left out or replaced.
    pub corrections: usize,
    /// Unknown syllable to how many readings it made us skip.
    pub unknown: BTreeMap<String, usize>,
    pub skipped: usize,
}

// a misread reading's log10 beside the right one's
const MISREAD_WEIGHT: f32 = -1.0;

impl Dictionary {
    pub fn read(&mut self, text: &str, source: &str, into: &mut PinyinBuilder) -> Result<()> {
        each_line(text, source, |line, _| {
            let f = fields(line);
            if f.is_empty() {
                return Ok(());
            }
            ensure!((2..=3).contains(&f.len()), "expected \"word pinyin [weight]\", got \"{line}\"");
            let weight = match f.get(2) {
                Some(w) => java_float(w).ok_or_else(|| format!("bad weight \"{w}\""))?,
                None => 0.0,
            };
            into.listed(weight);
            let word = f[0].to_string();
            let one = is_char(&word);
            let misread = self.misread.get(&word);
            if self.removed.contains(&word) || self.readings.get(&word).is_some() || !one && misread.is_some() {
                self.corrections += 1;
                return Ok(());
            }
            if !one {
                return self.add(&word, f[1], weight, into);
            }
            let given = misread.is_some_and(|m| m[1..].iter().any(|r| r == f[1]));
            let key = (word, f[1].to_string());
            let edit = self.chars.get(&key).copied();
            if edit.is_some() || misread.is_some() {
                self.met.insert(key.clone());
            }
            let weight = match edit {
                Some(CharEdit::Add(_)) => {
                    return Err(format!("{} {} is there already, not to be added", key.0, key.1).into());
                }
                Some(CharEdit::Weight(w)) if !given => w,
                None if !given => weight,
                // [`corrected`](Self::corrected) gives a misread one
                _ => {
                    self.corrections += 1;
                    return Ok(());
                }
            };
            self.add(&key.0, f[1], weight, into)
        })
    }

    /// The words of the corrections, each under the readings listed: after every dictionary is read. A misread
    /// character's other readings stay as they were; a line of `chars` that changes nothing is an error.
    pub fn corrected(&mut self, into: &mut PinyinBuilder) -> Result<()> {
        let mut all = Vec::new();
        for (key, edit) in &self.chars.entries {
            let (character, reading) = key;
            ensure!(
                !self.removed.contains(character) && self.readings.get(character).is_none(),
                "{character} {reading}: remove.tsv or readings.tsv has {character} whole"
            );
            let place = self.misread.get(character).and_then(|m| m.iter().position(|r| r == reading));
            match (edit, place) {
                (CharEdit::Weight(_), Some(1..)) => {}
                (CharEdit::Remove, Some(_)) | (CharEdit::Add(_), Some(1..)) => {
                    return Err(format!("{character} {reading} is in misreadings.tsv too").into());
                }
                (CharEdit::Add(weight), _) => all.push((character.clone(), reading.clone(), *weight)),
                _ => ensure!(self.met.contains(key), "{character} {reading} is in no dictionary"),
            }
        }
        for (word, list) in &self.readings.entries {
            if self.misread.get(word).is_none() {
                all.extend(list.iter().map(|r| (word.clone(), r.clone(), 0.0)));
            }
        }
        for (word, list) in &self.misread.entries {
            for (i, r) in list.iter().enumerate() {
                let key = (word.clone(), r.clone());
                let edit = self.chars.get(&key);
                // a character's true reading, by the dictionary or an `add`
                if i == 0 && (self.met.contains(&key) || edit.is_some()) {
                    continue;
                }
                let weight = match edit {
                    Some(CharEdit::Weight(w)) => *w,
                    _ if i == 0 => 0.0,
                    _ => MISREAD_WEIGHT,
                };
                all.push((key.0, key.1, weight));
            }
        }
        for (word, reading, weight) in all {
            if !self.removed.contains(&word) {
                self.add(&word, &reading, weight, into)?;
            }
        }
        Ok(())
    }

    fn add(&mut self, word: &str, pinyin: &str, weight: f32, into: &mut PinyinBuilder) -> Result<()> {
        if let Some(ids) = syllable_ids(pinyin) {
            into.entry(word, ids, weight, 0)?;
            self.entries += 1;
            return Ok(());
        }
        let unknown: HashSet<&str> = pinyin.split('\'').filter(|s| syllables().id(s) < 0).collect();
        for s in unknown {
            *self.unknown.entry(s.into()).or_default() += 1;
        }
        self.skipped += 1;
        Ok(())
    }
}

fn is_char(word: &str) -> bool {
    word.chars().nth(1).is_none()
}

fn syllable(marked: &str) -> Option<(i32, i32)> {
    let (spelling, tone) = ToneMark::parse(marked)?;
    Some((syllables().id(&spelling), tone)).filter(|s| s.0 >= 0)
}

/// pinyin-data's `U+597D: hǎo,hào` lines: character, syllable, tone; an untypable syllable (ê̄) is skipped.
pub fn char_tones(text: &str, source: &str, mut add: impl FnMut(i32, i32, i32) -> Result<()>) -> Result<()> {
    each_line(text, source, |line, _| {
        let body = trim(before(line, '#'));
        if body.is_empty() {
            return Ok(());
        }
        let (cp, readings) = body
            .strip_prefix("U+")
            .and_then(|b| b.split_once(':'))
            .and_then(|(cp, r)| Some((hex(cp)?, r)))
            .ok_or("expected \"U+XXXX: reading,reading\"")?;
        if cp < ToneTable::MAX_CODE_POINT {
            for (s, t) in readings.split([',', ' ']).filter_map(syllable) {
                add(cp, s, t)?;
            }
        }
        Ok(())
    })
}

/// A toned reading (`ài hào`) of [word]; None without one syllable a character.
pub fn toned(word: &str, reading: &str) -> Option<(Vec<i32>, Vec<i32>)> {
    let read: Vec<(i32, i32)> =
        trim(reading).split(' ').filter(|s| !s.is_empty()).map(syllable).collect::<Option<_>>()?;
    (!read.is_empty() && read.len() == word.chars().count()).then(|| read.into_iter().unzip())
}

/// phrase-pinyin-data's `爱好: ài hào` lines; a word without one syllable a character is skipped.
pub fn phrase_tones(text: &str, source: &str, into: &mut PinyinBuilder) -> Result<()> {
    each_line(text, source, |line, _| {
        let body = trim(before(line, '#'));
        if body.is_empty() {
            return Ok(());
        }
        let (word, reading) =
            body.split_once(':').filter(|(w, _)| !w.is_empty()).ok_or("expected \"word: reading\"")?;
        let word = trim(word);
        toned(word, reading).map_or(Ok(()), |(s, t)| into.word_tones(word, s, t))
    })
}

/// `lexicon/tones.tsv`'s lines: unlike a downloaded list's, one without one syllable a character is an error.
pub fn curated_tones(text: &str, source: &str, into: &mut PinyinBuilder) -> Result<()> {
    each_line(text, source, |line, _| {
        if is_blank(line) || line.starts_with('#') {
            return Ok(());
        }
        let f: Vec<&str> = line.split('\t').map(trim).collect();
        ensure!(f.len() >= 2 && !f[0].is_empty(), "expected \"word<TAB>reading<TAB>date<TAB>note\"");
        let (s, t) =
            toned(f[0], f[1]).ok_or_else(|| format!("\"{}\" is not a syllable a character of {}", f[1], f[0]))?;
        into.word_tones(f[0], s, t)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinyin::tests::ids;

    #[test]
    fn a_word_turned_down_is_gone_unless_a_dictionary_holds_it() {
        let removed = words("好骚\tjunk\n");
        let rejected = words("# word\tkind\n快三\tjunk\n长期\tphrase\n");
        let gone = gone(&removed, rejected, ["长期 chang'qi\n好骚 hao'sao 0\n"].into_iter());
        assert_eq!(gone, words("好骚\n快三\n"));
    }

    #[test]
    fn a_curated_list_is_refused_at_a_reading_the_engine_does_not_know() {
        let list = curated("# a list\n行 行\n", "l").err().unwrap();
        assert_eq!(list.0, "l:2: \"\" is no reading of 行 行");
        let list = curated("行\txing\t2026\n行\thang\n\u{20BB7}野\tji'ye\n", "l").unwrap();
        assert_eq!(list.entries[0], ("行".into(), vec!["xing".into(), "hang".into()]));
        assert_eq!(list.entries.len(), 2);
    }

    #[test]
    fn a_misread_word_has_its_reading_typed_and_the_misread_ones() {
        let read = misreadings("般若\tbō rě\tban'ruo,bo'ruo\tnote\n律\tlǜ\tlu\n", "m").unwrap();
        assert_eq!((read[0].1.as_str(), read[0].0.misread.len(), read[1].1.as_str()), ("bo're", 2, "lv"));
        for (line, wrong) in [
            ("般若\tbō rě", "expected \"word<TAB>reading<TAB>misreadings\""),
            ("般若\tbō rě\tban", "not a syllable a character: 般若\tbō rě\tban"),
            ("般若\tbō rě\tbo're", "a misreading is the reading: 般若\tbō rě\tbo're"),
            ("般若\tbō rě\tban'xx", "\"ban'xx\" is no reading of 般若"),
        ] {
            assert_eq!(misreadings(line, "m").unwrap_err().0, format!("m:1: {wrong}"));
        }
    }

    fn dictionary(removed: &str, readings: &str, misread: &str, chars: &str) -> Result<Dictionary> {
        let mut d = Dictionary {
            removed: words(removed),
            readings: curated(readings, "r")?,
            misread: Ordered::new(),
            chars: char_edits(chars, "c")?,
            met: HashSet::new(),
            entries: 0,
            corrections: 0,
            unknown: BTreeMap::new(),
            skipped: 0,
        };
        for (m, typed) in misreadings(misread, "m")? {
            d.misread.put(m.word, std::iter::once(typed).chain(m.misread).collect());
        }
        Ok(d)
    }

    // each reading compiled of what [text] and [d] give, with its weight, sorted
    fn compiled(d: Result<Dictionary>, text: &str) -> Result<Vec<String>> {
        let mut into = PinyinBuilder::new(&["base".into()])?;
        let mut d = d?;
        d.read(text, "t", &mut into)?;
        d.corrected(&mut into)?;
        let mut out: Vec<String> = into
            .read()
            .map(|(word, ids, weight)| {
                let spelt: Vec<String> = ids.iter().map(|&s| syllables().spelling(s).to_string()).collect();
                format!("{word} {} {weight}", spelt.join("'"))
            })
            .collect();
        out.sort();
        Ok(out)
    }

    #[test]
    fn correcting_a_characters_reading_leaves_every_other_weight() {
        // more weights than the codebook has places
        let text: String = (0..900).map(|i| format!("{} yi -{}\n", han(i), 0.001 * (i * i) as f32)).collect();
        let weights = |chars: &str| {
            let mut into = PinyinBuilder::new(&["base".into()]).unwrap();
            into.model.unigram("<unk>", -6.0, 0.0).unwrap();
            let mut d = dictionary("", "", "", chars).unwrap();
            d.read(&text, "t", &mut into).unwrap();
            d.corrected(&mut into).unwrap();
            let bytes = into.build(&[]).unwrap();
            let data = youmo_engine::PinyinData::open(&bytes, true).unwrap();
            let p = &data.dictionary;
            let yi = p.child(0, syllables().id("yi"));
            (0..p.word_count(yi))
                .map(|i| (data.vocabulary.word(p.word(yi, i) as usize), p.weight(yi, i)))
                .collect::<BTreeMap<_, _>>()
        };
        let before = weights("");
        let edits: String = (0..300).map(|i| format!("{}\tyi\tremove\t-\t2026-12-22\tt\n", han(i * 2))).collect();
        let after = weights(&edits);
        assert_eq!((before.len(), after.len()), (900, 600));
        assert!(after.iter().all(|(word, weight)| before[word] == *weight));
    }

    fn han(i: u32) -> char {
        char::from_u32(0x4e00 + i).unwrap()
    }

    const DICTIONARY: &str =
        "被 bei -0.5\n被 pi -1\n被子 bei'zi\n的 de 0\n的 di -3.5\n的 dian -5\n唔 en -0.2\n唔 ng -0.3\n唔 wu -0.1\n";

    #[test]
    fn a_characters_reading_is_edited_and_its_others_keep_their_weights() {
        let edits = "# a list\n被\tpi\tremove\t-\t2026-12-22\tnote\n的\tdi\tweight\t-2\n被\tbi\tadd\t-1.5\n";
        assert_eq!(
            compiled(dictionary("", "", "", edits), DICTIONARY).unwrap(),
            [
                "唔 en -0.2",
                "唔 ng -0.3",
                "唔 wu -0.1",
                "的 de 0",
                "的 di -2",
                "的 dian -5",
                "被 bei -0.5",
                "被 bi -1.5",
                "被子 bei'zi 0"
            ]
        );
    }

    #[test]
    fn a_character_is_edited_beside_the_other_lists() {
        let edits = "的\tdi\tremove\t-\n唔\twu\tweight\t-0.4\n";
        let d = dictionary("被子\n", "被\tbei\n", "唔\tńg\ten\n", edits);
        let expected = ["唔 en -1", "唔 ng -0.3", "唔 wu -0.4", "的 de 0", "的 dian -5", "被 bei 0"];
        assert_eq!(compiled(d, DICTIONARY).unwrap(), expected);
    }

    #[test]
    fn a_misread_character_keeps_its_other_readings() {
        let text = "骰 shai 0.2\n骰 tou -0.1\n帧 zheng 0\n帧 zhen 0\n豉 shi 0\n";
        let misread = "骰\ttóu\tshai\n帧\tzhēn\tzheng\n豉\tchǐ\tshi,si\n";
        let of = |edits: &str| compiled(dictionary("", "", misread, edits), text).unwrap();
        let rest = ["骰 shai -1", "骰 tou -0.1"];
        // the true reading where the dictionary lacks it, and a misread one's own weight
        let own = of("豉\tshi\tweight\t-0.3\n");
        assert_eq!(own[..5], ["帧 zhen 0", "帧 zheng -1", "豉 chi 0", "豉 shi -0.3", "豉 si -1"]);
        assert_eq!(own[5..], rest);
        assert_eq!(of("豉\tchi\tadd\t-0.6\n")[2], "豉 chi -0.6");
    }

    #[test]
    fn a_line_for_a_character_that_does_nothing_is_refused() {
        let wrong = |removed: &str, readings: &str, misread: &str, edits: &str| {
            compiled(dictionary(removed, readings, misread, edits), DICTIONARY).unwrap_err().0
        };
        for (edits, why) in [
            ("被", "c:1: expected \"character<TAB>reading<TAB>remove|add|weight<TAB>weight\""),
            ("被子\tbei\tremove\t-", "c:1: \"被子\" is not one character"),
            ("被\thng\tremove\t-", "c:1: \"hng\" is no reading of 被"),
            ("被\tbei'zi\tremove\t-", "c:1: \"bei'zi\" is no reading of 被"),
            ("被\tpi\tdrop\t-", "c:1: no \"drop\": remove, add or weight"),
            ("被\tpi\tremove\t-1", "c:1: bad weight \"-1\" for remove"),
            ("被\tpi\tweight\t-", "c:1: bad weight \"-\" for weight"),
            ("被\tpi\tremove\t-\n被\tpi\tweight\t0", "c:2: 被 pi twice"),
            ("被\tpo\tremove\t-", "被 po is in no dictionary"),
            ("被\tpo\tweight\t-1", "被 po is in no dictionary"),
            ("被\tpi\tadd\t-1", "t:2: 被 pi is there already, not to be added"),
        ] {
            assert_eq!(wrong("", "", "", edits), why);
        }
        let whole = "被 pi: remove.tsv or readings.tsv has 被 whole";
        assert_eq!(wrong("被\n", "", "", "被\tpi\tremove\t-"), whole);
        assert_eq!(wrong("", "被\tbei", "", "被\tpi\tremove\t-"), whole);
        for (edit, reading) in [("en\tremove\t-", "en"), ("ng\tremove\t-", "ng"), ("e\tadd\t0", "e")] {
            let twice = format!("唔 {reading} is in misreadings.tsv too");
            assert_eq!(wrong("", "", "唔\tńg\ten,e", &format!("唔\t{edit}")), twice);
        }
    }

    #[test]
    fn a_dictionary_is_corrected_by_the_lists() {
        let mut into = PinyinBuilder::new(&["base".into()]).unwrap();
        let mut d = dictionary("坏词\tnote\n# x\n", "行\txing", "", "").unwrap();
        d.misread.put("般若".into(), vec!["bo're".into(), "ban'ruo".into()]);
        d.read("坏词 huai'ci\n行 hang 0.5\n好 hao -0.5\n诶 ei'xx\n般若 ban'ruo\n", "t", &mut into).unwrap();
        d.corrected(&mut into).unwrap();
        assert_eq!((d.entries, d.corrections, d.skipped), (4, 3, 1));
        assert_eq!(d.unknown.keys().collect::<Vec<_>>(), ["xx"]);
        assert_eq!(d.read("好", "t", &mut into).unwrap_err().0, "t:1: expected \"word pinyin [weight]\", got \"好\"");
    }

    #[test]
    fn tones_are_read_by_their_marks() {
        let mut got = Vec::new();
        char_tones("# x\nU+597D: hǎo,hào  # 好\nU+8BF6: ê̄ ei1\n", "c", |c, s, t| {
            got.push((c, s, t));
            Ok(())
        })
        .unwrap();
        let hao = syllables().id("hao");
        assert_eq!(got, [(0x597D, hao, 3), (0x597D, hao, 4), (0x8BF6, syllables().id("ei"), 1)]);
        assert!(char_tones("597D: hǎo", "c", |_, _, _| Ok(())).is_err());
        assert_eq!(toned("爱好", "ài hào"), Some((ids("ai hao"), vec![4, 4])));
        assert_eq!(toned("爱好", "ài"), None);
    }
}
