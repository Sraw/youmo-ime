// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The app's `LayoutTexts` in Chinese, for a platform without Android's resources: a check's findings, an import's question
//! and refusal, 信息.

use youmo_engine::runtime::im;
use youmo_scene::kt::is_whitespace;
use youmo_scene::layout::check::{self, Finding, Report};
use youmo_scene::layout::model::Layout;
use youmo_scene::layout::table_keys;

use crate::custom_layouts::{Import, SHOWN};
use crate::im_keyboards::{self, CustomChoice};

/// By the finding's key: the resource's name after `layout_finding_` where that is another, and its text.
const FINDINGS: [(&str, &str, &str); 34] = [
    ("read", "", "读不进来：%1"),
    ("newer", "", "需要幽默输入法 %1 或更新（min-app）"),
    ("id-length", "", "id「%1」太长：最多 %2 个字符"),
    ("id-built-in", "", "id「%1」和 App 自带的键盘或片段重名，换一个"),
    ("id-prefix", "", "id「%1」是 App 按键名的前缀，换一个"),
    ("name-length", "", "名字（name）要 1–%2 个字符"),
    ("family", "", "family「%1」不认：只能是 letters、grouped、nine、luan17、zhuyin、zhuyin-nine、number、symbols"),
    ("based-on", "", "based-on「%1」不认：只能是 qwerty、k14、k18、nine、luan17、zhuyin、zhuyin-nine、number、symbols"),
    ("too-big", "", "文件 %1 字节，超过 %2 KB"),
    ("too-many-keys", "", "键太多：%1 个，最多 %2"),
    ("commit-long", "", "点按打出的文字太长：一个最多 %1 个字符"),
    ("too-many-commits", "", "打出一段文字的动作太多：%1 个，最多 %2"),
    ("label-long", "", "键「%1」显示的字太长：最多 %2 个字符"),
    ("include", "", "App 没有叫「%1」的片段（include 只能引用 App 自带的）"),
    ("layout-target", "", "「%1」切换到的面板 App 没有"),
    ("base", "", "App 没有这块底稿：%1"),
    ("scene", "", "在「%1」排不出来：%2"),
    ("blank", "", "键「%1」在「%2」什么都不显示（没有字也没有图标）"),
    ("name-no-slash", "", "按键名「%1」不是 App 的：新键的名字写成「布局 id/键 id」"),
    ("name-prefix", "", "按键名「%1」用了 App 的前缀，App 却没有这个键"),
    ("lacks", "", "少了键：%1"),
    ("groups", "", "字母分组不对：%1"),
    ("hidden-chars", "", "%1 里有看不见的字符（控制字符、方向字符、零宽字符或换行）"),
    ("command", "", "键 %1 的 %2 是命令：字母键和空格只能用底稿同一个键上有的命令"),
    ("no-way", "", "没有键能切到%1"),
    ("narrow", "", "键「%1」很窄，可能不好按"),
    ("commits", "", "%1 个键点按打出写死的文字"),
    ("theme-blank", "", "当前主题下这个键什么都不显示：%1"),
    ("unnamed", "", "键「%1」没有按键名（shortcut=）：在 App 里改不了它的长按、上下滑"),
    ("gestures", "", "长按和滑动请在 App 里设：%1 个键上写的不起作用"),
    ("held-letters", "", "%1 是%2的键，长按跟它走，不按这里写的字母；要用这些字母，给它起个自己的键名"),
    ("held-popups", "", "这里写的 popups= 不起作用，跟%1一样"),
    ("pad-lacks", "full_lacks", "数字键盘缺 %1：数字框里打不出来（比如金额的负号、小数点）"),
    ("bottom-left", "", "左下角通常是 %1（和 App 自带的一样）"),
];

const TABLE_NONE: &str = "缺 %1 键，码表不能用；拼音、双拼、英文能用";

const MORE_FINDINGS: [(&str, &str, &str); 9] = [
    ("table-none", "", TABLE_NONE),
    ("table-some", "", "缺 %2 键，%1不能用，还用全键盘"),
    ("row-wide", "", "这一行的键加起来比整行宽，按比例压窄到放得下"),
    ("gap-look", "", "空位（gap）的 look=、class= 不起作用"),
    ("backspace-top", "", "backspace-top 只在展开候选右边那一列成立，这块键盘上一直不成立"),
    ("pad-letters", "", "键「%1」打出的是字母：数字输入框多半不收字母"),
    ("split-scaled", "", "分体时这一行在「%2」有 %1 个键，不是 9 或 10 个，分不成左右两半，只能整行缩小"),
    ("scroll-tight", "", "滑动列太挤：一项不到 20 dp，减少 show= 或加宽"),
    ("expanded-bottom", "", "filter-… 开关和 action:filter-… 只在展开候选底栏起作用，这块键盘上没用"),
];

const NO_BASE: &str = "缺 based-on：从哪块内置键盘改来";

const LACKS: [(&str, &str); 16] = [
    ("backspace", "没有 ⌫：删不了字，打拼音时打错的字母去不掉（不在打字时可以用工具栏的文本编辑面板删）"),
    ("enter", "没有回车：换不了行，也按不了发送、搜索"),
    ("back", "没有返回键：回字母键盘要收起键盘再点输入框；数字输入框里一直是这块"),
    ("panel-back", "没有返回键：回字母键盘要收起键盘再点输入框"),
    ("lang", "没有地球键：换输入法要把长按空格设成切换输入法"),
    ("lang-no-space", "没有地球键：换输入法要把长按空格设成切换输入法；也没有空格，空格长按也用不了"),
    ("space", "没有空格键：打不出空格"),
    ("shift", "没有 Shift：打不出大写"),
    ("digits", "没有数字键 %1"),
    ("pad-digits", "数字输入框里键盘直接是这块，打不出 %1"),
    ("letters", "没有字母 %1（密码框里也用这块键盘）"),
    ("luan17", "没有发 %1 的键：这些键上的音打不出来"),
    ("zhuyin", "没有注音 %1：打不出来"),
    ("nine-side", "没有九键左列的位置：左列不显示"),
    ("symbol-categories", "没有符号分类的位置：分类不显示"),
    ("symbol-grid", "没有符号格子的位置：没有符号可选"),
];

const BOARDS: [(&str, &str); 16] = [
    ("qwerty", "全键盘"),
    ("k14", "14 键"),
    ("k18", "18 键"),
    ("luan17", "乱序17"),
    ("nine", "九键"),
    ("zhuyin", "注音全键盘"),
    ("zhuyin-nine", "注音九键"),
    ("stroke", "笔画"),
    ("number", "数字键盘"),
    ("symbols", "符号面板"),
    ("emoji", "表情"),
    ("emoticon", "颜文字"),
    ("emoji-search", "表情搜索"),
    ("expanded-side", "展开候选"),
    ("number-row", "数字行"),
    ("expanded-bottom", "展开候选底栏"),
];

/// What a keyboard that has not all of Android's lacks: [LACKS]' other words for it.
pub type OwnLacks = [(&'static str, &'static str)];

fn named<'a>(of: &'a [(&str, &'a str)], name: &'a str) -> Option<&'a str> {
    of.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

fn board(id: &str) -> &str {
    named(&BOARDS, id).unwrap_or(id)
}

// in one pass: an argument (the file's own words) is not read for `%1` itself
pub(crate) fn filled(text: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('%') {
        let n = rest[at + 1..].chars().next().and_then(|c| c.to_digit(10));
        out += &rest[..at];
        match n {
            Some(n) => {
                out += args.get((n as usize).wrapping_sub(1)).copied().unwrap_or_default();
                rest = &rest[at + 2..];
            }
            None => {
                out.push('%');
                rest = &rest[at + 1..];
            }
        }
    }
    out + rest
}

// 「是 18 键的键」: spaced only where it begins or ends with a digit or Latin letter
fn spaced(name: &str) -> String {
    let edge = |c: Option<char>| if c.is_some_and(|c| c.is_ascii_alphanumeric()) { " " } else { "" };
    format!("{}{name}{}", edge(name.chars().next()), edge(name.chars().next_back()))
}

fn words(f: &Finding, own: &OwnLacks) -> String {
    let arg = |i: usize| f.args.get(i).map_or("", String::as_str);
    let text = FINDINGS.iter().chain(&MORE_FINDINGS).find(|(k, ..)| *k == f.key).map(|(.., t)| *t);
    let Some(text) = text else { return std::iter::once(&f.key).chain(&f.args).cloned().collect::<Vec<_>>().join(" ") };
    match f.key.as_str() {
        "based-on" if arg(0).is_empty() => NO_BASE.into(),
        "too-big" => filled(text, &[arg(0), &(arg(1).parse::<u64>().unwrap_or(0) / 1024).to_string()]),
        "no-way" => {
            let to = |b: &String| match b.as_str() {
                "Number" => "数字键盘".to_string(),
                "Symbol" => "符号面板".into(),
                b => b.into(),
            };
            filled(text, &[&f.args.iter().map(to).collect::<Vec<_>>().join("、")])
        }
        "held-letters" => filled(text, &[arg(0), &spaced(board(arg(1)))]),
        "held-popups" => filled(text, &[&spaced(board(arg(0)))]),
        "pad-lacks" => filled(text, &[arg(1)]),
        "lacks" => match named(own, arg(0)).or_else(|| named(&LACKS, arg(0))) {
            Some(t) => filled(t, &[arg(1)]),
            None => filled(text, &[&f.args.join(" ")]),
        },
        "base" => filled(text, &[board(arg(0))]),
        "bottom-left" => {
            let role = |r: &str| match r {
                "symbols" => "符".to_string(),
                "back" => "返回".into(),
                "numbers" => "123".into(),
                r => r.into(),
            };
            let roles: Vec<String> = arg(0).split(' ').filter(|r| !r.is_empty()).map(role).collect();
            filled(text, &[&roles.join("、")])
        }
        "table-none" => table_none(arg(0)),
        "table-some" => filled(text, &[table_name(arg(0)), &table_keys::said(arg(1))]),
        _ => filled(text, &[arg(0), arg(1)]),
    }
}

pub(crate) fn table_name(im: &str) -> &str {
    match im {
        im::WUBI => "五笔",
        im::CANGJIE => "仓颉",
        im::ZIRANMA => "自然码",
        im::ERBI => "二笔",
        im::WUBI_PINYIN => "五笔拼音",
        im => im,
    }
}

/// Said of the tables' greyed row in 用在… too.
pub fn table_none(lacks: &str) -> String {
    filled(TABLE_NONE, &[&table_keys::said(lacks)])
}

/// Said of one table's greyed row in 用在….
pub(crate) fn table_lacks(lacks: &str) -> String {
    format!("缺 {} 键", table_keys::said(lacks))
}

/// The tables' row in 用在…, naming those that keep the full keyboard and what they lack.
pub fn tables_name(name: &str, layout: &CustomChoice) -> String {
    let lacking = im::TABLES.iter().filter_map(|t| {
        let lacks = im_keyboards::table_lacks(t, layout);
        (!lacks.is_empty()).then(|| format!("{}缺 {}", table_name(t), table_keys::said(&lacks)))
    });
    let lacking: Vec<String> = lacking.collect();
    if lacking.is_empty() { name.into() } else { format!("{name}（{}，还用全键盘）", lacking.join("；")) }
}

/// With its line where it has one (`第 12 行：…`).
pub fn finding(f: &Finding, own: &OwnLacks) -> String {
    if f.line > 0 { format!("第 {} 行：{}", f.line, words(f, own)) } else { words(f, own) }
}

/// [crate::custom_layouts::Verdict::Refused]'s.
pub fn refused(errors: &[Finding], more: usize, own: &OwnLacks) -> String {
    let mut lines: Vec<String> = errors.iter().map(|f| format!("· {}", finding(f, own))).collect();
    if more > 0 {
        lines.push(format!("……还有 {more} 条"));
    }
    lines.join("\n")
}

fn meta(layout: &Layout) -> Vec<String> {
    let Some(m) = &layout.meta else { return Vec::new() };
    [("作者", &m.author), ("版本", &m.version), ("许可", &m.license), ("说明", &m.description)]
        .into_iter()
        .filter_map(|(label, v)| Some((label, check::plain(v.as_ref()?))))
        .filter(|(_, v)| !v.chars().all(is_whitespace))
        .map(|(label, v)| format!("{label}：{v}"))
        .collect()
}

fn typed(commits: &[String]) -> String {
    let listed = commits.iter().take(SHOWN).map(|c| format!("「{c}」")).collect::<Vec<_>>().join("、");
    if commits.len() > SHOWN { format!("{listed}，还有 {} 个", commits.len() - SHOWN) } else { listed }
}

// all but the commits' (their own line above)
fn warnings(report: &Report, own: &OwnLacks) -> Option<String> {
    let each: Vec<String> =
        report.warnings.iter().filter(|f| f.key != "commits").map(|f| format!("\n· {}", finding(f, own))).collect();
    (!each.is_empty()).then(|| format!("注意：{}", each.concat()))
}

/// An import's question. `back`: what the input methods on the one replaced that cannot type on this go back to;
/// `uses`: where it may be used, and what it does not do here.
pub fn confirm(ok: &Import, back: Option<String>, uses: Vec<String>, own: &OwnLacks) -> String {
    let mut out = Vec::new();
    if let Some(old) = &ok.replaces {
        let versions = old.version.as_ref().zip(ok.layout.meta.as_ref().and_then(|m| m.version.as_ref()));
        let versions = versions.map_or(String::new(), |(a, b)| format!("{} → {}", check::plain(a), check::plain(b)));
        out.push(format!("替换已有的『{}』{versions}", old.name));
    }
    out.extend(back);
    out.extend(meta(&ok.layout));
    out.extend(uses);
    if !ok.report.commits.is_empty() {
        let n = ok.report.commits.len();
        out.push(format!("这个布局里有 {n} 个键会直接打出写好的文字：{}", typed(&ok.report.commits)));
    }
    out.extend(warnings(&ok.report, own));
    out.join("\n")
}

/// 信息; `report`: not strict, as a restored one is taken.
pub fn info(layout: &Layout, report: &Report, uses: Vec<String>, own: &OwnLacks) -> String {
    let mut out = meta(layout);
    out.extend(uses);
    if !report.commits.is_empty() {
        out.push(format!("直接打出写好的文字的键：{}", typed(&report.commits)));
    }
    out.extend(warnings(report, own));
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resource(name: &str) -> String {
        static XML: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let xml = XML.get_or_init(|| {
            let res = "../../../app/src/main/res/values-zh-rCN/strings.xml";
            std::fs::read_to_string(format!("{}/{res}", env!("CARGO_MANIFEST_DIR"))).unwrap()
        });
        let from = xml.split_once(&format!("<string name=\"{name}\">")).unwrap_or_else(|| panic!("no {name}")).1;
        from.split_once("</string>").unwrap().0.replace("$s", "").replace("$d", "")
    }

    #[test]
    fn the_findings_words_are_androids() {
        for (key, name, text) in FINDINGS.iter().chain(&MORE_FINDINGS) {
            let name = if name.is_empty() { key.replace('-', "_") } else { name.to_string() };
            assert_eq!(resource(&format!("layout_finding_{name}")), *text);
        }
        assert_eq!(resource("layout_finding_based_on_missing"), NO_BASE);
        for (key, text) in LACKS {
            assert_eq!(resource(&format!("layout_lacks_{}", key.replace('-', "_"))), text);
        }
    }

    #[test]
    fn a_finding_is_said_with_its_line_and_its_arguments_as_they_are() {
        let said = |line, key: &str, args: &[&str]| {
            finding(&Finding::new(line, key, args.iter().map(|a| a.to_string()).collect()), &[("lang", "没有地球键")])
        };
        assert_eq!(said(12, "too-big", &["140000", "131072"]), "第 12 行：文件 140000 字节，超过 128 KB");
        assert_eq!(said(0, "gestures", &["3"]), "长按和滑动请在 App 里设：3 个键上写的不起作用");
        assert_eq!(said(0, "table-none", &["c;"]), "缺 C、; 键，码表不能用；拼音、双拼、英文能用");
        assert_eq!(said(0, "table-some", &["engine-erbi", ";*"]), "缺 ;、* 键，二笔不能用，还用全键盘");
        assert_eq!(said(0, "held-popups", &["nine"]), "这里写的 popups= 不起作用，跟九键一样");
        assert_eq!(said(0, "blank", &["%2", "x"]), "键「%2」在「x」什么都不显示（没有字也没有图标）");
        assert_eq!(said(0, "lacks", &["lang"]), "没有地球键");
        assert_eq!(said(0, "lacks", &["digits", "1 2"]), "没有数字键 1 2");
        assert_eq!(said(0, "lacks", &["ear", "1"]), "少了键：ear 1");
        assert_eq!(said(0, "bottom-left", &["symbols numbers"]), "左下角通常是 符、123（和 App 自带的一样）");
        assert_eq!(said(0, "based-on", &[""]), NO_BASE);
        assert_eq!(said(0, "later", &["a"]), "later a");
    }
}
