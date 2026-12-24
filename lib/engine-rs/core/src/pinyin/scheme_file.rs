// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 双拼 schemes as text: fcitx5's `sp.dat`, 百度's and 搜狗's `.ini`, or bare `拼音=键` lines, read by what each line
//! says and not by its section; checked, and written in fcitx5's form with an id.

use super::shuangpin::{BUILT_IN, finals_in_order};
use super::spelling_index::{INITIALS, U_IS_V, split};
use super::{ShuangpinScheme, syllables};
use std::collections::BTreeMap;
use std::fmt;

pub const MOST_BYTES: usize = 64 << 10;
pub const MOST_LINES: usize = 2000;
pub const MOST_NAME: usize = 20;
/// Keys of one initial or final, and codes written out for one syllable.
const MOST_KEYS: usize = 4;
const MOST_CODES: usize = 8;
/// Syllables of one code: more is a mistake in the file.
const MOST_SHARED: usize = 8;

/// 0.4's 双拼 schemes and 搜狗's, added with a tap: id (libime's name, which their learning goes by), name, and the
/// table as [ShuangpinScheme::new] takes it.
const READY: [(&str, &str, &str, &str); 6] = [
    (
        "ABC",
        "智能ABC",
        "zh=a ch=e sh=v ai=l an=j ang=h ao=k ei=q en=f eng=g er=r ia=d ian=w iang=t iao=z ie=x in=c ing=y iong=s iu=r \
         ong=s ou=b ua=d uai=c uan=p uang=t ue=m ui=m un=n uo=o ve=m",
        "o",
    ),
    (
        "PinyinJiajia",
        "拼音加加",
        "zh=v ch=u sh=i ai=s an=f ang=g ao=d ei=w en=r eng=t er=q ia=b ian=j iang=h iao=k ie=m in=l ing=q iong=y iu=n \
         ong=y ou=p ua=b uai=x uan=c uang=h ue=x ui=v un=z uo=o ve=x",
        "o*",
    ),
    (
        "Ziguang",
        "紫光",
        "zh=u ch=a sh=i ai=p an=r ang=s ao=q ei=k en=w eng=t er=j ia=x ian=f iang=g iao=b ie=d in=y ing=; iong=h iu=j \
         ong=h ou=z ua=x uai=y uan=l uang=g ue=n ui=n un=m uo=o ve=n",
        "o",
    ),
    (
        "GB Standard",
        "国标",
        "zh=v ch=i sh=u ai=k an=f ang=g ao=c ei=b en=r eng=h er=l ia=q ian=d iang=n iao=m ie=t in=l ing=j iong=s iu=y \
         ong=s ou=p ua=q uai=y uan=w uang=n ue=x ui=v un=z uo=o ve=x",
        "a",
    ),
    (
        "Zhongwenzhixing",
        "中文之星",
        "zh=v ch=u sh=i ai=s an=f ang=g ao=d ei=w en=r eng=t er=q ia=b ian=j iang=h iao=k ie=m in=l ing=q iong=y iu=n \
         ong=y ou=p ua=b uai=x uan=c uang=h ue=x ui=v un=z uo=o ve=x",
        "o",
    ),
    (
        "Sogou",
        "搜狗",
        "zh=v ch=i sh=u ai=l an=j ang=h ao=k ei=z en=f eng=g er=r ia=w ian=m iang=d iao=c ie=x in=n ing=; iong=s iu=q \
         ong=s ou=b ua=w uai=y uan=r uang=d ue=t ui=v un=p uo=o ve=t v=y",
        "o",
    ),
];

/// What the app calls its own five.
const BUILT_IN_NAMES: [(&str, &str); 5] =
    [("ZIRANMA", "自然码"), ("MICROSOFT", "微软"), ("XIAOHE", "小鹤"), ("SHOUDAO", "首道"), ("LUAN17", "乱序17")];

/// A scheme's keys as text, one way of writing them for the same keys: initials and finals that type themselves alone
/// left out, all in a fixed order. The id of an imported scheme is made of it, so its form never changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemeKeys {
    // `ShuangpinScheme::new`'s three
    keys: String,
    zero: String,
    alone: String,
}

impl SchemeKeys {
    fn of(parts: &[(String, String)], zero: &str, alone: &[(String, Vec<String>)]) -> SchemeKeys {
        let mut keys: Vec<String> = Vec::new();
        for part in INITIALS.iter().chain(finals_in_order()) {
            let Some((_, k)) = parts.iter().find(|(p, _)| p == part) else { continue };
            if k != part {
                keys.extend(k.chars().map(|k| format!("{part}={k}")));
            }
        }
        let mut leads: Vec<char> = Vec::new();
        for c in zero.chars().filter(|c| *c != '*') {
            if !leads.contains(&c) {
                leads.push(c);
            }
        }
        let zero = leads.into_iter().chain(zero.contains('*').then_some('*')).collect();
        let mut alone: Vec<_> = alone.iter().collect();
        alone.sort_by_key(|(s, _)| syllables().id(s));
        let alone: Vec<String> = alone.iter().flat_map(|(s, c)| c.iter().map(move |c| format!("{s}={c}"))).collect();
        SchemeKeys { keys: keys.join(" "), zero, alone: alone.join(" ") }
    }

    fn of_table(keys: &str, zero: &str, alone: &str) -> SchemeKeys {
        let mut parts: Vec<(String, String)> = Vec::new();
        for (part, key) in keys.split(' ').filter_map(|e| e.split_once('=')) {
            add(&mut parts, part).push_str(key);
        }
        let mut codes: Vec<(String, Vec<String>)> = Vec::new();
        for (syllable, code) in alone.split(' ').filter_map(|e| e.split_once('=')) {
            add(&mut codes, syllable).push(code.to_string());
        }
        SchemeKeys::of(&parts, zero, &codes)
    }

    /// A scheme of the app's own by its name (`XIAOHE`).
    pub fn built_in(name: &str) -> Option<SchemeKeys> {
        BUILT_IN.iter().find(|(n, ..)| *n == name).map(|(_, k, z, a)| SchemeKeys::of_table(k, z, a))
    }

    pub fn ready(id: &str) -> Option<SchemeKeys> {
        READY.iter().find(|(i, ..)| *i == id).map(|(_, _, k, z)| SchemeKeys::of_table(k, z, ""))
    }

    pub fn scheme(&self) -> ShuangpinScheme {
        ShuangpinScheme::new(&self.keys, &self.zero, &self.alone).expect("checked as it was read")
    }

    /// The name of the app's own scheme with these very keys.
    pub fn same_as_built_in(&self) -> Option<&'static str> {
        BUILT_IN.iter().map(|(n, ..)| *n).find(|n| SchemeKeys::built_in(n).as_ref() == Some(self))
    }

    /// FNV-1a over [body](Self::body).
    pub fn hash(&self) -> u64 {
        self.body().bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }

    /// The sections after `[方案]`.
    fn body(&self) -> String {
        let mut out = String::new();
        if !self.zero.is_empty() {
            out.push_str(&format!("[零声母标识]\n={}\n", self.zero));
        }
        let entries = |of: &str| -> Vec<(String, String)> {
            of.split(' ').filter_map(|e| e.split_once('=')).map(|(p, k)| (p.into(), k.to_ascii_uppercase())).collect()
        };
        let (initials, finals): (Vec<_>, Vec<_>) =
            entries(&self.keys).into_iter().partition(|(p, _)| INITIALS.contains(&p.as_str()));
        for (section, entries) in [("声母", initials), ("韵母", finals), ("音节", entries(&self.alone))] {
            if !entries.is_empty() {
                out.push_str(&format!("[{section}]\n"));
                entries.iter().for_each(|(p, k)| out.push_str(&format!("{p}={k}\n")));
            }
        }
        out
    }

    /// The whole file. fcitx5 takes one named as its own schemes are for those, so such a name says 自定义 after it.
    pub fn write(&self, name: &str, id: &str) -> String {
        let name = if FCITX_NAMES.contains(&name) { format!("{name}{CUSTOM}") } else { name.to_string() };
        format!("[方案]\n方案名称={name}\n编号={id}\n{}", self.body())
    }
}

const FCITX_NAMES: [&str; 7] = ["自然码", "微软", "紫光", "拼音加加", "中文之星", "智能ABC", "小鹤"];
const CUSTOM: &str = "（自定义）";

/// 现成的方案: ids and names.
pub fn ready_made() -> impl Iterator<Item = (&'static str, &'static str)> {
    READY.iter().map(|(id, name, ..)| (*id, *name))
}

/// The name an app's own scheme (`XIAOHE`) is shown by.
pub fn built_in_name(name: &str) -> &'static str {
    BUILT_IN_NAMES.iter().find(|(n, _)| *n == name).map_or("", |(_, shown)| shown)
}

/// A user's scheme's id: `own-` and 8 hex digits, or one of [ready_made]'s. Never a path.
pub fn is_id(id: &str) -> bool {
    ready_made().any(|(i, _)| i == id)
        || id
            .strip_prefix("own-")
            .is_some_and(|h| h.len() == 8 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// [name] as kept: one line, at most [MOST_NAME] characters, no control or direction marks; None where nothing is left.
pub fn clean_name(name: &str) -> Option<String> {
    let hidden = |c: &char| {
        c.is_control()
            || matches!(*c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
    };
    let kept: String = name.chars().filter(|c| !hidden(c)).collect();
    let kept: String = kept.trim().chars().take(MOST_NAME).collect();
    let kept = kept.trim_end();
    (!kept.is_empty()).then(|| kept.to_string())
}

/// Why nothing was read, said as the settings page says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemeError {
    TooLarge,
    NotUtf8,
    NotText,
    Rime,
    Registry,
    Empty,
    /// The line and what it said.
    BadKey(usize, String),
    /// An initial or final on no key, the syllables it leaves untyped, and its line where one went unused.
    Missing(String, Vec<String>, Option<Skipped>),
    /// A code and its syllables.
    Crowded(String, Vec<String>),
}

const HOW: &str = "小鹤、自然码、微软、智能 ABC 等 App 里就有；自己改过的，按「声母=键、韵母=键」写成文字再导入。";

impl fmt::Display for SchemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchemeError::TooLarge => write!(f, "文件太大，不像双拼方案（最多 64 KB、2000 行）"),
            SchemeError::NotUtf8 => write!(f, "文字的编码读不了，请另存为 UTF-8 再导入"),
            SchemeError::NotText => write!(f, "这不是文字文件"),
            SchemeError::Rime => {
                write!(f, "这是 Rime 的方案文件，写的是替换规则，不是键位表，读不了。{HOW}")
            }
            SchemeError::Registry => {
                write!(f, "这是微软拼音存在注册表里的方案，不是键位表，读不了。{HOW}")
            }
            SchemeError::Empty => write!(f, "里面没有双拼的键位，要一行一个「声母=键」或「韵母=键」"),
            SchemeError::BadKey(line, said) => write!(f, "第 {line} 行：{said} 的键只能是字母或 ;"),
            SchemeError::Missing(part, untyped, line) => {
                if let Some(s) = line {
                    write!(f, "第 {} 行没用上：{}。", s.line, s.why)?;
                }
                let n = untyped.len();
                let some: Vec<&str> = untyped.iter().take(3).map(String::as_str).collect();
                let all = if n > some.len() { format!("等 {n} 个音") } else { String::new() };
                write!(f, "{part} 没有写在哪个键，{} {all}打不出", some.join("、"))
            }
            SchemeError::Crowded(code, of) => {
                let some: Vec<&str> = of.iter().take(3).map(String::as_str).collect();
                let more = if of.len() > some.len() { " 等" } else { "" };
                write!(
                    f,
                    "{} 这两个键对应 {} 个音（{}{more}），多半是写错了",
                    code.to_ascii_uppercase(),
                    of.len(),
                    some.join("、")
                )
            }
        }
    }
}

/// A line left out, by its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub line: usize,
    pub why: String,
    /// The initial or final it was of.
    part: String,
}

/// A scheme read from text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemeRead {
    pub name: Option<String>,
    /// The file's, where it is one ([is_id]).
    pub id: Option<String>,
    pub keys: SchemeKeys,
    pub skipped: Vec<Skipped>,
    /// Initial-less syllables the file types by nothing, typed after o.
    pub led_by_o: Vec<String>,
    /// Codes of two syllables or more.
    pub shared: usize,
}

impl SchemeRead {
    /// What to know before importing it, a line each.
    pub fn notes(&self) -> Vec<String> {
        const SHOWN: usize = 5;
        let mut out: Vec<String> =
            self.skipped.iter().take(SHOWN).map(|s| format!("第 {} 行没用上：{}", s.line, s.why)).collect();
        if self.skipped.len() > SHOWN {
            out.push(format!("一共 {} 行没用上", self.skipped.len()));
        }
        if !self.led_by_o.is_empty() {
            out.push(format!("{} 没写怎么打，按 o 加韵母打", self.led_by_o.join("、")));
        }
        if self.shared > 0 {
            out.push(format!("有 {} 个编码对应两个以上的音，由整句判断", self.shared));
        }
        out
    }
}

// the value kept under [key], made at its first use
fn add<'a, T: Default>(to: &'a mut Vec<(String, T)>, key: &str) -> &'a mut T {
    let at = to.iter().position(|(k, _)| k == key).unwrap_or_else(|| {
        to.push((key.to_string(), T::default()));
        to.len() - 1
    });
    &mut to[at].1
}

fn is_key(c: char) -> bool {
    c.is_ascii_lowercase() || c == ';'
}

fn decoded(bytes: &[u8]) -> Result<String, SchemeError> {
    if bytes.len() > MOST_BYTES {
        return Err(SchemeError::TooLarge);
    }
    let wide = |of: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|b| of([b[0], b[1]])).collect();
        String::from_utf16(&units).map_err(|_| SchemeError::NotText)
    };
    let text = match bytes {
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes)?,
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes)?,
        _ if bytes.contains(&0) => return Err(SchemeError::NotText),
        _ => String::from_utf8(bytes.to_vec()).map_err(|_| SchemeError::NotUtf8)?,
    };
    if text.contains('\0') {
        return Err(SchemeError::NotText);
    }
    Ok(text)
}

/// The scheme in a file's [bytes].
pub fn read(bytes: &[u8]) -> Result<SchemeRead, SchemeError> {
    let text = decoded(bytes)?;
    if text.lines().count() > MOST_LINES {
        return Err(SchemeError::TooLarge);
    }
    if text.contains("xform/") || text.contains("schema_id:") {
        return Err(SchemeError::Rime);
    }
    if text.contains("Windows Registry Editor") || text.contains("REGEDIT4") || text.contains("DoublePinyinScheme") {
        return Err(SchemeError::Registry);
    }
    let mut file = File::default();
    for (i, line) in text.lines().enumerate() {
        file.line(i + 1, line.trim_start_matches('\u{FEFF}').trim())?;
    }
    file.finish()
}

#[derive(Default)]
struct File {
    name: Option<String>,
    id: Option<String>,
    zero: Option<String>,
    parts: Vec<(String, String)>,
    alone: Vec<(String, Vec<String>)>,
    skipped: Vec<Skipped>,
}

impl File {
    fn line(&mut self, number: usize, line: &str) -> Result<(), SchemeError> {
        if line.is_empty() || line.starts_with(['#', ';', '[']) {
            return Ok(());
        }
        let Some((left, right)) = line.split_once(['=', '＝']) else {
            self.skip(number, "", format!("「{}」不是「拼音=键」", shown(line)));
            return Ok(());
        };
        let (left, right) = (left.trim(), right.trim());
        match left {
            "方案名称" | "title" | "name" => {
                let named = right.strip_suffix(CUSTOM).filter(|n| FCITX_NAMES.contains(n)).unwrap_or(right);
                self.name = clean_name(named);
                return Ok(());
            }
            "编号" => {
                self.id = is_id(right).then(|| right.to_string());
                return Ok(());
            }
            _ => {}
        }
        let part = left.to_lowercase().replace("u:", "v").replace('ü', "v");
        let keys: Vec<char> = right.to_lowercase().replace('；', ";").chars().collect();
        let bad = || SchemeError::BadKey(number, shown(line));
        if matches!(part.as_str(), "" | "零声母" | "empty") {
            if !keys.iter().all(|&c| is_key(c) || c == '*') {
                return Err(bad());
            }
            if !keys.is_empty() {
                self.zero = Some(keys.iter().take(MOST_KEYS + 1).collect());
            }
            return Ok(());
        }
        // 各家 write lüe either way; the syllables spell it lve
        let whole = if syllables().id(&part) < 0 { part.replace("ue", "ve") } else { part.clone() };
        let is_syllable = syllables().id(&whole) >= 0 && split(&whole).is_some();
        let is_part = INITIALS.contains(&part.as_str())
            || finals_in_order().contains(&part.as_str())
            || matches!(part.as_str(), "vn" | "van");
        if !is_syllable && !is_part {
            self.skip(number, "", format!("没有 {} 这个音", shown(left)));
            return Ok(());
        }
        let (full, n) = match keys.len() {
            1 if is_part => {
                let k = add(&mut self.parts, &part);
                if !is_key(keys[0]) {
                    return Err(bad());
                }
                if k.contains(keys[0]) {
                    return Ok(());
                }
                let full = k.len() >= MOST_KEYS;
                if !full {
                    k.push(keys[0]);
                }
                (full, MOST_KEYS)
            }
            2 if is_syllable => {
                let code: String = keys.iter().collect();
                if !keys.iter().all(|&c| is_key(c)) {
                    return Err(bad());
                }
                let codes = add(&mut self.alone, &whole);
                if codes.contains(&code) {
                    return Ok(());
                }
                let full = codes.len() >= MOST_CODES;
                if !full {
                    codes.push(code);
                }
                (full, MOST_CODES)
            }
            _ => {
                let one = if is_part && !is_syllable { "一个键" } else { "一个键，整个音节是两个键" };
                self.skip(number, &part, format!("{} 的键不对，声母、韵母是{one}", shown(left)));
                return Ok(());
            }
        };
        if full {
            self.skip(number, &part, format!("{} 已经有 {n} 种打法", shown(left)));
        }
        Ok(())
    }

    fn skip(&mut self, line: usize, part: &str, why: String) {
        self.skipped.push(Skipped { line, why, part: part.into() });
    }

    fn keys_of(&self, part: &str) -> Option<&String> {
        self.parts.iter().find(|(p, _)| p == part).map(|(_, k)| k)
    }

    fn finish(mut self) -> Result<SchemeRead, SchemeError> {
        if self.parts.is_empty() && self.alone.is_empty() {
            return Err(SchemeError::Empty);
        }
        self.u_umlaut();
        let mut led_by_o = Vec::new();
        self.zero_initials(&mut led_by_o);
        let keys = SchemeKeys::of(&self.parts, self.zero.as_deref().unwrap_or(""), &self.alone);
        let scheme = keys.scheme();
        missing(&scheme, &self.skipped)?;
        let shared = shared(&scheme)?;
        Ok(SchemeRead { name: self.name, id: self.id, keys, skipped: self.skipped, led_by_o, shared })
    }

    // ue and ve, un and vn, uan and van: one for the other where only one is said; said apart, the ü ones are j, q, x
    // and y's as well
    fn u_umlaut(&mut self) {
        for (u, v) in [("ue", "ve"), ("un", "vn"), ("uan", "van")] {
            match (self.keys_of(u).cloned(), self.keys_of(v).cloned()) {
                (Some(k), None) if v == "ve" => add(&mut self.parts, v).push_str(&k),
                (None, Some(k)) => add(&mut self.parts, u).push_str(&k),
                (Some(a), Some(b)) if v != "ve" && a != b => {
                    for i in U_IS_V {
                        let initial = self.keys_of(i).cloned().unwrap_or_else(|| i.to_string());
                        let codes = add(&mut self.alone, &format!("{i}{u}"));
                        for code in initial.chars().flat_map(|i| b.chars().map(move |f| format!("{i}{f}"))) {
                            if codes.len() < MOST_CODES && !codes.contains(&code) {
                                codes.push(code);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.parts.retain(|(p, _)| p != "vn" && p != "van");
    }

    // no 零声母 line: the syllables written out, and any other after o
    fn zero_initials(&mut self, led_by_o: &mut Vec<String>) {
        let s = syllables();
        let zero: Vec<&str> = (0..s.count() as i32)
            .map(|i| s.spelling(i))
            .filter(|s| split(s).is_some_and(|(i, _)| i.is_empty()))
            .collect();
        let written = |file: &File, s: &str| file.alone.iter().any(|(a, _)| a == s);
        if self.zero.is_none() {
            if !zero.iter().any(|s| written(self, s)) {
                self.zero = Some("o".to_string());
            } else {
                for f in zero.iter().filter(|s| !written(self, s)).copied().collect::<Vec<_>>() {
                    let keys =
                        self.keys_of(f).cloned().unwrap_or_else(|| if f.len() == 1 { f.into() } else { String::new() });
                    if !keys.is_empty() {
                        *add(&mut self.alone, f) = keys.chars().map(|k| format!("o{k}")).collect();
                        led_by_o.push(f.to_string());
                    }
                }
            }
        }
        if self.zero.as_ref().is_some_and(|z| z.contains('*')) {
            return;
        }
        // er is no other syllable's final: a file may leave it out, typed as it is spelt
        for f in zero.into_iter().filter(|f| f.len() == 2) {
            if self.keys_of(f).is_none() && !written(self, f) {
                add(&mut self.alone, f).push(f.to_string());
            }
        }
    }
}

// a line of the file in a message: its start
fn shown(text: &str) -> String {
    let start: String = text.chars().filter(|c| !c.is_control()).take(16).collect();
    if text.chars().count() > 16 { format!("{start}…") } else { start }
}

// each syllable with its codes
fn typed(scheme: &ShuangpinScheme) -> Vec<(&'static str, Vec<String>)> {
    let s = syllables();
    let of = |id: i32| {
        let spelling = s.spelling(id);
        let (init, fin) = split(spelling)?;
        let mut codes = scheme.codes(init, fin);
        codes.extend(scheme.encode(id));
        Some((spelling, codes))
    };
    (0..s.count() as i32).filter_map(of).collect()
}

fn missing(scheme: &ShuangpinScheme, skipped: &[Skipped]) -> Result<(), SchemeError> {
    let typed = typed(scheme);
    let mut untyped = typed.iter().filter(|(_, c)| c.is_empty()).map(|(s, _)| *s);
    let Some(first) = untyped.next() else { return Ok(()) };
    let (init, fin) = split(first).expect("initial plus final");
    let by_initial = scheme.initial_keys(init).is_empty() && !init.is_empty();
    let part = if by_initial { init } else { fin };
    let of = |s: &&str| split(s).is_some_and(|(i, f)| if by_initial { i == part } else { f == part });
    let all = std::iter::once(first).chain(untyped).filter(of).map(str::to_string).collect();
    // a file may say ue of ve
    let line = skipped.iter().find(|s| s.part == part || s.part.replace("ue", "ve") == part);
    Err(SchemeError::Missing(part.to_string(), all, line.cloned()))
}

fn shared(scheme: &ShuangpinScheme) -> Result<usize, SchemeError> {
    let mut by_code: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (syllable, codes) in typed(scheme) {
        for code in codes {
            let of = by_code.entry(code).or_default();
            if of.last().is_none_or(|s| s != syllable) {
                of.push(syllable.to_string());
            }
        }
    }
    if let Some((code, of)) = by_code.iter().find(|(_, of)| of.len() > MOST_SHARED) {
        return Err(SchemeError::Crowded(code.clone(), of.clone()));
    }
    Ok(by_code.values().filter(|of| of.len() > 1).count())
}

/// What a key types, for a key map: zh, ch, sh and any initial moved onto it, then its finals (ü as v).
pub fn legend(scheme: &ShuangpinScheme, key: char) -> (Vec<&'static str>, Vec<&'static str>) {
    let own = |p: &str| p.chars().eq([key]);
    let initials = scheme.initials_on(key).into_iter().filter(|i| !own(i)).collect();
    // ue and ve are one final where both are on the key
    let mut finals: Vec<&str> = scheme.finals_on(key).into_iter().filter(|f| !own(f)).collect();
    if finals.contains(&"ue") {
        finals.retain(|f| *f != "ve");
    }
    (initials, finals)
}

/// How initial-less syllables are typed, for the line under a key map: `安 oj`, by the scheme's first way.
pub fn zero_ways(scheme: &ShuangpinScheme) -> Vec<(&'static str, String)> {
    let s = syllables();
    let bare = |id: &i32| split(s.spelling(*id)).is_some_and(|(i, _)| i.is_empty());
    (0..s.count() as i32).filter(bare).filter_map(|id| Some((s.spelling(id), scheme.encode(id)?))).collect()
}

#[cfg(test)]
#[path = "scheme_file_tests.rs"]
mod tests;
