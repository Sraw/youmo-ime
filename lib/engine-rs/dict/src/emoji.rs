// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `emoji.data` from emoji-test.txt, CLDR's Chinese annotations and `lexicon/emoji.tsv`, and `chaizi.data` from
//! 汉语拆字字典 (kfcd/chaizi, CC BY 3.0).

use crate::text::{Ordered, Result, all_lines, before, ensure, one_char, units};
use std::collections::{BTreeMap, HashMap, HashSet};
use youmo_engine::PinyinData;
use youmo_engine::data::WordIndex;
use youmo_engine::lattice::{ModelScores, TextWords};
use youmo_engine::phrase::{Chaizi, EmojiData};
use youmo_engine::pinyin::LatinWords;
use youmo_engine::runtime::assets::{Blobs, EngineAssets};
use youmo_engine::runtime::queries::pinyins_of;
use youmo_engine::text::{lossy, u16s};
use youmo_engine::user::source_text::{is_blank, trim};
use youmo_engine::voice::is_han_script;

struct NoFiles;

impl Blobs for NoFiles {
    fn load(&self, name: &str) -> std::io::Result<youmo_engine::data::Bytes> {
        Err(std::io::Error::new(std::io::ErrorKind::NotFound, name))
    }
}

/// [data] as the engine reads words by it.
pub fn with_engine<R>(data: &PinyinData, see: impl FnOnce(&Reader) -> R) -> R {
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let latin = LatinWords::of(&data.dictionary);
    see(&Reader(EngineAssets::new(data, &index, &latin, &NoFiles, Box::new(|_| {}))))
}

pub struct Reader<'d>(EngineAssets<'d>);

impl Reader<'_> {
    /// [words], the commonest first by the model.
    fn by_use(&self, words: Vec<String>) -> Vec<String> {
        let model = &self.0.pinyin.model;
        let text = TextWords::new(model, self.0.index, ModelScores(model));
        let mut scored: Vec<(f32, String)> =
            words.into_iter().map(|w| (text.log_prob_after(&u16s(&w), &[]), w)).collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        scored.into_iter().map(|w| w.1).collect()
    }

    /// Each word's pinyin as the settings read a word the user adds, for the panel's search.
    fn pinyins(&self, words: &[String]) -> HashMap<String, Option<String>> {
        let texts: Vec<_> = words.iter().map(|w| u16s(w)).collect();
        pinyins_of(&self.0, &texts, true).into_iter().map(|(w, p)| (lossy(&w), p.map(|p| lossy(&p)))).collect()
    }
}

struct Annotation {
    emoji: String,
    keywords: Vec<String>,
    name: Option<String>,
}

/// emoji-test.txt's emoji: the panel's groups ([EmojiData::GROUPS]), and each written in full by how it is written bare.
struct Emoji {
    groups: Vec<(String, Vec<String>)>,
    full: HashMap<String, String>,
}

// the panel's groups; Component (skin tones alone) is none, as the panel tones an emoji itself
const GROUP_IDS: [(&str, &str); 9] = [
    ("Smileys & Emotion", "smileys"),
    ("People & Body", "people"),
    ("Animals & Nature", "nature"),
    ("Food & Drink", "food"),
    ("Travel & Places", "travel"),
    ("Activities", "activities"),
    ("Objects", "objects"),
    ("Symbols", "symbols"),
    ("Flags", "flags"),
];

// an emoji as CLDR and a user write it, U+FE0F left out
fn bare(emoji: &str) -> String {
    emoji.replace('\u{FE0F}', "")
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// A word pinyin can give: Han characters only, as [EmojiData]'s reader counts it.
fn is_word(w: &str) -> bool {
    (1..=EmojiData::MAX_WORD).contains(&w.encode_utf16().count()) && w.chars().all(|c| is_han_script(c as u32))
}

impl Emoji {
    /// emoji-test.txt's fully qualified emoji by group; a toned emoji is in no group (the long press makes those).
    fn read(test: &str) -> Result<Emoji> {
        let mut groups: HashMap<&str, Vec<String>> = HashMap::new();
        let mut full = HashMap::new();
        let mut group = None;
        for line in test.lines() {
            if let Some(name) = line.strip_prefix("# group: ") {
                let name = trim(name);
                group = GROUP_IDS.iter().find(|g| g.0 == name).map(|g| g.1);
                ensure!(
                    group.is_some() || name == "Component",
                    "a group emoji-test.txt has that the panel has not: {name}"
                );
            } else if !line.starts_with('#') && line.contains("; fully-qualified") {
                let code = |c: &str| u32::from_str_radix(c, 16).ok().and_then(char::from_u32);
                let emoji: Option<String> = trim(before(line, ';')).split(' ').map(code).collect();
                let emoji = emoji.ok_or_else(|| format!("not an emoji: {line}"))?;
                full.insert(bare(&emoji), emoji.clone());
                if let Some(group) = group.filter(|_| !emoji.contains(|c| ('\u{1F3FB}'..='\u{1F3FF}').contains(&c))) {
                    groups.entry(group).or_default().push(emoji);
                }
            }
        }
        let groups = EmojiData::GROUPS.iter().map(|&g| {
            let emoji = groups.remove(g).ok_or_else(|| format!("emoji-test.txt lacks groups: {g}"))?;
            Ok((g.to_string(), emoji))
        });
        Ok(Emoji { groups: groups.collect::<Result<_>>()?, full })
    }

    /// The annotations of CLDR's [xml] of the emoji there are, in its order, each written in full.
    fn annotations(&self, xml: &str) -> Vec<Annotation> {
        let mut keywords: Ordered<String, Vec<String>> = Ordered::new();
        let mut names = HashMap::new();
        for at in xml.split("<annotation cp=\"").skip(1) {
            let Some((cp, rest)) = at.split_once('"') else { continue };
            let (tts, rest) = rest.strip_prefix(" type=\"tts\"").map_or((false, rest), |r| (true, r));
            let Some((text, _)) = rest.strip_prefix('>').and_then(|r| r.split_once("</annotation>")) else { continue };
            let Some(emoji) = self.full.get(&bare(&unescape(cp))) else { continue };
            let text = unescape(text);
            if tts {
                names.insert(emoji.clone(), trim(&text).to_string());
            } else {
                let words = text.split('|').map(trim).filter(|w| !w.is_empty()).map(Into::into).collect();
                keywords.put(emoji.clone(), words);
            }
        }
        let annotation = |(emoji, keywords)| Annotation { name: names.remove(&emoji), emoji, keywords };
        keywords.entries.into_iter().map(annotation).collect()
    }

    /// The words of [annotations] and the edits (`word\temoji`, `-word\temoji`, `-word`), and how many of the edits take
    /// out what is not there.
    fn words(&self, annotations: &[Annotation], edits: &str) -> Result<(BTreeMap<String, Vec<String>>, usize)> {
        let mut words: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for a in annotations {
            if let Some(name) = a.name.as_ref().filter(|n| is_word(n)) {
                words.entry(name.clone()).or_default().push(a.emoji.clone());
            }
        }
        for a in annotations {
            for k in a.keywords.iter().filter(|k| is_word(k) && k.chars().nth(1).is_some()) {
                words.entry(k.clone()).or_default().push(a.emoji.clone());
            }
        }
        let mut stale = 0;
        for line in edits.lines() {
            let text = before(line, '#').trim_end();
            if is_blank(text) {
                continue;
            }
            let (word, listed) = text.split_once('\t').unwrap_or((text, ""));
            let word = trim(word);
            let full = listed
                .split(' ')
                .map(trim)
                .filter(|e| !e.is_empty())
                .map(|e| self.full.get(&bare(e)).cloned().ok_or_else(|| format!("not an emoji: {e}, in {line}")))
                .collect::<std::result::Result<Vec<String>, String>>()?;
            if let Some(word) = word.strip_prefix('-') {
                let had = match words.get_mut(word) {
                    Some(list) if !full.is_empty() => {
                        let before = list.len();
                        list.retain(|e| !full.contains(e));
                        list.len() < before
                    }
                    _ => words.remove(word).is_some(),
                };
                stale += usize::from(!had);
            } else {
                ensure!(is_word(word) && !full.is_empty(), "not a word and its emoji: {line}");
                let list = words.entry(word.into()).or_default();
                list.splice(0..0, full);
            }
        }
        for list in words.values_mut() {
            let mut seen = HashSet::new();
            list.retain(|e| seen.insert(e.clone()));
            list.truncate(EmojiData::MAX_EMOJI);
        }
        words.retain(|_, list| !list.is_empty());
        Ok((words, stale))
    }
}

const EMOJI_HEADER: &str =
    "emoji.data, youmo-dict's emoji: the panel's groups (@), then the Chinese words emoji stand for
from Unicode's emoji-test.txt and CLDR's annotations (Unicode-3.0, https://www.unicode.org/license.txt)";

/// `emoji.data` and what to say of it. Words alike in the panel's search are listed the commoner first (笑 before 孝).
pub fn emoji(test: &str, xml: &str, edits: &str, reader: &Reader) -> Result<(String, String)> {
    let emoji = Emoji::read(test)?;
    let annotations = emoji.annotations(xml);
    let (words, stale) = emoji.words(&annotations, edits)?;
    let mut sorted: Vec<String> = words.keys().cloned().collect();
    sorted.sort_by_cached_key(|w| units(w));
    let order = reader.by_use(sorted);
    let pinyin = reader.pinyins(&order);
    let unread = order.iter().filter(|w| !matches!(pinyin.get(*w), Some(Some(_)))).count();
    let mut said = String::new();
    if unread > 0 {
        said.push_str(&format!("emoji: {unread} words the pinyin data does not read: not found by search\n"));
    }
    if stale > 0 {
        said.push_str(&format!(
            "emoji: {stale} of the edits take out what is not there: CLDR has changed under them\n"
        ));
    }
    said.push_str(&format!(
        "emoji: {} in the panel, {} annotated, {} words\n",
        emoji.groups.iter().map(|g| g.1.len()).sum::<usize>(),
        annotations.len(),
        words.len()
    ));
    let listed: Vec<(String, Vec<String>)> = order.into_iter().map(|w| (w.clone(), words[&w].clone())).collect();
    Ok((EmojiData::format(&emoji.groups, &listed, EMOJI_HEADER, &pinyin), said))
}

/// Ways of more parts than this are no one's way to type a character.
const MAX_PARTS: usize = 4;

// a radical read as the character it stands for where the pinyin data's likeliest reading is another (艹 ao)
const RADICALS: [(&str, &str); 7] =
    [("艹", "草"), ("氵", "水"), ("亻", "人"), ("扌", "手"), ("犭", "犬"), ("刂", "刀"), ("灬", "火")];

const CHAIZI_HEADER: &str = "chaizi.data, youmo-dict's chaizi: characters by the pinyin of their parts, from the open
汉语拆字字典 (https://github.com/kfcd/chaizi, CC BY 3.0, https://creativecommons.org/licenses/by/3.0/)";

/// `chaizi.data` and what to say of it, less ways with a part the dictionary cannot read: each part by its likeliest
/// reading, as a rare one would spell the character as no one says it. The commonest characters of a spelling first.
pub fn chaizi(text: &str, reader: &Reader) -> (String, String) {
    let reading = |part: &str| {
        let part = RADICALS.iter().find(|r| r.0 == part).map_or(part, |r| r.1);
        before(&reader.0.char_reading(part), '/').to_string()
    };
    let spelt = |c: &str, way: &str| -> Option<String> {
        let parts: Vec<&str> = way.split(' ').filter(|p| !p.is_empty()).collect();
        let readings: Vec<String> = parts.iter().map(|p| reading(p)).collect();
        ((2..=MAX_PARTS).contains(&parts.len()) && !parts.contains(&c) && !readings.contains(&String::new()))
            .then(|| readings.concat())
    };
    let mut seen = HashSet::new();
    let mut chars = Vec::new();
    let mut spellings: Ordered<String, Vec<String>> = Ordered::new();
    for line in all_lines(text) {
        let mut fields = line.split('\t');
        let c = trim(fields.next().unwrap_or_default());
        let Some(character) = one_char(c) else { continue };
        if seen.insert(c.to_string()) {
            chars.push(c.to_string());
        }
        // a character, not the □ the dictionary writes for one it cannot
        if !is_han_script(character as u32) {
            continue;
        }
        for s in fields.filter_map(|way| spelt(c, way)) {
            let known = spellings.entry(c.into(), Vec::new);
            if !known.contains(&s) {
                known.push(s);
            }
        }
    }
    let count = chars.len();
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for c in reader.by_use(chars) {
        for s in spellings.get(&c).into_iter().flatten() {
            let list = found.entry(s.clone()).or_default();
            if list.len() < Chaizi::MAX {
                list.push(c.clone());
            }
        }
    }
    let by_parts = spellings.entries.len();
    let said = format!("chaizi: {count} characters, {by_parts} of them by their parts, {} spellings\n", found.len());
    (Chaizi::format(&found, CHAIZI_HEADER), said)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test() -> String {
        let of = |g: &str| match g {
            "Smileys & Emotion" => {
                "1F600 ; fully-qualified # x\n263A FE0F ; fully-qualified # x\n263A ; unqualified # x"
            }
            "People & Body" => "1F44B ; fully-qualified # x\n1F44B 1F3FB ; fully-qualified # x",
            _ => "1F415 ; fully-qualified # x",
        };
        let groups = GROUP_IDS.map(|g| format!("# group: {}\n{}\n", g.0, of(g.0)));
        format!("# emoji\n{}# group: Component\n1F3FB ; component\n", groups.concat())
    }

    const XML: &str = "<annotation cp=\"😀\">脸 | 笑脸|happy</annotation>\n<annotation cp=\"😀\" type=\"tts\">嘿嘿</annotation>\n<annotation cp=\"☺\">笑脸</annotation>\n<annotation cp=\"🐕\" type=\"tts\">狗</annotation>\n<annotation cp=\"🐕\">宠物 | 狗 &amp; 猫</annotation>\n<annotation cp=\"🦄\">独角兽</annotation>\n";

    #[test]
    fn words_are_the_annotations_with_the_edits() {
        let emoji = Emoji::read(&test()).unwrap();
        assert_eq!(emoji.groups[1].1, ["👋"]);
        let annotations = emoji.annotations(XML);
        assert_eq!(annotations.len(), 3);
        let words = |edits: &str| {
            let (words, stale) = emoji.words(&annotations, edits).map_err(|e| e.0)?;
            Ok::<_, String>((words.into_iter().map(|(w, e)| format!("{w} {}", e.concat())).collect::<Vec<_>>(), stale))
        };
        // a keyword of one character (脸) is no word, a name of one (狗) is
        assert_eq!(words("").unwrap().0, ["嘿嘿 😀", "宠物 🐕", "狗 🐕", "笑脸 😀☺\u{FE0F}"]);
        let edited = words("# x\n笑脸\t☺ 👋\n-狗\n-宠物\t🐕 # no\n-没有\n").unwrap();
        assert_eq!(edited, (vec!["嘿嘿 😀".to_string(), "笑脸 ☺\u{FE0F}👋😀".into()], 1));
        assert!(words("笑脸\tx").unwrap_err().starts_with("not an emoji: x"));
        assert!(words("happy\t👋").unwrap_err().starts_with("not a word and its emoji"));
        assert!(Emoji::read("# group: Robots\n").err().unwrap().0.contains("Robots"));
        assert!(Emoji::read("").err().unwrap().0.contains("lacks groups"));
    }

    /// The characters by their parts' spellings, as `chaizi.data` has them.
    fn spelt(words: &[(&str, &str, f32)], lines: &str) -> BTreeMap<String, String> {
        let mut b = crate::pinyin::PinyinBuilder::new(&["base".into()]).unwrap();
        b.model.unigram("<unk>", -9.0, 0.0).unwrap();
        let mut known = HashSet::new();
        for (i, (c, reading, weight)) in words.iter().enumerate() {
            if known.insert(c) {
                b.model.unigram(c, -1.0 - i as f32 / 100.0, 0.0).unwrap();
            }
            b.entry(c, crate::pinyin::tests::ids(reading), *weight, 0).unwrap();
        }
        let bytes = b.build(&[]).unwrap();
        let (text, _) = with_engine(&PinyinData::open(&bytes, true).unwrap(), |reader| chaizi(lines, reader));
        let row = |l: &str| l.split_once('\t').map(|(s, chars)| (s.to_string(), chars.to_string()));
        text.lines().filter(|l| !l.starts_with('#')).filter_map(row).collect()
    }

    #[test]
    fn a_character_is_spelt_by_its_parts_likeliest_readings() {
        // the side radicals' likeliest readings as dict_sc.txt has them: each is read as the character it stands for
        let words = [
            ("牛", "niu", 0.0),
            ("木", "mu", 0.0),
            ("林", "lin", 0.0),
            ("人", "ren", 0.0),
            ("弓", "gong", 0.0),
            ("长", "chang", 0.0),
            ("长", "zhang", -1.0),
            ("龙", "long", 0.0),
            ("可", "ke", 0.0),
            ("巴", "ba", 0.0),
            ("艹", "ao", 0.0),
            ("草", "cao", 0.0),
            ("氵", "san", 0.0),
            ("水", "shui", 0.0),
            ("亻", "dan", 0.0),
            ("扌", "ti", 0.0),
            ("手", "shou", 0.0),
            ("犭", "fan", 0.0),
            ("犬", "quan", 0.0),
            ("刂", "li", 0.0),
            ("刀", "dao", 0.0),
            ("灬", "biao", 0.0),
            ("火", "huo", 0.0),
        ];
        let lines = "犇\t牛 牛 牛\n森\t木 木 木\t木 林\n张\t弓 长\n芭\t草 巴\t艹 巴\n河\t氵 可\n何\t亻 可\n抲\t扌 可\n\
            犄\t犭 可\n剞\t可 刂\n炣\t可 灬\n从\t人 人\t从 人\n龘\t龙 龙 龙 龙 龙\n□\t人 木\n休\t人 木\n杀\t乂 木\n";
        let expected = [
            ("caoba", "芭"),
            ("gongchang", "张"),
            ("kedao", "剞"),
            ("kehuo", "炣"),
            ("mulin", "森"),
            ("mumumu", "森"),
            ("niuniuniu", "犇"),
            ("quanke", "犄"),
            ("renke", "何"),
            ("renmu", "休"),
            ("renren", "从"),
            ("shouke", "抲"),
            ("shuike", "河"),
        ];
        assert_eq!(spelt(&words, lines), expected.map(|(s, c)| (s.into(), c.into())).into());
    }

    #[test]
    fn a_spellings_characters_are_the_commonest_first_and_so_many() {
        let many: Vec<String> =
            (0..=Chaizi::MAX as u32).map(|i| char::from_u32(0x4E00 + i).unwrap().to_string()).collect();
        let lines: String = many.iter().rev().map(|c| format!("{c}\t口 木\n")).collect();
        let mut words: Vec<(&str, &str, f32)> = many.iter().map(|c| (c.as_str(), "yi", 0.0)).collect();
        words.extend([("口", "kou", 0.0), ("木", "mu", 0.0)]);
        let chars: String = spelt(&words, &lines)["koumu"].split_whitespace().collect();
        assert_eq!(chars, many[..Chaizi::MAX].concat());
    }
}
