// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `QuickPhraseBook.kt`: the user's quick phrases (`QuickPhraseEntry`, `QuickPhraseMine`), their files
//! (`QuickPhraseFiles`), the book that orders and finds them with the app's tables, and `QuickPhraseExcerpt`.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use unicode_properties::UnicodeEmoji;
use youmo_engine::phrase::{Now, TextVariables};
use youmo_engine::user::source_text::{is_blank, is_whitespace, trim};

use crate::ini::{escape_for_value, unescape_for_value};
use crate::quickphrase_table::{PkgDataDir, QuickPhraseTable};

/// `Character.toLowerCase(int)`: the simple mapping, one code point to one.
pub(crate) fn lower_code_point(c: u32) -> u32 {
    let Some(ch) = char::from_u32(c) else { return c };
    // U+0130's full lowering is two chars; its simple one is 'i'
    if ch == '\u{130}' {
        return 'i' as u32;
    }
    let mut lowered = ch.to_lowercase();
    match (lowered.next(), lowered.next()) {
        (Some(l), None) => l as u32,
        _ => c,
    }
}

fn folded(key: &str) -> String {
    key.chars().map(|c| char::from_u32(lower_code_point(c as u32)).unwrap_or(c)).collect()
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// A user's quick phrase: `key` ASCII ([`files::valid_key`]); `folder` only sorts the settings page, never the search.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct QuickPhraseEntry {
    pub key: String,
    pub content: String,
    pub note: String,
    pub folder: String,
    /// 使用变量: `content` is filled in as it is shown and typed.
    pub variables: bool,
}

impl QuickPhraseEntry {
    pub fn new(key: &str, content: &str) -> Self {
        Self { key: key.into(), content: content.into(), ..Self::default() }
    }

    pub fn noted(key: &str, content: &str, note: &str) -> Self {
        Self { note: note.into(), ..Self::new(key, content) }
    }

    pub fn filed(mut self, folder: &str) -> Self {
        self.folder = folder.into();
        self
    }

    /// 使用变量 `ticked`: of variables only where they change what it types.
    pub fn ticked(self, ticked: bool) -> Self {
        Self { variables: ticked && TextVariables::fills_in(&self.content), ..self }
    }

    /// The same entry to the user: key case, folder and 使用变量 aside (a move is no new entry).
    pub fn same_as(&self, other: &Self) -> bool {
        self.identity() == other.identity()
    }

    fn identity(&self) -> (String, &str, &str) {
        (folded(&self.key), &self.note, &self.content)
    }

    /// Out of any folder, 使用变量 aside: what `mine.used` keys its time by, and what finds it again after a move.
    pub fn unfiled(&self) -> Self {
        Self { folder: String::new(), variables: false, ..self.clone() }
    }

    /// No key: an old Chinese-first key moved into `note` on read ([`files::split`]); listed with nothing typed.
    pub fn keyless(&self) -> bool {
        self.key.is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuickPhraseMine {
    pub entries: Vec<QuickPhraseEntry>,
    pub folders: Vec<String>,
}

/// `QuickPhraseBook.Found`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub key: String,
    pub content: String,
    pub mine: bool,
    pub note: String,
    pub folder: String,
    pub variables: bool,
}

impl Found {
    pub fn entry(&self) -> QuickPhraseEntry {
        QuickPhraseEntry {
            key: self.key.clone(),
            content: self.content.clone(),
            note: self.note.clone(),
            folder: self.folder.clone(),
            variables: self.variables,
        }
    }

    /// What picking it at `now` types.
    pub fn typed(&self, now: &Now) -> String {
        if self.variables { TextVariables::expand(&self.content, now) } else { self.content.clone() }
    }

    pub fn of(e: &QuickPhraseEntry) -> Self {
        Self {
            key: e.key.clone(),
            content: e.content.clone(),
            mine: true,
            note: e.note.clone(),
            folder: e.folder.clone(),
            variables: e.variables,
        }
    }
}

pub const DIR: &str = "data/quickphrase.d";
pub const MINE: &str = "mine.mb";
pub const USED: &str = "mine.used";
/// The app's own tables, each of which can be turned off.
pub const BUILT_IN: [&str; 3] = ["emoji.mb", "emoji-eac.mb", "latex.mb"];

/// The file that turns a table off.
pub fn disable(name: &str) -> String {
    format!("{name}.disable")
}

/// Quick input takes at most 30 characters.
pub const MAX_KEY: usize = 30;
/// In code points: an old key's 30 moved into it fit.
pub const MAX_NOTE: usize = 30;
pub const MAX_FOLDER: usize = 20;
/// In UTF-16 units; a longer clipboard text is refused before the page opens.
pub const MAX_CONTENT: usize = 5000;

/// The user's entries in order of last use (kept in `mine.used` so the keyboard never writes a file the settings
/// page writes), then the app's tables (`built_in`) in table order.
pub struct QuickPhraseBook {
    pub built_in: QuickPhraseTable,
    // the file's order, the tie-break between two never used
    entries: Vec<QuickPhraseEntry>,
    // the entries never change: read off them once
    folders: Vec<String>,
    state: Mutex<(HashMap<QuickPhraseEntry, i64>, Vec<QuickPhraseEntry>)>,
}

impl Default for QuickPhraseBook {
    fn default() -> Self {
        Self::new(QuickPhraseTable::default(), Vec::new(), HashMap::new())
    }
}

impl QuickPhraseBook {
    pub fn new(built_in: QuickPhraseTable, mine: Vec<QuickPhraseEntry>, used: HashMap<QuickPhraseEntry, i64>) -> Self {
        let entries = files::distinct(mine);
        let ordered = Self::order(&entries, &used);
        let folders = Self::folders_of(&entries);
        Self { built_in, entries, folders, state: Mutex::new((used, ordered)) }
    }

    fn folders_of(entries: &[QuickPhraseEntry]) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut out: Vec<String> =
            entries.iter().filter(|e| seen.insert(e.folder.as_str())).map(|e| e.folder.clone()).collect();
        out.sort_by_key(|f| !f.is_empty());
        out
    }

    fn order(entries: &[QuickPhraseEntry], times: &HashMap<QuickPhraseEntry, i64>) -> Vec<QuickPhraseEntry> {
        let mut out: Vec<&QuickPhraseEntry> = entries.iter().collect();
        // stable: never used ones keep the file's order
        out.sort_by_key(|e| std::cmp::Reverse(times.get(&e.unfiled()).copied().unwrap_or(0)));
        out.into_iter().cloned().collect()
    }

    pub fn mine(&self) -> Vec<QuickPhraseEntry> {
        self.state.lock().unwrap().1.clone()
    }

    /// The folders the user's entries are in, as the settings page has them: "" (none, 未分类) first, then the file's
    /// order; one without an entry is not here.
    pub fn folders(&self) -> &[String] {
        &self.folders
    }

    /// One not in the book is left alone.
    pub fn use_entry(&self, entry: &QuickPhraseEntry, at: i64) {
        if !self.entries.contains(entry) {
            return;
        }
        let mut state = self.state.lock().unwrap();
        state.0.insert(entry.unfiled(), at);
        state.1 = Self::order(&self.entries, &state.0);
    }

    /// Entries whose key starts with `typed` (each place a set of code points, `QuickPhraseKeys`); nothing typed finds
    /// nothing.
    pub fn find(&self, typed: &[HashSet<u32>], with_mine: bool) -> Vec<Found> {
        if typed.is_empty() {
            return Vec::new();
        }
        let lowered: Vec<HashSet<u32>> =
            typed.iter().map(|s| s.iter().map(|&c| lower_code_point(c)).collect()).collect();
        let mut out = Vec::new();
        if with_mine {
            out.extend(self.mine().iter().filter(|e| starts(&e.key, &lowered, true)).map(Found::of));
        }
        out.extend(self.built_in_found(typed).into_iter().map(|(key, content)| Found {
            key,
            content,
            mine: false,
            note: String::new(),
            folder: String::new(),
            variables: false,
        }));
        out
    }

    // one char a place (26 keys, a hardware keyboard): the table's prefix walk; else every entry tried
    fn built_in_found(&self, typed: &[HashSet<u32>]) -> Vec<(String, String)> {
        if typed.iter().any(|s| s.len() != 1) {
            return self
                .built_in
                .entries()
                .filter(|(k, _)| starts(k, typed, false))
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
        }
        let prefix: String = typed.iter().filter_map(|s| s.iter().next().and_then(|&c| char::from_u32(c))).collect();
        self.built_in.populate(&prefix)
    }

    /// Reads only the user's `mine.mb`, `mine.used` and `<name>.mb.disable`, so a built-in table is never hidden by
    /// name.
    pub fn load(user: Option<&dyn PkgDataDir>, built_in: &dyn PkgDataDir) -> Self {
        struct Disables<'a>(&'a dyn PkgDataDir);
        impl PkgDataDir for Disables<'_> {
            fn read(&self, _: &str) -> Option<Vec<u8>> {
                None
            }
            fn list(&self, dir: &str) -> Vec<String> {
                self.0.list(dir).into_iter().filter(|n| n.ends_with(".disable")).collect()
            }
        }
        let table = match user {
            Some(u) => QuickPhraseTable::load(&[&Disables(u), built_in]),
            None => QuickPhraseTable::load(&[built_in]),
        };
        let mine =
            user.and_then(|u| u.read(&format!("{DIR}/{MINE}"))).map(|b| files::parse_mine(&b)).unwrap_or_default();
        let used = user
            .and_then(|u| u.read(&format!("{DIR}/{USED}")))
            .map(|b| files::parse_used(&String::from_utf8_lossy(&b)))
            .unwrap_or_default();
        Self::new(table, mine, used)
    }
}

fn starts(key: &str, typed: &[HashSet<u32>], ignore_case: bool) -> bool {
    let mut chars = key.chars();
    for set in typed {
        let Some(c) = chars.next() else { return false };
        let c = if ignore_case { lower_code_point(c as u32) } else { c as u32 };
        if !set.contains(&c) {
            return false;
        }
    }
    true
}

/// `QuickPhraseFiles`. `mine.mb` is fcitx's `.mb` (`key content`, content escaped), so fcitx5 on a computer and
/// older builds read it, and the export is the same file:
///
/// ```text
/// #youmo-quickphrase-v2
/// #wz｜百度 www.baidu.com
/// ｜地址 "北京市海淀区\n3 号楼"
/// 【目录】网址
/// gh https://github.com
/// 【变量】
/// rq｜今天 $year年$month月$day日
/// ```
///
/// [`HEADER`](files::HEADER) has no whitespace, so fcitx skips it. A key ends at its first ASCII whitespace, so notes'
/// and folders' spaces are written as no-break spaces. `mine.used` is [`USED_HEADER`](files::USED_HEADER), then
/// `millis<TAB>key+note<TAB>content` lines.
pub mod files {
    use super::*;

    pub const HEADER: &str = "#youmo-quickphrase-v2";
    pub const USED_HEADER: &str = "#youmo-quickphrase-used-v2";
    pub const NOTE_MARK: char = '｜';
    pub const FOLDER_MARK: &str = "【目录】";
    /// A line of its own before an entry of variables: skipped where it is not known, the entry then typed as it is.
    pub const VARIABLES_MARK: &str = "【变量】";
    const NBSP: char = '\u{a0}';
    const BOM: &[u8] = b"\xEF\xBB\xBF";

    /// The page's shelf names in every language the app has: a file moves between phones as it is.
    pub const RESERVED_FOLDERS: [&str; 8] =
        ["全部", "未分类", "未分類", "All", "No folder", "待补关键词", "待補關鍵詞", "Need a key"];

    pub fn reserved_folder(name: &str) -> bool {
        // String.equals(ignoreCase) over these names is ASCII case folding
        RESERVED_FOLDERS.iter().any(|r| r.eq_ignore_ascii_case(name))
    }

    /// Visible ASCII: what the keyboard types into quick input.
    pub fn key_char(c: char) -> bool {
        ('\u{21}'..='\u{7e}').contains(&c)
    }

    /// The key up to its first non-[`key_char`], the rest the note (one leading [`NOTE_MARK`] dropped). The same
    /// rule reads version 1 keys with notes typed in (`#wz百度`) and v2 lines an old build rewrote without the header.
    /// A lone bar is the note itself (0.5.x took `｜` as a key; [`joined`] writes it `｜｜`).
    pub fn split(joined: &str) -> (String, String) {
        let at = joined.find(|c| !key_char(c)).unwrap_or(joined.len());
        let rest = &joined[at..];
        let rest = match rest.strip_prefix(NOTE_MARK) {
            Some(r) if !r.is_empty() => r,
            _ => rest,
        };
        (joined[..at].to_string(), unspaced(rest))
    }

    /// Each whitespace a space, ends trimmed: the file's no-break spaces read back so.
    pub fn note(raw: &str) -> String {
        let spaced: String = raw.chars().map(|c| if is_whitespace(c) || c == NBSP { ' ' } else { c }).collect();
        trim(&spaced).to_string()
    }

    pub fn joined(e: &QuickPhraseEntry) -> String {
        if e.note.is_empty() { e.key.clone() } else { format!("{}{NOTE_MARK}{}", e.key, spaced(&e.note)) }
    }

    fn spaced(text: &str) -> String {
        text.chars().map(|c| if c.is_ascii() && is_whitespace(c) { NBSP } else { c }).collect()
    }

    fn unspaced(text: &str) -> String {
        text.replace(NBSP, " ")
    }

    #[derive(Debug)]
    pub struct Parsed {
        pub entries: Vec<QuickPhraseEntry>,
        pub folders: Vec<String>,
        pub v2: bool,
    }

    /// Lines fcitx skips are left out, but for [`HEADER`] and folders; a UTF-8 BOM (Notepad) is not part of the
    /// first key.
    pub fn parse(bytes: &[u8]) -> Parsed {
        let text = bytes.strip_prefix(BOM).unwrap_or(bytes);
        let folder = RefCell::new(String::new());
        let folders = RefCell::new(Vec::<String>::new());
        let variables = Cell::new(false);
        let mut v2 = false;
        let mut lines = Vec::new();
        QuickPhraseTable::parse_with_bare(
            text,
            |line| {
                variables.set(line == VARIABLES_MARK);
                if line == HEADER {
                    v2 = true;
                } else if let Some(name) = line.strip_prefix(FOLDER_MARK) {
                    // a name that cannot be one (a file made elsewhere): its entries in none
                    let name = unspaced(name);
                    let name = trim(&name);
                    let name = if valid_folder(name) { name.to_string() } else { String::new() };
                    if !name.is_empty() && !folders.borrow().contains(&name) {
                        folders.borrow_mut().push(name.clone());
                    }
                    *folder.borrow_mut() = name;
                }
            },
            |kv| lines.push((folder.borrow().clone(), variables.take(), kv)),
        );
        // a key field with no key char is a note alone, kept keyless; blank too, nothing to write it back by
        let entries = lines
            .into_iter()
            .filter_map(|(f, ticked, (k, content))| {
                let (key, note) = split(&k);
                let entry = QuickPhraseEntry { key, content, note, folder: f, variables: false };
                (!(entry.key.is_empty() && is_blank(&entry.note))).then(|| entry.ticked(ticked))
            })
            .collect();
        Parsed { entries, folders: folders.into_inner(), v2 }
    }

    /// [`parse`], deduplicated, over-long ones dropped, grouped by folder; what is left out goes at the next write.
    pub fn read_mine(bytes: &[u8]) -> QuickPhraseMine {
        let parsed = parse(bytes);
        let kept = parsed.entries.into_iter().filter(|e| utf16_len(&e.content) <= MAX_CONTENT).collect();
        grouped(distinct(kept), &parsed.folders)
    }

    pub fn parse_mine(bytes: &[u8]) -> Vec<QuickPhraseEntry> {
        read_mine(bytes).entries
    }

    pub fn distinct(entries: Vec<QuickPhraseEntry>) -> Vec<QuickPhraseEntry> {
        let mut seen = HashSet::new();
        entries.into_iter().filter(|e| seen.insert((folded(&e.key), e.note.clone(), e.content.clone()))).collect()
    }

    fn distinct_folders<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for n in names {
            if !n.is_empty() && !out.iter().any(|o| o == n) {
                out.push(n.to_string());
            }
        }
        out
    }

    /// As the file keeps them: no folder first, then `folders` in order; an unlisted folder after them.
    pub fn grouped(mut entries: Vec<QuickPhraseEntry>, folders: &[String]) -> QuickPhraseMine {
        let all = distinct_folders(folders.iter().map(String::as_str).chain(entries.iter().map(|e| e.folder.as_str())));
        let rank: HashMap<&str, usize> = all.iter().enumerate().map(|(i, f)| (f.as_str(), i + 1)).collect();
        entries.sort_by_key(|e| rank.get(e.folder.as_str()).copied().unwrap_or(0));
        QuickPhraseMine { entries, folders: all }
    }

    pub fn format_mine(entries: &[QuickPhraseEntry], folders: &[String]) -> String {
        let mine = grouped(entries.to_vec(), folders);
        let mut out = format!("{HEADER}\n");
        let line = |out: &mut String, f: &str| {
            for e in mine.entries.iter().filter(|e| e.folder == f) {
                if e.variables {
                    out.push_str(VARIABLES_MARK);
                    out.push('\n');
                }
                out.push_str(&joined(e));
                out.push(' ');
                out.push_str(&escape_for_value(&e.content));
                out.push('\n');
            }
        };
        line(&mut out, "");
        for f in &mine.folders {
            out.push_str(FOLDER_MARK);
            out.push_str(&spaced(f));
            out.push('\n');
            line(&mut out, f);
        }
        out
    }

    // String.lineSequence(): \r\n, \n or \r ends a line
    fn line_sequence(text: &str) -> impl Iterator<Item = &str> {
        text.split('\n').flat_map(|l| l.strip_suffix('\r').unwrap_or(l).split('\r'))
    }

    pub fn parse_used(text: &str) -> HashMap<QuickPhraseEntry, i64> {
        let mut out = HashMap::new();
        for line in line_sequence(text) {
            let parts: Vec<&str> = line.splitn(3, '\t').collect();
            if parts.len() != 3 {
                continue;
            }
            let (Ok(at), Some(content)) = (parts[0].parse::<i64>(), unescape_for_value(parts[2])) else { continue };
            let (key, note) = split(parts[1]);
            if !key.is_empty() || !is_blank(&note) {
                out.insert(QuickPhraseEntry { key, content, note, ..Default::default() }, at);
            }
        }
        out
    }

    /// Only the times of `entries`: one changed or deleted goes.
    pub fn format_used(used: &HashMap<QuickPhraseEntry, i64>, entries: &[QuickPhraseEntry]) -> String {
        let kept: HashSet<QuickPhraseEntry> = entries.iter().map(QuickPhraseEntry::unfiled).collect();
        let mut times: Vec<(&QuickPhraseEntry, i64)> =
            used.iter().filter(|(e, _)| kept.contains(*e)).map(|(e, &t)| (e, t)).collect();
        // Kotlin sorts a LinkedHashMap's entries stably; equal times here go by entry so the text is one text
        times.sort_by(|a, b| {
            a.1.cmp(&b.1).then_with(|| (&a.0.key, &a.0.note, &a.0.content).cmp(&(&b.0.key, &b.0.note, &b.0.content)))
        });
        let mut out = format!("{USED_HEADER}\n");
        for (e, t) in times {
            out.push_str(&format!("{t}\t{}\t{}\n", joined(e), escape_for_value(&e.content)));
        }
        out
    }

    pub fn valid_key(key: &str) -> bool {
        !key.is_empty() && key.len() <= MAX_KEY && key.chars().all(key_char)
    }

    /// At most [`MAX_NOTE`] and already as [`note`] keeps it, so it reads back as written.
    pub fn valid_note(n: &str) -> bool {
        n.chars().count() <= MAX_NOTE && n == note(n)
    }

    /// Not blank, at most [`MAX_FOLDER`], as [`note`] keeps it, and not reserved.
    pub fn valid_folder(name: &str) -> bool {
        !name.is_empty() && name == note(name) && name.chars().count() <= MAX_FOLDER && !reserved_folder(name)
    }

    /// What the row over the clipboard's 收藏 has besides the user's folders, in every language the app has: a backup moves
    /// between phones as it is.
    pub const RESERVED_CLIP_FOLDERS: [&str; 13] = [
        "全部",
        "号码",
        "號碼",
        "链接",
        "連結",
        "地址",
        "未分类",
        "未分類",
        "All",
        "Numbers",
        "Links",
        "Addresses",
        "No folder",
    ];

    /// Without what does not show, which would make two names of one look: an emoji's joiners, selectors and letters stay.
    fn shown(raw: &str) -> String {
        let emoji = |c: Option<char>| c.is_some_and(|c| !c.is_ascii() && c.is_emoji_char());
        let mut out = String::with_capacity(raw.len());
        let mut before = None;
        let mut chars = raw.chars().peekable();
        while let Some(c) = chars.next() {
            let next = chars.peek().copied();
            let stays = match c {
                '\u{200d}' => (emoji(before) || before == Some('\u{fe0f}')) && emoji(next),
                '\u{fe0f}' => emoji(before) || next == Some('\u{20e3}'),
                // England's flag is a black one and letters
                '\u{e0020}'..='\u{e007f}' => matches!(before, Some('\u{1f3f4}' | '\u{e0020}'..='\u{e007f}')),
                _ => !(c.is_control() && !is_whitespace(c) || invisible(c)),
            };
            if stays {
                out.push(c);
                before = Some(c);
            }
        }
        out
    }

    /// Unicode's Default_Ignorable_Code_Point, the interlinear marks and the blank Braille.
    fn invisible(c: char) -> bool {
        matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}' | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
            | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}'
            | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
    }

    /// As the half-width letters it looks like.
    fn half_width(name: &str) -> String {
        let half = |c| match c {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
            _ => c,
        };
        name.chars().map(half).collect()
    }

    /// `raw` as the name of a folder of 收藏 is kept, without what does not show; else why it cannot be: `reserved`, or
    /// `invalid`, blank or past [`MAX_FOLDER`].
    pub fn clip_folder(raw: &str) -> Result<String, &'static str> {
        let name = note(&shown(raw));
        if name.is_empty() || name.chars().count() > MAX_FOLDER {
            Err("invalid")
        } else if RESERVED_CLIP_FOLDERS.iter().any(|r| r.eq_ignore_ascii_case(&half_width(&name))) {
            Err("reserved")
        } else {
            Ok(name)
        }
    }

    /// [`merge`]'s result: how many lines it skipped, and how many keyless ones it added.
    #[derive(Debug)]
    pub struct Merged {
        pub entries: Vec<QuickPhraseEntry>,
        pub duplicates: usize,
        pub too_long: usize,
        pub bad_key: usize,
        pub folders: Vec<String>,
        pub keyless: usize,
    }

    /// `lines` added after `mine` when valid and not there already ([`QuickPhraseEntry::same_as`]); same-named
    /// folders merge.
    pub fn merge(
        mine: &[QuickPhraseEntry],
        lines: &[QuickPhraseEntry],
        folders: &[String],
        new_folders: &[String],
    ) -> Merged {
        let mut out = mine.to_vec();
        let mut seen: HashSet<(String, String, String)> =
            mine.iter().map(|e| (folded(&e.key), e.note.clone(), e.content.clone())).collect();
        let (mut duplicates, mut too_long, mut bad_key, mut keyless) = (0, 0, 0, 0);
        for line in lines {
            let e = QuickPhraseEntry { note: note(&line.note), ..line.clone() };
            if e.content.is_empty() {
                // only a quoted "" gives no content: no line at all
            } else if !(e.keyless() || valid_key(&e.key)) || !valid_note(&e.note) || (e.keyless() && e.note.is_empty())
            {
                bad_key += 1;
            } else if utf16_len(&e.content) > MAX_CONTENT {
                too_long += 1;
            } else if !seen.insert((folded(&e.key), e.note.clone(), e.content.clone())) {
                duplicates += 1;
            } else {
                if e.keyless() {
                    keyless += 1;
                }
                out.push(e);
            }
        }
        let all = distinct_folders(
            folders.iter().chain(new_folders).map(String::as_str).chain(out.iter().map(|e| e.folder.as_str())),
        );
        Merged { entries: out, duplicates, too_long, bad_key, folders: all, keyless }
    }
}

/// `QuickPhraseExcerpt`.
pub mod excerpt {
    use super::*;

    pub const ELLIPSIS: &str = "…";
    pub const MORE_LINES: &str = "⏎";

    /// The first line cut to `width` columns (a wide char two), with [`ELLIPSIS`], and [`MORE_LINES`] when more
    /// follow.
    pub fn of(content: &str, width: usize) -> String {
        let newline = content.find('\n');
        // a CRLF file's line ends at its \r too
        let first = newline.map_or(content, |n| &content[..n]);
        let first = first.strip_suffix('\r').unwrap_or(first);
        let more = newline.is_some_and(|n| !is_blank(&content[n + 1..]));
        let mut out = String::new();
        let mut used = 0;
        let mut cut = false;
        for c in first.chars() {
            let w = if wide(c as u32) { 2 } else { 1 };
            if used + w > width {
                cut = true;
                break;
            }
            out.push(c);
            used += w;
        }
        if cut {
            out.push_str(ELLIPSIS);
        }
        if more {
            out.push_str(MORE_LINES);
        }
        out
    }

    /// The settings page's and the candidate list's width.
    pub const WIDTH: usize = 24;

    // East Asian wide and full width, roughly
    fn wide(c: u32) -> bool {
        [
            0x1100..=0x115F,
            0x2E80..=0xA4CF,
            0xAC00..=0xD7A3,
            0xF900..=0xFAFF,
            0xFE30..=0xFE4F,
            0xFF00..=0xFF60,
            0xFFE0..=0xFFE6,
            0x1F300..=0x1F64F,
            0x1F900..=0x1F9FF,
            0x20000..=0x3FFFD,
        ]
        .iter()
        .any(|r| r.contains(&c))
    }
}
