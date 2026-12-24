// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Expressions made by a small grammar: however a number is written, it is the number said.

use youmo_voice::live::VoiceLive;
use youmo_voice::polish::{Labels, Tagger, VoicePolishStream, VoicePolishTags};
use youmo_voice::said;

const UNITS: &str = "个 天 年 月 号 分钟 小时 个小时 个月 周 秒 块 公里 米 斤 岁 次 楼 层 路 班 年级 度 倍 成 大 环 分 点 本 条 \
                     张 人 折 线 级 位 句 手 期 个半小时 个工作日 晚 代 万 平米 票 组 号楼 单元 页 轮 局 晚上 下午 院 会议室 学期";
const BEFORE: &str = "_ 第 初 周 星期 差 过 尾号 房间 图 方案 每 每周 这 同 十月 大年 买 共 GPT- 版本 比 到 早 下午 了 的 百分之 加 总数 计划 几";
const AFTER: &str = "_ 半 多 左右 后 的 了 ， 到 钟 整 去 也 和 是 有 要 夜里 分 准备";
const NUMERALS: &str = "零一二两三四五六七八九十百千万";

struct Walk(u64);

impl Walk {
    fn next(&mut self, n: i64) -> i64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as i64) % n
    }

    fn of(&mut self, words: &str) -> String {
        let all: Vec<&str> = words.split_whitespace().collect();
        all[self.next(all.len() as i64) as usize].replace('_', "")
    }

    fn number(&mut self) -> i64 {
        match self.next(10) {
            0..=5 => 1 + self.next(10),
            6..=8 => self.next(100),
            _ => 100 + self.next(9000),
        }
    }
}

fn chinese(n: i64) -> String {
    let digit = |n: i64| "零一二三四五六七八九".chars().nth(n as usize).unwrap().to_string();
    let (place, name) = match n {
        0..=9 => return digit(n),
        10..=19 => return if n == 10 { "十".into() } else { format!("十{}", digit(n - 10)) },
        20..=99 => (10, "十"),
        100..=999 => (100, "百"),
        _ => (1000, "千"),
    };
    let rest = n % place;
    let gap = if rest > 0 && rest < place / 10 { "零" } else { "" };
    let one = if (10..20).contains(&rest) { "一" } else { "" };
    let rest = if rest == 0 { String::new() } else { chinese(rest) };
    format!("{}{name}{gap}{one}{rest}", digit(n / place))
}

/// Every number of [text] by its value, one written over places or digit by digit alike; two side by side are two.
fn values(text: &str) -> String {
    let c: Vec<char> = text.replace('：', ":").replace(['-', '~'], "到").chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        let from = i;
        while i < c.len() && c[i].is_ascii_digit() {
            i += 1;
        }
        if i > from {
            let n: i64 = c[from..i].iter().collect::<String>().parse().unwrap();
            out += &format!("<{n}>");
            continue;
        }
        while i < c.len() && NUMERALS.contains(c[i]) {
            i += 1;
        }
        if i == from {
            out.push(if c[i] == ':' || c[i] == '.' { '点' } else { c[i] });
            i += 1;
            continue;
        }
        let (mut sum, mut last, mut lone) = (0, None, 10);
        for &ch in &c[from..i] {
            let place = [('十', 10), ('百', 100), ('千', 1000), ('万', 10_000)].iter().find(|p| p.0 == ch);
            match place {
                Some(&(_, 10_000)) => sum = (sum + last.take().unwrap_or(i64::from(sum == 0))) * 10_000,
                Some(&(_, p)) => (sum, lone) = (sum + last.take().unwrap_or(1) * p, p),
                None if last.is_some_and(|l| l > 0) => return format!("two at once: {text}"),
                None => {
                    let d = "零一二三四五六七八九".chars().position(|d| d == ch).unwrap_or(2) as i64;
                    lone = if d == 0 { 10 } else { lone };
                    last = Some(d);
                }
            }
        }
        // 三千五
        out += &format!("<{}>", sum + last.unwrap_or(0) * (lone / 10));
    }
    // 5万, 3点05分
    out.replace(">分", ">").replace("><10000>", "0000>")
}

/// A 2 the recognizer wrote, in Chinese the wrong way: 周两晚上, 两院, 两号, but 二个.
fn misread(written: &str) -> bool {
    let c: Vec<char> = written.chars().filter(|c| *c != '，').collect();
    let after = |i: usize, words: &str| words.split(' ').any(|w| c[i + 1..].iter().collect::<String>().starts_with(w));
    let before = |i: usize, words: &str| words.split(' ').any(|w| c[..i].iter().collect::<String>().ends_with(w));
    let alone =
        |i: usize| (i == 0 || !NUMERALS.contains(c[i - 1])) && !c.get(i + 1).is_some_and(|n| NUMERALS.contains(*n));
    let day = |i: usize| before(i, "周 星期 月") && after(i, "晚上 下午");
    (0..c.len()).filter(|&i| alone(i)).any(|i| match c[i] {
        '两' => day(i) || before(i, "第") || after(i, "号 楼 院 会议室 级 班 线 学期"),
        '二' => after(i, "个 天 小时 分钟 次 本 条 张") && !before(i, "第 初 周 星期 图 方案 版本"),
        _ => false,
    })
}

/// Labels each character as [0] has it, wherever the window starts; a numeral it does not have, a value.
struct Labelled(Vec<(char, i32)>);

impl Tagger for Labelled {
    fn labels(&mut self, window: &[u32]) -> Option<Labels> {
        let mut at = 0;
        let label = |&c: &u32| {
            let c = char::from_u32(c).unwrap();
            let Some(i) = (at..self.0.len()).find(|&i| self.0[i].0 == c) else {
                return i32::from(NUMERALS.contains(c));
            };
            at = i + 1;
            self.0[i].1
        };
        let num = window.iter().map(label).collect();
        Some(Labels { op: vec![0; window.len()], after: vec![0; window.len()], num })
    }
}

/// [said] in two segments, cut at [at], as either pack's voice writes it.
fn in_two(said: &[(char, i32)], at: usize, tags: &VoicePolishTags, add_marks: bool) -> String {
    let text = |part: &[(char, i32)]| part.iter().map(|c| c.0).collect::<String>().encode_utf16().collect::<Vec<u16>>();
    let mut tagger = Labelled(said.to_vec());
    let mut live = VoiceLive::new(Some(VoicePolishStream::new(tags.clone(), true, add_marks)));
    live.closed(&text(&said[..at]), true, &mut tagger);
    live.closed(&text(&said[at..]), false, &mut tagger);
    String::from_utf16(&live.finish(&mut tagger).flatten().unwrap_or_default()).unwrap()
}

/// What the field holds once [said] is taken in the middle, at [at], and then goes on: [closed], the segment had closed
/// before the taking was told.
fn taken(said: &str, at: usize, tags: &VoicePolishTags, closed: bool) -> String {
    let units = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let first: String = said.chars().take(at).collect();
    let mut tagger = Labelled(Vec::new());
    let mut live = VoiceLive::new(Some(VoicePolishStream::new(tags.clone(), true, false)));
    live.heard(&units(&first), &mut tagger);
    let (mark, left) = (live.mark(), live.finish(&mut tagger).flatten().unwrap_or_default());
    if closed {
        live.closed(&units(said), false, &mut tagger);
        live.restart(1, Some(&mark));
    } else {
        live.restart(1, Some(&mark));
        live.closed(&units(said), false, &mut tagger);
    }
    let rest = live.finish(&mut tagger).flatten().unwrap_or_default();
    String::from_utf16(&live.behind(&left, &rest)).unwrap()
}

// @Uat("VO-07")
#[test]
fn a_day_beside_other_numbers_and_a_number_taken_in_the_middle_keep_their_values() {
    let tags = VoicePolishTags::new(&["keep", "del"], &["", "，", "。"], &["none", "value", "digits", "date", "time"]);
    let mut walk = Walk(20_261_224);
    let mut wrong = Vec::new();
    for _ in 0..2_000 {
        let day = walk.of("周 下周 星期 每周 初 正月初 大年初");
        let first = chinese(1 + walk.next(6));
        let join = walk.of("到 和 、 至 ， 又");
        let (h, m) = (walk.next(24), 10 + walk.next(50));
        let other = if walk.next(6) == 0 { format!("{h}:{m}") } else { walk.number().to_string() };
        let text = format!("{day}{first}{join}{other}{}{}", walk.of(UNITS), walk.of(AFTER));
        let units: Vec<u16> = text.encode_utf16().collect();
        let written = String::from_utf16(&said::in_chinese(&units, false)).unwrap();
        if values(&written) != values(&text) {
            wrong.push(format!("{text} -> {written}"));
        }
        let text = format!(
            "{}{other}{}{}",
            walk.of("我们明天 大概要等 他买了 第 周 现在"),
            walk.of(UNITS),
            walk.of("_ 后到 见 吧 半见")
        );
        let plain = |s: &str| values(&s.replace(['，', ' ', '。'], ""));
        for at in 1..text.chars().count() {
            for closed in [true, false] {
                let written = taken(&text, at, &tags, closed);
                if plain(&written) != plain(&text) {
                    let first: String = text.chars().take(at).collect();
                    wrong.push(format!("{first}| {text} {closed} -> {written}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

// @Uat("VO-07")
#[test]
fn whatever_writes_a_number_its_value_is_the_one_said() {
    let tags = VoicePolishTags::new(&["keep", "del"], &["", "，", "。"], &["none", "value", "digits", "date", "time"]);
    let mut walk = Walk(20_261_223);
    let mut wrong = Vec::new();
    for round in 0..12_000 {
        let in_digits = walk.next(2) == 0;
        // text and the tagger's labels
        let mut said: Vec<(char, i32)> = Vec::new();
        let put = |said: &mut Vec<(char, i32)>, s: &str, k: i32| said.extend(s.chars().map(|c| (c, k)));
        let number = |n: i64| if in_digits { (n.to_string(), 0) } else { (chinese(n), 1) };
        // 周二十点 is 周二, 10点: no 周 before a number that is no day's
        let before = walk.of(BEFORE);
        let day = matches!(before.as_str(), "周" | "每周" | "星期" | "初");
        put(&mut said, &before, 0);
        match if day { 3 } else { walk.next(8) } {
            0 => {
                let a = 1 + walk.next(8);
                put(&mut said, &(chinese(a) + &chinese(a + 1)), 0);
            }
            1 => {
                let (h, m) = (walk.next(25), 10 + walk.next(50));
                let time = if in_digits { format!("{h}:{m}") } else { format!("{}点{}", chinese(h), chinese(m)) };
                put(&mut said, &time, if in_digits { 0 } else { 4 });
            }
            2 => {
                let (a, b) = (number(walk.number()), 1 + walk.next(9));
                let point = if in_digits { format!("{}.{b}", a.0) } else { format!("{}点{}", a.0, chinese(b)) };
                put(&mut said, &point, a.1);
            }
            k => {
                let a = number(if day { 1 + walk.next(6) } else { walk.number() });
                put(&mut said, &a.0, a.1);
                if k > 4 {
                    let between = if k == 5 { "到".into() } else { walk.of(UNITS) };
                    put(&mut said, &between, 0);
                    // two numbers side by side are no expression
                    let b = number(walk.number());
                    if !NUMERALS.contains(between.chars().last().unwrap()) {
                        put(&mut said, &b.0, b.1);
                    }
                }
            }
        }
        put(&mut said, &if day && walk.next(2) == 0 { "晚上".into() } else { walk.of(UNITS) }, 0);
        put(&mut said, &walk.of(AFTER), 0);
        let text: String = said.iter().map(|c| c.0).collect();
        // 一万, 万
        if text.contains("万万") {
            continue;
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let codes: Vec<u32> = said.iter().map(|c| u32::from(c.0)).collect();
        let mut num: Vec<i32> = said.iter().map(|c| c.1).collect();
        let digit = |i: usize| said[i].0.is_ascii_digit();
        for at in (1..said.len()).filter(|&i| round % 24 == 0 && !(digit(i - 1) && digit(i))) {
            // 第六, 周五 are whole: 第十‖五页 is two
            let before: String = said[..at].iter().map(|c| c.0).collect();
            let whole = ["第", "周", "星期", "初"]
                .iter()
                .any(|w| before.trim_end_matches(|c| NUMERALS.contains(c)).ends_with(w) || before.ends_with(w));
            let place = |i: usize| ".:".contains(said[i].0);
            if whole || place(at - 1) || place(at) {
                continue;
            }
            for add_marks in [true, false] {
                let written = in_two(&said, at, &tags, add_marks);
                let plain = |s: &str| values(&s.replace(['，', ' ', '。'], "")).replace("><", "> <");
                if plain(&written) != plain(&text) {
                    wrong.push(format!("{before}‖ {text} -> {written}"));
                }
            }
        }
        // the tagger drops the first or the last of a number now and then
        let edges: Vec<usize> = (1..num.len()).filter(|&i| num[i] != num[i - 1]).collect();
        if !edges.is_empty() && walk.next(3) == 0 {
            let i = edges[walk.next(edges.len() as i64) as usize];
            let labelled = if num[i] == 0 { i - 1 } else { i };
            num[labelled] = 0;
        }
        said::keep(&codes, &mut num, &[], None);
        let none = vec![0; codes.len()];
        let tagged = tags.apply(&codes, &none, &none, None, Some(&num), None, None, false);
        for written in [tagged, said::in_chinese(&units, false)] {
            let written = String::from_utf16(&written).unwrap();
            if values(&written) != values(&text) || (in_digits && misread(&written)) {
                wrong.push(format!("{text} -> {written}  {} {}", values(&text), values(&written)));
            }
        }
        // whatever the tagger's labels are
        let label = |c: &(char, i32)| if walk.next(3) == 0 { walk.next(5) as i32 } else { c.1 };
        let mut num: Vec<i32> = said.iter().map(label).collect();
        let (mut op, mut after) = (none.clone(), none.clone());
        tags.guarded(&codes, &mut op, &mut after, Some(&mut num), &[], &[], None, None);
        let written =
            String::from_utf16(&tags.apply(&codes, &op, &after, None, Some(&num), None, None, false)).unwrap();
        // 尾号三四路 may be 34
        let code = values(&text).starts_with("two at once") || text.contains("零万");
        if !code && values(&written) != values(&text) {
            wrong.push(format!("any labels {num:?}: {text} -> {written}"));
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}
