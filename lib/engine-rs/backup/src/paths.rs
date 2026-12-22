//! The names a backup may carry: zip entries and item paths are `/`-separated UTF-8 in NFC, nothing that
//! climbs out of where they are put, nothing two of them share once case is ignored; theme and layout ids are kept to
//! what is safe as a directory's name and inside `user:<id>`.

use crate::Refusal;
use crate::limits::{ENTRIES, NAMES_BYTES};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::Path;
use unicode_normalization::{UnicodeNormalization, is_nfc};

pub const SEGMENT_BYTES: usize = 255;
/// with the staging's own path before it, within the 1024 an iPhone opens
pub const PATH_BYTES: usize = 512;
/// a backup's deepest is six
pub const SEGMENTS: usize = 16;
pub const ID_BYTES: usize = 64;

/// A file's place as `Names` reads it, `/` between names: Windows writes `\` where a joined name wrote `/`.
pub(crate) fn place(p: &Path) -> String {
    let s = p.to_string_lossy();
    if cfg!(windows) { s.replace('\\', "/") } else { s.into_owned() }
}

/// A segment as a file system that folds case compares it (ext4's and f2fs's way): characters nobody sees dropped,
/// case folded in full (`ß` is `ss`), in one form.
pub(crate) fn fold(segment: &str) -> String {
    let seen = segment.nfd().filter(|&c| !ignorable(c));
    // there and back: each way alone leaves some pairs apart (`ſ`, `ẞ`)
    seen.flat_map(char::to_lowercase).flat_map(char::to_uppercase).flat_map(char::to_lowercase).nfc().collect()
}

/// Unicode's Default_Ignorable_Code_Point: the soft hyphen, joiners, the bidi controls, variation selectors.
pub(crate) fn ignorable(c: char) -> bool {
    matches!(u32::from(c), 0xAD | 0x34F | 0x61C | 0x115F..=0x1160 | 0x17B4..=0x17B5 | 0x180B..=0x180F
        | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0
        | 0xFFF0..=0xFFF8 | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A | 0xE0000..=0xE0FFF)
}

/// Whether a segment names one of the restores' own directories (`.youmo-restore/`, `.youmo-undo/`) on a file system
/// that folds case.
pub(crate) fn ours(segment: &str) -> bool {
    fold(segment).starts_with(".youmo-")
}

/// Whether `name` may be an entry's name or an item's path: `/` between segments, none empty, `.` or `..`, no
/// backslash or control character, not absolute, a `/` at the end only for a directory, at most [SEGMENT_BYTES] a
/// segment, [SEGMENTS] of them and [PATH_BYTES] in all, in NFC (a writer normalizes, a reader refuses what is not),
/// and no segment the restore's own.
pub fn valid_name(name: &str) -> bool {
    let body = name.strip_suffix('/').unwrap_or(name);
    let fits = |s: &str| s.len() <= SEGMENT_BYTES && !matches!(fold(s).as_str(), "" | "." | "..") && !ours(s);
    name.len() <= PATH_BYTES
        && !name.contains('\\')
        && !name.chars().any(char::is_control)
        && is_nfc(name)
        && body.split('/').count() <= SEGMENTS
        && body.split('/').all(fits)
}

/// Whether Windows keeps [name] as it is, put under a directory: no `:` (`C:x` is relative to a drive's own
/// directory and replaces the path it is joined to, `a:b` is a file's stream), none of `<>"|?*`, no segment ending in
/// `.` or ` ` (dropped, so two names land on one file), no device's name (`CON`, `com1.txt`). The phones take them
/// all, and a backup made there may carry one: only Windows holds a name to this ([fits_here]).
pub fn windows_keeps(name: &str) -> bool {
    let segment = |s: &str| {
        let stem = s.split('.').next().unwrap_or(s).trim_end_matches(' ').to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
            || ["COM", "LPT"].iter().filter_map(|d| stem.strip_prefix(d)).any(|n| {
                matches!(n, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "\u{b9}" | "\u{b2}" | "\u{b3}")
            });
        !device && !s.ends_with(['.', ' ']) && !s.contains([':', '<', '>', '"', '|', '?', '*'])
    };
    name.strip_suffix('/').unwrap_or(name).split('/').all(segment)
}

/// Whether [name] may be a path on this system: [windows_keeps] on Windows, anything [valid_name] takes elsewhere.
pub fn fits_here(name: &str) -> bool {
    !cfg!(windows) || windows_keeps(name)
}

/// The name as a writer puts it: iOS may hand a file's name over in NFD.
pub fn to_nfc(name: &str) -> String {
    name.nfc().collect()
}

/// The names one zip has carried, compared as [fold] makes them: Android's external storage folds case, so
/// `themes/Mine/x` and `themes/mine/x` would land on one file. A tree, so that a directory is held once.
#[derive(Default)]
pub struct Names {
    /// by the directory's number and the name in it, folded
    nodes: HashMap<(u32, Box<str>), Node>,
    bytes: u64,
}

struct Node {
    id: u32,
    what: What,
    /// the name, where folding changed it
    written: Option<Box<str>>,
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    File,
    /// a directory something is in
    Implied,
    /// a directory added itself
    Dir,
}

impl Names {
    /// False where `name` is one already added, would make a file where a directory is or the other way round, or has
    /// a directory of another's in other case.
    pub fn add(&mut self, name: &str) -> bool {
        let (body, end) = name.strip_suffix('/').map_or((name, What::File), |b| (b, What::Dir));
        self.bytes += name.len() as u64;
        let mut at = 0;
        let mut segments = body.split('/').peekable();
        while let Some(s) = segments.next() {
            let what = if segments.peek().is_some() { What::Implied } else { end };
            let folded = fold(s).into_boxed_str();
            let written = (*folded != *s).then(|| Box::from(s));
            let id = self.nodes.len() as u32 + 1;
            match self.nodes.entry((at, folded)) {
                Entry::Vacant(v) => at = v.insert(Node { id, what, written }).id,
                Entry::Occupied(mut o) => {
                    let n = o.get_mut();
                    if n.written != written
                        || n.what == What::File
                        || what == What::File
                        || (n.what, what) == (What::Dir, What::Dir)
                    {
                        return false;
                    }
                    if what == What::Dir {
                        n.what = what;
                    }
                    at = n.id;
                }
            }
        }
        true
    }

    /// One more entry's name held to every rule and to what all names may take: each directory counts as an entry,
    /// listed or not. It may be one this system cannot keep ([fits_here]), and is then not to be put anywhere.
    pub(crate) fn take(&mut self, name: &str) -> Result<(), Refusal> {
        if !valid_name(name) || !self.add(name) {
            return Err(Refusal::BadPath);
        }
        if self.nodes.len() as u64 > ENTRIES {
            return Err(Refusal::TooManyEntries);
        }
        if self.bytes > NAMES_BYTES { Err(Refusal::TooBig) } else { Ok(()) }
    }
}

/// `[a-z0-9_-]{1,64}`: a theme's or a layout's id, a directory's name and part of `user:<id>`.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= ID_BYTES && id.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
}

/// An id for a theme or layout named `name` (kept as the item's `name`): ASCII letters lowered, every run of other
/// characters one `-`, `fallback` where nothing is left; `-2`, `-3`… after it while `taken` says it is.
pub fn to_id(name: &str, fallback: &str, taken: impl Fn(&str) -> bool) -> String {
    debug_assert!(valid_id(fallback));
    let mut base = String::new();
    for c in name.chars().map(|c| c.to_ascii_lowercase()) {
        if matches!(c, 'a'..='z' | '0'..='9' | '_' | '-') {
            base.push(c);
        } else if !base.is_empty() && !base.ends_with('-') {
            base.push('-');
        }
    }
    let base = match base.trim_end_matches('-') {
        "" => fallback,
        b => b,
    };
    (1..)
        .map(|n| {
            let suffix = if n == 1 { String::new() } else { format!("-{n}") };
            // all ASCII: any cut is on a character's edge
            let cut = &base[..base.len().min(ID_BYTES - suffix.len())];
            let cut = match cut.trim_end_matches('-') {
                "" => cut,
                c => c,
            };
            format!("{cut}{suffix}")
        })
        .find(|id| !taken(id))
        .unwrap_or_else(|| unreachable!())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_backup_may_carry() {
        for ok in [
            "settings.json",
            "themes/mine/",
            "themes/mine/theme.xml",
            "words/学到的.fxlb",
            "a/.hidden",
            "a/b..c",
            "a/👨\u{200d}👩.mb",
        ] {
            assert!(valid_name(ok), "{ok}");
        }
        let long_segment = format!("a/{}", "x".repeat(SEGMENT_BYTES + 1));
        let long_path = vec!["x".repeat(200); 3].join("/");
        let deep = vec!["a"; SEGMENTS + 1].join("/");
        let nfd = "themes/caf\u{0065}\u{0301}.xml";
        for bad in [
            "",
            "/",
            "/etc/passwd",
            "../x",
            "a/../x",
            "a/./x",
            "a//b",
            "a\\b",
            "a/b//",
            "a\0b",
            "a\nb",
            ".youmo-restore/x",
            "android/files/.youmo-undo/",
            "android/external/.Youmo-undo/x",
            "android/external/.YOUMO-RESTORE/x",
            "android/external/.you\u{ad}mo-undo/x",
            "android/external/\u{200d}.youmo-undo/x",
            "a/.\u{200b}./x",
            "a/\u{feff}/x",
            nfd,
            &long_segment,
            &long_path,
            &deep,
        ] {
            assert!(!valid_name(bad), "{bad:?}");
        }
        assert!(!valid_name(nfd));
        // what Windows keeps: none of these is any other platform's fault
        for kept in
            ["themes/mine/theme.xml", "a/b..c", "a/.hidden", "a/console.xml", "a/com10", "a/lpt", "a/nul_x", "x/"]
        {
            assert!(windows_keeps(kept), "{kept}");
        }
        for bad in [
            "C:x",
            "a/C:x",
            "a/b:stream",
            "a/b.",
            "a/b ",
            "a./b",
            "CON",
            "a/con",
            "a/Nul.txt",
            "a/aux .x",
            "a/COM1",
            "a/lpt\u{b9}",
            "a/conout$",
            "a/b?",
            "a/<b>",
            "a/b|c",
            "a/\"b\"",
            "a/b*",
            "con/",
        ] {
            assert!(valid_name(bad) && !windows_keeps(bad), "{bad:?}");
            assert_eq!(fits_here(bad), !cfg!(windows), "{bad:?}");
            assert_eq!(Names::default().take(bad), Ok(()), "{bad:?}: a phone's backup may hold it");
        }
        assert!(valid_name(&to_nfc(nfd)));
        assert!(valid_name(&"x".repeat(SEGMENT_BYTES)) && valid_name(&vec!["a"; SEGMENTS].join("/")));
    }

    #[test]
    fn names_alike_once_case_and_form_are_ignored() {
        let mut n = Names::default();
        assert!(n.add("themes/mine/theme.xml"));
        assert!(!n.add("themes/mine/theme.xml"));
        assert!(!n.add("themes/Mine/theme.xml"));
        assert!(!n.add("THEMES/mine/THEME.XML"));
        assert!(n.add("themes/mine/"), "a directory already implied may be an entry of its own");
        assert!(!n.add("themes/mine/"));
        assert!(!n.add("themes/mine"), "a file where a directory is");
        assert!(!n.add("themes/mine/theme.xml/x"), "a directory where a file is");
        assert!(n.add("data/café"));
        assert!(!n.add("data/cafe\u{0301}"), "the same name in NFD");
        assert!(!n.add("data/CAFÉ"));
        assert!(
            n.add("data/strasse") && !n.add("data/Straße") && !n.add("data/STRAẞE") && !n.add("data/\u{17f}trasse")
        );
        assert!(!n.add("data/str\u{ad}asse"), "a character no one sees");
        assert!(!n.add("DATA/other"), "a directory in another case would merge with it");
        assert!(n.add("data/other"));
    }

    #[test]
    fn all_names_together_are_held_to_a_size() {
        let mut n = Names::default();
        // 14 directories each, none an entry
        let deep = |i: usize| format!("{i}{}", "/a".repeat(14));
        let last = (0..).map(|i| n.take(&deep(i))).position(|r| r == Err(Refusal::TooManyEntries)).unwrap();
        assert_eq!(last as u64, ENTRIES / 15);
        let mut n = Names::default();
        let long = |i: usize| format!("{i:0200}/{i:0200}");
        let last = (0..).map(|i| n.take(&long(i))).position(|r| r == Err(Refusal::TooBig)).unwrap();
        assert_eq!(last as u64, NAMES_BYTES / 401);
    }

    #[test]
    fn ids() {
        let none = |_: &str| false;
        assert!(valid_id("mine") && valid_id("my_theme-2") && valid_id(&"a".repeat(64)));
        assert!(
            !valid_id("") && !valid_id("Mine") && !valid_id("我的") && !valid_id("a b") && !valid_id(&"a".repeat(65))
        );
        assert_eq!(to_id("mine", "theme", none), "mine");
        assert_eq!(to_id("a--b", "theme", none), "a--b");
        assert_eq!(to_id("My Theme!", "theme", none), "my-theme");
        assert_eq!(to_id("我的主题", "theme", none), "theme");
        assert_eq!(to_id("我的 Pixel 主题", "theme", none), "pixel");
        assert_eq!(to_id("Mine", "theme", |id| id == "mine"), "mine-2");
        assert_eq!(to_id("我的", "theme", |id| id == "theme" || id == "theme-2"), "theme-3");
        let long = to_id(&"b".repeat(80), "theme", |id| id.len() == 64 && !id.contains('-'));
        assert_eq!(long, format!("{}-2", "b".repeat(62)));
        for id in [long, to_id("Ä-ö", "theme", none), to_id("x_-", "theme", none)] {
            assert!(valid_id(&id), "{id}");
        }
    }
}
