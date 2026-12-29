// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The cases the voice tests of the app's own post-processing held before it went to this crate: what the polish keeps,
//! how numbers are written, what types nothing, how segments join.

mod common;

use common::{golden, tags};
use youmo_voice::jtext::Text;
use youmo_voice::live::{self, VoiceLive};
use youmo_voice::numbers::{self, Kind};
use youmo_voice::polish::{self, Labels, NoTagger, Tagger, VoicePolishStream, VoicePolishTags};
use youmo_voice::said;
use youmo_voice::text;
use youmo_voice::writing::{Rule, VoiceWriting};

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
    num_tags.guarded(&slowly, &mut op, &mut after, None, &[], &[], None, None);
    assert_eq!(applied(&num_tags, &slowly, &op, &after, None), "一点一点");
    let perfect = cps("十全十美三个");
    let mut num = classes("1.1.1.");
    let (mut op, mut after) = (vec![0; perfect.len()], vec![0; perfect.len()]);
    num_tags.guarded(&perfect, &mut op, &mut after, Some(&mut num), &[], &[], None, None);
    assert_eq!(applied(&num_tags, &perfect, &op, &after, Some(&num)), "十全十美3个");
    // a number's character replaced still is: only deleting one is undone (二个 written 两个)
    let tags = tags(&golden());
    let two = cps("二个");
    let mut op = vec![tags.ops.iter().position(|o| *o == t("两")).unwrap() as i32, 0];
    let mut after = vec![0; 2];
    tags.guarded(&two, &mut op, &mut after, None, &[], &[], None, None);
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

// what is typed where the tagger takes every number for one, a time where it holds 点, and the recognizer wrote [raw]
fn typed(raw: &str) -> String {
    let mut live = VoiceLive::new(Some(VoicePolishStream::new(num_tags(), true, true)));
    live.closed(&t(raw), false, &mut By(numbers_and_times));
    live.finish(&mut By(numbers_and_times)).flatten().map(|t| s(&t)).unwrap()
}

fn numbers_and_times(w: &[u32]) -> Labels {
    let number = |c: u32| polish::NUMBER_CHARS.chars().any(|n| n as u32 == c);
    let mut num: Vec<i32> = w.iter().map(|&c| i32::from(number(c))).collect();
    for i in (0..w.len()).filter(|&i| w[i] == '点' as u32) {
        let from = (0..i).rev().take_while(|&k| num[k] != 0).last().unwrap_or(i);
        let to = (i + 1..w.len()).take_while(|&k| num[k] != 0).last().unwrap_or(i);
        num[i] = 0;
        if from < i && to > i {
            num[from..=to].fill(4);
        }
    }
    Labels { op: vec![0; w.len()], after: vec![0; w.len()], num }
}

// @Uat("VO-07")
#[test]
fn hours_short_lengths_and_fixed_phrases_are_in_chinese_whoever_wrote_the_number() {
    for (chinese, digits) in [
        ("十点半见", "10点半见"),
        ("十二点整", "12点整"),
        ("两点钟出发", "2点钟出发"),
        ("十点一刻", "10点1刻"),
        ("零点关门", "0点关门"),
        ("明天三点一起去", "明天3点一起去"),
        ("等我十分钟", "等我10分钟"),
        ("要三个小时", "要3个小时"),
        ("去两天", "去2天"),
        ("一个半小时", "1个半小时"),
        ("住了三个月", "住了3个月"),
        ("两年半了", "2年半了"),
        ("一小时十分钟", "1小时10分钟"),
        ("五到十分钟", "5到10分钟"),
        ("三点到五点", "3点到5点"),
        ("早上九点到晚上十点", "早上9点到晚上10点"),
        ("一会儿见", "1会儿见"),
        ("八成是忘了", "8成是忘了"),
        ("二手的", "2手的"),
        ("两边都有", "2边都有"),
        ("等一会，十分钟就好", "等1会，10分钟就好"),
    ] {
        assert_eq!(typed(chinese), chinese);
        assert_eq!(typed(digits), chinese);
        assert_eq!(typed(&digits.replace("10", "１０")), chinese, "full width");
    }
    assert_eq!(typed("5-10分钟"), "五到十分钟");
}

// @Uat("VO-07")
#[test]
fn the_words_around_a_number_say_it_is_in_chinese() {
    for (heard, written) in [
        // a lone 一, but before what is counted in digits
        ("一栋房子一闭眼睛就没了", "一栋房子一闭眼睛就没了"),
        ("一号楼一米八", "1号楼1米8"),
        // two in a row: about so many
        ("还有三四公里", "还有三四公里"),
        ("来了七八个人", "来了七八个人"),
        ("五六斤重", "五六斤重"),
        ("花了两三百块", "花了两三百块"),
        ("三四十个", "三四十个"),
        ("五六十岁", "五六十岁"),
        ("一两百", "一两百"),
        ("五六千块", "五六千块"),
        ("二三线城市", "二三线城市"),
        ("十五六分钟", "十五六分钟"),
        ("二十七八岁", "二十七八岁"),
        ("一二年级的孩子", "一二年级的孩子"),
        // read digit by digit, a third digit, a year
        ("编号二三四五", "编号2345"),
        ("尾号七八", "尾号78"),
        ("一二年毕业", "12年毕业"),
        ("两百三十四块", "234块"),
        // ordinals, tenths, families
        ("第一章第二章第三章", "第一章第二章第三章"),
        ("第十二名", "第12名"),
        ("近五成人同意", "近五成人同意"),
        ("一季度和三季度", "一季度和三季度"),
        ("三分之一的人", "三分之一的人"),
        ("三室两厅", "三室两厅"),
        ("一对一辅导", "一对一辅导"),
        ("买三送一", "买三送一"),
        ("五局三胜", "五局三胜"),
        ("六年三班", "六年三班"),
        ("四环以内", "四环以内"),
        ("腊月二十八回家", "腊月二十八回家"),
        // a phrase never takes part of a number
        ("二十一周岁生日", "21周岁生日"),
        ("二十一条船上", "21条船上"),
        ("三百三十六行代码", "336行代码"),
        ("二比一落败", "2比1落败"),
    ] {
        assert_eq!(typed(heard), written);
    }
}

// @Uat("VO-07")
#[test]
fn a_day_and_its_hour_are_two_numbers_and_an_hour_goes_with_its_date() {
    for (heard, written) in [
        ("周五九点开会", "周五九点开会"),
        ("周三十点半开会", "周三十点半开会"),
        ("周三10点半开会", "周三十点半开会"),
        ("初一八点见", "初一八点见"),
        ("周五九点二十开会", "周五9:20开会"),
        ("十月一日三点", "10月1日3点"),
        ("十月一日下午三点", "10月1日下午3点"),
        ("10月1日下午3点", "10月1日下午3点"),
        ("一天二十四小时", "一天24小时"),
    ] {
        assert_eq!(typed(heard), written);
    }
}

// @Uat("VO-07")
#[test]
fn the_recognizers_digits_are_turned_all_or_none() {
    for (digits, chinese) in [
        ("做2手准备", "做两手准备"),
        ("10年8个月", "十年八个月"),
        ("8成是忘了", "八成是忘了"),
        ("1对1辅导", "一对一辅导"),
        ("买1送1", "买一送一"),
        ("6合1", "六合一"),
        ("2战2胜", "两战两胜"),
        ("3年2班", "三年二班"),
        ("我们2人去", "我们两人去"),
        ("3分之1", "三分之一"),
    ] {
        assert_eq!(s(&said::in_chinese(&t(digits), false)), chinese);
    }
    for kept in [
        "第2-3天",
        "1.5到2个小时",
        "0.5-1小时",
        "1-1平",
        "3-1落败",
        "10点20多到",
        "1点5倍",
        "步骤1打开",
        "3点到下午5点20",
        "3万天",
        "第2天",
        "第1、2名",
        "1、2、3年级",
        "3、4天",
        "每周2更",
        "每个星期2次",
        "次数10次",
        "行李4件",
        "前头7个人",
        "再3个就够",
        "2块4夜里",
        "计划1和计划2",
        "其中20来自北京",
    ] {
        assert_eq!(s(&said::in_chinese(&t(kept), false)), kept);
    }
}

// @Uat("VO-07")
#[test]
fn every_other_number_is_still_the_taggers_or_the_recognizers() {
    for (heard, written) in [
        ("十点二十五见", "10:25见"),
        ("十点零五", "10:05"),
        ("十五分钟", "15分钟"),
        ("二十天", "20天"),
        // one way throughout: the end past ten, or with minutes, takes the other with it
        ("十到二十分钟", "10到20分钟"),
        ("三点到五点二十", "3点到5:20"),
        ("一小时二十分钟", "1小时20分钟"),
        ("二十一会", "21会"),
        ("得了五十分", "得了50分"),
        ("五年级二十个人", "五年级20个人"),
        ("三百块", "300块"),
    ] {
        assert_eq!(typed(heard), written);
    }
    for kept in [
        "110分钟",
        "1.5小时",
        "10:30",
        "3:10分钟",
        "10-20分钟",
        "V1会儿",
        "A4",
        "2024年",
        "2.10",
        "10.1分钟",
        "1,500天",
        "https://a.cn/3天",
        "iPhone 5天",
        "15分钟",
        "1小时20分钟",
        "3点到5点20",
        "13800138000",
        "25点",
    ] {
        assert_eq!(s(&said::in_chinese(&t(kept), false)), kept);
    }
}

// @Uat("VO-07")
#[test]
fn a_number_changes_once_at_most_as_more_is_said() {
    let changes = |whole: &str| {
        let mut live = VoiceLive::new(Some(VoicePolishStream::new(num_tags(), true, true)));
        let mut shown: Vec<String> = Vec::new();
        let said: Vec<char> = whole.chars().collect();
        for n in 1..=said.len() {
            let raw: String = said[..n].iter().collect();
            shown.push(s(&live.heard(&t(&raw), &mut By(numbers_and_times)).unwrap().whole));
        }
        live.closed(&t(whole), false, &mut By(numbers_and_times));
        shown.push(s(&live.finish(&mut By(numbers_and_times)).flatten().unwrap()));
        shown.windows(2).filter(|w| !w[1].starts_with(&w[0])).map(<[String]>::to_vec).collect::<Vec<_>>()
    };
    for (whole, most) in [
        ("十点半我们在公司楼下的咖啡店见面好不好", 0),
        ("十点二十五我们在公司楼下的咖啡店见面好不好", 1),
        ("10点25我们在公司楼下见", 0),
        ("10点半我们在公司楼下见", 1),
        ("10点", 1),
        ("8点过10分我们在公司楼下见", 1),
        ("1个工作日内给你答复好不好", 1),
        ("查了1个星期了还是没有结果", 1),
        ("1小时20分钟以后我们在公司楼下见", 0),
        ("5-10分钟以后我们在公司楼下见", 1),
        ("3点到下午5点20我们都在楼下等着你", 0),
        ("1级消防工程师的考试是在明天上午", 1),
        ("坐1路公交车到我们公司楼下见面吧", 1),
    ] {
        let shown = changes(whole);
        assert!(shown.len() <= most, "{whole}: {shown:?}");
    }
}

// @Uat("VO-72")
#[test]
fn how_the_user_writes_comes_after_and_units_go_by_digits_only() {
    let writing = VoiceWriting::new(true, &[Rule::new("十点半", "10:30", false)]);
    assert_eq!(s(&writing.write(&t(&typed("十点半走，等十分钟")), &[])), "10:30走，等十分钟");
    assert_eq!(s(&writing.write(&t(&typed("一毫米和两毫米，三公里")), &[])), "1mm和2mm，3km");
}

// @Uat("VO-72")
#[test]
fn a_unit_of_the_users_after_a_short_length_takes_its_number_in_digits() {
    let writing = VoiceWriting::new(false, &[Rule::new("分钟", "min", true), Rule::new("天", "d", true)]);
    let written = |text: &str| s(&writing.write(&t(text), &[]));
    assert_eq!(written("十分钟和15分钟"), "10min和15min");
    assert_eq!(written("五到十分钟"), "5到10min");
    assert_eq!(written("去两天，今天走"), "去2d，今天走");
    assert_eq!(written("去一天，休两天"), "去1d，休2d");
    for said in ["一天到晚都在说", "几十分钟", "数十天", "一天天", "有一天我", "两天一夜", "两天两夜"]
    {
        assert_eq!(written(said), said);
    }
    // the number is in the field already
    assert_eq!(s(&writing.write(&t("分钟"), &t("十"))), "分钟");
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
    tags.guarded(&stop, &mut vec![0; stop.len()], &mut after, None, &[], &[], None, None);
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
        tags.guarded(&text, &mut op, &mut after, None, &[], &[], None, None);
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

// @Uat("VO-06")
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

// what segments said one after another write; [marked]: the recognizer's own marks are kept, as the enhanced pack's
fn in_segments(said: &str, marked: bool) -> String {
    let mut live = VoiceLive::new(Some(VoicePolishStream::new(num_tags(), true, !marked)));
    let all: Vec<&str> = said.split('‖').collect();
    for (i, one) in all.iter().enumerate() {
        live.closed(&t(one), i + 1 < all.len(), &mut By(numbers_and_times));
    }
    live.finish(&mut By(numbers_and_times)).flatten().map(|t| s(&t)).unwrap()
}

// @Uat("VO-07")
#[test]
fn a_number_paused_inside_is_one_and_one_whole_by_itself_is_not_joined() {
    for (said, written) in [
        ("我排第10‖3天后到", "我排第10，三天后到"),
        ("我排第十‖三天后到", "我排第十，三天后到"),
        ("第10‖2个月以后", "第10，两个月以后"),
        ("我排第三‖五分钟后到我", "我排第三，五分钟后到我"),
        ("就在周五‖十点开会", "就在周五，十点开会"),
        ("电话是幺三八‖零零幺三", "电话是1380013"),
        ("花了两千‖三百六十块", "花了2360块"),
        ("大概要三千‖五百块", "大概要3500块"),
        ("还要二十‖五分钟", "还要25分钟"),
        ("今天是二零‖二六年", "今天是2026年"),
        ("密码是五二‖三四", "密码是5234"),
        ("还要20‖5分钟", "还要20 5分钟"),
        ("翻到第十‖七页", "翻到第17页"),
        ("第十‖二集", "第12集"),
        ("下午3点‖45", "下午3点45"),
        ("家长会定在这周五18点‖30", "家长会定在这周五18点30"),
        ("大概10点‖40", "大概10点40"),
        ("年终奖发1.‖5个月", "年终奖发1. 5个月"),
        ("决赛是3‖:3点球大战", "决赛是3:3点球大战"),
        ("1小时‖20分", "1小时20分"),
        ("等到第‖2天", "等到第2天"),
    ] {
        for marked in [true, false] {
            assert_eq!(in_segments(said, marked).replace('：', ":"), written, "{marked}");
        }
    }
}

// @Uat("VO-07")
#[test]
fn a_number_after_the_recognizers_comma_is_read_by_the_rules() {
    for (said, written) in [
        ("今天是周五，10点半开会", "今天是周五，十点半开会"),
        ("今天是周五，十点半开会", "今天是周五，十点半开会"),
        ("一共要200，3天以后付", "一共要200，三天以后付"),
        ("一共要两百，三天以后付", "一共要200，三天以后付"),
        ("我排第3，10分钟后到", "我排第3，十分钟后到"),
        ("我排第十，三天后到", "我排第十，三天后到"),
        ("花了1,500天", "花了1,500天"),
    ] {
        assert_eq!(in_segments(said, true), written);
    }
}

// @Uat("VO-07")
#[test]
fn what_stands_between_two_numbers_is_not_deleted_but_a_sound() {
    let tags = num_tags();
    for (text, gone, written) in [
        ("一共是343块3毛左右", "块", "一共是343块3毛左右"),
        ("11至13岁", "至", "11至13岁"),
        ("三个三个来", "个", "三个三来"),
        ("今年是2嗯6年", "嗯", "今年是26年"),
        ("今年是20那个26年", "那个", "今年是2026年"),
    ] {
        let text = cps(text);
        let mut op: Vec<i32> = text.iter().map(|&c| if cps(gone).contains(&c) { DEL } else { KEEP }).collect();
        let (mut after, mut num) = (vec![0; text.len()], vec![0; text.len()]);
        tags.guarded(&text, &mut op, &mut after, Some(&mut num), &[], &[], None, None);
        assert_eq!(applied(&tags, &text, &op, &after, Some(&num)), written);
    }
}

// @Uat("VO-07")
#[test]
fn a_number_is_frozen_whole() {
    // labelled as a number while it is all there, only in part later
    let mut tagger = By(|w: &[u32]| {
        let whole = w.contains(&('好' as u32));
        let num = |&c: &u32| i32::from(!whole && polish::NUMBER_CHARS.chars().any(|n| n as u32 == c));
        Labels { op: vec![0; w.len()], after: vec![0; w.len()], num: w.iter().map(num).collect() }
    });
    let text = "翻到第三十一章我们从这里开始一起慢慢往下读吧好";
    for (at, _) in text.char_indices().skip(8) {
        let mut stream = VoicePolishStream::new(num_tags(), true, true);
        stream.update(&t(&text[..at]), &[], &mut tagger);
        let written = s(&stream.finish(&t(text), &[], &mut tagger).unwrap());
        assert!(written.contains("第三十一章") || written.contains("第31章"), "{at}: {written}");
    }
}

// @Uat("VO-07")
#[test]
fn a_value_the_labels_would_change_and_half_a_price_are_not_written() {
    let tags = num_tags();
    for (text, labels, written) in [
        ("千分之三的手续费", "...6....", "千分之三的手续费"),
        ("高铁一零二七九点五十八开", "..111111111.", "高铁一零二七九点五十八开"),
        ("来了七八百人", "..11...", "来了七八百人"),
        ("四十七块三", "111..", "47块3"),
        ("五块五的", "..1.", "5块5的"),
        ("四十七块三斤", "111...", "47块三斤"),
        ("两万三", "11.", "两万三"),
        ("十二万六左右", "11.1..", "12万6左右"),
        ("现在是十点零五分", "...1111.", "现在是10:05"),
        ("现在是十点零五", "...1111", "现在是10:05"),
        ("高铁是九点零八的", "...1111.", "高铁是9.08的"),
        ("跑了三点零五公里", "..1111..", "跑了3.05公里"),
        ("赚了三点五个亿", "..111..", "赚了3.5个亿"),
        ("还剩一点三个G", "..111..", "还剩1.3个G"),
        ("美元七点零四", "..1111", "美元7.04"),
        ("版本三点零五", "..1111", "版本3.05"),
        ("考了九点零五分", "..1111.", "考了9.05分"),
        ("他拿了九点零五分", "...1111.", "他拿了9.05分"),
        ("难度系数三点零二分", "....1111.", "难度系数3.02分"),
        ("同比增长三点零五", "....1111", "同比增长3.05"),
        ("视力五点零二", "..1111", "视力5.02"),
        ("版本更新到二点零一", ".....1111", "版本更新到2.01"),
        ("六点零八级地震", "1111...", "6.08级地震"),
        ("股价现在是九点零七", ".....1111", "股价现在是9.07"),
        ("误差三点零五分贝", "..1111..", "误差3.05分贝"),
        ("早上八点零五到九点零五", "..1111.1111", "早上8:05到9:05"),
        ("发车是八点零五", "...4444", "发车是8:05"),
        ("凌晨零点零三分", "..1111.", "凌晨0:03"),
        ("十点零五分十秒", "11111..", "十点零五分十秒"),
        ("我们六点五个人去", "..111...", "我们六点五个人去"),
        ("今晚七点三桌客人", "..111...", "今晚七点三桌客人"),
        ("明天六点四辆车", "..111..", "明天六点四辆车"),
        ("买两张七点零五的票", "...1111..", "买两张7:05的票"),
        ("从五点零八涨到六点零二", ".1441..1111", "从5.08涨到6.02"),
        ("一次吃零点五个", "...111.", "一次吃0.5个"),
        ("平均每组三点五个人", "....111..", "平均每组3.5个人"),
        ("涨了一点五个点", "..111..", "涨了1.5个点"),
        ("百分之三点五", "666666", "3.5%"),
        ("十二万三千", "11111", "12.3万"),
    ] {
        let text = cps(text);
        let (mut op, mut after) = (vec![0; text.len()], vec![0; text.len()]);
        let mut num: Vec<i32> = labels.chars().map(|c| c.to_digit(10).unwrap_or(0) as i32).collect();
        num.resize(text.len(), 0);
        tags.guarded(&text, &mut op, &mut after, Some(&mut num), &[], &[], None, None);
        assert_eq!(applied(&tags, &text, &op, &after, Some(&num)), written);
    }
}

// @Uat("VO-07")
#[test]
fn both_ends_of_a_range_are_written_one_way() {
    for (heard, written) in [
        ("一到三号楼停水了", "1到3号楼停水了"),
        ("从一到一百", "从1到100"),
        ("一到二十号报名", "1到20号报名"),
        ("一到两百个", "1到200个"),
        ("三到五年级的学生", "3到5年级的学生"),
        ("一至六年级", "1至6年级"),
        ("两到三成", "2到3成"),
        ("七到八成新", "7到8成新"),
        ("三到五环", "3到5环"),
        ("一和二年级", "1和2年级"),
        ("1到3季度", "1到3季度"),
        ("1和2年级", "1和2年级"),
        ("1到3个", "1到3个"),
        ("1、2、3年级", "1、2、3年级"),
        ("五到十分钟", "五到十分钟"),
        ("五到十五分钟", "5到15分钟"),
        ("周三到五", "周三到五"),
        ("周三到5都有课", "周三到五都有课"),
        ("正月初一到15", "正月初一到十五"),
        ("周五和12号都行", "周五和12号都行"),
        ("周五和十二号都行", "周五和12号都行"),
        ("周六和十月一号去", "周六和10月1号去"),
        ("周五和三百个人", "周五和300个人"),
        ("初二和2024年", "初二和2024年"),
        ("七八到十个", "七八到十个"),
        ("三五到十个人", "三五到十个人"),
        ("科目三和一些", "科目3和一些"),
        ("从1:30到两三点", "从1:30到两三点"),
        ("大概9:30到十一二点", "大概9:30到十一二点"),
        ("3.5到四五公里", "3.5到四五公里"),
        ("跑了1.5和两三公里", "跑了1.5和两三公里"),
        ("1米75到八九十", "1米75到八九十"),
        ("9:37和三四个人", "9:37和三四个人"),
        ("我们6点五个人一起去", "我们六点五个人一起去"),
        ("我们六点五个人一起去", "我们六点五个人一起去"),
        ("订七点四个人的位子", "订七点四个人的位子"),
    ] {
        assert_eq!(typed(heard).replace('：', ":"), written);
    }
    let mut num = vec![1, 0, 0, 0, 0, 0];
    said::keep(&cps("六到八个人玩"), &mut num, &[], None);
    assert_eq!(num, [0; 6], "one end the tagger left");
}

// @Uat("VO-07")
#[test]
fn a_decimal_is_no_hour_and_about_so_many_and_the_days_are_said() {
    for left in
        ["两点五个月的押金", "三点五个小时就能到", "睡六点五个小时", "还剩三点五天", "零点五天", "三点五个百分点"]
    {
        let mut num: Vec<i32> = left.chars().map(|c| i32::from(polish::NUMBER_CHARS.contains(c))).collect();
        let labelled = num.clone();
        said::keep(&cps(left), &mut num, &[], None);
        assert_eq!(num, labelled, "{left}");
    }
    for said in [
        "三点两个人来",
        "六点五个人到",
        "二十几岁",
        "四十多分钟",
        "一百来米",
        "一千多个",
        "一万多",
        "十多个人",
        "十一我们打算去云南",
        "十一你去哪儿",
        "十一打算出去玩",
        "煎一分半",
        "煎两分半",
        "说一千道一万",
        "房租押一付三",
        "五粮液",
        "一层楼高",
        "点了一单外卖",
        "百分之五六",
        "他在二院住院",
        "两院都有",
    ] {
        assert_eq!(typed(said), said);
    }
    for (heard, written) in [
        ("零下八度", "零下8度"),
        ("零下十五度", "零下15度"),
        ("九年九月入学", "9年9月入学"),
        ("十一月十一那天", "11月11那天"),
        ("十月十一去北京", "10月11去北京"),
        ("二十多云", "20多云"),
        ("周2晚上8点", "周二晚上八点"),
        ("每周2晚上", "每周二晚上"),
        ("2院住院", "二院住院"),
        ("2会议室在3楼", "2会议室在3楼"),
        ("12月2下午", "12月2下午"),
        ("12月2晚上", "12月2晚上"),
        ("高2下学期", "高2下学期"),
        ("一周2晚", "一周两晚"),
        ("2边都有", "两边都有"),
        ("给我1个5号电池", "给我一个5号电池"),
        ("他1句话都没说", "他一句话都没说"),
        ("1开始我也不懂", "一开始我也不懂"),
        ("1边走1边说", "一边走一边说"),
        ("1件事", "一件事"),
        ("3个人", "3个人"),
        ("第1名", "第1名"),
        ("步骤1开始", "步骤1开始"),
        ("1双11块", "一双11块"),
        ("其中10来自北京", "其中10来自北京"),
    ] {
        assert_eq!(typed(heard), written);
    }
}

// @Uat("VO-07")
#[test]
fn a_phrase_waits_for_what_its_condition_reads() {
    // 三包 but not of 面; the condition reads what is not said yet
    assert_eq!(s(&said::in_chinese(&t("手机3包政策"), true)), "手机3包政策");
    assert_eq!(s(&said::in_chinese(&t("手机3包政策好"), true)), "手机三包政策好");
    assert_eq!(s(&said::in_chinese(&t("东西2手"), true)), "东西2手");
    assert_eq!(s(&said::in_chinese(&t("东西2手准"), true)), "东西2手准");
    assert_eq!(s(&said::in_chinese(&t("东西2手准备好"), true)), "东西两手准备好");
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

fn stream_of(tags: VoicePolishTags, freeze_after: usize, window: usize, add_marks: bool) -> VoicePolishStream {
    VoicePolishStream::with_window(tags, freeze_after, window, true, add_marks)
}

fn shown(stream: &mut VoicePolishStream, raw: &str, tagger: &mut dyn Tagger) -> (String, String) {
    let (a, b) = stream.update(&t(raw), &[], tagger).unwrap();
    (s(&a), s(&b))
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

// the model's worst: every number character but 点 a number
fn every_number(w: &[u32]) -> Labels {
    Labels {
        op: vec![0; w.len()],
        after: vec![0; w.len()],
        num: w
            .iter()
            .map(|&c| i32::from(c != '点' as u32 && polish::NUMBER_CHARS.chars().any(|n| n as u32 == c)))
            .collect(),
    }
}

// @Uat("VO-38")
#[test]
fn the_users_words_voice_put_in_are_no_number() {
    let with = |words: &[&str], raw: &str| {
        let mut stream = VoicePolishStream::new(num_tags(), true, true);
        stream.words = words.iter().map(|w| t(w)).collect();
        finished(&mut stream, raw, &mut By(every_number))
    };
    // none put in: numbers, as the model says
    assert_eq!(with(&[], "十一郎有三个"), "11郎有3个");
    // 十一郎 put in: as it is, the number after it still one
    assert_eq!(with(&["十一郎"], "十一郎有三个"), "十一郎有3个");
    assert_eq!(with(&["一帆"], "一帆说了三遍"), "一帆说了3遍");
    // a word put in once the stream began: read as the talk puts them in
    let mut stream = VoicePolishStream::new(num_tags(), true, true);
    let _ = stream.update(&t("好"), &[], &mut By(every_number));
    stream.words.push(t("十一郎"));
    assert_eq!(finished(&mut stream, "好十一郎来了", &mut By(every_number)), "好十一郎来了");
    // a word put in that is cut by a window's start: still kept
    let raw = format!("{}十一郎{}", "好".repeat(28), "好".repeat(70));
    assert_eq!(with(&["十一郎"], &raw), raw);
}

#[test]
fn a_hotwords_digits_are_never_deleted() {
    let tags = tags(&golden());
    // the vocabulary has ASCII digits 1–8 alone (0 and 9 are <unk>): digits the recognizer wrote are kept
    let deletes_digits = |raw: &str| {
        let mut tagger = By(|w: &[u32]| {
            let op = w.iter().map(|&c| if (0x30..=0x39).contains(&c) || c == '嗯' as u32 { DEL } else { 0 }).collect();
            labels(op, vec![0; w.len()])
        });
        finished(&mut VoicePolishStream::new(tags.clone(), true, true), raw, &mut tagger)
    };
    assert_eq!(deletes_digits("嗯我想买一个iPhone15"), "我想买一个iPhone15");
    assert_eq!(deletes_digits("我住在3号楼2单元"), "我住在3号楼2单元");
    assert_eq!(deletes_digits("嗯在B站2233看到的"), "在B站2233看到的");
    // a digit's replacement still applies: only deleting it is undone
    let two = polish::norm(&t("2个"));
    let mut op = vec![tags.ops.iter().position(|o| *o == t("两")).unwrap() as i32, 0];
    let mut after = vec![0; 2];
    tags.guarded(&two, &mut op, &mut after, None, &[], &[], None, None);
    assert_eq!(applied(&tags, &two, &op, &after, None), "两个");
}

// Fun-ASR writes some numbers in digits itself: the characters next to them are no part of a number the tagger marks
#[test]
fn characters_next_to_the_recognizers_digits_stay_as_said() {
    let num_tags = num_tags();
    let guarded_num = |raw: &str, marked: &str| {
        let text = polish::norm(&t(raw));
        let (mut op, mut after) = (vec![0; text.len()], vec![0; text.len()]);
        let mut num: Vec<i32> = raw.chars().map(|c| i32::from(marked.contains(c))).collect();
        num_tags.guarded(&text, &mut op, &mut after, Some(&mut num), &[], &[], None, None);
        applied(&num_tags, &text, &op, &after, Some(&num))
    };
    assert_eq!(guarded_num("3十个人", "3十"), "3十个人");
    assert_eq!(guarded_num("十5个", "十5"), "十5个");
    assert_eq!(guarded_num("3个和二十个", "3二十"), "3个和20个");
    assert_eq!(guarded_num("2002年", "2002"), "2002年");
    // digits ending the frozen part before it count too
    let text = polish::norm(&t("十个"));
    let mut num = vec![1, 0];
    num_tags.guarded(&text, &mut [0, 0], &mut [0, 0], Some(&mut num), &polish::norm(&t("3")), &[], None, None);
    assert_eq!(num, vec![0, 0]);
}

#[test]
fn fun_marks_stripped_leave_what_the_tagger_reads() {
    let unmarked = |raw: &str| s(&polish::unmarked(&t(raw)));
    assert_eq!(unmarked("他说：“好的。”我们走吧！"), "他说好的我们走吧");
    // an English sentence's marks go, a space kept between its words
    assert_eq!(unmarked("Hello,world."), "Hello world");
    // a point inside a number or a word, and an apostrophe, stay
    assert_eq!(unmarked("涨了3.5万，Node.js don't。"), "涨了3.5万Node.js don't");
    assert_eq!(unmarked("今天天气不错"), "今天天气不错");
}

#[test]
fn shows_the_frozen_prefix_polished_and_the_rest_as_heard() {
    let calls = std::cell::RefCell::new(Vec::<String>::new());
    // keep, a comma after each
    let mut keep_all = By(|w: &[u32]| {
        calls.borrow_mut().push(w.iter().map(|&c| char::from_u32(c).unwrap()).collect());
        labels(vec![0; w.len()], vec![1; w.len()])
    });
    let mut stream = stream_of(tags(&golden()), 2, 4, true);
    assert_eq!(shown(&mut stream, "一", &mut keep_all), pair("", "一"));
    assert_eq!(shown(&mut stream, "一二 三", &mut keep_all), pair("一，", "二三"));
    assert_eq!(shown(&mut stream, "一二三四", &mut keep_all), pair("一，二，", "三四"));
    // tagged again only from what changed, on the last four at most
    assert_eq!(*calls.borrow(), ["一", "一二三", "一二三四"]);
    assert_eq!(finished(&mut stream, "一二三四", &mut keep_all), "一，二，三，四，");
}

// the polished prefix shown is cached while its characters, spaces and marks' widths hold
#[test]
fn the_shown_prefix_follows_a_change_inside_it() {
    let mut tagger = By(|w: &[u32]| labels(vec![0; w.len()], vec![0; w.len()]));
    let stream = || stream_of(tags(&golden()), 1, 8, true);
    // a space coming between two frozen letters shows
    let mut a = stream();
    assert_eq!(shown(&mut a, "abc", &mut tagger), pair("ab", "c"));
    assert_eq!(shown(&mut a, "a bc", &mut tagger), pair("a b", "c"));
    assert_eq!(finished(&mut a, "a bc", &mut tagger), "a bc");
    // a frozen character revised shows revised
    let mut b = stream();
    shown(&mut b, "abc", &mut tagger);
    assert_eq!(shown(&mut b, "xbc", &mut tagger), pair("xb", "c"));
    // a frozen mark recognised again in ASCII shows ASCII
    let mut c = stream();
    assert_eq!(shown(&mut c, "Hi，a", &mut tagger), pair("Hi，", "a"));
    assert_eq!(shown(&mut c, "Hi, a", &mut tagger), pair("Hi,", " a"));
}

// the tagger trained on text without marks: with add_marks off it reads Fun-ASR's text without them, and Fun's marks are
// typed
#[test]
fn without_add_marks_the_recognizers_marks_are_written_in_place_of_the_taggers() {
    let read = std::cell::RefCell::new(Vec::<String>::new());
    // 嗯 deleted, 。 after 了 (never written here), 二零二六 a date
    let mut tagger = By(|w: &[u32]| {
        read.borrow_mut().push(w.iter().map(|&c| char::from_u32(c).unwrap()).collect());
        Labels {
            op: w.iter().map(|&c| if c == '嗯' as u32 { DEL } else { KEEP }).collect(),
            after: w.iter().map(|&c| if c == '了' as u32 { 2 } else { 0 }).collect(),
            num: w.iter().map(|&c| if "二零六".chars().any(|n| n as u32 == c) { 3 } else { 0 }).collect(),
        }
    });
    let stream = || stream_of(num_tags(), 2, 8, false);
    // the tagger reads no mark; Fun's comma stays, the tagger's 。 is not written
    assert_eq!(finished(&mut stream(), "我到了，二零二六年见。", &mut tagger), "我到了，2026年见。");
    assert!(read.borrow().iter().all(|w| !w.contains(['，', '。'])), "{:?}", read.borrow());
    // a deleted sound's mark at the start goes, inside it is one mark
    assert_eq!(finished(&mut stream(), "嗯，我，嗯，想", &mut tagger), "我，想");
    assert_eq!(finished(&mut stream(), "我们走吧。嗯，好的", &mut tagger), "我们走吧。好的");
    assert_eq!(finished(&mut stream(), "今天很好，嗯。", &mut tagger), "今天很好。");
    // an English word's ASCII mark stays ASCII
    assert_eq!(finished(&mut stream(), "OK, 好的", &mut tagger), "OK,好的");
    // a point between sentences is a mark with its space, inside a number or e.g part of it
    assert_eq!(finished(&mut stream(), "OK. Thanks.", &mut tagger), "OK. Thanks.");
    assert_eq!(finished(&mut stream(), "Windows 11. Next", &mut tagger), "Windows 11. Next");
    assert_eq!(finished(&mut stream(), "3.5个e.g", &mut tagger), "3.5个e.g");
    // a spaced ... is one 「…」 as the tagger reads it, the number's point after it still the number's
    let r = VoicePolishTags::read(&t("等等. .. 3.5个"), true);
    assert_eq!(r.text.iter().map(|&c| char::from_u32(c).unwrap()).collect::<String>(), "等等3.5个");
    assert_eq!(s(&r.marks.unwrap()[1]), "…");
    // what is not frozen shows with its marks, the frozen part counted without them
    let mut st = stream();
    assert_eq!(shown(&mut st, "我到，了吗？", &mut tagger), pair("我到，", "了吗？"));
    assert_eq!(shown(&mut st, "我到，了吗？你，好", &mut tagger), pair("我到，了吗？", "你，好"));
    assert_eq!(s(&st.frozen_prefix(&t("我到，"))), "我到，");
    // a mark changed inside the frozen part shows changed
    let mut st = stream();
    let _ = st.update(&t("我到，了吗？你好"), &[], &mut tagger);
    assert_eq!(shown(&mut st, "我到、了吗？你好", &mut tagger), pair("我到、了吗？", "你好"));
}

#[test]
fn the_space_between_two_english_words_is_kept_polished() {
    let tags = tags(&golden());
    let raw = t("用 Google Maps 和 3 D 打印");
    let normed = polish::norm(&raw);
    let spaced = polish::spaces(&raw, &normed);
    // before M and D only: a space beside a Chinese character is not one between words
    let at: String = (0..normed.len()).filter(|&i| spaced[i]).map(|i| char::from_u32(normed[i]).unwrap()).collect();
    assert_eq!(at, "MD");
    let keep = vec![0; normed.len()];
    assert_eq!(s(&tags.apply(&normed, &keep, &keep, Some(&spaced), None, None, None, false)), "用Google Maps和3 D打印");
    // a word deleted before: no space at the start
    let mut op = keep.clone();
    op[1..=6].fill(DEL);
    assert_eq!(s(&tags.apply(&normed, &op, &keep, Some(&spaced), None, None, None, false)), "用Maps和3 D打印");
}

#[test]
fn adjacent_marked_characters_are_one_number_of_their_most_class() {
    let num_tags = num_tags();
    let text = cps("涨了百分之三点五共十二个");
    let none = vec![0; text.len()];
    // 百分之三点五 percent but 五 value: most are percent
    assert_eq!(applied(&num_tags, &text, &none, &none, Some(&classes("..666661.11."))), "涨了3.5%共12个");
    // a mark after a character ends the number there: two runs, 点五 no number
    let mut after = none.clone();
    after[5] = 1;
    assert_eq!(applied(&num_tags, &text, &none, &after, Some(&classes("..666661.11."))), "涨了3%，点五共12个");
    assert_eq!(applied(&num_tags, &text, &none, &none, None), "涨了百分之三点五共十二个");
    assert!(std::panic::catch_unwind(|| applied(&num_tags, &text, &none, &none, Some(&[0]))).is_err());
    assert!(std::panic::catch_unwind(|| VoicePolishTags::new(&["keep", "del"], &[""], &["value"])).is_err());
}

#[test]
fn a_deleted_character_is_in_no_number_and_leaves_it_whole() {
    let num_tags = num_tags();
    // 「幺三八，幺二三四」: the recognizer's pause comma deleted inside a phone number
    let text = cps("幺三八，幺二三四");
    let mut op = vec![0; text.len()];
    op[3] = DEL;
    let none = vec![0; text.len()];
    assert_eq!(applied(&num_tags, &text, &op, &none, Some(&classes("22202222"))), "1381234");
    // kept, the comma breaks the run though marked
    assert_eq!(applied(&num_tags, &text, &none, &none, Some(&classes("22222222"))), "138，1234");
}

#[test]
fn a_shorter_text_drops_what_went_and_normed_marks_are_one() {
    let mut tagger = By(|w: &[u32]| labels(vec![0; w.len()], vec![1; w.len()]));
    let mut stream = stream_of(tags(&golden()), 1, 8, true);
    assert_eq!(shown(&mut stream, "我想去", &mut tagger), pair("我，想，", "去"));
    assert_eq!(shown(&mut stream, "我", &mut tagger), pair("我，", ""));
    // . then ...: one 「…」 in place of the 「.」, tagged again; the frozen 好 keeps its labels
    assert_eq!(shown(&mut stream, "好.", &mut tagger), pair("好，", "."));
    assert_eq!(shown(&mut stream, "好...", &mut tagger), pair("好，", "…"));
    assert_eq!(finished(&mut stream, "好...", &mut tagger), "好……，");
}

#[test]
fn a_revised_character_is_tagged_again_frozen_or_not() {
    let mark = std::cell::Cell::new(1);
    let mut tagger = By(|w: &[u32]| labels(vec![0; w.len()], vec![mark.get(); w.len()]));
    let mut stream = stream_of(tags(&golden()), 1, 8, true);
    assert_eq!(shown(&mut stream, "我想去", &mut tagger), pair("我，想，", "去"));
    mark.set(2);
    // the recogniser wrote 想 again as 要: from there on tagged again, the frozen 想 too
    assert_eq!(shown(&mut stream, "我要去", &mut tagger), pair("我，要。", "去"));
    assert_eq!(finished(&mut stream, "我要去", &mut tagger), "我，要。去。");
}

#[test]
fn the_stream_freezes_number_classes_with_the_rest() {
    let kind = std::cell::Cell::new(3);
    let mut tagger = By(|w: &[u32]| Labels {
        op: vec![0; w.len()],
        after: vec![0; w.len()],
        num: w.iter().map(|&c| if c == '年' as u32 { 0 } else { kind.get() }).collect(),
    });
    let mut stream = stream_of(num_tags(), 1, 8, true);
    assert_eq!(shown(&mut stream, "二零二六年", &mut tagger), pair("2026", "年"));
    // tagged again as no number: the frozen digits keep their date
    kind.set(0);
    assert_eq!(finished(&mut stream, "二零二六年", &mut tagger), "2026年");
    assert_eq!(s(&stream.frozen_prefix_of(4)), "2026");
}

#[test]
fn english_letters_are_kept_and_a_full_stop_gets_no_mark_after() {
    let tags = tags(&golden());
    let op_of = |o: &str| tags.ops.iter().position(|x| *x == t(o)).unwrap() as i32;
    let stop = tags.afters.iter().position(|a| *a == t("。")).unwrap() as i32;
    // the tagger on a 6T labelled del on the second r and 。 after the full stop: 「I'm sory」 once the end's marks went
    let text = polish::norm(&t("I'm sorry."));
    let mut op = vec![0; text.len()];
    op[6] = DEL;
    op[0] = op_of("的");
    let mut after = vec![0; text.len()];
    after[text.len() - 1] = stop;
    tags.guarded(&text, &mut op, &mut after, None, &[], &[], None, None);
    // no spaces passed: the letters and marks only
    assert_eq!(applied(&tags, &text, &op, &after, None), "I'msorry.");
    // a Chinese character's labels still apply, a digit's too (「2个」 to 「两个」)
    let zh = polish::norm(&t("嗯2个"));
    let mut zop = vec![DEL, op_of("两"), 0];
    let mut zafter = vec![0, 0, stop];
    tags.guarded(&zh, &mut zop, &mut zafter, None, &[], &[], None, None);
    assert_eq!(applied(&tags, &zh, &zop, &zafter, None), "两个。");
    let r_and_stop = |w: &[u32]| {
        labels(
            w.iter().map(|&c| if c == 'r' as u32 { DEL } else { 0 }).collect(),
            w.iter().map(|&c| if c == '.' as u32 { stop } else { 0 }).collect(),
        )
    };
    assert_eq!(
        finished(&mut VoicePolishStream::new(tags.clone(), true, true), "I'm sorry.", &mut By(r_and_stop)),
        "I'm sorry."
    );
    let r_only =
        |w: &[u32]| labels(w.iter().map(|&c| if c == 'r' as u32 { DEL } else { 0 }).collect(), vec![0; w.len()]);
    assert_eq!(finished(&mut VoicePolishStream::new(tags, false, true), "I'm sorry.", &mut By(r_only)), "I'm soy.");
}

#[test]
fn vocabulary_encodes_code_points_between_cls_and_sep() {
    let vocab = polish::VoicePolishVocab::new(&[t("[PAD]"), t("[UNK]"), t("好"), t("😀")], 4, 5, 1);
    assert_eq!(vocab.encode(&cps("好😀吗")), vec![4, 2, 3, 1, 5]);
    assert_eq!(polish::VoicePolishVocab::best(&[0.0, 1.0, 3.0, 5.0, -1.0, 2.0], 2, 3), vec![2, 0]);
}

#[test]
fn a_segment_starting_with_a_mark_ends_the_one_before_with_it() {
    let mut live = VoiceLive::new(None);
    for raw in ["然后就教我们", "。然后那会", "，还小"] {
        live.closed(&t(raw), false, &mut NoTagger);
    }
    assert_eq!(s(&live.raw()), "然后就教我们。然后那会，还小");
    let mut marked = VoiceLive::new(None);
    marked.closed(&t("可以直接付款，"), false, &mut NoTagger);
    marked.closed(&t("。而且"), false, &mut NoTagger);
    assert_eq!(s(&marked.raw()), "可以直接付款。而且");
}

#[test]
fn english_words_across_segments_keep_a_space() {
    let join = |a: &str, b: &str| s(&live::join(&t(a), &t(b)));
    assert_eq!(join("hello", "world"), "hello world");
    assert_eq!(join("你好", "world"), "你好world");
    // numbers in digits too: glued, 2026 and 11 would be one
    assert_eq!(join("2026", "11"), "2026 11");
    assert_eq!(join("你好", "世界"), "你好世界");
    assert_eq!(join("hello。", "你好"), "hello。你好");
    assert_eq!(join("", "你好"), "你好");
    assert_eq!(join("你好", ""), "你好");
    // an English sentence's mark is followed by a space
    assert_eq!(join("OK.", "Thanks"), "OK. Thanks");
    assert_eq!(join("Yes,", "I"), "Yes, I");
    assert_eq!(join("好。", "Thanks"), "好。Thanks");
    assert_eq!(join("OK.", "好的"), "OK.好的");
}

fn live_tags() -> VoicePolishTags {
    VoicePolishTags::new(&["keep", "del"], &["", "，", "。"], &["none", "value", "digits", "date"])
}

#[test]
fn english_words_keep_their_space_polished() {
    let mut keep = By(|w: &[u32]| labels(vec![0; w.len()], vec![0; w.len()]));
    let mut live = VoiceLive::new(Some(stream_of(live_tags(), 2, 8, true)));
    live.closed(&t("我用 Google Maps 找"), false, &mut keep);
    assert_eq!(live.finish(&mut keep).flatten().map(|t| s(&t)).as_deref(), Some("我用Google Maps找"));
}

#[test]
fn settled_polished_is_the_frozen_part_only() {
    // 嗯 deleted, a 。 after 了, digits a date
    let mut tagger = By(|w: &[u32]| Labels {
        op: w.iter().map(|&c| if c == '嗯' as u32 { DEL } else { KEEP }).collect(),
        after: w.iter().map(|&c| if c == '了' as u32 { 2 } else { 0 }).collect(),
        num: w.iter().map(|&c| if "零一二三四五六七八九".chars().any(|n| n as u32 == c) { 3 } else { 0 }).collect(),
    });
    let mut live = VoiceLive::new(Some(stream_of(live_tags(), 2, 8, true)));
    let heard = live.closed(&t("嗯我到了马上走"), false, &mut tagger).unwrap();
    assert_eq!(s(&heard.whole), "我到了。马上走");
    // 「我到了。马」 frozen (two after it): up to its mark
    assert_eq!(s(&heard.whole[..heard.settled]), "我到了。");
}

#[test]
fn settled_end_is_after_a_mark_followed_by_text() {
    let end = |s: &str| live::settled_end(&t(s));
    assert_eq!(end(""), 0);
    assert_eq!(end("你好，"), 0);
    assert_eq!(end("你好，我"), 3);
    assert_eq!(end("你好！？我"), 4);
    // a space after it, a colon or a decimal point: not there
    assert_eq!(end("hello, world"), 0);
    assert_eq!(end("如下：一"), 0);
    assert_eq!(end("3.5"), 0);
}

#[test]
fn nothing_settled_where_what_shows_does_not_start_with_what_stays() {
    let settled = |whole: &str, fixed: &str| live::settled(&t(whole), &t(fixed));
    assert_eq!(settled("你好，我们", "你好，我"), 3);
    // the frozen text and what shows out of step: nothing typed, rather than the wrong thing
    assert_eq!(settled("您好，我们", "你好，我"), 0);
    assert_eq!(settled("你好", "你好，我"), 0);
}

#[test]
fn times_are_hour_and_minutes_or_keep_their_characters() {
    written(
        Kind::Time,
        &[
            ("十点十五", "10:15"),
            ("八点十", "8:10"),
            ("三点四十", "3:40"),
            ("八点五分", "8:05"),
            ("十点零五分", "10:05"),
            ("八点半", "8点半"),
            ("八点一刻", "8点一刻"),
            ("八点", "8点"),
            ("七点整", "7点整"),
            ("十一", "11"),
            // an hour alone, 24 too
            ("二十四点", "24点"),
            // past a day's hours or an hour's minutes, or 分 with no minutes: as said
            ("二十五点十分", "二十五点十分"),
            ("八点六十", "八点六十"),
            ("八点分", "八点分"),
            ("二零二六点", "二零二六点"),
        ],
    );
}

#[test]
fn money_percent_model_and_ratio() {
    written(Kind::Money, &[("三百五十", "350"), ("五千九百九十九", "5999")]);
    written(Kind::Percent, &[("百分之三点五", "3.5%"), ("百分之二十", "20%"), ("百分之九十九", "99%")]);
    written(
        Kind::Model,
        &[("一点二三", "1.23"), ("二点一点三", "2.1.3"), ("四", "4"), ("十五", "15"), ("三点十二", "3.12")],
    );
    written(Kind::Ratio, &[("四分之三", "3/4"), ("三比二", "3:2")]);
}

#[test]
fn values_are_integers_and_decimals_with_their_big_places() {
    written(
        Kind::Value,
        &[
            ("四十五", "45"),
            ("一亿七万", "100070000"),
            ("三十亿五万", "3000050000"),
            ("一亿零七万", "100070000"),
            ("一百二十三", "123"),
            ("二十八", "28"),
            ("十", "10"),
            ("十二", "12"),
            ("四千五", "4500"),
            ("一千二百", "1200"),
            ("三十三万六千零五", "336005"),
            // 万 and 亿 at the end stay characters
            ("十四亿", "14亿"),
            ("五万", "5万"),
            ("三十三万", "33万"),
            ("三万亿", "3万亿"),
            ("十二点五", "12.5"),
            ("零点五", "0.5"),
            ("三点五亿", "3.5亿"),
        ],
    );
}

#[test]
fn dates_without_a_place_are_digit_by_digit() {
    written(Kind::Date, &[("二零二六", "2026"), ("九八", "98"), ("十一", "11"), ("二十四", "24"), ("八", "8")]);
}

#[test]
fn a_sound_with_other_words_still_types() {
    let long = "m".repeat(65);
    for said in [
        "哼。",
        "哼哈哈",
        "嗯哼因为感觉香港好多深圳人",
        "阿牛哥，晒命通告最好表贴酱大张，哼哼。",
        "这时，刘志冷哼一声，咳嗽了几下。",
        "咳咳，大家好",
        "Huh, really?",
        "哎呦喂。",
        "hummus",
        // one letter past the longest sound is a word, not a hum
        long.as_str(),
    ] {
        assert_eq!(text::clean(&t(said)).map(|c| s(&c)).as_deref(), Some(said), "{said}");
    }
}

#[test]
fn spelled_letters_are_one_abbreviation() {
    assert_eq!(text::clean(&t("订了 C E P 的票")).map(|c| s(&c)).as_deref(), Some("订了CEP的票"));
    assert_eq!(text::clean(&t("an A B test")).map(|c| s(&c)).as_deref(), Some("an AB test"));
}

#[test]
fn a_letter_glued_to_a_word_is_not_spelled() {
    for (raw, typed) in [("3C E", "3C E"), ("C E Pa", "CE Pa"), ("x_A B", "x_A B"), ("éA B", "éA B")] {
        assert_eq!(text::clean(&t(raw)).map(|c| s(&c)).as_deref(), Some(typed), "{raw}");
    }
}

// one `(sound pause*)+` pattern split "mmmm…m okay" 2^n ways (a hang); a generous bound, not a timing
#[test]
fn a_long_hum_before_a_word_is_checked_fast() {
    let raw = format!("{} okay", "m".repeat(60));
    let start = std::time::Instant::now();
    // typed whole: "okay" is no sound
    assert_eq!(text::clean(&t(&raw)).map(|c| s(&c)), Some(raw.clone()));
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
}

#[test]
fn stretches_are_cleaned_and_joined_as_a_hold_types_them() {
    let raw: Vec<Text> = ["嗯。", "订了 C E P 的票，", "hello", "world", "二零二六年"].iter().map(|r| t(r)).collect();
    assert_eq!(
        youmo_voice::post::text(&raw, None, &mut NoTagger).map(|t| s(&t)).as_deref(),
        Some("订了CEP的票，hello world二零二六年")
    );
}

// @Uat("VO-07")
#[test]
fn an_expression_is_written_one_way_throughout() {
    for (heard, written) in [
        ("一小时二十分", "1小时20分"),
        ("三小时二十五分到", "3小时25分到"),
        ("两小时五分", "两小时五分"),
        ("差十五分十点", "差15分10点"),
        ("差五分十点", "差五分十点"),
        ("八点过二十分", "8点过20分"),
        ("三年级二班的", "三年级二班的"),
        ("一年级十二班", "1年级12班"),
        ("方案一便宜方案二贵", "方案1便宜方案2贵"),
        ("一栋二单元", "1栋2单元"),
        ("二栋一单元", "2栋1单元"),
        ("坐在一排三座", "坐在1排3座"),
        ("一食堂和二食堂", "1食堂和2食堂"),
        ("一期和二期", "1期和2期"),
        ("一面过了二面挂了", "1面过了2面挂了"),
        ("十二月二十五号周五下午三点", "12月25号周五下午3点"),
        ("五月一号早晨八点", "5月1号早晨8点"),
        ("五月一号晚八点", "5月1号晚8点"),
        ("五天四晚", "五天四晚"),
        ("合同一式三份", "合同一式三份"),
        ("早九晚五", "早九晚五"),
    ] {
        assert_eq!(typed(heard), written);
    }
    for (digits, chinese) in [
        ("3小时20分", "3小时20分"),
        ("3年级2班", "三年级二班"),
        ("1模1样", "一模一样"),
        ("3心2意", "三心二意"),
        ("3天2晚", "三天两晚"),
        ("借了2本书", "借了2本书"),
        ("10/1下午3点", "10/1下午3点"),
    ] {
        assert_eq!(s(&said::in_chinese(&t(digits), false)), chinese);
    }
}

// @Uat("VO-07")
#[test]
fn what_may_be_a_code_a_label_or_a_price_is_left_to_the_tagger() {
    for (heard, written) in [
        ("尾号五六的手机号", "尾号56的手机号"),
        ("坐五六路公交车", "坐56路公交车"),
        ("图一这些数据", "图1这些数据"),
        ("一做妇科检查", "1做妇科检查"),
        ("一米七八的姑娘", "1米78的姑娘"),
        ("一年三十块钱", "一年30块钱"),
        ("当初三十块钱买的", "当初30块钱买的"),
        ("月初二十个人报名", "月初20个人报名"),
        ("五角钱", "5角钱"),
        ("十五大箱", "15大箱"),
        ("米酒二大匙", "米酒2大匙"),
        ("九秒八", "9秒8"),
        ("二加三是五", "2加3是5"),
        ("编号三四的", "编号34的"),
        ("计划一和计划二", "计划1和计划2"),
        ("一双十一块", "一双11块"),
    ] {
        assert_eq!(typed(heard), written);
    }
    for said in [
        "等了六七年了",
        "三四米高",
        "打六七折",
        "差三四票",
        "五六平米",
        "两三平米的厕所",
        "分成三四组",
        "下个月五六号回来",
        "一月五六号",
        "五六号左右",
        "一期工程",
        "学了五六年钢琴",
        "七八年没见面",
        "一份合同和一页说明",
        "变化十分之快",
        "十月一放假",
        "逛一逛",
    ] {
        assert_eq!(typed(said), said);
    }
}

// @Uat("VO-07")
#[test]
fn a_number_beside_anothers_numeral_keeps_its_labels_but_one_of_several_does_not() {
    // N: labelled, .: not
    for (text, labels, kept) in [
        ("一个人二十两个人三十五", "...NN...NNN", "...NN...NNN"),
        ("二十四两班", "NNN..", "NNN.."),
        ("国六六万辆", "..N..", "..N.."),
        ("一一一四六七乐彩", "NNNNN...", "........"),
        ("血糖六点一有点高", "..NNN...", "..NNN..."),
        ("版本二点一要更新", "..NNN...", "..NNN..."),
        ("明天三点一起去", "..NN...", "......."),
        ("三十五一共", "NNN..", "NNN.."),
        ("三千五", "N..", "..."),
        ("三千五", "NN.", "..."),
        ("二十一个人头", "NN....", "......"),
        ("一百一一点", "NN...", "....."),
        ("科目二九十分", "...NN.", "...NN."),
        ("票六十五一个人", ".NNN...", ".NNN..."),
        ("五千块", "N..", "N.."),
        ("一米七八才到", "N.N...", "N....."),
        ("住在五零一", "..NN.", "....."),
        ("七平米十四个小时", "N..N....", "N......."),
        ("评分三点五是及格", "..NNN...", "..NNN..."),
        ("五点一版本下周上线", "NNN......", "NNN......"),
        ("八零后都来了", "N.....", "......"),
        ("卡号五六", "..N.", "...."),
    ] {
        let mut num: Vec<i32> = labels.chars().map(|c| i32::from(c == 'N')).collect();
        said::keep(&text.chars().map(u32::from).collect::<Vec<_>>(), &mut num, &[], None);
        assert_eq!(num.iter().map(|&n| if n == 1 { 'N' } else { '.' }).collect::<String>(), kept, "{text}");
    }
}

// @Uat("VO-07")
#[test]
fn no_number_nor_name_is_written_in_part() {
    let whole = [
        "3.2",
        "1.2",
        "0.5",
        "1,000",
        "12,500",
        "2/3",
        "1/2",
        "10:30",
        "3:10",
        "GPT-4",
        "V1.23",
        "iPhone 5",
        "A4",
        "3D",
        "13800138000",
        "2024",
        "110",
        "1.5",
        "10.1",
        "95%",
        "3-1",
    ];
    let words: Vec<&str> = said::PHRASES
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .filter_map(|l| l.split('\t').next())
        .chain(["是新的", "公里", "次", "个人", "是", "天", "点", "张", "每", "买", "第", "初", "大", "三", "一"])
        .collect();
    // a fixed walk: the same texts at every run
    let mut seed = 7usize;
    let mut next = |n: usize| {
        seed = (seed * 1_103_515_245 + 12_345) % (1 << 31);
        seed / 7 % n
    };
    let mut wrong = Vec::new();
    for _ in 0..20_000 {
        let number = whole[next(whole.len())];
        // the first or the last numeral of a word beside it would make it another number
        let numeral = |w: &str, last: bool| {
            let c = if last { w.chars().last() } else { w.chars().next() };
            c.is_some_and(|c| "零一二两三四五六七八九十百千万亿".contains(c))
        };
        let (a, b) = (words[next(words.len())], words[next(words.len())]);
        if numeral(a, true) || numeral(b, false) {
            continue;
        }
        for text in [format!("{a}{number}{b}"), format!("{number}{b}{a}"), format!("{b}{a}{number}")] {
            for more in [false, true] {
                let written = s(&said::in_chinese(&t(&text), more));
                if !written.contains(number) {
                    wrong.push(format!("{text} -> {written}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {}", wrong.len(), wrong.join("\n"));
}
