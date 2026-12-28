// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A talk's text without what the app took of it before the talk heard: what is left to type.

use std::collections::HashMap;

use crate::{values, writing};

/// What of [text] still goes in after [shown], which the app took. `left`: it stands in the field as text, before the
/// cursor: its end mark goes behind it, and English said on behind a mark keeps the space that parts them.
pub fn rest_after(text: &str, shown: &str, left: bool) -> String {
    let rest = rest_of(text, shown);
    if !left {
        return rest;
    }
    if rest.is_empty() {
        return text.strip_prefix(shown).unwrap_or_default().into();
    }
    let spaced = !shown.ends_with(char::is_whitespace);
    let space = text.strip_suffix(rest.as_str()).and_then(|t| t.chars().last()).filter(|c| spaced && c.is_whitespace());
    space.into_iter().collect::<String>() + &rest
}

/// What of [text] is not in a field that has the preview [shown] in its place and took nothing after. Heard otherwise by
/// then, it goes on after the preview's last characters where they are again, else after as much as was shown. Marks
/// alone are nothing.
pub fn rest_of(text: &str, shown: &str) -> String {
    let shown = in_units_of(text, shown);
    let (text, shown): (Vec<char>, Vec<char>) = (text.chars().collect(), shown.chars().collect());
    let mut same = text.iter().zip(&shown).take_while(|(a, b)| a == b).count();
    // a word or number heard otherwise from its middle on is another whole one
    while (1..shown.len()).contains(&same) && goes_on(&text, same) {
        same -= 1;
    }
    let mut at = same;
    if let Some(&end) = shown.get(same..).and_then(<[char]>::last) {
        let near = after_as_much(&text, same, &shown[same..]);
        at = within_number(&text, near, &shown).unwrap_or_else(|| after_tail(&text, &shown, same, near));
        // 3:00 and 三点钟; 三点整 where it ends there, not 整理's
        let ends = text.get(at + 1).is_none_or(|c| !c.is_alphanumeric());
        let whole = text.get(at).is_some_and(|c| *c == '钟' || *c == '整' && ends);
        if whole && at > 0 && text[at - 1] == '点' && shown.contains(&':') {
            at += 1;
        }
        while text.get(at).is_some_and(|c| matches!(c, '%' | '％') || !end.is_alphanumeric() && !c.is_alphanumeric()) {
            at += 1;
        }
    }
    let rest = &text[at..];
    if rest.iter().any(|c| c.is_alphanumeric()) { rest.iter().collect() } else { String::new() }
}

/// [shown] with its units as [text] writes them (公里, km), each as long as the other then.
fn in_units_of(text: &str, shown: &str) -> String {
    let mut shown = shown.to_owned();
    for (said, written) in writing::UNITS.iter().rev() {
        if !shown.contains(written) && !text.contains(said) && text.contains(written) {
            shown = shown.replace(said, written);
        }
    }
    // 三点钟 and 3:00
    for whole in ['钟', '整'].into_iter().filter(|c| !text.contains(*c)) {
        shown = shown.replace(&format!("点{whole}"), "点");
    }
    shown
}

fn is_letter(c: char) -> bool {
    c.is_alphabetic() && c < '\u{2e80}'
}

fn is_figure(c: char) -> bool {
    "零〇一二两三四五六七八九十百千万亿点分之".contains(c)
}

/// Whether [at] is within a word of letters or a number in figures.
fn goes_on(text: &[char], at: usize) -> bool {
    let (Some(&a), Some(&b)) = (at.checked_sub(1).and_then(|i| text.get(i)), text.get(at)) else { return false };
    let digit = |i: usize| text.get(i).is_some_and(char::is_ascii_digit);
    is_letter(a) && is_letter(b)
        || a.is_ascii_digit() && (digit(at) || matches!(b, '.' | ',' | ':') && digit(at + 1))
        || matches!(a, '.' | ',' | ':') && at > 1 && digit(at - 2) && digit(at)
}

/// The end of the word or number that starts at [at]: one in characters too where the other text has [digits].
fn token_end(text: &[char], at: usize, digits: bool) -> usize {
    let mut end = at + 1;
    while goes_on(text, end) {
        end += 1;
    }
    let figures = |from: usize| text[from..].iter().take_while(|c| is_figure(**c)).count();
    if text[at].is_ascii_digit() {
        // 3万: not 3点钟's 点
        end + text[end..].iter().take_while(|c| "百千万亿".contains(**c)).count()
    } else if digits && is_figure(text[at]) {
        at + figures(at)
    } else {
        end
    }
}

// characters of a number however written: a time's 半 and colon too
fn is_of_number(c: char) -> bool {
    c.is_ascii_digit() || is_figure(c) || matches!(c, '半' | '刻' | '比' | ':' | '：' | '.' | '%' | '％')
}

fn is_time(token: &[char]) -> bool {
    token.contains(&':') && token.last().is_some_and(char::is_ascii_digit)
}

fn ends_in_hour(shown: &[char]) -> bool {
    let hour = shown.strip_suffix(&['点']).unwrap_or(shown);
    hour.last().is_some_and(|c| c.is_ascii_digit() || is_figure(*c))
        && !hour.iter().rev().take(4).any(|c| matches!(c, '点' | ':'))
}

const NUMBER_MOST: usize = 12;
// how far apart the two texts may have the same number, more said before it in one than in the other
const APART: usize = 8;

/// The end of each number of [shown] that [text] has from [from] on in the other writing (两点半, 2:30), by its start, and
/// of those in [text]: where they part from the text around them is told by their values alone (三点, 3点钟).
fn numbers_alike(text: &[char], from: usize, shown: &[char]) -> (HashMap<usize, usize>, HashMap<usize, usize>) {
    let run = |t: &[char], at: usize| t[at..].iter().take(NUMBER_MOST).take_while(|c| is_of_number(**c)).count();
    // a time's quarters in minutes, as digits have them
    let units = |t: &[char]| {
        let t = t.iter().collect::<String>();
        let t = t.replace("点半", "点三十").replace("点一刻", "点十五").replace("点三刻", "点四十五");
        t.encode_utf16().collect::<Vec<u16>>()
    };
    // 三 and 3 of 3点, 三点 and 3点: the word after a number goes with both or neither
    let alike = |a: &[char], b: &[char]| {
        let ends = |t: &[char], c: char| t.last() == Some(&c);
        ends(a, '点') == ends(b, '点') && (ends(a, '分') == ends(b, '分') || a.contains(&':') || b.contains(&':'))
    };
    let starts = |t: &[char], at: usize| (t[at].is_ascii_digit() || is_figure(t[at])) && !goes_on(t, at);
    let digits = |t: &[char]| t.iter().any(char::is_ascii_digit);
    let (mut of_shown, mut of_text) = (HashMap::new(), HashMap::new());
    let (mut i, mut next) = (0, from);
    'shown: while i < shown.len() {
        if starts(shown, i) {
            for j in next.max((from + i).saturating_sub(APART))..text.len().min(from + i + APART) {
                if !starts(text, j) {
                    continue;
                }
                for a in (i + 1..=i + run(shown, i)).rev().filter(|a| !goes_on(shown, *a)) {
                    for b in (j + 1..=j + run(text, j)).rev().filter(|b| !goes_on(text, *b)) {
                        let (one, other) = (&shown[i..a], &text[j..b]);
                        let (said, written) = if digits(one) { (other, one) } else { (one, other) };
                        if !digits(said)
                            && digits(written)
                            && alike(one, other)
                            && values::same(&units(said), &units(written))
                        {
                            of_shown.insert(i, a);
                            of_text.insert(j, b);
                            (i, next) = (a, b);
                            continue 'shown;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    (of_shown, of_text)
}

/// Where [text] from [from] on has said as much as [shown]: a number is as much as a number however written, a word of
/// letters at most its letters, and shown one a third of them, too little passed over rather than too much.
fn after_as_much(text: &[char], from: usize, shown: &[char]) -> usize {
    let has_digits = |t: &[char]| t.iter().any(char::is_ascii_digit);
    let (in_text, in_shown) = (has_digits(&text[from..]), has_digits(shown));
    let (of_shown, of_text) = numbers_alike(text, from, shown);
    let (mut much, mut i) = (0, 0);
    while i < shown.len() {
        let end = of_shown.get(&i).copied().unwrap_or_else(|| token_end(shown, i, in_text));
        much += if is_letter(shown[i]) { (end - i).div_ceil(3) } else { usize::from(shown[i].is_alphanumeric()) };
        i = end;
    }
    let mut at = from;
    while much > 0 && at < text.len() {
        let end = of_text.get(&at).copied().unwrap_or_else(|| token_end(text, at, in_shown));
        much -= if is_letter(text[at]) { much.min(end - at) } else { usize::from(text[at].is_alphanumeric()) };
        // the hour alone was shown: its minutes are nowhere in the field
        if much == 0
            && !of_text.contains_key(&at)
            && is_time(&text[at..end])
            && !text[at..end].ends_with(&[':', '0', '0'])
            && ends_in_hour(shown)
        {
            return at;
        }
        at = end;
    }
    at
}

/// Where a number said digit by digit goes on, [shown] having its first ones alone (一三八, 13812345678): [end] is past it.
/// One digit is too little to tell: 二 may be 二十五.
fn within_number(text: &[char], end: usize, shown: &[char]) -> Option<usize> {
    let digit =
        |c: &char| c.to_digit(10).or_else(|| "零一二三四五六七八九".chars().position(|d| d == *c).map(|d| d as u32));
    let run = |t: &[char]| t.iter().rev().map_while(digit).collect::<Vec<_>>();
    let (whole, begun) = (run(&text[..end]), run(shown));
    let part = |t: &[char], n: usize| t.len().checked_sub(n + 1).is_some_and(|i| is_of_number(t[i]));
    let more = whole.len().checked_sub(begun.len()).filter(|n| *n > 0)?;
    let apart = begun.len() > 1 && !part(&text[..end], whole.len()) && !part(shown, begun.len());
    (apart && whole[more..] == begun).then_some(end - more)
}

/// After [shown]'s last three characters, or two, where [text] has them past [from], the nearest to [near]; else [near].
fn after_tail(text: &[char], shown: &[char], from: usize, near: usize) -> usize {
    let said = |t: &[char]| -> Vec<(usize, char)> {
        let said = t.iter().enumerate().filter(|(_, c)| c.is_alphanumeric());
        said.map(|(i, c)| (i, c.to_lowercase().next().unwrap_or(*c))).collect()
    };
    let (text_said, shown_said) = (said(text), said(shown));
    let reach = (shown.len() - from).max(4);
    for many in [3, 2] {
        let Some(tail) = shown_said.len().checked_sub(many).map(|i| &shown_said[i..]) else { continue };
        let ends = text_said.windows(many).filter(|w| w.iter().map(|x| x.1).eq(tail.iter().map(|x| x.1)));
        let ends = ends.map(|w| w[many - 1].0 + 1).filter(|e| *e > from && e.abs_diff(near) <= reach);
        if let Some(mut end) = ends.min_by_key(|e| e.abs_diff(near)) {
            while goes_on(text, end) {
                end += 1;
            }
            return end;
        }
    }
    near
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("VO-91")
    #[test]
    fn the_rest_of_a_text_is_what_its_preview_lacks() {
        for (text, shown, rest) in [
            ("今天天气不错，下午一起去公园吧。", "今天天气不错，下午一", "起去公园吧。"),
            ("今天天气。", "", "今天天气。"),
            ("今天天气。", "今天天气", ""),
            ("今天，天气", "今天。", "天气"),
            ("今天天气，很好", "今天天汽", "，很好"),
            ("今天天气，很好", "今天天汽，", "很好"),
            ("hello world", "hello wor", "ld"),
            ("今天", "今天天气", ""),
            ("今天天气不错，下午一起去公园吧。", "今天天气不错下午一", "起去公园吧。"),
            ("涨了50%左右吧。", "涨了百分之五十", "左右吧。"),
            ("涨了百分之五十左右吧。", "涨了50%", "左右吧。"),
            ("一共12.3万人参加。", "一共十二点三万", "人参加。"),
            ("一共12.5万人参加。", "一共12.3万", "人参加。"),
            ("用iPhone打字", "用爱疯", "打字"),
            ("用iPhone打字", "用iphone", "打字"),
            ("用爱疯打字", "用iPhone", "打字"),
            ("hello world again", "hello wars", " again"),
            ("天气一起去公园", "天汽一起", "去公园"),
            ("我们下午3点钟去公园", "我们下午三", "点钟去公园"),
            ("下午3点钟去公园", "下午三点", "钟去公园"),
            ("下午3点钟去公园", "下午三点钟", "去公园"),
            ("下午2:30出发去公园", "下午两点半", "出发去公园"),
            ("下午两点半出发去公园", "下午2:30", "出发去公园"),
            ("下午两点半出发去公园", "下午2点半", "出发去公园"),
            ("下午2点半出发去公园", "下午两点半", "出发去公园"),
            ("下午10:15出发去公园", "下午十点十五", "出发去公园"),
            ("下午10:15出发去公园", "下午十点十五分", "出发去公园"),
            ("2026年去公园", "二零二六年", "去公园"),
            ("二零二六年去公园", "2026年", "去公园"),
            ("他说2026年3月5号去公园", "她说二零二六年三月五号", "去公园"),
            ("他有1.5倍的钱", "她有一点五倍", "的钱"),
            ("走了200km到家了", "走了两百公里", "到家了"),
            ("今天30℃好热", "今天三十摄氏度", "好热"),
            ("他说12.3万人参加", "她说十二万三千人", "参加"),
            // more was said of the time than the preview has: the whole of it, nothing of it lost
            ("下午2:30出发", "下午两点", "2:30出发"),
            ("下午3:15出发", "下午三", "3:15出发"),
            ("下午3:00开会", "下午三点", "开会"),
            ("下午3:00开会", "下午三点钟", "开会"),
            ("下午3:00开会", "下午三点整", "开会"),
            ("下午三点钟开会", "下午3:00", "开会"),
            ("下午三点整理房间", "下午3:00", "整理房间"),
            ("下午三点整，开会", "下午3:00", "，开会"),
            ("下午3:15出发", "下午三点钟", "3:15出发"),
            ("比分3:2赢了", "比分三比二", "赢了"),
            ("比分三比二赢了", "比分3:2", "赢了"),
            ("13812345678", "一三八一二三", "45678"),
            ("一三八一二三四五六七八", "138123", "四五六七八"),
            ("电话13812345678谢谢", "店话13812", "345678谢谢"),
            ("电话13812345678谢谢", "电话一三八一二三四五六七八", "谢谢"),
            ("一共25人", "一共二十五", "人"),
            // marks alone were shown
            ("钟坏了", "，", "钟坏了"),
            ("整。", "。", "整。"),
            ("钟", ":", "钟"),
        ] {
            assert_eq!(rest_of(text, shown), rest, "{text} {shown}");
        }
    }

    // @Uat("VO-29")
    #[test]
    fn what_stands_in_the_field_has_its_mark_and_space_behind_it() {
        for (text, shown, left, rest) in [
            ("你好。", "你好", true, "。"),
            ("你好。", "你好", false, ""),
            ("你好。", "你好，", true, ""),
            ("你好", "你好。", true, ""),
            ("您好世界。", "你好", true, "世界。"),
            ("您好世界。", "你好", false, "世界。"),
            ("您好。", "你好", true, ""),
            ("Hello, how are you.", "Hello.", true, " how are you."),
            ("Hello, how are you.", "Hello. ", true, "how are you."),
            ("Hello, how are you.", "Hello.", false, "how are you."),
        ] {
            assert_eq!(rest_after(text, shown, left), rest, "{text} {shown} {left}");
        }
    }
}
