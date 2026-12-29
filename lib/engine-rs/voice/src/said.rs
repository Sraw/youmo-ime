// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Numbers written in Chinese whatever the tagger or the recognizer took them for: fixed phrases
//! (`data/said-phrases.tsv`) and the families below, a lone 一 before its counter (一栋房子), an ordinal to 第十, an
//! approximate number (三四公里), an hour with no minutes (十点半), a length of ten or less (十分钟). Whether any other
//! number goes in digits is the tagger's say, and where a rule is not sure (尾号五六, 图一) it is too.

use crate::jtext::Text;
use crate::marks;
use crate::values;
use std::collections::HashMap;
use std::sync::LazyLock;
use youmo_engine::text::is_ideographic;

/// A phrase a line: phrase, condition, an example where it holds, one where it does not. The condition's parts:
/// `+a|b` what follows starts with one, `!a|b` with none; `<+`, `<!` the same of what comes before; `$` a mark or no
/// more text, `#` a numeral; `?` alone: left to the tagger, listed so it is not added again.
pub const PHRASES: &str = include_str!("../data/said-phrases.tsv");

/// N: a number to ten, its digit 2 二; in [PAIRS] 两. The longest of a kind first.
const FAMILIES: &str = "N对N N打N N拖N N带N N换N N合一 N选一 N缺一 N季度 N年级N班 N年级 N环路 N分之N N中全会 N年N班 \
                        N级建造师 朝N晚N 早N晚N";
const PAIRS: &str = "买N送N 买N赠N N局N胜 N战N胜 N菜N汤 N连胜 N连败 N连冠 N室N厅N卫 N房N厅N卫 N室N厅N厨 N室N厅 N房N厅 \
                     N室N卫 N进N出 N荤N素 N男N女 一式N份";

const DIGITS: &str = "一二三四五六七八九十";
const NUMERALS: &str = "零〇幺一二两三四五六七八九十百千万亿";
const PLACES: &str = "十百千万亿";
const RANGE: &str = "到至-~～—";
// what may stand between a range's ends (上午九点到下午五点), or a date and its hour
const DAY_PARTS: &str = "第二天 上午 下午 晚上 早上 中午 凌晨 半夜 傍晚 明天 明早 次日";
const DATED: &str = "早晨 清晨 夜里 当天 当晚 晚 早 的 周一 周二 周三 周四 周五 周六 周日 星期一 星期二 星期三 星期四 \
                     星期五 星期六 星期日 星期天";
// after 点 a digit of these is not of the hour (六点五个人); of a length it is a decimal (两点五个月)
const COUNTED: &str = "个位名人号几桌辆";
// numbers these stand between are written one way (1到3号楼, 3、4天)
const JOINS: &str = "到至-~～—、和";
// what a recognizer's 2 is 两 before in a phrase of two (2边); it may be 二 or a number before others (2院, 2会议室)
const TWO_OF: &str = "边侧旁者人样手腿眼极端";
// a 1 after these is a label's (步骤1开始, 第1名)
const LABELS: &str = "第图表案骤";
const DAY_HOURS: i32 = 24;
/// The largest number of a length still said (十分钟, but 15分钟).
const LENGTH_SAID: i32 = 10;
// longest first
const UNITS: &str = "分钟 秒钟 刻钟 小时 钟头 星期 礼拜 周年 秒 天 周 年 夜 晚";
const COUNTED_UNITS: &str = "工作日 晚上 上午 下午 早上 小时 钟头 星期 礼拜 周末 学期 季度 世纪 年头 通宵 月 钟";
// what a lone 一 counts, the recognizer's own 1 too (1个, 1句话), but no step's number (步骤1打开)
const ONE_COUNTS: &str = "个次种位名家件张只条份些会样直把口声句步段场部本根棵颗粒面双群堆套间辆朵幅首篇封杯瓶碗盒袋包阵回\
                          趟遍顿批代排栋页例台盘片";
// more of them, and what it makes a word with (一定, 一闪): before any other it may be a list's or a name's (图一)
const ONE_WORDS: &str = "支股团滴票丝缕串束席幕枚扇幢架匹领则掌具尊曲艘户株桶顶端盆锅桌伙重卷壶罐床勺坨炮摞拨瓣窝簇节届轮\
                         项处类所脚招拳拍笔盏座尾字剂册缸屋门针箭棍锤丛炷寸篮餐觉杠道词服跤般边旦定起切共同致向律再概来去\
                         并见闪下上整举转笑流动言语生开辈脸体头心波发刹念扫改眨唱眼方半带想瞬听圈说晚跳提惊味新亮反试走帮\
                         意命干探了朝抖飞死翻讲聊推拉碰查搏拐停应触溜摇玩瞧闻饮换洗压天肚数番身旁世贯事抹愣击有齐地变目侧\
                         通挥要就众气筹颤跃往紧落震晃现怔截睹热空色沉技瞥统袭遇扭抓喜息握收正隅吹吻绝闹响撇振霎吸途闭进出\
                         看问到手而员趁睡懂找遭早夜系对副无如站连模打刀剑枪堂阶桩脉局叠碟宿沓杆茬付担腿退梦网臂墙树注客潭\
                         池瓢石诺搭摸拖瘸挺晒搜冲摆吐按掷骑粟行章集课题期大小人决";
// after 点, 一 and one of these is no decimal (三点一起去, but 六点一有点高)
const HOUR_ONE: &str = "起直定到过下会来些边齐同共开";
// 平均三点五个人
const AVERAGES: &str = "平均 人均 每人 每家 每组 每个 分到 吃";
// two numerals in a row before or after these are a code (尾号三四, 五六路); before anything else about so many
const CODES: &str = "号 号码 电话 密码 车次 房间 号是 密码是 码是";
const CODED: &str = "的路房楼班室";
const WEEK: [&str; 3] = ["周", "星期", "礼拜"];
// the shortest phrase read before any rule
const WHOLE: usize = 4;
// the longest text of the table's conditions: what must be heard before one is settled
const CONDITION: usize = 3;

#[derive(Debug)]
struct Side {
    before: bool,
    wanted: bool,
    any: Vec<Vec<u32>>,
    numeral: bool,
    edge: bool,
}

#[derive(Debug)]
struct Phrase {
    text: Vec<u32>,
    sides: Vec<Side>,
}

static TABLE: LazyLock<HashMap<u32, Vec<Phrase>>> = LazyLock::new(|| {
    let mut table: HashMap<u32, Vec<Phrase>> = HashMap::new();
    for line in PHRASES.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let mut fields = line.split('\t');
        let (text, condition) = (codes(fields.next().unwrap_or_default()), fields.next().unwrap_or_default());
        if condition != "?" {
            let sides = condition.split_whitespace().map(side).collect();
            table.entry(text[0]).or_default().push(Phrase { text, sides });
        }
    }
    table
});

fn side(part: &str) -> Side {
    let (before, part) = part.strip_prefix('<').map_or((false, part), |p| (true, p));
    let wanted = part.starts_with('+');
    assert!(wanted || part.starts_with('!'), "said-phrases.tsv: {part}");
    let all: Vec<&str> = part[1..].split('|').collect();
    let any = all.iter().filter(|a| !["$", "#"].contains(a)).map(|a| codes(a)).collect();
    Side { before, wanted, any, numeral: all.contains(&"#"), edge: all.contains(&"$") }
}

fn codes(s: &str) -> Vec<u32> {
    s.chars().map(u32::from).collect()
}

fn among(c: u32, set: &str) -> bool {
    set.chars().any(|s| u32::from(s) == c)
}

/// An ASCII or full-width digit's ASCII one.
fn digit(c: u32) -> Option<i32> {
    match c {
        0x30..=0x39 => Some(c as i32 - 0x30),
        0xFF10..=0xFF19 => Some(c as i32 - 0xFF10),
        _ => None,
    }
}

fn is_numeral(c: u32) -> bool {
    among(c, NUMERALS) || digit(c).is_some()
}

fn is_latin(c: u32) -> bool {
    char::from_u32(c).is_some_and(|c| c.is_ascii_alphabetic())
}

fn is_mark(c: u32) -> bool {
    among(c, marks::WIDE) || among(c, marks::ASCII) || among(c, "。、…\u{2063}")
}

/// The first of [words] that [text] goes on with at [at]: how long it is.
fn word_at(text: &[u32], at: usize, words: &str) -> Option<usize> {
    words.split_whitespace().find(|w| starts(text, at, w)).map(|w| w.chars().count())
}

fn starts(text: &[u32], at: usize, with: &str) -> bool {
    let mut n = at;
    with.chars().all(|c| {
        n += 1;
        text.get(n - 1) == Some(&u32::from(c))
    })
}

fn ends(text: &[u32], to: usize, with: &str) -> bool {
    to.checked_sub(with.chars().count()).is_some_and(|at| starts(text, at, with))
}

fn is_at(text: &[u32], at: usize, set: &str) -> bool {
    text.get(at).is_some_and(|&c| among(c, set))
}

fn numeral_at(text: &[u32], at: usize) -> bool {
    text.get(at).is_some_and(|&c| is_numeral(c))
}

/// Where a number stays or is put in Chinese: [from, to), its [numbers]; one of [day] is cleared by itself, the hour
/// after it (周五九点) being another number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub from: usize,
    pub to: usize,
    numbers: Vec<Number>,
    day: bool,
    time: bool,
    // more to be heard before it is settled
    look: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Number {
    from: usize,
    to: usize,
    // none: not one this file reads (一百二十, 零五)
    value: Option<i32>,
    in_digits: bool,
    two: char,
}

/// The number at [at], a whole one; [apart]: what is before it is known to be another.
fn number(text: &[u32], at: usize, apart: bool) -> Option<Number> {
    let first = *text.get(at)?;
    if !is_numeral(first) || (!apart && cut_before(text, at)) {
        return None;
    }
    let in_digits = digit(first).is_some();
    let of_it = |c: u32| is_numeral(c) && digit(c).is_some() == in_digits;
    let to = (at..text.len()).find(|&i| !of_it(text[i])).unwrap_or(text.len());
    // 3万, 1.5
    let value = if numeral_at(text, to) || (in_digits && cut_after(text, to)) {
        None
    } else if in_digits {
        let short = to - at <= 2 && (digit(first) != Some(0) || to - at == 1);
        short.then(|| text[at..to].iter().fold(0, |n, &c| n * 10 + digit(c).unwrap_or(0)))
    } else {
        value(&text[at..to])
    };
    Some(Number { from: at, to, value, in_digits, two: '两' })
}

/// Whether what is before [at] is of the same number or name: 3.2, 2/3, 1,000, GPT-4, 二比一. No number nor phrase
/// starts there, unless known to be another's (周五九点, 三点一起去).
fn cut_before(text: &[u32], at: usize) -> bool {
    let Some(before) = at.checked_sub(1).map(|i| text[i]) else { return false };
    let far = at.checked_sub(2).map(|i| text[i]);
    let latin = far.is_some_and(is_latin);
    is_numeral(before)
        || is_latin(before)
        || among(before, "._/#@+")
        || (among(before, "点:：-~～—比") && far.is_some_and(is_numeral))
        || grouped(text, at - 1)
        || (among(before, "- :：") && latin)
}

/// The same of what is after [to].
fn cut_after(text: &[u32], to: usize) -> bool {
    text.get(to).is_some_and(|&c| is_latin(c) || among(c, "%％"))
        || (is_at(text, to, ".:：/") && digit_at(text, to + 1))
        || grouped(text, to)
}

/// The comma of 1,000 at [at], not of 200，3天以后.
fn grouped(text: &[u32], at: usize) -> bool {
    let three = (at + 1..at + 4).all(|i| digit_at(text, i)) && !digit_at(text, at + 4);
    is_at(text, at, ",，") && three && at > 0 && digit_at(text, at - 1)
}

/// [cut_after], or a score or a range (3-1): only a time is read over that.
fn goes_on(text: &[u32], to: usize) -> bool {
    cut_after(text, to) || (is_at(text, to, "-~～—") && digit_at(text, to + 1))
}

fn digit_at(text: &[u32], at: usize) -> bool {
    text.get(at).is_some_and(|&c| digit(c).is_some())
}

/// One to nine.
fn one(c: u32) -> Option<i32> {
    match char::from_u32(c)? {
        '两' => Some(2),
        c => DIGITS.chars().position(|d| d == c).filter(|&n| n < 9).map(|n| n as i32 + 1),
    }
}

/// Up to 九十九.
pub fn value(said: &[u32]) -> Option<i32> {
    let ten = u32::from('十');
    match *said {
        [c] if c == u32::from('零') => Some(0),
        [c] if c == ten => Some(10),
        [c] => one(c),
        [a, b] if a == ten => Some(10 + one(b)?),
        [a, b] if b == ten => Some(one(a)? * 10),
        [a, t, b] if t == ten => Some(one(a)? * 10 + one(b)?),
        _ => None,
    }
}

/// 三四公里, 三五个, 两三百, 十五六, 三四十万: two in a row, no third, never 34 but in a code ([CODES], [CODED]).
fn approximate(text: &[u32], n: &Number) -> bool {
    let run = &text[n.from..n.to];
    if n.in_digits || digit_at(text, n.to) {
        return false;
    }
    let pairs: Vec<usize> = (1..run.len()).filter(|&i| !among(run[i], PLACES) && !among(run[i - 1], PLACES)).collect();
    let [at] = pairs[..] else { return false };
    let (Some(a), Some(b)) = (one(run[at - 1]), one(run[at])) else { return false };
    let after = |set: &str| is_at(text, n.to, set);
    // 七八年 may be a year, 五六号 a room, 一米七八 a height
    let counted = if after("年号") {
        run.contains(&u32::from('两'))
            || is_before(text, n.from, "了有过月")
            || word_at(text, n.to + 1, "级 前 后 左右 来 内 间 多 以 了 没 的时间 工作经验").is_some()
    } else {
        let coded = CODES.split_whitespace().any(|w| ends(text, n.from, w)) && !after("个");
        (text.get(n.to).is_some_and(|&c| is_ideographic(c)) || ends(text, n.from, "百分之"))
            && !coded
            && !after(CODED)
            && !is_before(text, n.from, "米")
    };
    (counted || run.len() > 2) && run[at + 1..].iter().all(|&c| among(c, PLACES)) && (b == a + 1 || (a, b) == (3, 5))
}

fn is_before(text: &[u32], at: usize, set: &str) -> bool {
    at > 0 && among(text[at - 1], set)
}

/// An hour or a length: where it ends, and whether it is said.
struct Item {
    to: usize,
    said: bool,
    hour: bool,
    // a day or a year: what follows one is in it, no part of a sum (一天二十四小时)
    long: bool,
}

/// Whether the hour at [at] is of a date in digits or not (10月1日周五下午3点), written as it is.
fn dated(text: &[u32], at: usize) -> bool {
    let mut to = at;
    while let Some(w) = DATED.split_whitespace().chain(DAY_PARTS.split_whitespace()).find(|w| ends(text, to, w)) {
        to -= w.chars().count();
    }
    to >= 2 && is_numeral(text[to - 2]) && among(text[to - 1], "日号")
        || (to < at && to >= 2 && is_numeral(text[to - 1]) && cut_before(text, to - 1) && !is_numeral(text[to - 2]))
}

fn hour(text: &[u32], n: &Number) -> Option<Item> {
    let to = n.to;
    let about = approximate_hour(text, n);
    if !is_at(text, to, "点") || !(about || n.value.is_some_and(|h| h <= DAY_HOURS)) {
        return None;
    }
    let to = to + 1;
    let item = |to, said| Some(Item { to, said: said && !dated(text, n.from), hour: true, long: false });
    for tail in ["半", "整", "钟", "一刻", "三刻", "1刻", "3刻"] {
        if starts(text, to, tail) {
            return item(to + tail.chars().count(), true);
        }
    }
    let end = (to..text.len()).find(|&i| !is_numeral(text[i])).unwrap_or(text.len());
    let few = end - to == 1 && text[to] != u32::from('十');
    // 三点一起去, 三点两个人: no minutes; 三点五是: a decimal, or half heard
    let one = is_at(text, to, "一1") && is_at(text, end, HOUR_ONE);
    let units = end + usize::from(is_at(text, end, "个"));
    // 三点五个月, 三点五个亿, 三点五个G
    let decimal = text.get(units).is_some_and(|&c| is_latin(c))
        || n.value == Some(0)
        || AVERAGES.split_whitespace().any(|w| ends(text, n.from, w))
        || [UNITS, COUNTED_UNITS, "百分 亿 万 点 度 单位 立方 平方"]
            .iter()
            .any(|set| word_at(text, units, set).is_some());
    if end == to || few && (one || (is_at(text, end, COUNTED) && !decimal) || is_at(text, to, "两")) {
        return item(to, true);
    }
    let fen = is_at(text, end, "分");
    if !few || fen { item(end + usize::from(fen), false) } else { None }
}

/// 三四点
fn approximate_hour(text: &[u32], n: &Number) -> bool {
    let run = &text[n.from..n.to];
    !n.in_digits && run.len() == 2 && one(run[0]).is_some_and(|a| one(run[1]) == Some(a + 1))
}

fn length(text: &[u32], n: &Number) -> Option<Item> {
    let mut to = n.to;
    // 十几分钟, 十来天
    if n.value == Some(LENGTH_SAID) && is_at(text, to, "几来多") {
        to += 1;
    }
    let counted = is_at(text, to, "个");
    to += usize::from(counted);
    if counted && is_at(text, to, "半") {
        to += 1;
    }
    let next = |i: usize, set: &str| number(text, i, true).is_some_and(|n| is_at(text, n.to, set));
    let unit = match word_at(text, to, if counted { COUNTED_UNITS } else { UNITS }) {
        Some(unit) => unit,
        // 一小时二十分, 差五分十点, 八点过五分, 三分二十秒, 两分半; 三分 alone is a score
        None if !counted && is_at(text, to, "分") => {
            let hour = is_before(text, n.from, "差过")
                && (next(to + 1, "点") || (n.from > 1 && is_before(text, n.from - 1, "点钟")));
            let of_a_time = hour
                || ends(text, n.from, "小时")
                || ends(text, n.from, "钟头")
                || next(to + 1, "秒")
                || is_at(text, to + 1, "半");
            of_a_time.then_some(1)?
        }
        None => return None,
    };
    let year = unit == 1 && text[to] == u32::from('年');
    // 三年级, 五年代, 三年十二班, 九年九月; 九秒八; 两块四夜里, 12月2晚上
    if (year && (is_at(text, to + 1, "级代") || next(to + 1, "班月")))
        || (is_at(text, to, "秒") && numeral_at(text, to + 1))
        || (n.in_digits && (starts(text, to, "夜里") || (is_at(text, to, "晚") && is_before(text, n.from, "月"))))
    {
        return None;
    }
    let ten = year && n.in_digits && n.value == Some(LENGTH_SAID);
    if ten && !is_at(text, to + 1, "前后来间内以了") && !next(to + 1, "个") {
        return None;
    }
    let long = unit == 1 && among(text[to], "天年");
    to += unit;
    if is_at(text, to, "半") && !starts(text, to, "半夜") {
        to += 1;
    }
    let said = n.value.is_some_and(|v| (1..=LENGTH_SAID).contains(&v)) || approximate(text, n);
    Some(Item { to, said, hour: false, long: long && n.value == Some(1) })
}

fn item(text: &[u32], n: &Number) -> Option<Item> {
    hour(text, n).or_else(|| length(text, n))
}

/// The hour, the length, or the range or sum of them from [n], one way throughout: 三点到5:20, 1小时20分钟 are not mixed.
fn time(text: &[u32], n: Number) -> Option<(Said, bool)> {
    let from = n.from;
    let ranged = |i: usize| is_at(text, i, RANGE);
    let mut numbers = vec![n.clone()];
    let first = match item(text, &n) {
        Some(first) => first,
        // 五到十分钟, 三到五点: the first end without its unit
        None if ranged(n.to) => {
            let next = after_range(text, n.to)?;
            let end = item(text, &next)?;
            // 3-1
            if n.value >= next.value && !(end.hour && is_at(text, n.to, "到至")) {
                return None;
            }
            let most = if end.hour { DAY_HOURS } else { LENGTH_SAID };
            let said = end.said && n.value.is_some_and(|v| v <= most);
            numbers.push(next);
            Item { said, ..end }
        }
        None => return None,
    };
    let (mut to, mut said, mut hour, long) = (first.to, first.said, first.hour, first.long);
    // 差十五分十点
    let to_go = is_before(text, from, "差") && !hour;
    loop {
        let range = ranged(to);
        let next = if range {
            after_range(text, to)
        } else if hour {
            // 八点过二十分
            number(text, to + 1, true).filter(|_| is_at(text, to, "过差"))
        } else {
            number(text, to + usize::from(is_at(text, to, "零又")), true)
        };
        let Some(next) = next else { break };
        let Some(end) = item(text, &next).filter(|e| e.hour == hour || (hour && !range) || to_go) else {
            // 3点到5点2, more to be said
            said &= !(range && hour && is_at(text, next.to, "点"));
            break;
        };
        if !range && long && numbers.len() == 1 && !end.said {
            break;
        }
        (to, said, hour) = (end.to, said && end.said, hour || end.hour);
        numbers.push(next);
    }
    // 10点1刻
    let quarters = (from + 1..to).filter(|&i| text[i] == u32::from('刻') && digit(text[i - 1]).is_some());
    let one = |i: usize| Number { from: i - 1, to: i, value: digit(text[i - 1]), in_digits: true, two: '两' };
    numbers.extend(quarters.filter(|&i| !numbers.iter().any(|n| n.to == i)).map(one).collect::<Vec<_>>());
    numbers.sort_by_key(|n| n.from);
    Some((Said { from, to, numbers, day: false, time: true, look: 0 }, said))
}

fn after_range(text: &[u32], at: usize) -> Option<Number> {
    number(text, at + 1 + word_at(text, at + 1, DAY_PARTS).unwrap_or(0), true)
}

/// The digits at [at], as what they are said as, and where they end.
fn token(text: &[u32], at: usize) -> Option<(i32, usize)> {
    let to = (at..text.len()).find(|&i| digit(text[i]).is_none()).unwrap_or(text.len());
    let zero = digit(*text.get(at)?)? == 0;
    let short = to - at <= 2 && !(zero && to - at > 1) && !is_at(text, to, PLACES);
    short.then(|| (text[at..to].iter().fold(0, |n, &c| n * 10 + digit(c).unwrap_or(0)), to))
}

/// Where [phrase] ends in [text] from [at], its numerals in Chinese or in digits, and those in digits.
fn matched(text: &[u32], at: usize, phrase: &[u32]) -> Option<(usize, Vec<Number>)> {
    let (mut i, mut k, mut numbers) = (at, 0, Vec::new());
    while k < phrase.len() {
        if text.get(i) == Some(&phrase[k]) {
            (i, k) = (i + 1, k + 1);
            continue;
        }
        let (value, to) = token(text, i)?;
        let ways = [(chinese(value), '二'), ("两".into(), '两')];
        let (way, two) = ways.iter().take(1 + usize::from(value == 2)).find(|(w, _)| starts(phrase, k, w))?;
        k += way.chars().count();
        // 1一 of a phrase that goes on: another number
        if phrase.get(k).is_some_and(|&c| among(c, NUMERALS)) {
            return None;
        }
        numbers.push(Number { from: i, to, value: Some(value), in_digits: true, two: *two });
        i = to;
    }
    let cut = is_numeral(text[i - 1]) && (numeral_at(text, i) || goes_on(text, i));
    let cut = cut || (numeral_at(text, i) && !numbers.is_empty());
    (!cut).then_some((i, numbers))
}

/// The longest of the table's phrases at [at] whose condition holds.
fn phrase_at(text: &[u32], at: usize, apart: bool) -> Option<Said> {
    if is_numeral(text[at]) && !apart && cut_before(text, at) {
        return None;
    }
    let firsts = match token(text, at) {
        Some((v, _)) if v > 0 => chinese(v).chars().next().map(u32::from).into_iter().collect(),
        Some(_) => vec![u32::from('零')],
        None => vec![text[at]],
    };
    // the last of equals: 2者 is 两者 before 二者
    let two = (firsts == [u32::from('二')] && digit(text[at]).is_some()).then_some(u32::from('两'));
    let mut best: Option<Said> = None;
    for p in firsts.into_iter().chain(two).filter_map(|c| TABLE.get(&c)).flatten() {
        let Some((to, numbers)) = matched(text, at, &p.text) else { continue };
        let holds = p.sides.iter().all(|s| holds(s, text, at, to));
        // the recognizer's own: 每周2更 is no 周二, 行李4件 no 李四
        let two = p.text.len() > 2 || p.text[0] != u32::from('两') || among(p.text[1], TWO_OF);
        let sure = numbers.iter().all(|n| n.to < to && two && !is_before(text, at, LABELS));
        if holds && sure && best.as_ref().is_none_or(|b| to >= b.to) {
            let look = if p.sides.is_empty() { 0 } else { CONDITION };
            best = Some(Said { from: at, to, numbers, day: false, time: false, look });
        }
    }
    best
}

fn holds(s: &Side, text: &[u32], from: usize, to: usize) -> bool {
    let next = if s.before { from.checked_sub(1).map(|i| text[i]) } else { text.get(to).copied() };
    let edge = next.is_none_or(is_mark);
    let found = s.any.iter().any(|a| if s.before { text[..from].ends_with(a) } else { text[to..].starts_with(a) });
    ((s.edge && edge) || (s.numeral && next.is_some_and(is_numeral)) || found) == s.wanted
}

/// 三室两厅, 买一送一, 三分之一: [FAMILIES] at [at], every N a number to ten.
fn family_at(text: &[u32], at: usize) -> Option<Said> {
    if !(is_numeral(text[at]) || is_at(text, at, "买朝早")) {
        return None;
    }
    let forms = |all: &'static str, two: char| all.split_whitespace().map(move |f| (f, two));
    forms(FAMILIES, '二').chain(forms(PAIRS, '两')).find_map(|(form, two)| {
        let (mut i, mut numbers) = (at, Vec::new());
        for c in form.chars() {
            if text.get(i) == Some(&u32::from(c)) {
                i += 1;
                continue;
            }
            let most = match c {
                'N' => LENGTH_SAID,
                '一' => 1,
                _ => return None,
            };
            let n = number(text, i, i > at).filter(|n| n.value.is_some_and(|v| (1..=most).contains(&v)))?;
            i = n.to;
            numbers.push(Number { two, ..n });
        }
        // 一年级十二班
        let cut = if is_numeral(text[i - 1]) {
            numeral_at(text, i) || goes_on(text, i)
        } else {
            ends(text, i, "年级") && number(text, i, true).is_some_and(|n| is_at(text, n.to, "班"))
        };
        (!cut).then_some(Said { from: at, to: i, numbers, day: false, time: false, look: 1 })
    })
}

/// 一 with none beside it, before what it counts or is a word with.
fn lone_one(text: &[u32], n: &Number) -> bool {
    let Some(&next) = text.get(n.to).filter(|_| n.value == Some(1)) else { return false };
    // 一期和二期, 一栋二单元: a name's, as the other is
    let named = (2..text.len()).any(|i| text[i] == next && among(text[i - 1], "二2") && !is_numeral(text[i - 2]))
        || (among(next, "栋幢排") && numeral_at(text, n.to + 1));
    if n.in_digits {
        return !named && among(next, ONE_COUNTS) && !is_before(text, n.from, LABELS);
    }
    // 逛一逛
    !named
        && (among(next, ONE_COUNTS)
            || among(next, ONE_WORDS)
            || is_before(text, n.from, &String::from_iter(char::from_u32(next))))
}

/// Whether the word around a number in Chinese keeps it so: 第二章, 三成, 三大, 三环, 初一, 腊月二十八, 二十来,
/// 三四公里, 一栋房子. A count the recognizer wrote in digits stays, but 1个.
fn worded(text: &[u32], n: &Number) -> bool {
    let value = n.value.unwrap_or(0);
    let next = |set: &str| is_at(text, n.to, set);
    let after = |set: &str| is_at(text, n.to + 1, set);
    let after_any = |words: &str| words.split_whitespace().any(|w| ends(text, n.from, w));
    let by_word = match value {
        1..=10 if after_any("第") => !next(RANGE) && !next("点"),
        // 三月初八, 大年初二; 当初三块, 年初五个人
        1..=10 if after_any("初") => {
            !next("月年点时个块") && (!is_before(text, n.from - 1, "最当起年") || after_any("大年初"))
        }
        1..=30 if after_any("正月 腊月") => !next("月年点时个块"),
        // 一月初三, 一月五六号
        1..=12 if next("月") => after("初") || number(text, n.to + 1, true).is_some_and(|day| approximate(text, &day)),
        1..=9 if next("成") => !numeral_at(text, n.to + 1),
        2..=10 if next("大") => !numeral_at(text, n.to + 1) && !after("于到至号码岁箱包袋盒桶瓶碗勺匙杯块"),
        1..=6 if next("环") => true,
        20..=90 if value % 10 == 0 => word_at(text, n.to, "出头 好几 开外").is_some(),
        _ => false,
    };
    // 二十几岁, 四十多分钟, 一百来米
    let about = is_before(text, n.to, PLACES)
        && (next("几") || (next("多余") && !after("少云亏谢")) || (next("来") && !after("自了到过电看说")));
    lone_one(text, n) || (!n.in_digits && (by_word || about || approximate(text, n)))
}

/// The numeral of a weekday, or of 初一, with an hour of its own after it: 周五九点, 周三10点半, 初一八点; in digits, with
/// a part of the day or nothing (周2晚上, not 每周2次, 一周2晚).
fn day_at(text: &[u32], at: usize) -> Option<Number> {
    let week = WEEK.iter().find(|w| ends(text, at, w));
    let value = digit(text[at]).or(one(text[at])).filter(|&v| v > 0 && week.is_none_or(|_| v < 7));
    let day = Number { from: at, to: at + 1, value, in_digits: digit(text[at]).is_some(), two: '二' };
    if day.in_digits {
        let of_it = week.is_some_and(|w| !is_before(text, at - w.chars().count(), NUMERALS) && !digit_at(text, at + 1));
        let alone = text.get(at + 1).is_none_or(|&c| is_mark(c)) || word_at(text, at + 1, DAY_PARTS).is_some();
        return (of_it && value.is_some() && alone).then_some(day);
    }
    // 一周五十点 is none
    let named =
        (week.is_some() && among(text[at], "一二三四五六")) || (ends(text, at, "初") && among(text[at], DIGITS));
    let to = (at + 1..text.len()).find(|&i| !is_numeral(text[i])).unwrap_or(text.len());
    let hour = to > at + 1 && is_at(text, to, "点") && number(text, at + 1, true).is_some_and(|n| n.value.is_some());
    (named && hour).then_some(day)
}

/// Numbers [JOINS] stand between, one way throughout: digits where a rule leaves any of them, but 周三到五.
fn one_way(text: &[u32], out: &mut Vec<(Said, bool)>) {
    let run = |from: usize| {
        let to = (from..text.len()).find(|&i| !is_numeral(text[i])).unwrap_or(text.len());
        // the 30 of 1:30到两三点, the 1 of 1米75
        let part = digit(text[from]).is_some()
            && ((from > 1 && is_before(text, from, ".:：点米块") && digit_at(text, from - 2))
                || (is_at(text, to, ".:：点米块") && digit_at(text, to + 1)));
        let value = number(text, from, true).filter(|n| n.to == to && !part).and_then(|n| n.value);
        Number { from, to, value, in_digits: digit(text[from]).is_some(), two: '二' }
    };
    let mut at = 0;
    while at < text.len() {
        if !is_numeral(text[at]) {
            at += 1;
            continue;
        }
        let mut chain = vec![run(at)];
        loop {
            at = chain[chain.len() - 1].to;
            if !is_at(text, at, JOINS) || !numeral_at(text, at + 1) {
                break;
            }
            let next = run(at + 1);
            // 科目三和一些, 三和两天
            if next.to == next.from + 1
                && (is_at(text, at + 1, "一1") || (is_at(text, at, "和") && is_at(text, at + 1, "两")))
            {
                break;
            }
            chain.push(next);
        }
        let first = chain[0].clone();
        let week = WEEK.iter().any(|w| ends(text, first.from, w));
        let most = if week { 6 } else { 30 };
        let days =
            |n: &Number| n.value.is_some_and(|v| (1..=most).contains(&v)) && !is_at(text, n.to, "月号日点个天年人块");
        let day = !first.in_digits && (week || ends(text, first.from, "初"));
        // 周五和12号, 统一和三: the first is a word's
        let word = day || out.iter().any(|(s, _)| s.from < first.from && s.to >= first.to);
        let day = day && chain.iter().skip(1).all(days);
        if word && !day {
            chain.remove(0);
        }
        let said = |n: &Number| out.iter().any(|(s, said)| *said && s.from <= n.from && n.to <= s.to);
        if chain.len() < 2 || chain.iter().all(said) {
            continue;
        }
        let from = chain[0].from;
        // 周三到五, 七八到十个
        let said = day || chain.iter().any(|n| approximate(text, n));
        if !said {
            out.retain(|(s, _)| s.to <= from || s.from >= at);
        }
        out.push((Said { from, to: at, numbers: chain, day: false, time: false, look: 0 }, said));
    }
}

/// Every place in [text] a number is written in Chinese, and, false, the times that are not.
fn scan(text: &[u32]) -> Vec<(Said, bool)> {
    let mut out: Vec<(Said, bool)> = Vec::new();
    // up to where a time is in digits, whatever phrase it holds; where one ends and another number may start
    let (mut taken, mut fresh) = (0, usize::MAX);
    for i in 0..text.len() {
        if i < taken {
            continue;
        }
        if let Some(day) = day_at(text, i) {
            out.push((Said { from: i, to: i + 1, numbers: vec![day], day: true, time: false, look: 0 }, true));
            fresh = i + 1;
            continue;
        }
        let apart = i == fresh;
        // 五百年前是一家: no length
        if let Some(phrase) = phrase_at(text, i, apart).filter(|p| p.look == 0 && p.to - p.from >= WHOLE) {
            taken = phrase.to;
            out.push((phrase, true));
            continue;
        }
        out.extend(family_at(text, i).map(|f| (f, true)));
        let n = number(text, i, apart);
        if let Some(n) = n.clone().filter(|n| worded(text, n)) {
            // 百分之五六
            let from = if ends(text, i, "百分之") { i - 3 } else { i };
            out.push((Said { from, to: n.to, numbers: vec![n], day: false, time: false, look: 0 }, true));
        }
        if let Some((time, said)) = n.filter(|_| !ends(text, i, "第")).and_then(|n| time(text, n)) {
            fresh = time.to;
            if !said {
                // an approximate number stays so
                taken = time.to;
                if out.last().is_some_and(|(s, _)| s.from == i && s.to < time.to && !s.day) {
                    out.pop();
                }
            }
            out.push((time, said));
        }
        if i >= taken {
            out.extend(phrase_at(text, i, apart).map(|p| (p, true)));
        }
    }
    one_way(text, &mut out);
    out
}

/// Every place in [text] a number is written in Chinese.
pub fn said(text: &[u32]) -> Vec<Said> {
    scan(text).into_iter().filter(|(_, said)| *said).map(|(s, _)| s).collect()
}

/// [num]'s runs, of [lead] and then [text], that are said: none. [marks]: the recognizer's, after each character of
/// both, where the text has none (第十，三天后).
pub fn keep(text: &[u32], num: &mut [i32], lead: &[u32], marks: Option<&[Text]>) {
    if let Some(marks) = marks {
        let marked = |of: &[u32], num: &[i32], marks: &[Text]| -> (Vec<u32>, Vec<i32>) {
            let each = of.iter().enumerate().flat_map(|(i, &c)| {
                let mark = marks[i].first().map(|&m| (u32::from(m), -1));
                [Some((c, num.get(i).copied().unwrap_or(0))), mark].into_iter().flatten()
            });
            each.unzip()
        };
        let (before, _) = marked(lead, &[], marks);
        let (text, mut all) = marked(text, num, &marks[lead.len()..]);
        // a mark's own label ends a number, as it does where it is written
        let is_mark: Vec<bool> = all.iter().map(|&k| k < 0).collect();
        all.iter_mut().for_each(|k| *k = (*k).max(0));
        keep(&text, &mut all, &before, None);
        let kept = all.iter().zip(is_mark).filter(|(_, mark)| !mark).map(|(&k, _)| k);
        num.iter_mut().zip(kept).for_each(|(n, k)| *n = k);
        return;
    }
    let all = [lead, text].concat();
    let mut days = Vec::new();
    let mut hours = Vec::new();
    let mut held = vec![false; all.len()];
    for (s, said) in scan(&all) {
        // a time some of whose numbers the tagger leaves is not half in digits
        let left =
            |n: &Number| n.from >= lead.len() && num[n.from - lead.len()..n.to - lead.len()].iter().all(|&k| k == 0);
        if said || s.numbers.iter().any(left) {
            held[s.from..s.to].fill(true);
        }
        if said && s.time && ends(&all, s.to, "点") {
            hours.push(s.to);
        }
        if s.day && s.from >= lead.len() {
            num[s.from - lead.len()] = 0;
            days.push(s.from);
        }
    }
    let mut i = 0;
    while i < num.len() {
        let from = i;
        while i < num.len() && num[i] != 0 {
            i += 1;
        }
        // 3000五, 住在50一, 十2病区; but 两块5一斤
        let run = &text[from..i];
        let price = run.len() == 1 && is_before(text, from, "块点毛") && is_at(text, i, "一");
        let day = days.contains(&(from + lead.len()).wrapping_sub(1));
        let half = i > from && ((!day && split(text, from, run)) || (!price && split(text, i, run)));
        let kept = &held[from + lead.len()..i + lead.len()];
        // the unit may be labelled too
        let all = kept.contains(&true) && kept.iter().zip(run).all(|(&h, &c)| h || !is_numeral(c));
        // 六点五 of 六点五个人
        let past = hours.iter().any(|&to| from + lead.len() < to && to < i + lead.len());
        if half || all || past {
            num[from..i].fill(0);
        }
        i += usize::from(i == from);
    }
}

/// Whether labelled [run] starts or ends at [at] inside one number: a place beside a digit of it, or a code. Not
/// 二十四两班, 科目二九十分, 5千, 三十五一共.
fn split(text: &[u32], at: usize, run: &[u32]) -> bool {
    const ONES: &str = "零〇幺一二三四五六七八九";
    let ones = is_before(text, at, ONES);
    let code = ones && !run.iter().any(|&c| among(c, PLACES)) && !is_at(text, at + 1, "万亿");
    let word = is_at(text, at, "一") && is_at(text, at + 1, "直定些齐同共");
    // 两万, 三
    let lone = run.last() == Some(&u32::from('万')) && !numeral_at(text, at + 1);
    let place = is_at(text, at, "十") || (is_at(text, at, "百千") && is_at(text, at + 1, ONES));
    ((code || is_before(text, at, "十百千零") || lone) && is_at(text, at, ONES) && !word) || (ones && place)
}

/// [raw] with the digits the recognizer wrote for what is said written so: 10点半 十点半, 1会儿 一会儿, 2天 两天.
/// [more]: it is still being said, and a number what follows may yet belong to waits (10点 may become 10点25).
pub fn in_chinese(raw: &[u16], more: bool) -> Text {
    if !raw.iter().any(|&c| digit(u32::from(c)).is_some()) {
        return raw.to_vec();
    }
    // a unit a character: none this reads is past the first plane
    let text: Vec<u32> = raw.iter().map(|&c| u32::from(c)).collect();
    let decided = if more { decided(&text) } else { usize::MAX };
    let mut numbers = Vec::new();
    let mut waits = 0;
    for s in said(&text) {
        // 1小 in 1小时
        if s.to >= decided || (more && s.to + s.look > text.len()) || s.from < waits {
            waits = s.to.max(waits);
            continue;
        }
        numbers.extend(s.numbers.iter().filter(|n| n.in_digits && n.value.is_some()).map(|n| (s.from, n.clone())));
    }
    numbers.sort_by_key(|(_, n)| n.from);
    let mut out = Text::with_capacity(raw.len() + 2);
    let mut at = 0;
    for (from, n) in numbers {
        if n.from < at {
            continue;
        }
        out.extend_from_slice(&raw[at..n.from]);
        // 5-10分钟
        if n.from > from && out.last().is_some_and(|&c| among(u32::from(c), "-~～—")) {
            out.pop();
            out.extend("到".encode_utf16());
        }
        let way = if n.value == Some(2) { n.two.to_string() } else { chinese(n.value.unwrap_or(0)) };
        out.extend(way.encode_utf16());
        at = n.to;
    }
    out.extend_from_slice(&raw[at..]);
    if values::same(raw, &out) { out } else { raw.to_vec() }
}

/// Whether a segment [after] another starts with a number and the one [before] ends in is whole by itself (第十, 周五):
/// any other may go on (两千, 三百六十块).
pub fn two_numbers(before: &[u16], after: &[u16]) -> bool {
    let before = codes(&String::from_utf16_lossy(&before[before.len().saturating_sub(8)..]));
    let from = before.iter().rposition(|&c| !is_numeral(c)).map_or(0, |i| i + 1);
    let next = after.first().map_or(0, |&c| u32::from(c));
    if from == before.len() || !is_numeral(next) {
        return false;
    }
    let digits = digit(before[from]).is_some();
    let single = before.len() == from + 1;
    let day = ends(&before, from, "初") || WEEK.iter().any(|w| ends(&before, from, w));
    // 第二, 十五页 and 第十, 七页 may be one, 第十, 三天后 not
    let after = codes(&String::from_utf16_lossy(&after[..after.len().min(8)]));
    let own = number(&after, 0, true).is_some_and(|n| item(&after, &n).is_some());
    let nth = own && (digits || before[from] == u32::from('十'))
        || (single && !digits && before[from] != u32::from('十') && !among(next, PLACES));
    (day && single) || (ends(&before, from, "第") && nth)
}

/// [before], heard as [raw], with the hour it ends in in digits again, where [after] goes on in digits
/// (3点, 45).
pub fn digits_go_on(before: &[u16], raw: &[u16], after: &[u16]) -> Option<Text> {
    after.first().filter(|&&c| digit(u32::from(c)).is_some())?;
    let text: Vec<u32> = before.iter().map(|&c| u32::from(c)).collect();
    let to = text.len() - ["点", "小时"].iter().find(|w| ends(&text, text.len(), w))?.chars().count();
    let raw = &raw[..raw.strip_suffix(&before[to..])?.len()];
    let hours = &raw[raw.iter().rposition(|&c| digit(u32::from(c)).is_none()).map_or(0, |i| i + 1)..];
    let hour = String::from_utf16_lossy(hours).parse().ok();
    // 十八 of 周五十八点
    let from = (0..to).find(|&i| hour.is_some() && value(&text[i..to]) == hour)?;
    Some([&before[..from], hours, &before[to..]].concat())
}

/// [in_chinese] of a segment after [before]: digits that go with what it ends in stay (20, 5分钟; 1., 5个; 第, 2天).
pub fn segment_in_chinese(before: &[u16], raw: &[u16], more: bool) -> Text {
    let is_digit = |c: &u16| digit(u32::from(*c)).is_some();
    let last = before.last().is_some_and(|c| is_digit(c) || among(u32::from(*c), "第初周期拜月.:"));
    let of_it = last && !two_numbers(before, raw);
    let in_it = |c: &&u16| is_digit(c) || among(u32::from(**c), ".:");
    let own = if of_it { raw.iter().take_while(in_it).count() } else { 0 };
    [&raw[..own], &in_chinese(&raw[own..], more)].concat()
}

/// Up to where nothing still to be said changes what a number is.
fn decided(text: &[u32]) -> usize {
    let goes_on = |c: u32| is_numeral(c) || among(c, RANGE) || among(c, "个半又小分秒点过") || is_mark(c);
    let strip = |t: &[u32]| t.iter().rposition(|&c| !goes_on(c)).map_or(0, |i| i + 1);
    let end = strip(text);
    // 3点到下: a range whose other end may come
    let open = |r: &usize| {
        let tail = &text[r + 1..end.max(r + 1)];
        among(text[*r], RANGE) && *r > 0 && DAY_PARTS.split_whitespace().any(|p| codes(p).starts_with(tail))
    };
    (0..text.len()).find(open).map_or(end, |r| end.min(r))
}

/// The lengths of [text] in Chinese that end in the number at [at]'s unit: where each of their numbers is, and its value.
/// 五到十 of 五到十分钟. A unit's own way of writing, for a number in digits, takes them so.
pub fn length_before(text: &[u16], at: usize) -> Vec<(usize, usize, i32)> {
    const BACK: usize = 16;
    let from = at.saturating_sub(BACK);
    let near: Vec<u32> = text[from..text.len().min(at + BACK)].iter().map(|&c| u32::from(c)).collect();
    let at = at - from;
    let all = said(&near);
    let Some(time) = all.iter().find(|s| s.time && s.numbers.iter().any(|n| n.to == at && !n.in_digits)) else {
        return Vec::new();
    };
    // 周一天气, 几十分钟; 一天天, 有一天, 两天一夜
    let words = starts(&near, at - 1, "一天天")
        || ends(&near, at + 1, "有一天")
        || word_at(&near, at, "天一夜 天两夜").is_some();
    if words || is_before(&near, time.from, "周期拜初大几数头") {
        return Vec::new();
    }
    // 一天到晚
    if all.iter().any(|s| !s.time && s.from < at && s.to > at && s.to > s.from + 2) {
        return Vec::new();
    }
    let mut out: Vec<(usize, usize, i32)> = Vec::new();
    for n in time.numbers.iter().rev().filter(|n| n.to <= at) {
        if out.last().is_some_and(|l| l.0 != from + n.to + 1) {
            break;
        }
        let Some(value) = n.value else { return Vec::new() };
        out.push((from + n.from, from + n.to, value));
    }
    out
}

/// 0 to 99.
fn chinese(n: i32) -> String {
    let one = |n: i32| DIGITS.chars().nth((n - 1) as usize).map(String::from).unwrap_or_default();
    match (n / 10, n % 10) {
        (0, 0) => "零".into(),
        (0, b) => one(b),
        (a, b) => format!("{}十{}", if a > 1 { one(a) } else { String::new() }, one(b)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> impl Iterator<Item = Vec<&'static str>> {
        PHRASES.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).map(|l| l.split('\t').collect())
    }

    /// Whether [phrase] is one of [text]'s, there itself or within a longer one or a length.
    fn found(phrase: &str, text: &str) -> bool {
        let (phrase, text) = (codes(phrase), codes(text));
        let at: Vec<usize> = (0..text.len()).filter(|&i| text[i..].starts_with(&phrase)).collect();
        said(&text).iter().any(|s| at.iter().any(|&i| s.from <= i && i < s.to))
    }

    // @Uat("VO-07")
    #[test]
    fn every_line_holds_in_its_first_example_and_not_in_its_second() {
        let mut wrong = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for r in rows() {
            assert_eq!(4, r.len(), "{r:?}");
            assert!(seen.insert(r[0]), "twice: {}", r[0]);
            if r[1] == "?" {
                continue;
            }
            assert!(r[1].is_empty() || r[3] != "-", "a condition wants an example against it: {}", r[0]);
            let example = if r[2] == "-" { r[0] } else { r[2] };
            if !found(r[0], example) || (r[3] != "-" && found(r[0], r[3])) {
                wrong.push(r.join(" "));
            }
        }
        assert!(wrong.is_empty(), "{}: {}", wrong.len(), wrong.join("\n"));
    }
}
