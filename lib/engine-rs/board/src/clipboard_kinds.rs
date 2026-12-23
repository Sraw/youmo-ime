// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a clipboard entry holds, for the panel's 号码 链接 地址: told by rules from its text each time, kept nowhere. An
//! address missed is still under 全部, so where it is unsure it says none.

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
    let links = links(text);
    let mut plain: Vec<char> = Vec::with_capacity(text.len());
    let mut at = 0;
    for link in &links {
        plain.extend(folded(&text[at..link.start]));
        plain.push(LINK);
        at = link.end;
    }
    plain.extend(folded(&text[at..]));
    Kinds { number: has_number(&plain), link: !links.is_empty(), address: has_address(&plain) }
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
            '\u{3000}' | '\u{A0}' | '\t' => ' ',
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

/// Digits, and what stands between them and the group before.
struct Group {
    from: usize,
    to: usize,
    spaced: bool,
    dotted: bool,
}

const PHONE_WORDS: [&str; 17] = [
    "电话", "手机", "座机", "客服", "热线", "拨打", "致电", "总机", "前台", "传真", "拨", "请打", "tel", "phone",
    "mobile", "call", "咨询",
];
const NOT_PHONE_WORDS: [&str; 19] = [
    "单号",
    "编号",
    "卡号",
    "流水号",
    "qq",
    "群",
    "群号",
    "验证码",
    "尾号",
    "id",
    "代码",
    "编码",
    "工号",
    "订单",
    "营收",
    "会议号",
    "人民币",
    "金额",
    "合计",
];
const COUNTED: &str = "元块人个件次张条日美万亿%度分";

fn has_number(text: &[char]) -> bool {
    let mut at = 0;
    while at < text.len() {
        if !text[at].is_ascii_alphanumeric() {
            at += 1;
            continue;
        }
        let groups = groups(text, &mut at);
        if !groups.is_empty() && any_phone(text, &groups) {
            return true;
        }
    }
    false
}

/// From the word at `at`: the groups of digits joined by single marks, `at` moved past them; none of a word with letters.
fn groups(text: &[char], at: &mut usize) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    loop {
        let from = *at;
        while text.get(*at).is_some_and(char::is_ascii_alphanumeric) {
            *at += 1;
        }
        if !text[from..*at].iter().all(char::is_ascii_digit) {
            return out;
        }
        let between = out.last().map_or(&[][..], |g| &text[g.to..from]);
        let spaced = between.iter().any(|c| " ()".contains(*c));
        out.push(Group { from, to: *at, spaced, dotted: between.contains(&'.') });
        let mut next = *at;
        while next < text.len() && next - *at < 3 && " -.()".contains(text[next]) {
            next += 1;
        }
        if next == *at || !text.get(next).is_some_and(char::is_ascii_digit) {
            return out;
        }
        *at = next;
    }
}

fn any_phone(text: &[char], groups: &[Group]) -> bool {
    let before = &text[..groups[0].from];
    let abroad = ends(before, "+") || ends(before, "+(");
    let near = trimmed_end(before);
    let near = near.strip_suffix(&['是']).or(near.strip_suffix(&['为'])).map_or(near, trimmed_end);
    let last = near[near.len().saturating_sub(12)..].iter().map(char::to_ascii_lowercase).collect::<Vec<_>>();
    if near.last().is_some_and(|c| "¥$€£￥#_".contains(*c)) || (!abroad && ends_any(&last, &NOT_PHONE_WORDS)) {
        return false;
    }
    if abroad && is_abroad(text, groups) {
        return true;
    }
    (0..groups.len()).filter(|&i| i == 0 || groups[i].spaced).any(|i| {
        (i + 1..=groups.len())
            .filter(|&j| j == groups.len() || groups[j].spaced)
            .take(5)
            // no number is as long, a table's column of them is
            .take_while(|&j| groups[j - 1].to - groups[i].from <= 24)
            .any(|j| is_phone(text, &groups[i..j], i == 0 && j == groups.len()))
            || (i == 0 && is_spelled_out(text, groups))
    })
}

fn trimmed_end(text: &[char]) -> &[char] {
    let end = text.iter().rposition(|c| !" :+(".contains(*c)).map_or(0, |i| i + 1);
    &text[..end]
}

fn digits(text: &[char], groups: &[Group]) -> String {
    groups.iter().flat_map(|g| &text[g.from..g.to]).collect()
}

/// After a +: a country's code and 8 to 15 digits in all.
fn is_abroad(text: &[char], groups: &[Group]) -> bool {
    let mut count = 0;
    for (i, g) in groups.iter().enumerate() {
        count += g.to - g.from;
        let ends = groups.get(i + 1).is_none_or(|next| next.spaced);
        if ends && (8..=15).contains(&count) {
            return text[groups[0].from] != '0' && !counted(text, g.to);
        }
    }
    false
}

/// 1 3 8 0 0 …: a mobile's 11 digits however they are parted, nothing else beside them.
fn is_spelled_out(text: &[char], groups: &[Group]) -> bool {
    (4..=11).contains(&groups.len()) && !groups.iter().any(|g| g.dotted) && is_mobile(&digits(text, groups))
}

fn is_mobile(digits: &str) -> bool {
    let d = digits.as_bytes();
    d.len() == 11 && d[0] == b'1' && (b'3'..=b'9').contains(&d[1])
}

fn is_phone(text: &[char], mut groups: &[Group], alone: bool) -> bool {
    let end = groups[groups.len() - 1].to;
    // 95 numbers' 5, an area's with an extension 17
    if !(5..=17).contains(&groups.iter().map(|g| g.to - g.from).sum::<usize>()) {
        return false;
    }
    let mut first = digits(text, &groups[..1]);
    if groups.len() > 1 && (first == "86" || first == "0086") {
        groups = &groups[1..];
        first = digits(text, &groups[..1]);
    }
    let shape: Vec<usize> = groups.iter().map(|g| g.to - g.from).collect();
    let all = digits(text, groups);
    let local = all.strip_prefix("0086").or(all.strip_prefix("86")).filter(|d| d.len() == 11);
    if is_money(text, end) {
        return false;
    }
    match shape[..] {
        [11] | [3, 4, 4] if is_mobile(&all) => return true,
        [3, 8] | [5, 6] | [7, 4] | [3, 3, 5] if is_mobile(&all) && !groups.iter().any(|g| g.dotted) => return true,
        [13 | 15] => return local.is_some_and(is_mobile),
        _ => {}
    }
    if groups.iter().any(|g| g.dotted) || counted(text, end) {
        return false;
    }
    if (all.starts_with("400") || all.starts_with("800")) && all.len() == 10 {
        // 700 800 900 1000 is a list
        return shape.len() == 1 || (alone && matches!(shape[..], [3, 7] | [3, 3, 4] | [3, 4, 3]));
    }
    if is_landline(&first, &all, &shape) {
        // 12 in one are an invoice's code as often
        return shape[..] != [12] || has_phone_word(text, groups[0].from);
    }
    let short = match shape[..] {
        [5 | 6] => all.starts_with("95"),
        [7] | [3, 4] => true,
        [8] | [4, 4] => !is_date(&all),
        _ => false,
    };
    short && alone && has_phone_word(text, groups[0].from)
}

/// An area's code of 3 or 4 digits, a number of 7 or 8, an extension or none.
fn is_landline(first: &str, all: &str, shape: &[usize]) -> bool {
    let d = all.as_bytes();
    let area = if d.len() < 10 || d[0] != b'0' || d[1] == b'0' {
        return false;
    } else if d[1] <= b'2' {
        3
    } else {
        4
    };
    if shape.len() == 1 {
        return d.len() == 11 || (d.len() == 12 && area == 4);
    }
    first.len() == area && matches!(shape[1..], [7 | 8] | [7 | 8, 1..=5] | [3 | 4, 4] | [3 | 4, 4, 1..=5])
}

fn is_date(d: &str) -> bool {
    let part = |r: std::ops::Range<usize>| d[r].parse::<u32>().unwrap_or(0);
    (1900..2100).contains(&part(0..4)) && (1..=12).contains(&part(4..6)) && (1..=31).contains(&part(6..8))
}

fn counted(text: &[char], at: usize) -> bool {
    let next = at + text[at..].iter().take_while(|c| **c == ' ').count();
    text.get(next).is_some_and(|c| COUNTED.contains(*c)) && !starts(text, next, "人工")
}

/// A mobile's digits may be an amount too: 元, but no 元旦.
fn is_money(text: &[char], at: usize) -> bool {
    let next = at + text[at..].iter().take_while(|c| **c == ' ').count();
    starts_any(text, next, &["元", "美元", "万元", "亿元", "块钱"]) && !starts_any(text, next, &["元旦", "元宵"])
}

/// 电话, 客服 … within a few characters before, no sentence ended between; another number may stand there (95019 或 95020).
fn has_phone_word(text: &[char], at: usize) -> bool {
    let from = at.saturating_sub(18);
    let before: Vec<char> = text[from..at].iter().map(char::to_ascii_lowercase).collect();
    let cut = before.iter().rposition(|c| "。;!?".contains(*c)).map_or(0, |i| i + 1);
    let before = &before[cut..];
    (0..=before.len()).rev().any(|end| {
        let gap = &before[end..];
        let far = gap.iter().filter(|c| !c.is_ascii_digit() && !" :-(\n".contains(**c)).count();
        far <= 3 && ends_any(&before[..end], &PHONE_WORDS)
    })
}

// ---- addresses

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clue {
    /// 省 市 区 县 镇 乡 街道
    Region,
    /// 路 街 大道 巷 胡同
    Road,
    /// A named 小区, 大厦, 医院 …
    Place,
    Village,
    Door(Door),
    /// 地址: 送到
    Label,
    /// 东门 路口 对面: beside a named place.
    Beside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Door {
    /// 18号
    Number,
    /// 3弄 3号院
    Lane,
    /// 3栋 A座 2单元 3号楼
    Building,
    /// 5楼 3层
    Floor,
    /// 501室, 3-2-501
    Room,
    /// 501, 12-3: only right after a building
    Bare,
    /// 村's 3组
    Group,
}

#[derive(Clone, Copy, Debug)]
struct Found {
    clue: Clue,
    from: usize,
    to: usize,
}

const REGIONS: [&str; 10] = ["自治区", "开发区", "街道", "省", "市", "区", "县", "镇", "乡", "旗"];
const NOT_REGIONS: [&str; 36] = [
    "全市", "超市", "城市", "本市", "夜市", "股市", "上市", "门市", "都市", "集市", "菜市", "楼市", "入市", "地区",
    "小区", "社区", "景区", "园区", "市区", "山区", "城区", "校区", "郊区", "专区", "分区", "时区", "战区", "全区",
    "全县", "全省", "省区", "城镇", "下乡", "故乡", "护区", "的省",
];
const SHORT_REGIONS: [&str; 34] = [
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
];

const ROADS: [&str; 7] = ["大道", "胡同", "弄堂", "路", "街", "巷", "道"];
const NOT_ROADS: [&str; 41] = [
    "网路", "线路", "思路", "套路", "半路", "走路", "速路", "让路", "销路", "修路", "堵路", "条路", "段路", "绕路",
    "迷路", "退路", "赶路", "逛街", "上街", "条街", "扫街", "知道", "味道", "频道", "通道", "轨道", "报道", "管道",
    "隧道", "赛道", "渠道", "地道", "难道", "行道", "车道", "跑道", "一道", "几道", "国道", "省道", "街巷",
];
/// Many a road's name ends so (交通路, 民生路, 沪南公路): one with its number behind it, or where the entry says 地址.
const SELDOM_ROADS: [&str; 18] = [
    "马路", "公路", "铁路", "电路", "道路", "大路", "小路", "字路", "回路", "门路", "通路", "末路", "生路", "气路",
    "油路", "行街", "小街", "小巷",
];
/// 明天上路 18 号: a day of the month too, so none behind these is a house's.
const ON_THE_ROAD: [&str; 7] = ["上路", "过路", "问路", "领路", "出路", "带路", "顺路"];

/// Named by the two 汉字 or more before them.
const PLACES: [&str; 60] = [
    "购物中心",
    "写字楼",
    "科技园",
    "软件园",
    "产业园",
    "创意园",
    "工业园",
    "物流园",
    "工业区",
    "图书馆",
    "体育馆",
    "电影院",
    "菜市场",
    "火车站",
    "停车场",
    "小区",
    "花园",
    "公寓",
    "家园",
    "嘉园",
    "佳园",
    "佳苑",
    "新村",
    "庄园",
    "公馆",
    "名邸",
    "别墅",
    "大厦",
    "大楼",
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
    "公园",
    "农场",
    "名苑",
    "雅苑",
    "豪庭",
    "华府",
    "山庄",
    "新城",
    "大院",
    "园区",
    "车站",
    "苑",
    "府",
    "城",
    "坊",
    "湾",
];
// one 汉字, in many words: a place only with a door right after
const ONE_CHAR_PLACES: &str = "苑府城坊湾里郡阁轩邸居园庭庄寨";
const NOT_PLACES: [&str; 21] = [
    "这家", "那家", "哪家", "这个", "那个", "哪个", "整个", "一个", "每个", "各个", "我们", "你们", "他们", "咱们",
    "全国", "附近", "所有", "本地", "城市", "其他", "什么",
];
/// Ends no name: 我住 5栋, 送到 5栋.
const NO_NAME_END: &str = "在住是到的了去和你我他她们来从有或跟与给说往叫送这那哪第共及至";

/// A bare number right after these is a room's.
const WITH_ROOMS: [&str; 13] =
    ["写字楼", "公寓", "大厦", "大楼", "酒店", "宾馆", "小区", "花园", "家园", "苑", "中心", "公馆", "塔"];

/// 5楼人太多了 speaks of the floor.
const NOT_AFTER_FLOOR: [&str; 12] = ["人", "太", "很", "好", "都", "没", "不", "有", "是", "的", "风景", "排队"];

/// Of a hospital or a hotel, between its name and the floor.
const PARTS: [&str; 7] = ["住院部", "门诊楼", "门诊部", "主楼", "附楼", "写字楼", "教学楼"];

const VILLAGES: [&str; 3] = ["村", "寨", "屯"];
const NOT_VILLAGES: [&str; 6] = ["农村", "全村", "乡村", "新村", "山村", "本村"];

const LABELS: [&str; 14] = [
    "地址",
    "住址",
    "地点",
    "位置",
    "送到",
    "寄到",
    "导航到",
    "所在地",
    "送货",
    "收货",
    "集合",
    "看房",
    "定位",
    "地区",
];
const BESIDE: [&str; 17] = [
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
    "驿站",
    "居委会",
    "停车场",
];
const CROSSING: [&str; 5] = ["路口", "交叉", "交汇", "交界", "街口"];

/// 12号 is the 12th before these.
const DATE_AFTER: [&str; 34] = [
    "上午", "下午", "中午", "早", "晚", "凌晨", "起", "前", "后", "止", "截", "开", "线", "选手", "停", "举", "出发",
    "去", "来", "到", "发", "公告", "方案", "调研", "同事", "电池", "赶集", "同学", "决赛", "有", "是", "要", "会",
    "就",
];

const DOOR_FIRST: &str = "甲乙丙丁附负底地";
const NUMERALS: &str = "零〇一二三四五六七八九十百两";

fn clues(text: &[char]) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    let mut at = 0;
    while at < text.len() {
        match found(text, at, &out) {
            Some((clue, to)) => {
                out.push(Found { clue, from: at, to });
                at = to;
            }
            None => at += 1,
        }
    }
    out
}

fn found(text: &[char], at: usize, before: &[Found]) -> Option<(Clue, usize)> {
    static WORDS: LazyLock<Firsts> = LazyLock::new(|| {
        let words: [&[&str]; 8] = [&LABELS, &BESIDE, &CROSSING, &ROADS, &VILLAGES, &PLACES, &REGIONS, &SHORT_REGIONS];
        Firsts::of(words.into_iter().flatten().filter_map(|w| w.chars().next()))
    });
    static DOORS: LazyLock<Firsts> = LazyLock::new(|| Firsts::of(NUMERALS.chars().chain(DOOR_FIRST.chars())));
    let c = text[at];
    if c.is_ascii_alphanumeric() || DOORS.has(c) {
        if let Some((door, to)) = door(text, at) {
            return Some((Clue::Door(door), to));
        }
    }
    if !is_han(c) || !WORDS.has(c) {
        return None;
    }
    let of = |words: &[&str]| words.iter().find(|w| starts(text, at, w)).map(|w| at + w.chars().count());
    if let Some(to) = of(&LABELS)
        && (starts_any(text, at, &["送到", "寄到", "导航到"]) || text.get(to).is_none_or(|c| ": \n在是就".contains(*c)))
    {
        return Some((Clue::Label, to));
    }
    if let Some(to) = of(&BESIDE).or_else(|| of(&CROSSING)) {
        return Some((Clue::Beside, to));
    }
    let name = han_before(text, at);
    if name >= 1
        && let Some(to) = of(&ROADS)
        && !ends_any(&text[..to], &NOT_ROADS)
        && !is_seldom_road(text, to, before)
        && !starts_any(text, to, &["由", "人", "灯", "况", "程", "线", "上", "过", "舞", "头", "具", "理", "德", "歉"])
    {
        // 一路平安 is no road, 泡泡一路 is
        let counted_road = text[at - 1..at].iter().all(|c| NUMERALS.contains(*c)) && name < 2;
        if !(counted_road || ends(&text[..to], "街") && text.get(to) == Some(&'道')) {
            return Some((Clue::Road, section(text, to)));
        }
    }
    if name >= 1
        && let Some(to) = of(&VILLAGES)
        && !ends_any(&text[..to], &NOT_VILLAGES)
        && !starts_any(text, to, &["里", "民", "干", "庄", "子"])
    {
        return Some((Clue::Village, to));
    }
    if name >= 2
        && let Some(to) = of(&PLACES)
        && !ends_any(&text[..at], &NOT_PLACES)
        && !NO_NAME_END.contains(text[at - 1])
        && !starts_any(text, to, &["部", "价", "化", "舞", "市"])
    {
        return Some((Clue::Place, part(text, to)));
    }
    if name >= 2
        && let Some(to) = of(&REGIONS)
        && !ends_any(&text[..to], &NOT_REGIONS)
        && !starts_any(text, to, &["场", "民", "长", "值", "级"])
    {
        return Some((Clue::Region, to));
    }
    of(&SHORT_REGIONS).map(|to| (Clue::Region, to))
}

/// Of the word that ends at `to`, by what is behind it and the clues before.
fn is_seldom_road(text: &[char], to: usize, before: &[Found]) -> bool {
    let of = |words: &[&str]| words.iter().any(|w| ends(&text[..to], w));
    let (seldom, on) = (of(&SELDOM_ROADS), of(&ON_THE_ROAD) && !ends_any(&text[..to], &["海上路", "抚顺路"]));
    if !seldom && !on {
        return false;
    }
    // 这条马路, and the word alone
    let start = to - 2;
    if start == 0 || !is_han(text[start - 1]) || "条段个的这那在".contains(text[start - 1]) {
        return true;
    }
    // 地址 or a 区 before says a road comes
    let said = before.iter().rev().take(4).any(|f| match f.clue {
        Clue::Label => start - f.to.min(start) <= 25,
        Clue::Region => f.to <= start && start - f.to <= 2 && text[f.to..start].iter().all(|c| is_han(*c)),
        _ => false,
    });
    if said {
        return false;
    }
    let from = to + text[to..].iter().take_while(|c| **c == ' ').count();
    let house = match door(text, from) {
        Some((Door::Number | Door::Lane, _)) => {
            let n = text[from..].iter().skip_while(|c| !c.is_ascii_digit()).map_while(|c| c.to_digit(10));
            seldom || n.take(4).fold(0, |n, d| n * 10 + d) > 31
        }
        _ => false,
    };
    !house
}

/// 汉字 right before, no more than three counted.
fn han_before(text: &[char], at: usize) -> usize {
    text[..at].iter().rev().take(3).take_while(|c| is_han(**c)).count()
}

/// A road's 四段 or 中段 with it.
fn section(text: &[char], at: usize) -> usize {
    match text.get(at..at + 2) {
        Some([c, '段']) if NUMERALS.contains(*c) || c.is_ascii_digit() || "东西南北中".contains(*c) => at + 2,
        _ => at,
    }
}

/// A place's 东区, B区, 二期, 南塔 with it.
fn part(text: &[char], mut at: usize) -> usize {
    while let Some([c, '区' | '期' | '塔' | '馆']) = text.get(at..at + 2)
        && (NUMERALS.contains(*c) || c.is_ascii_alphanumeric() || "东西南北中".contains(*c))
    {
        at += 2;
    }
    at
}

/// The door that begins at `at`, and where it ends.
fn door(text: &[char], at: usize) -> Option<(Door, usize)> {
    text.get(at)?;
    if at > 0 && (text[at - 1].is_ascii_alphanumeric() || (text[at - 1] == '.' && text[at].is_ascii_digit())) {
        return None;
    }
    // tried from the numeral it begins with
    if at > 0 && NUMERALS.contains(text[at - 1]) && NUMERALS.contains(text[at]) {
        return None;
    }
    if starts(text, at, "地下") || starts(text, at, "底楼") || starts(text, at, "底层") {
        return Some((Door::Floor, at + 2));
    }
    let mut to = at;
    if starts_any(text, at, &["No.", "NO.", "no."]) {
        to = at + 3;
        while text.get(to) == Some(&' ') {
            to += 1;
        }
        let digits = text[to..].iter().take_while(|c| c.is_ascii_digit()).count();
        return (digits > 0).then_some((Door::Number, to + digits));
    }
    if "甲乙丙丁附负".contains(text[to]) {
        to += 1;
        // 甲 48号
        if text.get(to) == Some(&' ') && text.get(to + 1).is_some_and(char::is_ascii_digit) {
            to += 1;
        }
    }
    let from = to;
    let numeral = text.get(to).is_some_and(|c| NUMERALS.contains(*c));
    let mut dashes = 0;
    let mut last = to;
    // no door's is as long, and to scan a long run again from each of its characters takes its square
    while let Some(&c) = text.get(to)
        && to - from <= 11
    {
        if (numeral && NUMERALS.contains(c)) || (!numeral && c.is_ascii_alphanumeric()) {
            to += 1;
        } else if !numeral
            && to > last
            && "-~～".contains(c)
            && text.get(to + 1).is_some_and(char::is_ascii_alphanumeric)
        {
            dashes += 1;
            to += 1;
            last = to;
        } else {
            break;
        }
    }
    if to == from || to - from > 11 || to - last > 5 {
        return None;
    }
    // a word (Room, Tel) is no door's number; R2-B is
    let letters = text[from..to].iter().filter(|c| c.is_ascii_alphabetic()).count();
    if text[from..to].split(|c| "-~～".contains(*c)).any(|p| p.iter().filter(|c| c.is_ascii_alphabetic()).count() > 1)
    {
        return None;
    }
    let mut unit = to;
    while text.get(unit) == Some(&' ') && unit < to + 2 {
        unit += 1;
    }
    const UNITS: [(&str, Door); 28] = [
        ("号楼", Door::Building),
        ("号院", Door::Lane),
        ("号门", Door::Building),
        ("号馆", Door::Building),
        ("号库", Door::Building),
        ("号厂房", Door::Building),
        ("号别墅", Door::Building),
        ("号宿舍", Door::Building),
        ("号摊位", Door::Room),
        ("号教学楼", Door::Building),
        ("单元", Door::Building),
        ("栋", Door::Building),
        ("幢", Door::Building),
        ("座", Door::Building),
        ("弄", Door::Lane),
        ("巷", Door::Lane),
        ("院", Door::Lane),
        ("楼", Door::Floor),
        ("层", Door::Floor),
        ("室", Door::Room),
        ("铺", Door::Room),
        ("房", Door::Room),
        ("门", Door::Building),
        ("组", Door::Group),
        ("队", Door::Group),
        ("社", Door::Group),
        ("户", Door::Room),
        ("号", Door::Number),
    ];
    if let Some((word, door)) = UNITS.iter().find(|(w, _)| starts(text, unit, w)) {
        let end = unit + word.chars().count();
        if *door == Door::Number
            && starts_any(text, end, &DATE_AFTER)
            && !starts_any(text, end, &["前面", "后面", "对面"])
        {
            return None;
        }
        return Some((*door, end));
    }
    if numeral || !text[from].is_ascii_alphanumeric() {
        return None;
    }
    let digits = to - last - text[last..to].iter().filter(|c| c.is_ascii_alphabetic()).count();
    match dashes {
        2 if (2..=4).contains(&digits) => Some((Door::Room, to)),
        0 if letters <= 1 && (3..=4).contains(&digits) => Some((Door::Bare, to)),
        1 if digits >= 1 => Some((Door::Bare, to)),
        _ => None,
    }
}

fn has_address(text: &[char]) -> bool {
    let clues = clues(text);
    // right after, but for a space or a mark
    let next = |a: &Found, b: &Found| {
        let part = PARTS.iter().find(|p| starts(text, a.to, p)).map_or(0, |p| p.chars().count());
        let between = text.get(a.to + part..b.from).unwrap_or(&text[a.to..b.from]);
        between.len() <= 3 && between.iter().all(|c| " ,、\n()-·".contains(*c))
    };
    // 汉字 only from one to the next: a name, no sentence's mark
    let runs_on = |a: &Found, b: &Found| {
        b.from - a.to <= 10 && text[a.to..b.from].iter().all(|c| is_han(*c) || " \n".contains(*c))
    };
    let after = |f: &Found| text.get(f.to).copied();
    clues.iter().enumerate().any(|(i, a)| {
        let b = clues.get(i + 1);
        let door = b.filter(|b| next(a, b)).and_then(|b| match b.clue {
            Clue::Door(d) => Some((d, b)),
            _ => None,
        });
        let beside = b.is_some_and(|b| b.clue == Clue::Beside && b.from - a.to <= 2);
        match a.clue {
            Clue::Road => {
                matches!(door, Some((Door::Number | Door::Lane | Door::Building | Door::Room, _)))
                    || b.is_some_and(|b| {
                        // 小熊路和饼干街路口
                        b.clue == Clue::Road
                            && b.from - a.to <= 7
                            && text[a.to..b.from].iter().any(|c| "和与、/".contains(*c))
                            && clues.get(i + 2).is_some_and(|c| c.clue == Clue::Beside && c.from - b.to <= 1)
                    })
            }
            Clue::Place => {
                beside
                    || match door {
                        // 咕噜小区8号停水
                        Some((Door::Number, d)) => after(d).is_none_or(|c| !is_han(c)),
                        // 彩虹写字楼1506, no 公园100
                        Some((Door::Bare, d)) => {
                            after(d).is_none_or(|c| !is_han(c))
                                && text[a.to..d.from].iter().all(|c| *c == ' ')
                                && ends_any(&text[..a.to], &WITH_ROOMS)
                        }
                        // 逛了彩虹广场3楼, 5楼人太多了
                        Some((Door::Floor, d)) => {
                            let lead = text[..a.from].iter().rev().take(8).take_while(|c| is_han(**c));
                            !lead.into_iter().any(|c| "了逛".contains(*c)) && !starts_any(text, d.to, &NOT_AFTER_FLOOR)
                        }
                        Some(_) => true,
                        None => false,
                    }
            }
            Clue::Village => {
                beside || matches!(door, Some((Door::Number | Door::Group | Door::Building | Door::Room, _)))
            }
            Clue::Region => {
                // 星河市云岭区彩虹大厦, 泡泡镇饼干村
                let Some(b) = b.filter(|b| runs_on(a, b)) else { return false };
                let ended = |f: &Found| after(f).is_none_or(|c| !is_han(c));
                let place = |f: &Found| matches!(f.clue, Clue::Place | Clue::Village) && ended(f);
                b.clue == Clue::Region && clues.get(i + 2).is_some_and(|c| runs_on(b, c) && place(c))
            }
            Clue::Label => clues[i + 1..].iter().take_while(|b| b.from <= a.to + 25).enumerate().any(|(n, b)| {
                matches!(b.clue, Clue::Road | Clue::Place | Clue::Village)
                    || (n > 0 && b.clue == Clue::Region)
                    || (b.clue == Clue::Beside && starts(text, b.from, "路口") && han_before(text, b.from) >= 2)
            }),
            Clue::Door(Door::Building) => {
                // 万花城市之光5栋302: a name of no known kind, then a building and what is in it
                let end = a.from - text[..a.from].iter().rev().take_while(|c| **c == ' ').count();
                let named = han_before(text, end) >= 3 && !NO_NAME_END.contains(text[end - 1]);
                named && matches!(door, Some((Door::Building | Door::Room | Door::Bare | Door::Floor, _)))
            }
            _ => false,
        }
    }) || has_one_char_place(text, &clues)
}

/// 小熊苑8号楼, 饼干里7号: a character of many words names a place only with a door behind it.
fn has_one_char_place(text: &[char], clues: &[Found]) -> bool {
    clues.iter().any(|d| {
        let Clue::Door(door) = d.clue else { return false };
        let sure = match door {
            Door::Building | Door::Room => true,
            Door::Number => text.get(d.to).is_none_or(|c| !is_han(*c)),
            _ => false,
        };
        let mut end = d.from;
        while end > 1 && text[end - 1] == ' ' {
            end -= 1;
        }
        // its 南区, 3期
        while end > 2 && "区期".contains(text[end - 1]) && !is_region_name(text[end - 2]) {
            end -= 2;
        }
        sure && end > 0 && ONE_CHAR_PLACES.contains(text[end - 1]) && han_before(text, end - 1) >= 2
    })
}

fn is_region_name(c: char) -> bool {
    !(c.is_ascii_alphanumeric() || NUMERALS.contains(c) || "东西南北中".contains(c))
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
