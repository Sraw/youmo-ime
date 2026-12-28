// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a clipboard entry holds, for the panel's 号码 链接 地址: told by rules from its text each time, kept nowhere.
//! One missed has to be hunted for under 全部 and one too many is only passed over: where it is unsure it tells.

use std::sync::LazyLock;

use crate::clipboard_chunks::links;

/// The kinds one entry is of: none, or several.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kinds {
    pub number: bool,
    pub link: bool,
    pub address: bool,
}

impl Kinds {
    /// A bit a kind: 1 号码, 2 链接, 4 地址.
    pub fn bits(self) -> u8 {
        u8::from(self.number) | u8::from(self.link) << 1 | u8::from(self.address) << 2
    }
}

/// The filter's row, dp: its height, and how far below it a finger still means it, 44 in all.
pub const ROW_DP: f32 = 36.0;
pub const ROW_REACH_DP: f32 = 8.0;
/// Of one card with a line of text: less room than it under the row, and the row scrolls away with the cards.
const CARD_DP: f32 = 48.0;

/// The filter once a page's entries are told, `offered` the bits of them all: `chosen` (0 全部) while any is still of it.
pub fn kept(chosen: u8, offered: u8) -> u8 {
    chosen & offered
}

/// Whether an entry of `kinds` shows under `chosen`.
pub fn shown(kinds: u8, chosen: u8) -> bool {
    chosen == 0 || kinds & chosen != 0
}

/// In a panel `height` dp high the row stays while the cards scroll.
pub fn row_stays(height: f32) -> bool {
    height >= ROW_DP + CARD_DP
}

/// As much of an entry as is looked at, 切词's own length.
pub const LOOKED_AT: usize = 5000;

// stands where a link was: neither digit, letter nor 汉字
const LINK: char = '\u{1}';

pub fn kinds(text: &[u16]) -> Kinds {
    let text = &text[..text.len().min(LOOKED_AT)];
    let mut plain: Vec<char> = Vec::with_capacity(text.len());
    let mut at = 0;
    for link in links(text) {
        plain.extend(folded(&text[at..link.start]));
        plain.push(LINK);
        at = link.end;
    }
    plain.extend(folded(&text[at..]));
    let plain = without_names(&plain);
    Kinds { number: has_number(&plain), link: plain.contains(&LINK), address: has_address(&plain) }
}

// ---- links

/// None that ends a file's name as often: md, rs, sh, py.
const DOMAINS: [&str; 40] = [
    "com", "cn", "net", "org", "edu", "gov", "io", "co", "me", "cc", "tv", "app", "dev", "top", "xyz", "info", "vip",
    "site", "club", "shop", "online", "store", "tech", "link", "fun", "pro", "ltd", "cloud", "live", "ai", "im", "uk",
    "jp", "kr", "de", "fr", "ru", "eu", "hk", "tw",
];

/// Of what 切词 takes for no link: example.com/a and any://thing, each made a LINK too.
fn without_names(text: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let run = |from: usize, of: fn(&char) -> bool| from + text[from..].iter().take_while(|c| of(c)).count();
        let end = run(at, |c| c.is_ascii_alphanumeric() || ".-".contains(*c));
        if end == at {
            out.push(text[at]);
            at += 1;
            continue;
        }
        let name: String = text[at..end].iter().collect::<String>().to_ascii_lowercase();
        let known = name.trim_matches(['.', '-']).rsplit_once('.').is_some_and(|(_, last)| DOMAINS.contains(&last));
        let scheme = starts(text, end, "://") && text.get(end + 3).is_some_and(|c| !c.is_whitespace());
        if known || scheme {
            out.push(LINK);
            at = if scheme || text.get(end).is_some_and(|c| "/:?".contains(*c)) {
                run(end, |c| c.is_ascii_graphic())
            } else {
                end
            };
        } else {
            out.extend(&text[at..end]);
            at = end;
        }
    }
    out
}

/// The characters some words begin with, a bit each: most of a text begins none, and every word tried at each of its
/// characters is many times as slow.
struct Firsts(Vec<u64>);

impl Firsts {
    fn of(chars: impl Iterator<Item = char>) -> Self {
        let mut bits = vec![0; 1024];
        for c in chars {
            bits[c as usize >> 6 & 1023] |= 1 << (c as u32 & 63);
        }
        Self(bits)
    }

    fn has(&self, c: char) -> bool {
        self.0[c as usize >> 6 & 1023] >> (c as u32 & 63) & 1 == 1
    }
}

const TRADITIONAL: &str = "號号樓楼棟栋層层區区縣县鎮镇鄉乡單单廈厦廣广場场園园門门莊庄電电話话機机學学醫医臺台灣湾國国幾几熱热線线館馆寫写貨货點点網网鐵铁馬马這这條条個个";

/// Full-width letters, digits and marks as ASCII; the traditional characters the rules look for as simplified.
fn folded(text: &[u16]) -> impl Iterator<Item = char> {
    static FOLDED: LazyLock<Firsts> = LazyLock::new(|| Firsts::of(TRADITIONAL.chars().step_by(2)));
    char::decode_utf16(text.iter().copied()).map(|c| {
        let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
        match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            '\u{3000}' | '\u{A0}' | '\t' | LINK => ' ',
            '–' | '—' | '‐' | '‑' => '-',
            '\u{4E00}'..='\u{9FFF}' if FOLDED.has(c) => {
                let mut pairs = TRADITIONAL.chars();
                while let (Some(from), Some(to)) = (pairs.next(), pairs.next()) {
                    if from == c {
                        return to;
                    }
                }
                c
            }
            _ => c,
        }
    })
}

fn is_han(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' | '〇')
}

fn starts(text: &[char], at: usize, with: &str) -> bool {
    let mut i = at;
    with.chars().all(|c| {
        i += 1;
        text.get(i - 1) == Some(&c)
    })
}

fn ends(text: &[char], with: &str) -> bool {
    let mut left = text.iter().rev();
    with.chars().rev().all(|c| left.next() == Some(&c))
}

fn starts_any(text: &[char], at: usize, with: &[&str]) -> bool {
    with.iter().any(|w| starts(text, at, w))
}

fn ends_any(text: &[char], with: &[&str]) -> bool {
    with.iter().any(|w| ends(text, w))
}

// ---- numbers

/// 110 and 1234 are numbers only after these.
const PHONE_WORDS: [&str; 9] = ["电话", "热线", "客服", "拨", "打", "致电", "tel", "phone", "call"];
/// What makes digits an amount.
const UNITS: [&str; 10] = ["元", "块", "万", "亿", "%", "度", "美元", "日元", "港元", "欧元"];

/// What a file's name ends with: the digits in it are no number to call or look up.
const FILES: [&str; 37] = [
    "jpg", "jpeg", "png", "gif", "webp", "heic", "bmp", "svg", "dng", "mp4", "mov", "mkv", "avi", "webm", "mp3", "m4a",
    "wav", "flac", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "csv", "json", "zip", "rar", "7z", "gz",
    "tar", "apk", "ipa", "hap", "html",
];
/// After these letters and digits however mixed are a number.
const NUMBER_WORDS: [&str; 13] =
    ["单号", "订单", "运单", "快递", "编号", "号码", "序列号", "信用代码", "发票代码", "税号", "sn", "s/n", "order"];
/// What says that the digits after a # are a colour's.
const COLOUR_WORDS: [&str; 4] = ["色", "背景", "底", "渐变"];

/// Five digits or more, however parted and with letters or none, that are no date, time or amount, nor a colour, a key or
/// a file's name.
fn has_number(text: &[char]) -> bool {
    let mut at = 0;
    // digits so far, and where the word before ended and whether it was of digits alone
    let mut count = 0;
    let mut last = (0, false);
    // as far as a chain of words was looked at: each once, or a long one takes the square of its length
    let mut looked = 0;
    while at < text.len() {
        if !text[at].is_ascii_alphanumeric() {
            at += 1;
            continue;
        }
        let from = at;
        let labelled = after_number_word(text, from);
        let mut machine = colour(text, from);
        if machine.is_none() && from >= looked && !labelled {
            let chain = chain_end(text, from);
            looked = chain;
            machine = file_name(text, chain);
            if machine.is_none() {
                match key(&text[from..chain]) {
                    Key::Holding => return true,
                    Key::Whole => machine = Some(chain),
                    Key::No => {}
                }
            }
        }
        if let Some(end) = machine {
            (at, last, count) = (end, (end, false), 0);
            continue;
        }
        at += text[at..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
        let word = &text[from..at];
        let digits = if labelled { word.iter().filter(|c| c.is_ascii_digit()).count() } else { digits_of(word) };
        let alone = text[from..at].iter().all(char::is_ascii_digit);
        let gap = &text[last.0..from];
        let joined = (1..=3).contains(&gap.len()) && gap.iter().all(|c| " -.()".contains(*c));
        if digits == 0 || !joined || !(alone && last.1 || gap == ['-']) {
            count = 0;
        }
        last = (at, alone);
        if let Some(end) = plainly_none(text, from, at) {
            (at, last, count) = (end, (end, true), 0);
            continue;
        }
        count += digits;
        if count >= 5 || (count >= 3 && after_phone_word(text, from)) {
            return true;
        }
    }
    false
}

/// How often letters and digits take turns in `word`.
fn turns(word: &[char]) -> usize {
    let turn = |w: &[char]| w[0].is_ascii_alphanumeric() && w[1].is_ascii_alphanumeric();
    word.windows(2).filter(|w| turn(w) && w[0].is_ascii_digit() != w[1].is_ascii_digit()).count()
}

/// The digits of a word that count: all of 1234 and SF1234, of any other with letters in it a run of five (RA123456789CN),
/// not 1920x1080's nor a long one's of both cases.
fn digits_of(word: &[char]) -> usize {
    if turns(word) <= 1 {
        return word.iter().filter(|c| c.is_ascii_digit()).count();
    }
    let has = |of: fn(&char) -> bool| word.iter().any(of);
    let longest = word.split(|c| !c.is_ascii_digit()).map(<[char]>::len).max().unwrap_or(0);
    let secret = word.len() >= 20 && has(char::is_ascii_lowercase) && has(char::is_ascii_uppercase);
    if longest >= 5 && !secret { longest } else { 0 }
}

/// What stands before `at`, but for what joins it to its name: 单号：, 订单号是, 单号(.
fn said_before(text: &[char], at: usize) -> Vec<char> {
    let before = &text[at.saturating_sub(12)..at];
    let end = before.iter().rposition(|c| !" :#=(\n\r是为".contains(*c)).map_or(0, |i| i + 1);
    before[..end].iter().map(char::to_ascii_lowercase).collect()
}

/// Whether `text` ends with one of `words`, no part of a longer English one: border is no order.
fn ends_word(text: &[char], words: &[&str]) -> bool {
    words.iter().any(|w| {
        let start = text.len().saturating_sub(w.chars().count());
        let inside = w.is_ascii() && start > 0 && text[start - 1].is_ascii_alphanumeric();
        ends(text, w) && !inside
    })
}

fn after_number_word(text: &[char], at: usize) -> bool {
    at > 0 && !text[at - 1].is_ascii_alphanumeric() && ends_word(&said_before(text, at), &NUMBER_WORDS)
}

/// Where the colour ends that begins at `from`: #000000, 0xFF123456. 订单 #123456 is a number.
fn colour(text: &[char], from: usize) -> Option<usize> {
    let word = from + text[from..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
    let hex = |from: usize| text[from..word].iter().all(char::is_ascii_hexdigit);
    if word - from > 2 && text[from] == '0' && matches!(text[from + 1], 'x' | 'X') && hex(from + 2) {
        return Some(word);
    }
    if from == 0 || text[from - 1] != '#' || !matches!(word - from, 3 | 6 | 8) || !hex(from) {
        return None;
    }
    let before = said_before(text, from);
    let coloured = (0..before.len()).any(|i| starts_any(&before, i, &COLOUR_WORDS));
    let named = text[from..word].iter().all(char::is_ascii_digit)
        && !coloured
        && (before.last().is_some_and(|c| is_han(*c))
            || ends_word(&before, &["order", "ticket", "issue", "no", "no.", "qq"]));
    let one = text[from..word].iter().all(|c| *c == text[from]);
    (one || !named).then_some(word)
}

/// The end of the words joined by what joins a key's.
fn chain_end(text: &[char], from: usize) -> usize {
    from + text[from..].iter().take_while(|c| c.is_ascii_alphanumeric() || "_+/=-".contains(**c)).count()
}

enum Key {
    No,
    Whole,
    /// With a number joined to it: a1b2c3d4/13800000001.
    Holding,
}

/// Whether a chain is a key or hash: letters and digits all mixed up, where a number that has letters has them before,
/// after or in one place within.
fn key(chain: &[char]) -> Key {
    let parts: Vec<&[char]> = chain.split(|c| !c.is_ascii_alphanumeric()).collect();
    let hex = || chain.iter().all(|c| c.is_ascii_hexdigit() || *c == '-');
    if parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12]) && hex() {
        return Key::Whole;
    }
    if turns(chain) < 5 {
        return Key::No;
    }
    // a phone, QQ12345678, RA123456789CN; a company's code; UPS's
    let number = |p: &&[char]| {
        let letters = p.iter().take_while(|c| c.is_ascii_alphabetic()).count();
        let digits = p[letters..].iter().take_while(|c| c.is_ascii_digit()).count();
        let rest = &p[letters + digits..];
        let few = letters <= 3 && digits >= 8 && rest.len() <= 3 && rest.iter().all(char::is_ascii_alphabetic);
        let capital = p.len() == 18 && !p.iter().any(char::is_ascii_lowercase);
        few || (capital && (p.starts_with(&['1', 'Z']) || (letters == 0 && digits >= 8)))
    };
    if parts.iter().any(number) { Key::Holding } else { Key::Whole }
}

/// Where the file's name ends whose first words end at `chain`: also a second copy's, and one with an app's name in it.
fn file_name(text: &[char], chain: usize) -> Option<usize> {
    let run = |from: usize, of: fn(&char) -> bool| from + text[from..].iter().take_while(|c| of(c)).count();
    let mut at = chain;
    let open = run(at, |c| *c == ' ').min(at + 1);
    if text.get(open) == Some(&'(') {
        let close = run(open + 1, char::is_ascii_digit);
        if close > open + 1 && text.get(close) == Some(&')') {
            at = close + 1;
        }
    }
    for _ in 0..5 {
        if text.get(at) != Some(&'.') {
            return None;
        }
        let end = run(at + 1, char::is_ascii_alphanumeric);
        let last: String = text[at + 1..end].iter().take(6).map(char::to_ascii_lowercase).collect();
        if FILES.contains(&last.as_str()) && text.get(end) != Some(&'.') {
            return Some(end);
        }
        at = end;
    }
    None
}

/// Where the date, time or amount ends that the word `from..to` begins or is.
fn plainly_none(text: &[char], from: usize, to: usize) -> Option<usize> {
    // the number at `at`, no longer than a date's or an amount's
    let number = |at: usize| {
        let n = text.get(at..)?.iter().take(12).take_while(|c| c.is_ascii_digit()).count();
        (n > 0).then(|| (at + n, text[at..at + n].iter().fold(0u64, |v, c| v * 10 + u64::from(*c as u8 - b'0'))))
    };
    let (end, value) = number(from).filter(|n| n.0 == to)?;
    let is = |at: usize, marks: &str| text.get(at).is_some_and(|c| marks.contains(*c));
    let near = |at: usize| at.checked_sub(1).is_some_and(|i| is(i, ":")) || (is(at, ":") && number(at + 1).is_some());
    let (len, year) = (end - from, |y: u64| (1900..2100).contains(&y));
    if len <= 2 && (near(from) || near(end)) {
        return Some(end);
    }
    if len == 8 && year(value / 10000) && (1..=12).contains(&(value / 100 % 100)) && (1..=31).contains(&(value % 100)) {
        return Some(end);
    }
    if len == 4
        && year(value)
        && is(end, "-.")
        && let Some((month, m)) = number(end + 1)
        && month - end <= 3
        && (1..=12).contains(&m)
    {
        let day = number(month + 1).filter(|d| is(month, "-.") && d.0 - month <= 3 && d.1 <= 31);
        return Some(day.map_or(month, |d| d.0));
    }
    if is(end, ".")
        && !from.checked_sub(1).is_some_and(|i| is(i, "."))
        && let Some((part, _)) = number(end + 1)
        && !(is(part, ".") && number(part + 1).is_some())
        // 1.13800000001 is a list's first, 010.62345678 a phone
        && (part - end - 1 < 8 || (value == 0 && len == 1))
    {
        return Some(part);
    }
    let next = end + text[end..].iter().take(3).take_while(|c| **c == ' ').count();
    // 13800000001 万先生
    let unit = len < 11 && starts_any(text, next, &UNITS) && !starts(text, next, "元旦");
    (unit || from.checked_sub(1).is_some_and(|i| is(i, "¥$€£￥"))).then_some(end)
}

fn after_phone_word(text: &[char], at: usize) -> bool {
    let before = &text[at.saturating_sub(10)..at];
    let before: Vec<char> = before.iter().map(char::to_ascii_lowercase).collect();
    let end = before.iter().rposition(|c| !" :是".contains(*c)).map_or(0, |i| i + 1);
    ends_any(&before[..end], &PHONE_WORDS)
}

// ---- addresses

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    /// 地址, 送到
    Label,
    /// 北京 with no 市: the first of two words, never the second.
    City,
    /// 西湖区, 小熊路, 彩虹大厦
    Named,
    /// 东门, 对面
    Beside,
}

const LABELS: [&str; 9] = ["地址", "住址", "地点", "位置", "送到", "寄到", "导航到", "所在地", "集合"];
const CITIES: [&str; 35] = [
    "北京",
    "上海",
    "天津",
    "重庆",
    "河北",
    "山西",
    "辽宁",
    "吉林",
    "江苏",
    "浙江",
    "安徽",
    "福建",
    "江西",
    "山东",
    "河南",
    "湖北",
    "湖南",
    "广东",
    "海南",
    "四川",
    "贵州",
    "云南",
    "陕西",
    "甘肃",
    "青海",
    "台湾",
    "台北",
    "广西",
    "西藏",
    "宁夏",
    "新疆",
    "香港",
    "澳门",
    "黑龙江",
    "内蒙古",
];
const PLACES: [&str; 30] = [
    "小区",
    "公寓",
    "新村",
    "公馆",
    "名邸",
    "别墅",
    "大厦",
    "大楼",
    "写字楼",
    "广场",
    "中心",
    "酒店",
    "饭店",
    "宾馆",
    "商场",
    "商城",
    "市场",
    "医院",
    "大学",
    "中学",
    "小学",
    "学院",
    "学校",
    "社区",
    "农场",
    "山庄",
    "车站",
    "地铁站",
    "图书馆",
    "高速",
];
/// After two 汉字 or more.
const REGIONS: [&str; 9] = ["自治区", "开发区", "街道", "省", "市", "区", "县", "镇", "乡"];
/// After one or more.
const ROADS: [&str; 10] = ["大道", "胡同", "弄堂", "路", "街", "巷", "道", "园", "苑", "村"];
const BESIDE: [&str; 21] = [
    "东门",
    "南门",
    "西门",
    "北门",
    "正门",
    "后门",
    "侧门",
    "大门",
    "门口",
    "对面",
    "旁边",
    "隔壁",
    "村口",
    "村委会",
    "居委会",
    "驿站",
    "停车场",
    "路口",
    "交叉口",
    "交汇",
    "出口",
];
/// Everyday words that end as a region or a road does.
const NO_NAMES: [&str; 40] = [
    "超市", "城市", "全市", "上市", "股市", "夜市", "都市", "门市", "地区", "山区", "景区", "校区", "市区", "误区",
    "节省", "全省", "家乡", "老乡", "知道", "味道", "频道", "通道", "难道", "报道", "轨道", "渠道", "网路", "线路",
    "思路", "套路", "半路", "走路", "上路", "修路", "让路", "带路", "电路", "逛街", "上街", "条街",
];
/// 路上, 市场, 区别: the word goes on.
const GOES_ON: [&str; 16] =
    ["上", "由", "人", "过", "线", "况", "程", "场", "民", "长", "值", "别", "分", "域", "理", "具"];
/// 3号 is a day before these.
const DAY_AFTER: [&str; 10] = ["上午", "下午", "中午", "早", "晚", "凌晨", "之前", "以前", "见", "线"];
const NUMERALS: &str = "零〇一二三四五六七八九十百两";

/// The word at `at`, and where it ends.
fn word(text: &[char], at: usize) -> Option<(Word, usize)> {
    static FIRST: LazyLock<Firsts> = LazyLock::new(|| {
        let words: [&[&str]; 6] = [&LABELS, &CITIES, &PLACES, &REGIONS, &ROADS, &BESIDE];
        Firsts::of(words.into_iter().flatten().filter_map(|w| w.chars().next()))
    });
    if !FIRST.has(text[at]) {
        return None;
    }
    let of = |words: &[&str]| words.iter().find(|w| starts(text, at, w)).map(|w| at + w.chars().count());
    if let Some(to) = of(&LABELS) {
        return Some((Word::Label, to));
    }
    if let Some(to) = of(&BESIDE) {
        return Some((Word::Beside, to));
    }
    if let Some(to) = of(&CITIES) {
        // 北京市 is one word
        let more = ["自治区", "省", "市"].iter().find(|w| starts(text, to, w)).map_or(0, |w| w.chars().count());
        return Some((Word::City, to + more));
    }
    if let Some(to) = of(&PLACES) {
        return Some((Word::Named, to));
    }
    let name = text[..at].iter().rev().take(2).take_while(|c| is_han(**c)).count();
    let to = of(&REGIONS).filter(|_| name >= 2).or_else(|| of(&ROADS).filter(|_| name >= 1))?;
    (!ends_any(&text[..to], &NO_NAMES) && !starts_any(text, to, &GOES_ON)).then_some((Word::Named, to))
}

/// A region, road or building with a number near it, two of them in a row, one after 地址; or 3楼, 5栋 by itself.
fn has_address(text: &[char]) -> bool {
    let mut last: Option<(Word, usize)> = None;
    let mut at = 0;
    while at < text.len() {
        if is_numeral(text[at]) {
            let to = numeral_end(text, at);
            if is_door(text, at, to) {
                return true;
            }
            at = to;
            continue;
        }
        let Some((word, to)) = word(text, at) else {
            at += 1;
            continue;
        };
        if let Some((before, end)) = last
            && matches!(word, Word::Named | Word::Beside)
            && at - end <= if before == Word::Label { 25 } else { 4 }
            && (before == Word::Label || text[end..at].iter().all(|c| is_name(*c)))
        {
            return true;
        }
        let said = word == Word::Label
            && starts(text, to, ":")
            && text[to + 1..].iter().find(|c| **c != ' ').is_some_and(|c| is_han(*c));
        if said || (word != Word::Beside && has_number_near(text, to)) {
            return true;
        }
        if word != Word::Beside {
            last = Some((word, to));
        }
        at = to;
    }
    false
}

/// Of what may stand between two words in a row: 小熊路与饼干街, but no 上海的小区.
fn is_name(c: char) -> bool {
    (is_han(c) && !"的在是了去到有我你他".contains(c)) || " \n".contains(c)
}

fn is_numeral(c: char) -> bool {
    c.is_ascii_digit() || NUMERALS.contains(c)
}

fn numeral_end(text: &[char], at: usize) -> usize {
    let ascii = text[at].is_ascii_digit();
    at + text[at..].iter().take_while(|c| c.is_ascii_digit() == ascii && is_numeral(**c)).count()
}

/// 3楼, 三栋: words of a building that need no name; 一层意思 is none.
fn is_door(text: &[char], at: usize, to: usize) -> bool {
    let next = to + usize::from(text.get(to) == Some(&' '));
    starts_any(text, next, &["楼", "栋", "幢", "单元", "号楼", "号院"])
        || (text[at].is_ascii_digit() && starts_any(text, next, &["层", "室"]))
}

/// Within a few characters after a word and in its sentence, no date or time.
fn has_number_near(text: &[char], from: usize) -> bool {
    let mut at = from;
    while at < text.len().min(from + 8) && !",。!?;\u{1}".contains(text[at]) {
        let c = text[at];
        if c.is_ascii_uppercase() && text.get(at + 1).is_some_and(|c| "座栋幢区".contains(*c)) {
            return true;
        }
        if !is_numeral(c) {
            at += 1;
            continue;
        }
        let to = numeral_end(text, at);
        let next = to + usize::from(text.get(to) == Some(&' '));
        let unit = text.get(next).copied().unwrap_or(' ');
        let day = text[at - 1] == '月' || (unit == '号' && starts_any(text, next + 1, &DAY_AFTER));
        let counts = if c.is_ascii_digit() {
            !"年月日点时分天岁:%元万亿".contains(unit)
        } else {
            "号弄巷组队社室层期段".contains(unit)
        };
        if counts && !day {
            return true;
        }
        at = to;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_falls_back_to_all_with_the_last_of_its_kind() {
        let told =
            [Kinds { number: true, address: true, ..Kinds::default() }, Kinds { link: true, ..Kinds::default() }];
        let offered = |all: &[Kinds]| all.iter().fold(0, |o, k| o | k.bits());
        assert_eq!(offered(&told), 7);
        assert_eq!(kept(4, offered(&told)), 4);
        // the address deleted, or the other page has none
        assert_eq!(kept(4, offered(&told[1..])), 0);
        assert_eq!(told.map(|k| shown(k.bits(), 4)), [true, false]);
        assert_eq!(told.map(|k| shown(k.bits(), 0)), [true, true]);
    }

    #[test]
    fn the_row_scrolls_away_where_it_leaves_no_card() {
        assert!(row_stays(200.0) && !row_stays(80.0));
    }
}
