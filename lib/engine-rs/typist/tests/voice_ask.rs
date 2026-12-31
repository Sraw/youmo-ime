//! 改错后问要不要记住 typed through the typist over a few words compiled in memory: what a keyboard past Android is told to ask.

// the compilers' own source, as core/tests/runtime takes it: their crate is a command alone, with no library to depend on
#[allow(dead_code)]
#[path = "../../dict/src/char_readings.rs"]
mod char_readings;
#[allow(dead_code)]
#[path = "../../dict/src/container.rs"]
mod container;
#[allow(dead_code)]
#[path = "../../dict/src/ngram.rs"]
mod ngram;
#[allow(dead_code)]
#[path = "../../dict/src/pinyin.rs"]
mod pinyin;
#[allow(dead_code)]
#[path = "../../dict/src/text.rs"]
mod text;

use char_readings::ReadingSource;
use pinyin::PinyinBuilder;
use std::time::Duration;
use youmo_board::voice_ask::Now;
use youmo_engine::handwriting::InkReading;
use youmo_engine::pinyin::syllables;
use youmo_pack::testing::{scratch, stored_zip};
use youmo_typist::typist::{Key, Typist, WordKind};
use youmo_typist::voice_ask::VoiceAsked;

const NOW: Now = Now { on: true, sensitive: false, started: true };

// 攻势 far less likely than 公式: the word model leaves 公式
const WORDS: [(&str, f32, &str); 8] = [
    ("我", -2.0, "wo"),
    ("找", -3.0, "zhao"),
    ("徐", -4.0, "xu"),
    ("静", -4.0, "jing"),
    ("徐婧", -5.0, "xu jing"),
    ("婧", -4.5, "jing"),
    ("公式", -4.7, "gong shi"),
    ("攻势", -9.0, "gong shi"),
];
const READINGS: [(char, &str, i32); 9] = [
    ('我', "wo", 3),
    ('找', "zhao", 3),
    ('徐', "xu", 2),
    ('静', "jing", 4),
    ('婧', "jing", 4),
    ('公', "gong", 1),
    ('攻', "gong", 1),
    ('式', "shi", 4),
    ('势', "shi", 4),
];

fn open(name: &str) -> Typist {
    open_with(name, &[])
}

fn open_with(name: &str, more: &[(&str, f32, &str)]) -> Typist {
    let id = |s: &str| syllables().id(s);
    let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
    b.model.unigram("<unk>", -7.0, 0.0).unwrap();
    for &(word, p, reading) in WORDS.iter().chain(more) {
        b.model.unigram(word, p, 0.0).unwrap();
        b.entry(word, reading.split(' ').map(id).collect(), 0.0, 0).unwrap();
    }
    for (c, syllable, tone) in READINGS {
        b.readings.add(ReadingSource::Mandarin, c as i32, id(syllable), tone);
        b.char_tone(c as i32, id(syllable), tone).unwrap();
    }
    let data = b.build(&[]).unwrap();
    let pack = scratch(name).join("text.youmopack");
    std::fs::write(&pack, stored_zip(&[("manifest.json", b"{}"), ("engine/pinyin.data", &data)])).unwrap();
    Typist::open(&pack, None, 8 * 3_600_000, Duration::from_millis(500)).unwrap()
}

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

// a talk of [text], heard in an empty field
fn talked(t: &mut Typist, text: &str, hinted: bool, now: Now) {
    t.field("", None, false, true, true).unwrap();
    t.voice_talk_began();
    let talk = t.voice_posting();
    assert_eq!(t.voice_talk_ended(), None, "not in yet");
    let whole = t.voice_landed(talk, Some(&u(text))).expect("all in");
    assert_eq!(whole, u(text));
    t.voice_told(&whole, Some(&u(text)), hinted, now).unwrap();
}

// as many characters deleted as [word] has, it typed by [keys] in their place and put in
fn retyped(t: &mut Typist, keys: &str, word: &str) -> Option<i32> {
    for _ in word.chars() {
        assert!(t.key(Key::Backspace, true).unwrap().handed_back);
    }
    let mut shown = Vec::new();
    for c in keys.chars() {
        shown = t.key(Key::Char(c), true).unwrap().candidates;
    }
    let at = shown.iter().position(|c| c == word).unwrap_or_else(|| panic!("{word} in {shown:?}"));
    assert_eq!(t.pick(at as i32, word, true).unwrap().commit, word);
    t.voice_ask_put(&u(word), NOW).unwrap()
}

// [heard] corrected to [reads]
fn asked(t: &mut Typist, heard: &str, reads: &str, keys: &str, word: &str) -> VoiceAsked {
    talked(t, heard, false, NOW);
    let window = retyped(t, keys, word).expect("something to ask");
    t.voice_asks(window, Some(&u(reads)), Some(&[]), false, NOW).unwrap().expect("asked")
}

fn added(t: &Typist) -> Vec<String> {
    t.user_words(WordKind::Added).unwrap().into_iter().map(|w| w.text).collect()
}

// @Uat("VO-41", "WD-59")
#[test]
fn a_word_typed_again_is_asked_about_remembered_on_a_tap_and_taken_off_by_its_undo() {
    let mut t = open("voice-ask");
    let ask = asked(&mut t, "我找徐静", "我找徐婧", "xujing", "徐婧");
    assert_eq!((ask.hint, ask.said.as_str(), ask.action.as_str()), (false, "让语音记住『徐婧』？", "记住"));
    assert!(added(&t).is_empty(), "not before the tap");
    assert_eq!(t.voice_remember(ask.id - 1).unwrap(), None, "another notice's button");
    let done = t.voice_remember(ask.id).unwrap().unwrap();
    assert_eq!((done.said.as_str(), done.undo), ("语音记住了『徐婧』", true));
    assert!(done.reply.candidates.is_empty(), "the 联想 of before is gone");
    assert_eq!(added(&t), ["徐婧"]);
    t.voice_forget(ask.id).unwrap();
    assert!(added(&t).is_empty());
}

#[test]
fn one_the_model_would_not_put_in_is_asked_about_always() {
    let mut t = open("voice-ask-always");
    let ask = asked(&mut t, "我找公式", "我找攻势", "gongshi", "攻势");
    assert_eq!((ask.said.as_str(), ask.action.as_str()), ("以后总是把『公式』写成『攻势』？", "总是换"));
    assert_eq!(t.voice_remember(ask.id).unwrap().unwrap().said, "语音以后总是写『攻势』");
}

// @Uat("VO-51")
#[test]
fn one_character_typed_again_is_told_how_to_have_the_word_remembered_once() {
    let mut t = open("voice-ask-hint");
    let ask = asked(&mut t, "我找徐静", "我找徐婧", "jing", "婧");
    assert_eq!((ask.hint, ask.said.as_str(), ask.action.as_str()), (true, "把整个词删掉重打，语音才能记住", ""));
    assert_eq!(t.voice_remember(ask.id).unwrap(), None, "nothing to tap");
    talked(&mut t, "我找徐静", true, NOW);
    assert_eq!(retyped(&mut t, "jing", "婧"), None);
}

// @Uat("VO-45")
#[test]
fn a_word_written_by_hand_over_voices_is_asked_about() {
    let mut t = open("voice-ask-ink");
    talked(&mut t, "我找徐静", false, NOW);
    for _ in 0..2 {
        assert!(t.key(Key::Backspace, true).unwrap().handed_back);
    }
    let mut asks = None;
    for (piece, c) in [(1, "徐"), (2, "婧")] {
        let written = t.ink(piece, InkReading::new(vec![u(c)], vec![0.9]), true).unwrap().unwrap();
        assert_eq!(written.candidates[0], c);
        t.ink_ended().unwrap();
        assert_eq!(t.pick(0, c, true).unwrap().commit, c);
        asks = t.voice_ask_put(&u(c), NOW).unwrap();
    }
    let ask = t.voice_asks(asks.unwrap(), Some(&u("我找徐婧")), Some(&[]), false, NOW).unwrap().unwrap();
    assert_eq!(ask.said, "让语音记住『徐婧』？");
}

#[test]
fn a_field_that_reads_otherwise_or_was_left_is_not_asked_over() {
    let mut t = open("voice-ask-left");
    talked(&mut t, "我找徐静", false, NOW);
    let window = retyped(&mut t, "xujing", "徐婧").unwrap();
    assert_eq!(t.voice_asks(window, Some(&u("别的")), Some(&[]), false, NOW).unwrap(), None);
    talked(&mut t, "我找徐静", false, NOW);
    let window = retyped(&mut t, "xujing", "徐婧").unwrap();
    t.voice_ask_reset().unwrap();
    assert_eq!(t.voice_asks(window, Some(&u("我找徐婧")), Some(&[]), false, NOW).unwrap(), None);
    assert_eq!(t.voice_ask_put(&u("徐婧"), NOW).unwrap(), None);
}

// @Uat("VO-46", "WD-58")
#[test]
fn where_it_does_not_ask_the_engine_follows_nothing() {
    let mut t = open("voice-ask-off");
    for now in [Now { on: false, ..NOW }, Now { sensitive: true, ..NOW }] {
        talked(&mut t, "我找徐静", false, now);
        assert_eq!(retyped(&mut t, "xujing", "徐婧"), None);
    }
}

// @Uat("VO-46")
#[test]
fn a_field_that_became_a_passwords_has_nothing_of_it_followed() {
    let mut t = open("voice-ask-password");
    talked(&mut t, "我找徐静", false, NOW);
    let password = Now { sensitive: true, ..NOW };
    assert_eq!(t.voice_ask_put(&u("hunter2"), password).unwrap(), None);
    assert_eq!(retyped(&mut t, "xujing", "徐婧"), None, "ended there, asked nowhere after");
}

#[test]
fn the_notice_of_a_field_left_does_nothing() {
    let mut t = open("voice-ask-gone");
    let ask = asked(&mut t, "我找徐静", "我找徐婧", "xujing", "徐婧");
    t.voice_ask_reset().unwrap();
    assert_eq!(t.voice_remember(ask.id).unwrap(), None);
    assert!(added(&t).is_empty());
}

// what voice kept apart is judged apart, told only where it asks: whole, 徐静 is part of a longer word
#[test]
fn a_talks_stretches_are_kept_only_where_it_asks() {
    for (i, (now, asks)) in [
        (NOW, Some("让语音记住『徐婧』？".to_string())),
        (Now { on: false, ..NOW }, None),
        (Now { sensitive: true, ..NOW }, None),
    ]
    .into_iter()
    .enumerate()
    {
        let mut t = open_with(&format!("voice-ask-stretches-{i}"), &[("找徐静", -3.0, "zhao xu jing")]);
        t.field("", None, false, true, true).unwrap();
        t.voice().stretches(&[u("我找"), u("徐静")], now);
        talked(&mut t, "我找徐静", false, NOW);
        let said = retyped(&mut t, "xujing", "徐婧")
            .and_then(|w| t.voice_asks(w, Some(&u("我找徐婧")), Some(&[]), false, NOW).unwrap());
        assert_eq!(said.map(|a| a.said), asks);
    }
}

// @Uat("VO-47")
#[test]
fn text_put_in_at_once_is_gathered_and_typing_during_a_talk_ends_the_last_ones_window() {
    let mut t = open("voice-ask-during");
    talked(&mut t, "我找徐静", false, NOW);
    t.voice_talk_began();
    t.voice_wrote(&u("再"));
    assert_eq!(retyped(&mut t, "xujing", "徐婧"), None);
    t.voice_wrote(&u("来"));
    assert_eq!(t.voice_talk_ended(), Some(u("再来")));
}
