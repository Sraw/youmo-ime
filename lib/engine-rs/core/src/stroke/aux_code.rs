// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 辅助码: each character's shape codes, a letter or a few, which 笔画筛选's filter keeps the first character by
//! once the user has asked for them (形, or `` ` ``). One text format for the table the app carries (自然码, 万象's
//! `ZRM-wanxiang.txt`) and one the user imports: UTF-8, a character a line and its codes after a `=`, a tab or spaces,
//! several codes on one line or on as many.

use crate::pinyin::NineKeyLetters;
use crate::text::picked::whole_text;
use std::rc::Rc;

/// Which table the codes are read from: the setting `AuxCode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AuxScheme {
    #[default]
    Off,
    /// 自然码辅助码, the one table in the app itself; the rest below are the text pack's (v5 on).
    Ziranma,
    /// 魔然's own division of 自然码's codes.
    Moran,
    Moqi,
    /// 鹤形, 小鹤音形's shape half.
    Hexing,
    /// 虎码's first and last roots.
    Huma,
    /// The first two letters of 五笔's full codes.
    Wubi86,
    Wubi98,
    /// The user's, imported into the user directory.
    Imported,
}

impl AuxScheme {
    pub const ALL: [AuxScheme; 9] = [
        AuxScheme::Off,
        AuxScheme::Ziranma,
        AuxScheme::Moran,
        AuxScheme::Moqi,
        AuxScheme::Hexing,
        AuxScheme::Huma,
        AuxScheme::Wubi86,
        AuxScheme::Wubi98,
        AuxScheme::Imported,
    ];

    pub fn key(self) -> &'static str {
        match self {
            AuxScheme::Off => "Off",
            AuxScheme::Ziranma => "Ziranma",
            AuxScheme::Moran => "Moran",
            AuxScheme::Moqi => "Moqi",
            AuxScheme::Hexing => "Hexing",
            AuxScheme::Huma => "Huma",
            AuxScheme::Wubi86 => "Wubi86",
            AuxScheme::Wubi98 => "Wubi98",
            AuxScheme::Imported => "Imported",
        }
    }

    /// Anything unknown is [Off](Self::Off).
    pub fn of(key: &str) -> Self {
        Self::ALL.into_iter().find(|s| s.key() == key).unwrap_or_default()
    }

    /// Its table among the engine's files; None for the user's own and for none. The pack's are under `engine/table/`,
    /// which apps before 0.8.1 take as a text pack's too: they refuse a pack with a file anywhere new.
    pub fn file(self) -> Option<&'static str> {
        match self {
            AuxScheme::Off | AuxScheme::Imported => None,
            AuxScheme::Ziranma => Some(BUILT_IN),
            AuxScheme::Moran => Some("engine/table/auxcode-moran.data"),
            AuxScheme::Moqi => Some("engine/table/auxcode-moqi.data"),
            AuxScheme::Hexing => Some("engine/table/auxcode-hexing.data"),
            AuxScheme::Huma => Some("engine/table/auxcode-huma.data"),
            AuxScheme::Wubi86 => Some("engine/table/auxcode-wubi86.data"),
            AuxScheme::Wubi98 => Some("engine/table/auxcode-wubi98.data"),
        }
    }

    /// The schemes whose table is the text pack's and which a pack does not have, [has] asked for each file.
    pub fn lacking(has: impl Fn(&str) -> bool) -> Vec<AuxScheme> {
        let packed = |s: &AuxScheme| *s != AuxScheme::Ziranma && s.file().is_some_and(|f| !has(f));
        Self::ALL.into_iter().filter(packed).collect()
    }
}

/// How a keyboard's keys type a code's letters.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum AuxKeys {
    /// Each letter by its own key, or by a grouped key it is on.
    #[default]
    Letters,
    /// 乱序17: a letter by the key labelled with the initial it stands for, shown as that key's whole label.
    Luan17,
    /// The nine keys, pinyin's by the user's own letters or 双拼's: a letter by the key it is on, none on no key.
    Nine(NineKeyLetters),
}

impl AuxKeys {
    /// The letters the key [c] (a–z) types.
    pub fn letters(&self, c: u16) -> Vec<u16> {
        let on_key = match self {
            AuxKeys::Letters | AuxKeys::Nine(_) => None,
            AuxKeys::Luan17 => LUAN17_KEYS.iter().find(|k| u16::from(k.0) == c),
        };
        // a hardware key 乱序17 has not is the letter itself
        on_key.map_or_else(|| vec![c], |k| k.2.iter().map(|&l| u16::from(l)).collect())
    }

    /// The letters of the nine keys' key [c], or of every key a letter is on; None for a key without any.
    pub fn nine_letters(&self, c: u16) -> Option<Vec<u16>> {
        let AuxKeys::Nine(nine) = self else { return None };
        let keys = if nine.is_code(c) { vec![c] } else { nine.keys_of(c) };
        let on = keys.iter().flat_map(|&k| nine.letters(k));
        let letters: Vec<u16> = on.copied().filter(|l| (b'a' as u16..=b'z' as u16).contains(l)).collect();
        (!letters.is_empty()).then_some(letters)
    }

    // [code] as far as the keys type it: a nine key's letters may leave some on no key
    fn typable<'c>(&self, code: &'c [u8]) -> &'c [u8] {
        let AuxKeys::Nine(nine) = self else { return code };
        let on = code.iter().take_while(|&&l| !nine.keys_of(l.into()).is_empty()).count();
        &code[..on]
    }

    // whether the same keys type both
    fn same(&self, a: &[u8], b: &[u8]) -> bool {
        let key = |l: u8| match self {
            AuxKeys::Nine(nine) => nine.keys_of(l.into()),
            _ => vec![l.into()],
        };
        a.len() == b.len() && a.iter().zip(b).all(|(&a, &b)| key(a) == key(b))
    }

    /// [letters] of a code as the user is to press them.
    pub fn shown(&self, letters: &[u8]) -> String {
        let label = |l: u8| match self {
            AuxKeys::Letters | AuxKeys::Nine(_) => (l as char).to_string(),
            AuxKeys::Luan17 => {
                LUAN17_KEYS.iter().find(|k| k.2.contains(&l)).map_or_else(|| (l as char).to_string(), |k| k.1.into())
            }
        };
        letters.iter().map(|&l| label(l)).collect()
    }
}

// 乱序17's keys: what each sends, its label, and the code letters it types, those of the initials on it as 自然码 writes
// zh, ch and sh (v, i, u); a, e and o (no initial) on Q, where its syllables without one start
const LUAN17_KEYS: [(u8, &str, &[u8]); 17] = [
    (b'h', "HP", b"hp"),
    (b's', "Sh", b"u"),
    (b'z', "Zh", b"v"),
    (b'b', "B", b"b"),
    (b'x', "X", b"x"),
    (b'm', "MS", b"ms"),
    (b'l', "L", b"l"),
    (b'd', "D", b"d"),
    (b'y', "Y", b"y"),
    (b'w', "WZ", b"wz"),
    (b'j', "JK", b"jk"),
    (b'n', "NR", b"nr"),
    (b'c', "Ch", b"i"),
    (b'q', "Q", b"aeoq"),
    (b'g', "G", b"g"),
    (b'f', "CF", b"cf"),
    (b't', "T", b"t"),
];

// characters by the part a code of initials names first, and that part's letter: what tells such a table from one of
// shapes (五笔, 仓颉), at 91–99% against 4–11% of these in the tables tried
const NAMED_PARTS: [(u8, &str); 22] = [
    (b'k', "吃叫吗听啊呢"),
    (b'm', "林村样校机桥"),
    (b'd', "河海没法江汉"),
    (b'f', "打找把提拉推"),
    (b'y', "说话让请谁认"),
    (b'h', "灯炸炒烧烤"),
    (b't', "地场城块坏"),
    (b'j', "钱铁错银针"),
    (b'c', "花草菜茶英药"),
    (b'v', "笑等答算笔"),
    (b'i', "轻辆输较转"),
    (b'u', "破碗硬码确"),
    (b'n', "妈她姐妹好"),
    (b'i', "蚂蛇蚊蛋虾"),
    (b'm', "骑驾骗验"),
    (b'y', "鲜鲁鲸"),
    (b'n', "鸡鸭鸽鹅"),
    (b'm', "粉糖粗精"),
    (b'z', "跑跳路跟"),
    (b'h', "种秋科租"),
    (b'g', "张弹强引"),
    (b'u', "饭饿饱馆"),
];

// [NAMED_PARTS]' characters a table must have for [AuxTable::by_initials] to tell
const FEWEST_TOLD: usize = 10;

/// The app's table among the engine's files.
pub const BUILT_IN: &str = "engine/auxcode.data";
/// The imported table in the user directory.
pub const IMPORTED: &str = "auxcode.txt";
/// The longest code a line may have.
pub const MOST_LETTERS: usize = 4;
/// A code's letters kept, 自然码's two: a longer code is its first two, so a third letter typed filters nothing away.
pub const KEPT_LETTERS: usize = 2;
/// What an import reads at most, and the codes it keeps, each a line of its own as written: a table of every character
/// in Unicode is under both.
pub const MOST_BYTES: usize = 8 << 20;
pub const MOST_LINES: usize = 200_000;
// so as many codes as are kept are never too large to read back
const _: () = assert!(MOST_LINES * (char::MAX.len_utf8() + "=\n".len() + KEPT_LETTERS) <= MOST_BYTES);

/// Why a table did not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuxError {
    TooLarge,
    /// More codes than are kept, in a file that may be small.
    TooMany,
    NotText,
    /// Not one line of a character and its code.
    Empty,
}

/// A table read: how many lines were no character and its code and were left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuxRead {
    pub table: AuxTable,
    pub skipped: usize,
}

/// Codes by character, sorted, a code its first [KEPT_LETTERS] letters (a–z) in a fixed slot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuxTable {
    entries: Vec<(u32, [u8; KEPT_LETTERS])>,
    longest: usize,
}

impl AuxTable {
    /// [bytes] read as the format says, in any charset of [whole_text]'s; a BOM, `\r`, blank lines and `#` lines are no lines.
    pub fn parse(bytes: &[u8]) -> Result<AuxRead, AuxError> {
        if bytes.len() > MOST_BYTES {
            return Err(AuxError::TooLarge);
        }
        let text = whole_text(bytes).ok_or(AuxError::NotText)?;
        let (mut entries, mut skipped, mut lines) = (Vec::new(), 0, 0);
        for line in text.lines() {
            // a BOM within, of files put together, is no character
            let line = line.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            lines += 1;
            if lines > MOST_LINES {
                return Err(AuxError::TooLarge);
            }
            let before = entries.len();
            entries.extend(codes_of(line));
            skipped += usize::from(entries.len() == before);
        }
        if entries.is_empty() {
            return Err(AuxError::Empty);
        }
        entries.sort_unstable();
        entries.dedup();
        if entries.len() > MOST_LINES {
            return Err(AuxError::TooMany);
        }
        let longest = entries.iter().map(|(_, code)| letters(code).len()).max().unwrap_or(0);
        Ok(AuxRead { table: AuxTable { entries, longest }, skipped })
    }

    /// How many characters have codes.
    pub fn chars(&self) -> usize {
        let mut n = 0;
        let mut last = None;
        for &(c, _) in &self.entries {
            if last != Some(c) {
                n += 1;
                last = Some(c);
            }
        }
        n
    }

    /// How many codes, all characters'.
    pub fn codes_count(&self) -> usize {
        self.entries.len()
    }

    /// The longest code's letters: how many an aux code typed takes.
    pub fn longest(&self) -> usize {
        self.longest
    }

    /// [c]'s codes, in letter order.
    pub fn codes(&self, c: u32) -> impl Iterator<Item = &[u8]> {
        let from = self.entries.partition_point(|&(k, _)| k < c);
        self.entries[from..].iter().take_while(move |&&(k, _)| k == c).map(|(_, code)| letters(code))
    }

    /// Whether one of [c]'s codes starts with what was typed, each place any of its letters (a grouped key's).
    pub fn fits(&self, c: u32, typed: &[Vec<u16>]) -> bool {
        self.codes(c).any(|code| starts(code, typed))
    }

    /// Whether its letters stand for initials, as 自然码's, 鹤形's and 墨奇's do: at least half of [NAMED_PARTS]'
    /// characters it has start with their part's. 乱序17 types no other; a table with too few of them to tell is let
    /// through rather than refused for a wrong reason.
    pub fn by_initials(&self) -> bool {
        let (mut has, mut named) = (0, 0);
        for (part, chars) in NAMED_PARTS {
            for c in chars.chars() {
                let mut codes = self.codes(u32::from(c)).peekable();
                has += usize::from(codes.peek().is_some());
                named += usize::from(codes.any(|code| code.first() == Some(&part)));
            }
        }
        has < FEWEST_TOLD || named * 2 >= has
    }

    /// The table as the format writes it: a line each, by character.
    pub fn normalized(&self) -> String {
        let mut out = String::with_capacity(self.entries.len() * 8);
        for &(c, ref code) in &self.entries {
            let Some(ch) = char::from_u32(c) else { continue };
            out.push(ch);
            out.push('=');
            out.extend(letters(code).iter().map(|&b| b as char));
            out.push('\n');
        }
        out
    }

    /// [c]'s codes as a candidate's hint shows them, typed on [keys], their first [most] letters, spaces between, those
    /// typed by the same nine keys once; empty for none.
    pub fn hint(&self, c: u32, keys: &AuxKeys, most: usize) -> String {
        let mut codes: Vec<&[u8]> = Vec::new();
        for code in self.codes(c) {
            let code = keys.typable(&code[..code.len().min(most)]);
            if !code.is_empty() && !codes.iter().any(|&other| keys.same(other, code)) {
                codes.push(code);
            }
        }
        codes.into_iter().map(|code| keys.shown(code)).collect::<Vec<_>>().join(" ")
    }

    /// The code of [c] that [typed] starts, the first it has with nothing typed, as far as [keys] type it.
    pub fn code_of(&self, c: u32, typed: &[Vec<u16>], keys: &AuxKeys) -> Option<&[u8]> {
        let codes = self.codes(c).map(|code| (code, keys.typable(code)));
        codes.filter(|(_, on)| !on.is_empty()).find(|(code, _)| starts(code, typed)).map(|(_, on)| on)
    }
}

fn starts(code: &[u8], typed: &[Vec<u16>]) -> bool {
    code.len() >= typed.len() && code.iter().zip(typed).all(|(&l, keys)| keys.contains(&u16::from(l)))
}

fn letters(code: &[u8; KEPT_LETTERS]) -> &[u8] {
    let n = code.iter().position(|&b| b == 0).unwrap_or(KEPT_LETTERS);
    &code[..n]
}

// `字=码`, `字 码` or `字 码1 码2`: the codes up to the first field that is none, a weight or the parts' names in the
// tables of other input methods
fn codes_of(line: &str) -> impl Iterator<Item = (u32, [u8; KEPT_LETTERS])> {
    let c = line.chars().next().unwrap_or_default();
    let rest = &line[c.len_utf8().min(line.len())..];
    let codes = match rest.trim_start().strip_prefix('=') {
        Some(codes) => codes,
        // a header's `- text` is no character's
        None if !c.is_ascii() && rest.starts_with(char::is_whitespace) => rest,
        None => "",
    };
    codes.split_whitespace().map_while(code).map(move |code| (c as u32, code))
}

// 1 to [MOST_LETTERS] letters
fn code(field: &str) -> Option<[u8; KEPT_LETTERS]> {
    if field.len() > MOST_LETTERS || !field.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let mut code = [0u8; KEPT_LETTERS];
    for (slot, b) in code.iter_mut().zip(field.bytes()) {
        *slot = b.to_ascii_lowercase();
    }
    Some(code)
}

/// What an import did, for its notice: characters and codes kept, lines left out, and [AuxTable::by_initials].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuxImported {
    pub chars: usize,
    pub codes: usize,
    pub skipped: usize,
    pub by_initials: bool,
}

/// An import's work, the user directory's side left to [write]: the table read, and its text as written.
pub fn import(bytes: &[u8], write: impl FnOnce(&str) -> std::io::Result<()>) -> Result<AuxImported, ImportError> {
    let read = AuxTable::parse(bytes).map_err(ImportError::Table)?;
    write(&read.table.normalized()).map_err(|e| ImportError::Write(e.to_string()))?;
    Ok(AuxImported {
        chars: read.table.chars(),
        codes: read.table.codes_count(),
        skipped: read.skipped,
        by_initials: read.table.by_initials(),
    })
}

/// Why an import failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    Table(AuxError),
    Write(String),
}

impl ImportError {
    /// The platforms' word for it: `too_large`, `too_many`, `not_text`, `empty` or `write`.
    pub fn key(&self) -> &'static str {
        match self {
            ImportError::Table(AuxError::TooLarge) => "too_large",
            ImportError::Table(AuxError::TooMany) => "too_many",
            ImportError::Table(AuxError::NotText) => "not_text",
            ImportError::Table(AuxError::Empty) => "empty",
            ImportError::Write(_) => "write",
        }
    }
}

/// [import] into the user directory [dir]: the table written beside its place and moved over the last one, so a
/// keyboard reading it meanwhile reads the old or the new whole.
pub fn import_into(dir: &std::path::Path, bytes: &[u8]) -> Result<AuxImported, ImportError> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU32, Ordering};
    // two imports at once (a double tap) each write their own part
    static PARTS: AtomicU32 = AtomicU32::new(0);
    import(bytes, |text| {
        std::fs::create_dir_all(dir)?;
        let pid = std::process::id();
        // a process killed between writing and moving leaves its part; this process's own may be a double tap's
        let theirs = |name: &str| {
            name.strip_prefix(IMPORTED)
                .and_then(|n| n.strip_prefix('.'))
                .and_then(|n| n.strip_suffix(".part"))
                .is_some_and(|n| n.split('.').next() != Some(pid.to_string().as_str()))
        };
        for e in std::fs::read_dir(dir)?.flatten() {
            if e.file_name().to_str().is_some_and(theirs) {
                let _ = std::fs::remove_file(e.path());
            }
        }
        let part = dir.join(format!("{IMPORTED}.{pid}.{}.part", PARTS.fetch_add(1, Ordering::Relaxed)));
        let written = std::fs::File::create(&part).and_then(|mut f| {
            f.write_all(text.as_bytes())?;
            // synced before the rename, else a power cut can leave the new name on an empty file
            f.sync_all()
        });
        let moved = written.and_then(|()| std::fs::rename(&part, dir.join(IMPORTED)));
        if moved.is_err() {
            let _ = std::fs::remove_file(&part);
        } else if let Ok(d) = std::fs::File::open(dir) {
            // the rename itself kept through a power cut; a platform that cannot open a directory goes without
            let _ = d.sync_all();
        }
        moved
    })
}

/// The table imported into [dir]: how many characters it has, 0 for none (or one that does not read), and
/// [AuxTable::by_initials].
pub fn imported(dir: &std::path::Path) -> (usize, bool) {
    let read = std::fs::read(dir.join(IMPORTED)).ok().and_then(|b| AuxTable::parse(&b).ok());
    read.map_or((0, false), |r| (r.table.chars(), r.table.by_initials()))
}

/// The imported table, read again where it changed (its length and time): None where there is none or it does not
/// read.
#[derive(Default)]
pub struct AuxFile {
    seen: Option<(u64, i64)>,
    table: Option<Rc<AuxTable>>,
}

impl AuxFile {
    /// The table as the file is now: [stat] its length and time (None: none there), [read] its bytes.
    pub fn now(
        &mut self,
        stat: impl FnOnce() -> Option<(u64, i64)>,
        read: impl FnOnce() -> Option<Vec<u8>>,
    ) -> Option<Rc<AuxTable>> {
        let now = stat();
        if now != self.seen {
            self.seen = now;
            self.table = now.and_then(|_| read()).and_then(|b| AuxTable::parse(&b).ok()).map(|r| Rc::new(r.table));
        }
        self.table.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> AuxRead {
        AuxTable::parse(text.as_bytes()).unwrap()
    }

    fn keys(s: &str) -> Vec<Vec<u16>> {
        s.split(',').map(|k| k.encode_utf16().collect()).collect()
    }

    #[test]
    fn lines_read_with_a_bom_returns_comments_and_several_codes_a_character() {
        let r = table("\u{FEFF}镇=jv\r\n# 注释\n\n行=xd\n行=XI\n行=xd\n𠼞=hy\n");
        assert_eq!((r.table.chars(), r.table.codes_count(), r.skipped), (3, 4, 0));
        assert_eq!(r.table.codes('行' as u32).collect::<Vec<_>>(), vec![b"xd".as_slice(), b"xi".as_slice()]);
        assert_eq!(r.table.hint('行' as u32, &AuxKeys::Letters, KEPT_LETTERS), "xd xi");
        assert_eq!(r.table.hint('𠼞' as u32, &AuxKeys::Letters, KEPT_LETTERS), "hy");
        assert_eq!(r.table.hint('无' as u32, &AuxKeys::Letters, KEPT_LETTERS), "");
        assert_eq!(r.table.longest(), 2);
    }

    #[test]
    fn a_line_not_one_character_and_one_to_four_letters_is_left_out_and_counted() {
        let r = table("镇=jv\n镇镇=jv\n=jv\n镇=\n镇=j1\n镇=abcde\n镇jv\n 啊 = ka \n");
        assert_eq!((r.table.chars(), r.skipped), (2, 6));
        assert!(r.table.fits('啊' as u32, &keys("k,a")));
    }

    #[test]
    fn a_tab_or_spaces_separate_too_and_a_line_has_several_codes() {
        let r = table("㑇\trp\r\n㕮  kp\r\n行\txd xi\n镇=jv jq\n啊\u{3000}ka\tkk\n");
        assert_eq!((r.table.chars(), r.table.codes_count(), r.skipped), (5, 8, 0));
        assert_eq!(r.table.normalized(), "㑇=rp\n㕮=kp\n啊=ka\n啊=kk\n行=xd\n行=xi\n镇=jq\n镇=jv\n");
    }

    #[test]
    fn other_input_methods_tables_read_as_far_as_they_are_a_character_and_its_codes() {
        // Rime: a header, then the text, its code and a weight; 首尾码: the parts after the code
        let rime =
            "---\nname: wubi86\ncolumns:\n  - text\n  - code\n...\n图\tltu\t941000000\n随访\tbdyy\t19\n㐁\tar\t一人\n";
        let r = table(rime);
        assert_eq!((r.table.normalized().as_str(), r.skipped), ("㐁=ar\n图=lt\n", 7));
        // the pinyin and the code in one field, a pinyin with its tone: no code to guess at
        assert_eq!(AuxTable::parse("阿\taa[ek\t40\n啊\tā\tka\n".as_bytes()), Err(AuxError::Empty));
        // the code first, as input methods' own tables are and no aux table tried is
        assert_eq!(AuxTable::parse("a 工\naajv 暥\n".as_bytes()), Err(AuxError::Empty));
    }

    #[test]
    fn an_accepted_import_reads_back_whole_up_to_the_most_codes() {
        let dir = std::env::temp_dir().join(format!("youmo-aux-most-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // each of [n] characters of four bytes, with all its [codes]
        let rows = |n: usize, codes: &str| -> String {
            (0..n).map(|i| format!("{}\t{codes}\n", char::from_u32(0x20000 + i as u32).unwrap())).collect()
        };
        let at = rows(MOST_LINES / 5, "ab cd ef gh ij");
        assert_eq!(import_into(&dir, at.as_bytes()).map(|i| i.codes), Ok(MOST_LINES));
        assert_eq!(imported(&dir).0, MOST_LINES / 5);
        // one code more: refused, and the last one stays
        let over = at + "镇=jv\n";
        assert_eq!(import_into(&dir, over.as_bytes()).map_err(|e| e.key()), Err("too_many"));
        assert_eq!(imported(&dir).0, MOST_LINES / 5);
        // a BOM is no character to lose, alone or where files were put together
        assert_eq!(import_into(&dir, "\u{FEFF}\tab\n".as_bytes()).map_err(|e| e.key()), Err("empty"));
        assert_eq!(import_into(&dir, "行=xd\n\u{FEFF}镇=jv\n".as_bytes()).map(|i| i.chars), Ok(2));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_code_past_two_letters_is_its_first_two_so_a_third_letter_filters_nothing_away() {
        let r = table("圕=ugr\n圕=ug\n镇=jvab\n");
        assert_eq!((r.table.chars(), r.table.codes_count(), r.skipped), (2, 2, 0));
        assert_eq!(r.table.longest(), 2);
        assert_eq!(r.table.hint('圕' as u32, &AuxKeys::Letters, KEPT_LETTERS), "ug");
        assert!(r.table.fits('镇' as u32, &keys("j,v")));
        assert_eq!(r.table.normalized(), "圕=ug\n镇=jv\n");
    }

    #[test]
    fn a_table_reads_the_same_in_each_charset_and_is_kept_as_utf8() {
        let text = "镇=jv\r\n行 xd xi\r\n";
        let units = |text: &str, to: fn(u16) -> [u8; 2]| text.encode_utf16().flat_map(to).collect::<Vec<u8>>();
        let gbk = b"\xD5\xF2=jv\r\n\xD0\xD0 xd xi\r\n";
        for bytes in [
            text.as_bytes(),
            format!("\u{feff}{text}").as_bytes(),
            gbk,
            &units(&format!("\u{feff}{text}"), u16::to_le_bytes),
            &units(&format!("\u{feff}{text}"), u16::to_be_bytes),
            &units(text, u16::to_le_bytes),
            &units(text, u16::to_be_bytes),
        ] {
            let mut kept = String::new();
            let done = import(bytes, |t| {
                kept = t.into();
                Ok(())
            });
            assert_eq!(done.map(|d| (d.chars, d.codes, d.skipped)), Ok((2, 3, 0)), "{bytes:x?}");
            assert_eq!(kept, "行=xd\n行=xi\n镇=jv\n");
        }
        let cut = [&gbk[..], b"\xD5"].concat();
        assert_eq!(AuxTable::parse(&cut), Err(AuxError::NotText));
    }

    #[test]
    fn nothing_readable_too_large_or_not_text_fails() {
        assert_eq!(AuxTable::parse(b"# only\nno line\n"), Err(AuxError::Empty));
        for no_text in [&b"\xFF\xFE\0"[..], b"PK\x03\x04\x14\0\x06\0", b"\xFF\xD8\xFF\xE0", "镇=jv\n\0".as_bytes()] {
            assert_eq!(AuxTable::parse(no_text), Err(AuxError::NotText), "{no_text:x?}");
        }
        assert_eq!(AuxTable::parse(&vec![b'a'; MOST_BYTES + 1]), Err(AuxError::TooLarge));
        let many = "a=b\n".repeat(MOST_LINES + 1);
        assert_eq!(AuxTable::parse(many.as_bytes()), Err(AuxError::TooLarge));
    }

    #[test]
    fn a_code_fits_by_its_start_each_place_any_letter_of_a_key() {
        let t = table("镇=jv\n针=jq\n真=hl\n").table;
        assert!(t.fits('镇' as u32, &[]));
        assert!(t.fits('镇' as u32, &keys("j")));
        assert!(t.fits('镇' as u32, &keys("j,v")));
        assert!(!t.fits('针' as u32, &keys("j,v")));
        assert!(!t.fits('镇' as u32, &keys("j,v,a")));
        assert!(t.fits('真' as u32, &keys("gh,kl")));
        assert!(!t.fits('无' as u32, &keys("j")));
    }

    #[test]
    fn luan17s_keys_type_the_letters_of_the_initials_they_are_labelled_with() {
        let on = |c: char| String::from_utf16(&AuxKeys::Luan17.letters(c as u16)).unwrap();
        let labels = [
            ('h', "hp"),
            ('s', "u"),
            ('z', "v"),
            ('b', "b"),
            ('x', "x"),
            ('m', "ms"),
            ('l', "l"),
            ('d', "d"),
            ('y', "y"),
            ('w', "wz"),
            ('j', "jk"),
            ('n', "nr"),
            ('c', "i"),
            ('q', "aeoq"),
            ('g', "g"),
            ('f', "cf"),
            ('t', "t"),
        ];
        assert_eq!(labels.map(|(k, _)| on(k)), labels.map(|(_, l)| l.to_string()));
        let typed: std::collections::BTreeSet<char> = labels.iter().flat_map(|(_, l)| l.chars()).collect();
        assert_eq!(typed, ('a'..='z').collect(), "every letter has a key");
        // not on its keyboard: a hardware key is the letter
        assert_eq!(['v', 'i', 'u', 'a', 'e', 'o'].map(on), ["v", "i", "u", "a", "e", "o"]);
        assert_eq!(AuxKeys::Luan17.shown(b"jv"), "JKZh");
        assert_eq!(AuxKeys::Luan17.shown(b"uo"), "ShQ");
        assert_eq!(AuxKeys::Luan17.shown(b"sc"), "MSCF", "a key of two initials by its whole label");
        // each initial on the key the scheme puts it on
        let scheme = crate::pinyin::ShuangpinScheme::named("LUAN17").unwrap();
        for (key, _, letters) in LUAN17_KEYS {
            for &l in letters {
                let initial = match l {
                    b'v' => "zh".to_string(),
                    b'i' => "ch".into(),
                    b'u' => "sh".into(),
                    b'a' | b'e' | b'o' => continue,
                    _ => (l as char).into(),
                };
                assert!(scheme.initial_keys(&initial).contains(key as char), "{initial}");
            }
        }
        assert_eq!(
            (AuxKeys::Letters.shown(b"jv").as_str(), AuxKeys::Letters.letters(b'z'.into())),
            ("jv", vec![b'z'.into()])
        );
    }

    #[test]
    fn a_table_of_initials_is_told_by_the_parts_it_names() {
        // ten of the sample's characters, [initials] of them coded by their part
        let ten = |initials: usize, more: &str| {
            let named = ["林=mm", "钱=jd", "打=fd", "说=yh", "河=dk", "花=ch", "地=tb", "妈=nm", "笑=vy", "轻=ig"];
            let shapes = ["林=ss", "钱=qg", "打=rs", "说=yu", "河=ik", "花=aw", "地=fb", "妈=vc", "笑=tt", "轻=lc"];
            let lines: Vec<&str> = (0..10).map(|i| if i < initials { named[i] } else { shapes[i] }).collect();
            table(&(lines.join("\n") + "\n" + more)).table.by_initials()
        };
        assert!(ten(10, ""));
        assert!(ten(5, ""), "half is enough");
        assert!(!ten(4, ""));
        assert!(!ten(0, ""), "五笔 86");
        assert!(ten(4, "河=dk\n"), "a code among several counts");
        // nine or fewer: too few to tell, let through
        assert!(table("林=ss\n钱=qg\n打=rs\n说=yu\n").table.by_initials());
        assert!(table("镇=jv\n真=uj\n").table.by_initials(), "none of them in it");
    }

    #[test]
    fn a_pack_lacks_the_schemes_whose_table_it_has_not_never_the_apps_own() {
        let keys = |s: Vec<AuxScheme>| s.into_iter().map(AuxScheme::key).collect::<Vec<_>>();
        assert_eq!(
            keys(AuxScheme::lacking(|_| false)),
            ["Moran", "Moqi", "Hexing", "Huma", "Wubi86", "Wubi98"],
            "before v5"
        );
        assert_eq!(keys(AuxScheme::lacking(|f| f != "engine/table/auxcode-moran.data")), ["Moran"]);
        assert!(AuxScheme::lacking(|_| true).is_empty());
        // 0.8.0 refuses a pack with a file outside a text pack's own places
        let packed = AuxScheme::ALL.into_iter().filter(|s| *s != AuxScheme::Ziranma).filter_map(AuxScheme::file);
        assert!(packed.into_iter().all(|f| f.starts_with("engine/table/")));
    }

    #[test]
    fn written_out_sorted_and_read_back_the_same() {
        let r = table("行=xi\n镇=jv\n行=xd\n");
        let text = r.table.normalized();
        assert_eq!(text, "行=xd\n行=xi\n镇=jv\n");
        assert_eq!(table(&text).table, r.table);
    }

    #[test]
    fn an_import_writes_the_table_as_read_and_tells_what_it_kept() {
        let mut written = String::new();
        let done = import("镇=jv\nbad\n行=xd\n行=xi\n".as_bytes(), |t| {
            written = t.to_string();
            Ok(())
        });
        assert_eq!(done, Ok(AuxImported { chars: 2, codes: 3, skipped: 1, by_initials: true }));
        assert_eq!(written, "行=xd\n行=xi\n镇=jv\n");
        let failed = import(b"bad\n", |_| panic!("nothing to write"));
        assert_eq!(failed, Err(ImportError::Table(AuxError::Empty)));
    }

    #[test]
    fn an_import_into_a_directory_replaces_the_last_and_a_failed_one_leaves_it() {
        let dir = std::env::temp_dir().join(format!("youmo-aux-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(imported(&dir), (0, false));
        assert_eq!(import_into(&dir, "镇=jv\n".as_bytes()).map(|i| i.chars), Ok(1));
        assert_eq!(import_into(&dir, "镇=jv\n行=xd\n".as_bytes()).map(|i| i.chars), Ok(2));
        let failed = import_into(&dir, b"\xFF");
        assert_eq!(failed.map_err(|e| e.key()), Err("not_text"));
        assert_eq!(imported(&dir), (2, true), "too few to tell");
        let parts = |dir: &std::path::Path| {
            std::fs::read_dir(dir)
                .unwrap()
                .filter(|e| e.as_ref().unwrap().path().to_string_lossy().ends_with(".part"))
                .count()
        };
        assert_eq!(parts(&dir), 0);
        // a killed process's part goes at the next import
        std::fs::write(dir.join(format!("{IMPORTED}.1.0.part")), "half").unwrap();
        assert_eq!(import_into(&dir, "镇=jv\n".as_bytes()).map(|i| i.chars), Ok(1));
        assert_eq!(parts(&dir), 0);
        std::fs::remove_dir_all(&dir).unwrap();
        // the move fails onto a directory in the table's place: the write fails and leaves no part
        std::fs::create_dir_all(dir.join(IMPORTED).join("x")).unwrap();
        assert_eq!(import_into(&dir, "镇=jv\n".as_bytes()).map_err(|e| e.key()), Err("write"));
        assert_eq!(parts(&dir), 0, "a failed import leaves no part behind");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_file_is_read_again_only_when_it_changed() {
        let mut f = AuxFile::default();
        let reads = std::cell::Cell::new(0);
        let read = |text: &'static str| {
            reads.set(reads.get() + 1);
            Some(text.as_bytes().to_vec())
        };
        let first = f.now(|| Some((6, 1)), || read("镇=jv\n")).unwrap();
        let again = f.now(|| Some((6, 1)), || read("x")).unwrap();
        assert!(Rc::ptr_eq(&first, &again) && reads.get() == 1);
        let changed = f.now(|| Some((6, 2)), || read("针=jq\n")).unwrap();
        assert!(changed.fits('针' as u32, &keys("j")) && reads.get() == 2);
        assert!(f.now(|| None, || read("x")).is_none());
        assert_eq!(AuxScheme::of("Ziranma"), AuxScheme::Ziranma);
        assert_eq!(AuxScheme::of("nope"), AuxScheme::Off);
    }
}
