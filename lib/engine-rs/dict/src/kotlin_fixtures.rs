//! The engine data the Kotlin tests type on, checked against its committed files; `PARITY_RECORD=1 cargo test -p youmo-dict`
//! writes them anew.

use crate::chars::{TABLE, levels};
use crate::english;
use crate::ngram::Ngrams;
use crate::pinyin::PinyinBuilder;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use youmo_engine::pinyin::{ShuangpinScheme, syllables};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ime-core/src/testFixtures/resources/engine-data");
const PARITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/user");

fn pinyin(words: &[(&str, &str, f32)]) -> Vec<u8> {
    let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
    b.model.unigram("<unk>", -9.0, 0.0).unwrap();
    for (word, reading, prob) in words {
        b.model.unigram(word, *prob, 0.0).unwrap();
        b.entry(word, reading.split(' ').map(|s| syllables().id(s)).collect(), 0.0, 0).unwrap();
    }
    b.build(&[]).unwrap()
}

/// A made-up 通用规范汉字表 (TestCharLevels.kt names its characters): its first ones given, the boundaries' ranks placed, the
/// rest from U+4E00.
fn char_levels() -> Vec<u8> {
    let first = "的是大打你拟好角色一二三四五六七上八下叫员日期妤人山高谈淡话天行长畅达发干";
    let first: Vec<i32> = first.chars().map(|c| c as i32).collect();
    let placed = BTreeMap::from([
        (3500, 0x4E59),
        (3501, 0x4E5C),
        (6500, 0x4E5E),
        (6501, 0x3447),
        (8104, 0x7287),
        (8105, 0x2C8D9),
    ]);
    let others = [0x9AEE, 0x9B31, 0x9F98, 0x24770];
    let taken: HashSet<i32> = first.iter().chain(placed.values()).chain(&others).copied().collect();
    let mut rest = (0x4E00..).filter(|c| !taken.contains(c));
    let ranks = (1..=TABLE as i32).map(|r| {
        let given = first.get(r as usize - 1).or_else(|| placed.get(&r));
        (given.copied().unwrap_or_else(|| rest.next().unwrap()), r)
    });
    levels(&ranks.collect(), "髮\t发 髪\n鬱\t郁")
}

/// A syllable a line, then its keys under each 双拼 scheme; `-` where it has none.
fn shuangpin() -> Vec<u8> {
    let schemes = ["ZIRANMA", "MICROSOFT", "XIAOHE", "SHOUDAO", "LUAN17"];
    let mut out = format!("# syllable\t{}\n", schemes.join("\t"));
    for id in 0..syllables().count() as i32 {
        let keys = schemes.map(|s| ShuangpinScheme::named(s).unwrap().encode(id).unwrap_or("-".into()));
        if keys.iter().any(|k| k != "-") {
            out += &format!("{}\t{}\n", syllables().spelling(id), keys.join("\t"));
        }
    }
    out.into_bytes()
}

/// What the user model's own tests read: 你 好 吗 seen after each other, 了 and 行 at two readings.
fn user_words() -> Vec<u8> {
    let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
    for (word, prob, backoff) in [
        ("<unk>", -7.0, 0.0),
        ("你", -2.0, -0.5),
        ("好", -2.5, 0.0),
        ("吗", -3.5, 0.0),
        ("你好", -3.0, 0.0),
        ("了", -2.0, 0.0),
        ("解", -3.0, 0.0),
        ("行", -2.0, 0.0),
    ] {
        b.model.unigram(word, prob, backoff).unwrap();
    }
    b.model.ngram(&["你", "好"], -0.5, 0.0).unwrap();
    b.model.ngram(&["好", "吗"], -1.0, 0.0).unwrap();
    b.model.ngram(&["你", "好", "吗"], -0.1, 0.0).unwrap();
    for (word, reading) in [
        ("你", "ni"),
        ("好", "hao"),
        ("吗", "ma"),
        ("你好", "ni hao"),
        ("了", "le"),
        ("了", "liao"),
        ("解", "jie"),
        ("行", "hang"),
        ("行", "xing"),
    ] {
        b.entry(word, reading.split(' ').map(|s| syllables().id(s)).collect(), 0.0, 0).unwrap();
    }
    b.build(&[]).unwrap()
}

/// What readings of bare texts are tested on: 江 and 河 in words alone, 儿 read r and 了 liao only inside words,
/// 𠀀 beyond the basic plane.
fn polyphones() -> Vec<u8> {
    let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
    for (word, prob) in [("<unk>", -7.0), ("行", -2.0), ("银", -3.0), ("银行", -3.0), ("好", -2.5), ("西安", -3.0)]
    {
        b.model.unigram(word, prob, 0.0).unwrap();
    }
    for (word, reading, weight) in [
        ("行", "hang", -1.0),
        ("行", "xing", 0.0),
        ("银", "yin", 0.0),
        ("银行", "yin hang", 0.0),
        ("好", "hao", 0.0),
        ("银河", "yin he", 0.0),
        ("江河", "jiang he", 0.0),
        ("西安", "xi an", 0.0),
        ("这", "zhe", 0.0),
        ("儿", "er", 0.0),
        ("这儿", "zhe r", 0.0),
        ("𠀀", "qiu", 0.0),
        ("𠀀儿", "ba r", 0.0),
        ("了", "le", 0.0),
        ("解", "jie", 0.0),
        ("了解", "liao jie", 0.0),
    ] {
        b.entry(word, reading.split(' ').map(|s| syllables().id(s)).collect(), weight, 0).unwrap();
    }
    b.build(&[]).unwrap()
}

#[test]
fn the_kotlin_tests_data_is_what_this_builds() {
    let words = [
        ("你好", "ni hao", -1.0),
        ("你", "ni", -2.0),
        ("尼", "ni", -3.0),
        ("好", "hao", -2.0),
        ("号", "hao", -3.0),
        ("先", "xian", -2.0),
        ("西安", "xi an", -3.0),
        ("应", "ying", -2.0),
        ("一", "yi", -2.5),
        ("大雨", "da yu", -1.0),
        ("大于", "da yu", -1.5),
        ("大", "da", -3.0),
        ("毛", "mao", -1.0),
        ("猫", "mao", -1.5),
    ];
    // a first page of words, then 你
    let mut ni = vec![("你", "ni", -2.0)];
    ni.extend(["你好", "拟好", "尼好", "泥好", "你号", "拟号", "尼号"].map(|w| (w, "ni hao", -2.0)));
    // a hundred characters of xi, the likeliest first
    let xi: Vec<(String, f32)> =
        (0..100).map(|n| (char::from_u32('一' as u32 + n).unwrap().to_string(), -2.0 - n as f32 / 20.0)).collect();
    let xi: Vec<(&str, &str, f32)> = xi.iter().map(|(c, p)| (c.as_str(), "xi", *p)).collect();
    // each traditional character read as the WD-14p case's file reads it
    let trad = include_str!("../../../../uat/fixtures/trad-words.txt").lines().flat_map(|l| {
        let (word, reading) = l.split_once(' ').unwrap();
        let chars: Vec<&str> = word.split("").filter(|c| !c.is_empty()).collect();
        chars.into_iter().zip(reading.split(' ')).map(|(c, r)| (c, r, -3.0)).collect::<Vec<_>>()
    });
    let mut known = HashSet::new();
    let trad: Vec<(&str, &str, f32)> = trad.filter(|(c, r, _)| known.insert((*c, *r))).collect();
    let mut en = Ngrams::default();
    for (word, prob, backoff) in [("<unk>", -7.0, 0.0), ("<s>", -9.0, -0.5), ("hello", -1.3, 0.0)] {
        en.unigram(word, prob, backoff).unwrap();
    }
    let record = std::env::var_os("PARITY_RECORD").is_some_and(|v| v == "1");
    for (dir, name, made) in [
        (DIR, "words.data", pinyin(&words)),
        (DIR, "ni.data", pinyin(&ni)),
        (DIR, "xi.data", pinyin(&xi)),
        (DIR, "trad.data", pinyin(&trad)),
        (DIR, "english.data", english::build(&en).unwrap()),
        (DIR, "charlevels.data", char_levels()),
        (DIR, "shuangpin.tsv", shuangpin()),
        (PARITY, "words.data", user_words()),
        (PARITY, "polyphones.data", polyphones()),
    ] {
        let file = Path::new(dir).join(name);
        if record {
            std::fs::write(&file, &made).unwrap();
        }
        assert!(std::fs::read(&file).is_ok_and(|there| there == made), "{name} is not what this builds");
    }
}
