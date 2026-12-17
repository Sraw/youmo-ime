// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's words put in for what reads alike, the dictionary and their own words having a say; the word model has
//! none here, so each word's bonus puts it in.

use super::*;

const XU: i32 = 1;
const JING: i32 = 2;

fn u(s: &str) -> Text {
    s.encode_utf16().collect()
}

fn chars() -> Arc<CharTable> {
    let of: [(&str, &[(i32, i32)]); 14] = [
        ("徐", &[(XU, 2)]),
        ("许", &[(XU, 3)]),
        ("静婧靖", &[(JING, 4)]),
        ("公攻", &[(3, 1)]),
        ("式势", &[(4, 4)]),
        ("雨", &[(5, 3)]),
        ("长", &[(7, 2), (6, 3)]),
        ("掌", &[(6, 3)]),
        ("和", &[(8, 2), (8, 4)]),
        ("何", &[(8, 2)]),
        ("瑞芮", &[(9, 4)]),
        ("典", &[(10, 3)]),
        ("来", &[(11, 2)]),
        ("了", &[(12, 0)]),
    ];
    let readings = |r: &[(i32, i32)]| r.iter().map(|&(s, tone)| reading(s, tone)).collect::<Vec<i32>>();
    Arc::new(of.iter().flat_map(|(cs, r)| u(cs).into_iter().map(move |c| (c, readings(r)))).collect())
}

/// [read]: 徐静 a word of it, its second character's tone.
struct Fake {
    read: Option<i32>,
}

impl Dictionary for Fake {
    fn is_word(&self, text: &[u16]) -> bool {
        let words: &[&str] =
            if self.read.is_some() { &["徐静"] } else { &["公式", "攻势", "徐静雨", "瑞典"] };
        words.iter().any(|w| u(w) == text)
    }

    fn is_common(&self, text: &[u16]) -> bool {
        self.read.is_none() && ["公式", "瑞典"].iter().any(|w| u(w) == text)
    }

    fn word_reading(&self, text: &[u16]) -> Option<Vec<i32>> {
        self.read.filter(|_| text == u("徐静")).map(|tone| vec![reading(XU, 2), reading(JING, tone)])
    }
}

fn word(text: &str, kind: UserWordKind, count: f32) -> UserWord {
    UserWord {
        text: u(text),
        pinyin: Text::new(),
        kind,
        count,
        never_corrected: false,
        last_used: UserWord::NEVER,
        idle: UserWord::NEVER,
        order: 0,
        voice_always: false,
        table: Text::new(),
    }
}

fn added(text: &str) -> UserWord {
    word(text, UserWordKind::Added, 0.0)
}

fn learned(text: &str, count: f32) -> UserWord {
    word(text, UserWordKind::Learned, count)
}

fn homophones(words: &[UserWord]) -> VoiceHomophones {
    let chars = chars();
    // as typed: a character's first reading of its syllable
    let readings = |w: &UserWord| w.text.iter().map(|c| chars.get(c).map(|r| vec![r[0]])).collect();
    VoiceHomophones::of(words, &readings, chars.clone())
}

fn replaced(h: &VoiceHomophones, text: &str, dictionary: &Fake) -> String {
    let spans: Vec<Span> = h.candidates(&u(text)).into_iter().filter(|s| allowed(s, h.word(s), dictionary)).collect();
    String::from_utf16(&h.pick(&u(text), &spans, &[], &mut |texts| vec![0.0; texts.len()])).unwrap()
}

// @Uat("VO-38")
#[test]
fn what_reads_as_a_word_of_the_users_becomes_it_but_where_the_dictionary_or_their_own_words_say_otherwise() {
    let of_a_table = |text: &str| UserWord { table: u("wbx"), ..learned(text, 9.0) };
    let xu = || added("徐婧");
    let several = || vec![xu(), added("何芮"), added("婧攻")];
    for (why, words, heard, out) in [
        ("learned, typed more than three times", vec![learned("徐婧", 4.0)], "找一下徐静，", "找一下徐婧，"),
        ("added: at once", vec![xu()], "找一下徐静，", "找一下徐婧，"),
        ("learned, typed three times: no part", vec![learned("徐婧", 3.0)], "找一下徐静，", "找一下徐静，"),
        ("the tones must match too", vec![xu()], "许静来了", "许静来了"),
        ("a word the user typed themselves, however seldom", vec![xu(), learned("徐静", 1.0)], "徐静来了", "徐静来了"),
        ("nor one inside a longer word of theirs", vec![xu(), learned("徐静静", 1.0)], "徐静静", "徐静静"),
        ("over a common word too: the user's say", vec![added("攻势")], "这个公式", "这个攻势"),
        ("and a learned one", vec![learned("攻势", 4.0)], "这个公式", "这个攻势"),
        ("nothing inside a longer word of the dictionary", vec![xu()], "徐静雨来了", "徐静雨来了"),
        ("nothing across a common word's edge", vec![added("何芮")], "和瑞典", "和瑞典"),
        ("no word crossing it", vec![added("何芮")], "和瑞来了", "何芮来了"),
        ("a character of several readings matches by any", vec![added("掌掌")], "长长", "掌掌"),
        ("of words read alike, the added first", vec![learned("徐靖", 9.0), xu()], "徐静", "徐婧"),
        ("then the most typed", vec![learned("徐婧", 5.0), learned("徐靖", 9.0)], "徐静", "徐靖"),
        ("several in one segment", several(), "徐静和和瑞", "徐婧和何芮"),
        ("of overlapping ones the first from the start", several(), "徐静公", "徐婧公"),
        ("next to digits and letters", several(), "3徐静OK", "3徐婧OK"),
        ("a single character is no stretch", several(), "a徐", "a徐"),
        ("a word a table remembered is never put in", vec![of_a_table("徐婧")], "徐静", "徐静"),
        ("yet it is the user's own word", vec![xu(), of_a_table("徐静")], "徐静来了", "徐静来了"),
    ] {
        assert_eq!(replaced(&homophones(&words), heard, &Fake { read: None }), out, "{why}");
    }
    // a dictionary word read in other tones is left alone; one whose tone is not known reads as any
    let h = homophones(&[xu()]);
    assert_eq!(replaced(&h, "徐静", &Fake { read: Some(3) }), "徐静");
    assert_eq!(replaced(&h, "徐静", &Fake { read: Some(0) }), "徐婧");
}

// @Uat("VO-66")
#[test]
fn only_the_always_words_stay_hard_replaced_beside_the_hotword_prompt() {
    let h = homophones(&[UserWord { voice_always: true, ..added("徐婧") }, added("何芮")]);
    let always = h.always_only();
    let heard = "徐静来了，和瑞说";
    assert_eq!(replaced(&always, heard, &Fake { read: None }), "徐婧来了，和瑞说");
    assert_eq!(replaced(&h, heard, &Fake { read: None }), "徐婧来了，何芮说");
    assert_eq!(always.always_only().words().len(), 1);
    assert!(homophones(&[added("何芮")]).always_only().is_empty());
}
