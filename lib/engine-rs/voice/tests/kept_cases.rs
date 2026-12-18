// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The cases the voice tests of the app's own post-processing held before it went to this crate: what the polish keeps,
//! how numbers are written, what types nothing, how segments join.

mod common;

use common::{golden, tags};
use youmo_voice::jtext::Text;
use youmo_voice::live::VoiceLive;
use youmo_voice::numbers::{self, Kind};
use youmo_voice::polish::{self, Labels, NoTagger, Tagger, VoicePolishStream, VoicePolishTags};
use youmo_voice::text;

const KEEP: i32 = 0;
const DEL: i32 = 1;

fn t(s: &str) -> Text {
    s.encode_utf16().collect()
}

fn s(t: &[u16]) -> String {
    String::from_utf16(t).unwrap()
}

fn cps(s: &str) -> Vec<u32> {
    s.chars().map(|c| c as u32).collect()
}

struct By<F>(F);

impl<F: FnMut(&[u32]) -> Labels> Tagger for By<F> {
    fn labels(&mut self, w: &[u32]) -> Option<Labels> {
        Some((self.0)(w))
    }
}

fn labels(op: Vec<i32>, after: Vec<i32>) -> Labels {
    Labels { num: vec![0; op.len()], op, after }
}

fn num_tags() -> VoicePolishTags {
    VoicePolishTags::new(
        &["keep", "del"],
        &["", "，", "。"],
        &["none", "value", "digits", "date", "time", "money", "percent", "model", "ratio"],
    )
}

fn classes(s: &str) -> Vec<i32> {
    s.chars().map(|c| if c == '.' { 0 } else { c.to_digit(10).unwrap() as i32 }).collect()
}

fn applied(tags: &VoicePolishTags, text: &[u32], op: &[i32], after: &[i32], num: Option<&[i32]>) -> String {
    s(&tags.apply(text, op, after, None, num, None, None, false))
}

fn finished(stream: &mut VoicePolishStream, raw: &str, tagger: &mut dyn Tagger) -> String {
    s(&stream.finish(&t(raw), &[], tagger).unwrap())
}

// @Uat("VO-07")
#[test]
fn a_numbers_character_is_never_deleted_nor_an_idiom_marked_a_number() {
    let num_tags = num_tags();
    // 「一点一点」 lost an 一 to a del, 「十全十美」 written 10全十美
    let slowly = cps("一点一点黑");
    let mut op = vec![DEL, DEL, 0, 0, DEL];
    let mut after = vec![0; slowly.len()];
    num_tags.guarded(&slowly, &mut op, &mut after, None, &[], &[], None);
    assert_eq!(applied(&num_tags, &slowly, &op, &after, None), "一点一点");
    let perfect = cps("十全十美三个");
    let mut num = classes("1.1.1.");
    let (mut op, mut after) = (vec![0; perfect.len()], vec![0; perfect.len()]);
    num_tags.guarded(&perfect, &mut op, &mut after, Some(&mut num), &[], &[], None);
    assert_eq!(applied(&num_tags, &perfect, &op, &after, Some(&num)), "十全十美3个");
    // a number's character replaced still is: only deleting one is undone (二个 written 两个)
    let tags = tags(&golden());
    let two = cps("二个");
    let mut op = vec![tags.ops.iter().position(|o| *o == t("两")).unwrap() as i32, 0];
    let mut after = vec![0; 2];
    tags.guarded(&two, &mut op, &mut after, None, &[], &[], None);
    assert_eq!(applied(&tags, &two, &op, &after, None), "两个");
    let mut tens = By(|w: &[u32]| Labels {
        op: vec![0; w.len()],
        after: vec![0; w.len()],
        num: w.iter().map(|&c| i32::from(c == '十' as u32)).collect(),
    });
    assert_eq!(
        finished(&mut VoicePolishStream::new(num_tags, true, true), "十全十美，十个", &mut tens),
        "十全十美，10个"
    );
}

// a raw text kept whole, as the stream polishes it: spaces and marks' widths from the raw text
fn kept_whole(raw: &str, tags: &VoicePolishTags, num: Option<&[i32]>) -> String {
    let raw = t(raw);
    let text = polish::norm(&raw);
    let keep = vec![0; text.len()];
    let spaced = polish::spaces(&raw, &text);
    let ascii = polish::ascii_marks(&raw, &text);
    s(&tags.apply(&text, &keep, &keep, Some(&spaced), num, Some(&ascii), None, false))
}

// English marks and their spaces; a full width mark said in Chinese stays
// @Uat("VO-36")
#[test]
fn a_mark_keeps_the_width_the_recognizer_wrote_it_in() {
    let tags = tags(&golden());
    let kept = |raw: &str| kept_whole(raw, &tags, None);
    // an English sentence's marks stay ASCII, the space after its comma kept
    assert_eq!(kept("Yes, I know? 好的？"), "Yes, I know?好的？");
    assert_eq!(kept("Hello, world"), "Hello, world");
    // a full width mark after an English word in Chinese stays full width
    assert_eq!(kept("我买了iPhone，很好用"), "我买了iPhone，很好用");
    assert_eq!(kept("我喜欢Python！"), "我喜欢Python！");
    // after a number written from Chinese the mark follows the number, not the word before it, full width
    let num_tags = num_tags();
    for raw in ["买了iPhone十五，", "买了iPhone十五,"] {
        let mut num = vec![0; polish::norm(&t(raw)).len()];
        num[8] = 1;
        num[9] = 1;
        assert_eq!(kept_whole(raw, &num_tags, Some(&num)), "买了iPhone15，", "{raw}");
    }
    assert_eq!(kept("Windows 11，"), "Windows 11，");
    // a non-breaking space is one to spaces as to norm
    assert_eq!(kept("Windows\u{a0}11"), "Windows 11");
}

// nothing after 。 either (。。 would read as an ellipsis)
// @Uat("VO-36")
#[test]
fn nothing_is_written_after_a_full_stop() {
    let tags = tags(&golden());
    let stop = polish::norm(&t("好。"));
    let mut after = vec![0, tags.afters.iter().position(|a| *a == t("。")).unwrap() as i32];
    tags.guarded(&stop, &mut vec![0; stop.len()], &mut after, None, &[], &[], None);
    assert_eq!(after[1], 0);
}

// @Uat("VO-68")
#[test]
fn a_word_said_again_apart_is_kept_a_stutter_still_goes() {
    let tags = tags(&golden());
    // the tagger's dels at the characters marked ^ under the text
    let guarded = |raw: &str, deleted: &str| {
        let text = cps(raw);
        let marks: Vec<char> = deleted.chars().collect();
        let mut op: Vec<i32> = (0..text.len()).map(|i| if marks.get(i) == Some(&'^') { DEL } else { 0 }).collect();
        let mut after = vec![0; text.len()];
        tags.guarded(&text, &mut op, &mut after, None, &[], &[], None);
        applied(&tags, &text, &op, &after, None)
    };
    let more = format!("可能{}可能吧", "好".repeat(21));
    let more_marks = format!("  {}^^ ", " ".repeat(21));
    let rows = [
        // said again further on: kept
        ("这个东西可能有两三种可能吧", "          ^^ ", "这个东西可能有两三种可能吧".to_string()),
        ("还是一个比较大的一个问题", "        ^^  ", "还是一个比较大的一个问题".into()),
        // a name with a character of Extension A said again further on
        ("找王㛃还是王㛃来", "     ^^ ", "找王㛃还是王㛃来".into()),
        // said three times in a row, beside itself, a word's start twice, inside two copies side by side: goes
        ("可能可能可能吧", "^^^^   ", "可能吧".into()),
        ("我们我们去", "^^   ", "我们去".into()),
        ("平平台", "^  ", "平台".into()),
        ("不不能不能去", "^^^  ", "不能去".into()),
        // a sound said again: goes
        ("嗯好的嗯走", "   ^ ", "嗯好的走".into()),
        // said first more than 20 characters before: goes
        (more.as_str(), more_marks.as_str(), format!("可能{}吧", "好".repeat(21))),
        // not Chinese: as the tagger says
        ("OK好OK", "     ", "OK好OK".into()),
        // said apart before, then beside the copy before it, after it, inside two copies: goes
        ("我们去我们我们走", "     ^^ ", "我们去我们走".into()),
        ("我们去我们我们走", "   ^^   ", "我们去我们走".into()),
        ("能不能去不能不能走", "     ^^  ", "能不能去不能走".into()),
        // a word of two same characters said again: kept
        ("我妈妈说明天我们去看妈妈吧", "          ^^ ", "我妈妈说明天我们去看妈妈吧".into()),
        // a word deleted both times: the second kept (就是, 然后 said again are more often meant than not)
        ("那个我想问一下那个明天几点开会", "^^     ^^      ", "我想问一下那个明天几点开会".into()),
        // A not A: kept
        ("你喜欢不喜欢", "    ^^", "你喜欢不喜欢".into()),
        // only a sound between: goes
        ("我们嗯我们去", "   ^^ ", "我们嗯去".into()),
    ];
    for (raw, deleted, want) in rows {
        assert_eq!(guarded(raw, deleted), want, "{raw}");
    }
    // the first copy before the window the second is tagged in: still found
    let raw = format!("{}可能有两三种可能吧{}", "好".repeat(26), "好".repeat(40));
    let mut before_ba = By(|w: &[u32]| {
        // 可能 before 吧 deleted
        let mut op = vec![0; w.len()];
        for i in 0..w.len().saturating_sub(2) {
            if w[i] == '可' as u32 && w[i + 2] == '吧' as u32 {
                op[i] = DEL;
                op[i + 1] = DEL;
            }
        }
        labels(op, vec![0; w.len()])
    });
    assert_eq!(finished(&mut VoicePolishStream::new(tags, true, true), &raw, &mut before_ba), raw);
}

// as the voice pack's tagger labels Fun's text read without marks: of copies side by side, all but the first deleted,
// or the first
fn copies(second: bool) -> impl FnMut(&[u32]) -> Labels {
    move |w: &[u32]| {
        let mut op = vec![0; w.len()];
        let same = |a: usize, b: usize, n: usize| (0..n).all(|k| w[a + k] == w[b + k]);
        let pair =
            (1..=w.len() / 2).rev().find_map(|n| (0..=w.len() - 2 * n).find(|&s| same(s, s + n, n)).map(|s| (s, n)));
        if let Some((s, n)) = pair {
            let mut count = 2;
            while s + (count + 1) * n <= w.len() && same(s, s + count * n, n) {
                count += 1;
            }
            let (from, to) = if second { (s + n, s + count * n) } else { (s, s + n) };
            op[from..to].fill(DEL);
        }
        labels(op, vec![0; w.len()])
    }
}

fn deleting(at: &'static [usize]) -> impl FnMut(&[u32]) -> Labels {
    move |w: &[u32]| labels((0..w.len()).map(|i| if at.contains(&i) { DEL } else { 0 }).collect(), vec![0; w.len()])
}

// @Uat("VO-68", "VO-72")
#[test]
fn a_sentence_said_again_after_a_stop_or_a_pause_is_kept() {
    let tags = tags(&golden());
    let with = |raw: &str, tagger: &mut dyn Tagger| {
        finished(&mut VoicePolishStream::new(tags.clone(), true, false), raw, tagger)
    };
    let said = |raw: &str| with(raw, &mut By(copies(true)));
    let long_talk = "我们今天开会讨论了下个季度的计划大家都觉得应该先把产品的质量做好再考虑扩大市场另外还要招聘几位新同事来帮忙处理客户的问题顺便把办公室重新布置成更舒服的样子";
    // after Fun's stop, its question mark: both kept
    assert_eq!(said("发微信给我。发微信给我。"), "发微信给我。发微信给我。");
    assert_eq!(said("好了吗？好了吗？"), "好了吗？好了吗？");
    // the first one deleted instead: both kept
    assert_eq!(with("发微信给我。发微信给我。", &mut By(copies(false))), "发微信给我。发微信给我。");
    // a character of the second copy deleted: kept
    assert_eq!(with("发微信给我。发微信给我。", &mut By(deleting(&[7]))), "发微信给我。发微信给我。");
    assert_eq!(with("发微信给我发微信给我。", &mut By(deleting(&[7]))), "发微信给我发微给我。");
    // a run over the stop between: both kept
    assert_eq!(with("发微信给我。发微信给我。", &mut By(deleting(&[4, 5]))), "发微信给我。发微信给我。");
    // three times: all kept
    assert_eq!(said("好的。好的。好的。"), "好的。好的。好的。");
    // with a digit, English or a character of Extension A in it: kept
    assert_eq!(said("我买了3个。我买了3个。"), "我买了3个。我买了3个。");
    assert_eq!(said("打开WiFi。打开WiFi。"), "打开WiFi。打开WiFi。");
    assert_eq!(said("我叫王㛃。我叫王㛃。"), "我叫王㛃。我叫王㛃。");
    // late in a long talk: kept
    let late = format!("{long_talk}。明天早上记得带伞。明天早上记得带伞。");
    assert_eq!(said(&late), late);
    // after a block's pause (a seam's mark): both kept
    assert_eq!(said("发微信给我\u{2063}发微信给我。"), "发微信给我发微信给我。");
    // a word again across a cut's stop, a sentence's end said again: the overlap still goes
    assert_eq!(said("你就要。就要费心。"), "你就要。费心。");
    assert_eq!(said("买手机。手机。"), "买手机。");
    // after a comma, or no mark between: a stutter still
    assert_eq!(with("我们，我们去。", &mut By(copies(false))), "我们去。");
    assert_eq!(said("发微信给我发微信给我。"), "发微信给我。");
}

fn written(kind: Kind, rows: &[(&str, &str)]) {
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|(said, want)| {
            let got = s(&numbers::written(&t(said), kind));
            (got != *want).then(|| format!("{said} as {kind:?}: {got}, not {want}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn more_after_a_big_place_is_its_decimal_of_at_most_two_places() {
    written(
        Kind::Value,
        &[
            ("十二万三千", "12.3万"),
            ("三万五", "3.5万"),
            ("一亿两千万", "1.2亿"),
            ("一亿两千三百万", "1.23亿"),
            ("一万零五百", "1.05万"),
            // three places or more to be exact: in full; 万亿 one place, not 30000.5亿
            ("一百二十三万四千五百六十七", "1234567"),
            ("一万零五", "10005"),
            ("一亿零五万", "100050000"),
            ("三万亿五千万", "3000050000000"),
            ("九百万亿九千万", "900000090000000"),
        ],
    );
    written(Kind::Money, &[("十二万三千", "12.3万")]);
    written(Kind::Digits, &[("十二万三千", "12.3万")]);
}

// @Uat("VO-06")
#[test]
fn digits_are_digit_by_digit() {
    // with 点: read as a model, an address's parts
    written(
        Kind::Digits,
        &[
            ("幺三八幺二三四五六七八", "13812345678"),
            ("四七二九幺五", "472915"),
            ("三零二", "302"),
            ("一九二点一六八", "192.168"),
        ],
    );
    // a place among them: read as a value
    written(Kind::Digits, &[("一百二十三", "123"), ("三万", "3万"), ("十二", "12")]);
}

// @Uat("VO-06")
#[test]
fn what_does_not_read_as_its_kind_stays_as_said() {
    let as_said = |kind: Kind, said: &[&str]| written(kind, &said.iter().map(|s| (*s, *s)).collect::<Vec<_>>());
    as_said(Kind::Value, &["一点二点三", "万一", "二十三四", "一千零", "三点十"]);
    as_said(Kind::Time, &["八点七十", "万点"]);
    // 24 is an hour alone (24:30 is no clock's), a quarter one or three, a lone minute character maybe misheard
    as_said(Kind::Time, &["二十四点三十", "二十四点半", "八点九刻", "八点五"]);
    // 两 is no digit said one by one
    as_said(Kind::Value, &["三点两"]);
    as_said(Kind::Percent, &["百分之几", "百分之百"]);
    as_said(Kind::Ratio, &["三四", "几比二"]);
    as_said(Kind::Model, &["V点"]);
    as_said(Kind::None, &["二十"]);
    assert_eq!(Kind::of("percent"), Kind::Percent);
}

// what voice-eval's noise set (coughs, throat clearing, breathing) came back as
// @Uat("VO-09")
#[test]
fn mouth_noises_type_nothing() {
    let longest = "m".repeat(64);
    for said in [
        "咳咳咳咳咳咳咳咳咳咳咳咳。",
        "咳咳咳咳。",
        "咳咳咳咳咳咳咳咳咳咳咳咳咳咳咳咳",
        "哼哼哼",
        "哼哼哼。",
        "哼哼哼哼哼哼。",
        "嗯哼哼哼。",
        "Huh,",
        "Huh。",
        "Huh.",
        "hmm",
        "Hmm... uh",
        "嗯。",
        "uhhm",
        "Uh huh, hmm.",
        "Ah",
        "Ah.",
        // a sound word up to 64 letters still counts
        longest.as_str(),
    ] {
        assert_eq!(text::clean(&t(said)), None, "{said}");
    }
}

// @Uat("VO-29")
#[test]
fn segments_joined_with_nothing_where_they_have_no_mark() {
    let mut live = VoiceLive::new(None);
    live.closed(&t("今天天气不错"), false, &mut NoTagger);
    live.closed(&t("我们出去走走。"), false, &mut NoTagger);
    // a mark at the pause is the tagger's: none without it
    assert_eq!(s(&live.raw()), "今天天气不错我们出去走走。");
    assert_eq!(live.finish(&mut NoTagger).flatten().map(|t| s(&t)).as_deref(), Some("今天天气不错我们出去走走。"));
}

// @Uat("VO-29")
#[test]
fn digits_across_a_pause_stay_one_number_when_the_tagger_says_so() {
    let tags = VoicePolishTags::new(&["keep", "del"], &["", "，", "。"], &["none", "value", "digits", "date"]);
    // 嗯 deleted, a 。 after 了, digits a date: the tagger's number head marks every digit said
    let mut tagger = By(|w: &[u32]| Labels {
        op: w.iter().map(|&c| if c == '嗯' as u32 { DEL } else { KEEP }).collect(),
        after: w.iter().map(|&c| if c == '了' as u32 { 2 } else { 0 }).collect(),
        num: w
            .iter()
            .map(|&c| if "零一二三四五六七八九".contains(char::from_u32(c).unwrap()) { 3 } else { 0 })
            .collect(),
    });
    let mut live = VoiceLive::new(Some(VoicePolishStream::new(tags, true, true)));
    live.closed(&t("一二三四五"), false, &mut tagger);
    live.closed(&t("六七"), false, &mut tagger);
    assert_eq!(live.finish(&mut tagger).flatten().map(|t| s(&t)).as_deref(), Some("1234567"));
}
