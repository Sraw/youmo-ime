// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A talk's text without what the app took of it before the talk heard: what is left to type.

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
    let (text, shown): (Vec<char>, Vec<char>) = (text.chars().collect(), shown.chars().collect());
    let mut same = text.iter().zip(&shown).take_while(|(a, b)| a == b).count();
    // a word or number heard otherwise from its middle on is another whole one
    while (1..shown.len()).contains(&same) && goes_on(&text, same) {
        same -= 1;
    }
    let mut at = same;
    if let Some(&end) = shown.get(same..).and_then(<[char]>::last) {
        at = after_tail(&text, &shown, same, after_as_much(&text, same, &shown[same..]));
        while text.get(at).is_some_and(|c| matches!(c, '%' | '％') || !end.is_alphanumeric() && !c.is_alphanumeric()) {
            at += 1;
        }
    }
    let rest = &text[at..];
    if rest.iter().any(|c| c.is_alphanumeric()) { rest.iter().collect() } else { String::new() }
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

/// Where [text] from [from] on has said as much as [shown]: a number is as much as a number however written, a word of
/// letters at most its letters, and shown one a third of them, too little passed over rather than too much.
fn after_as_much(text: &[char], from: usize, shown: &[char]) -> usize {
    let has_digits = |t: &[char]| t.iter().any(char::is_ascii_digit);
    let (in_text, in_shown) = (has_digits(&text[from..]), has_digits(shown));
    let (mut much, mut i) = (0, 0);
    while i < shown.len() {
        let end = token_end(shown, i, in_text);
        much += if is_letter(shown[i]) { (end - i).div_ceil(3) } else { usize::from(shown[i].is_alphanumeric()) };
        i = end;
    }
    let mut at = from;
    while much > 0 && at < text.len() {
        let end = token_end(text, at, in_shown);
        much -= if is_letter(text[at]) { much.min(end - at) } else { usize::from(text[at].is_alphanumeric()) };
        at = end;
    }
    at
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
