// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How texts are read: their pinyin, and what voice may write for what it heard.

use crate::char_readings::ReadingSource;
use crate::container::{Writer, packed};
use crate::fixture::{Files, With, World, ids, run, strings, words};
use crate::pinyin::PinyinBuilder;
use youmo_engine::data::{CharLevels, Level};
use youmo_engine::pinyin::syllables;
use youmo_engine::runtime::assets::files::CHAR_LEVELS_DATA;
use youmo_engine::runtime::{UserWord, UserWordKind};
use youmo_engine::text::{Text, lossy, u16s};
use youmo_engine::voice::homophones::LEARNED_MIN;

/// 了 read le alone and liao in 了解.
fn liao_jie() -> Files {
    Files::with_words(&[("了", -2.0, "le"), ("解", -2.5, "jie"), ("了解", -3.0, "liao jie")])
}

fn read(w: &mut World, text: &str) -> Option<String> {
    w.engines.pinyin_of(&u16s(text)).map(|p| lossy(&p))
}

#[test]
fn a_word_is_read_as_its_first_character_never_is_alone() {
    run(&liao_jie(), With::default(), |w| {
        let long = format!("le{}", " liao jie".repeat(5));
        for (text, pinyin) in
            [("了解", "liao jie"), ("了了解", "le liao jie"), (&format!("了{}", "了解".repeat(5)), &long)]
        {
            assert_eq!(read(w, text).as_deref(), Some(pinyin), "{text}");
        }
    });
}

#[test]
fn a_sentence_is_read_up_to_thirty_two_characters() {
    run(&liao_jie(), With::default(), |w| {
        assert_eq!(read(w, &"了解".repeat(16)), Some(["liao jie"; 16].join(" ")));
        assert_eq!(read(w, &("了解".repeat(16) + "了")), None);
        assert_eq!(read(w, ""), None);
    });
}

fn homophones() -> PinyinBuilder {
    let mut b = words(&[
        ("公式", -4.7, "gong shi"),
        ("攻势", -6.0, "gong shi"),
        ("是", -2.0, "shi"),
        ("十", -3.0, "shi"),
        ("式", -4.0, "shi"),
        ("势", -6.0, "shi"),
    ]);
    for (c, syllable, tone) in [
        ('徐', "xu", 2),
        ('许', "xu", 3),
        ('静', "jing", 4),
        ('公', "gong", 1),
        ('攻', "gong", 1),
        ('式', "shi", 4),
        ('势', "shi", 4),
        ('长', "chang", 2),
        ('长', "zhang", 3),
        ('掌', "zhang", 3),
        ('是', "shi", 4),
        ('十', "shi", 2),
    ] {
        b.char_tone(c as i32, syllables().id(syllable), tone).unwrap();
        b.readings.add(ReadingSource::Mandarin, c as i32, syllables().id(syllable), tone);
    }
    // no tone in the tone table: its readings have it
    b.readings.add(ReadingSource::Mandarin, '婧' as i32, ids("jing")[0], 4);
    b
}

#[test]
fn a_word_of_the_users_is_put_in_for_what_voice_heard_alike() {
    let mut files = Files::default();
    files.pinyin(homophones());
    use UserWordKind::{Added, Learned};
    run(&files, With::default(), |w| {
        for (word, pinyin, kind, heard, written) in [
            ("徐婧", "xu jing", Added, "找徐静", "找徐婧"),
            // 许 is xu3
            ("徐婧", "xu jing", Added, "找许静", "找许静"),
            // any reading of a character that has several
            ("掌掌", "zhang zhang", Added, "长长", "掌掌"),
            // 攻势 is 1.3 less likely than 公式: past a learned word's 1, within an added one's 1.5
            ("攻势", "gong shi", Learned, "这个公式", "这个公式"),
            ("攻势", "gong shi", Added, "这个公式", "这个攻势"),
            ("公式", "gong shi", Added, "这个攻势", "这个公式"),
            // 婧 is never read qing
            ("徐婧", "xu qing", Added, "找徐静", "找徐静"),
        ] {
            let mut user = UserWord::new(u16s(word), u16s(pinyin), kind);
            user.count = LEARNED_MIN + 1.0;
            let h = w.engines.voice_homophones(&[user]);
            let put = w.engines.voice_pick(&h, &u16s(heard), &[], &[]);
            assert_eq!(lossy(&put), written, "{word} {pinyin} {kind:?} over {heard}");
        }
    });
}

#[test]
fn voices_other_writings_sound_the_same_tones_too_and_are_common() {
    let mut files = Files::default();
    files.pinyin(homophones());
    fn alike(w: &mut World, text: &str) -> Vec<String> {
        strings(&w.engines.voice_alike(&u16s(text)) as &[Text])
    }
    run(&files, With::default(), |w| {
        assert_eq!(alike(w, "公式"), ["攻势"]);
        // 十 is shi2; with no 通用规范汉字表 the model says what is common
        assert_eq!(alike(w, "势"), ["是", "式"]);
        assert!(alike(w, "式").iter().all(|t| t != "势"));
        assert!(alike(w, "徐静").is_empty());
        assert!(alike(w, "").is_empty());
    });
    // with it 一级 and 二级 alone, whatever the model says
    let mut levels = Writer::new(CharLevels::KIND, CharLevels::VERSION);
    let listed = [('势', Level::L1), ('式', Level::L2), ('是', Level::L3)];
    levels.add(CharLevels::CHARS, packed(&listed.map(|(c, _)| c as i32)));
    levels.add(CharLevels::LEVELS, packed(&listed.map(|(_, l)| l.ordinal() as i32)));
    files.put(CHAR_LEVELS_DATA, levels.bytes());
    run(&files, With::default(), |w| {
        assert_eq!(alike(w, "势"), ["式"]);
        assert_eq!(alike(w, "式"), ["势"]);
    });
}
