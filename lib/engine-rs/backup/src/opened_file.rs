//! What a file another app opens with this one is: by its first zip entry or its root, then by its name, as a file
//! manager may give no extension and a type that says nothing. The file is untrusted: only its start is looked at,
//! and each kind's own import checks the rest and asks.

use crate::{MANIFEST, THEME_XML};
use youmo_engine::text::picked;
use youmo_scene::layout::pack_layouts;

/// The most of a file [of] looks at: what a layout may hold.
pub const HEAD: usize = pack_layouts::MAX_BYTES;

/// A pack's first entry (`youmo_pack::manifest::NAME`; this crate does not link the pack's signatures).
const PACK_MANIFEST: &str = "manifest.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenedFile {
    Pack,
    Backup,
    /// A 4.0 pack, or by its name a 3.0 theme, whose first entry says nothing.
    Theme,
    Layout,
    /// A double pinyin scheme: `.youmosp`, or fcitx5's own `.ini`.
    Scheme,
    /// Named as the dictionary import takes them.
    Dictionary,
    /// Nothing the app imports.
    Other,
}

/// What the file starting with [head] (its first [HEAD] bytes, or all of it) and called [name] is.
pub fn of(head: &[u8], name: Option<&str>) -> OpenedFile {
    let head = &head[..head.len().min(HEAD)];
    let read = if head.starts_with(b"PK") { by_first_entry(head) } else { by_root(&picked::decode(head)) };
    read.or_else(|| name.and_then(named)).unwrap_or(OpenedFile::Other)
}

/// By its extension: one damaged, or that would not open, is then refused by its own import, which says why.
fn named(name: &str) -> Option<OpenedFile> {
    let name = name.to_lowercase();
    Some(match name.rsplit_once('.')?.1 {
        "youmopack" => OpenedFile::Pack,
        "youmobackup" => OpenedFile::Backup,
        "theme" => OpenedFile::Theme,
        "layout" => OpenedFile::Layout,
        "youmosp" => OpenedFile::Scheme,
        "txt" | "dict" | "scel" | "fxlb" => OpenedFile::Dictionary,
        "yaml" if name.ends_with(".dict.yaml") => OpenedFile::Dictionary,
        // one turned off on Android's dictionary page, as shared from there
        "disable" if name.ends_with(".txt.disable") => OpenedFile::Dictionary,
        _ => return None,
    })
}

// from its local header: the directory at the end may be gigabytes on
fn by_first_entry(head: &[u8]) -> Option<OpenedFile> {
    if !head.starts_with(b"PK\x03\x04") {
        return None;
    }
    let len = usize::from(u16::from_le_bytes([*head.get(26)?, *head.get(27)?]));
    match std::str::from_utf8(head.get(30..30 + len)?).ok()? {
        PACK_MANIFEST => Some(OpenedFile::Pack),
        MANIFEST => Some(OpenedFile::Backup),
        THEME_XML => Some(OpenedFile::Theme),
        _ => None,
    }
}

fn by_root(text: &str) -> Option<OpenedFile> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if is_layout(text) {
        Some(OpenedFile::Layout)
    } else if is_scheme(text) {
        Some(OpenedFile::Scheme)
    } else {
        None
    }
}

// its first section, after comments
fn is_scheme(text: &str) -> bool {
    text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with(['#', ';'])) == Some("[方案]")
}

// <keyboard after the declaration and comments, by hand: the import's reader refuses what is wrong further on
fn is_layout(text: &str) -> bool {
    let mut rest = text.trim_start();
    while let Some((open, close)) = [("<?", "?>"), ("<!--", "-->")].into_iter().find(|(o, _)| rest.starts_with(o)) {
        let Some(end) = rest[open.len()..].find(close) else { return false };
        rest = rest[open.len() + end + close.len()..].trim_start();
    }
    rest.strip_prefix("<keyboard").is_some_and(|r| r.starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    // the local headers of stored entries, all the rule reads of a zip
    fn zip(names: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for n in names {
            out.extend(b"PK\x03\x04\x14\0\0\x08\0\0");
            out.extend([0; 16]);
            out.extend((n.len() as u16).to_le_bytes());
            out.extend([0; 2]);
            out.extend(*n);
            out.extend(b"{}");
        }
        out
    }

    fn cut() -> Vec<u8> {
        zip(&[b"manifest.json"])[..12].to_vec()
    }

    fn text(t: &str, name: Option<&str>) -> OpenedFile {
        of(t.as_bytes(), name)
    }

    #[test]
    fn the_first_entry_of_a_pack_is_the_pack_crates() {
        assert_eq!(PACK_MANIFEST, youmo_pack::manifest::NAME);
    }

    // @Uat("ST-372")
    #[test]
    fn a_file_is_told_by_its_first_entry_then_its_name() {
        // a file manager's URI may name no extension: the first entry alone says which
        assert_eq!(of(&zip(&[b"manifest.json", b"manifest.sig"]), None), OpenedFile::Pack);
        assert_eq!(of(&zip(&[MANIFEST.as_bytes(), b"settings.json"]), None), OpenedFile::Backup);
        // the manifest not first is no pack an import would take, a zip of words none either
        assert_eq!(of(&zip(&[b"engine/pinyin.data", b"manifest.json"]), None), OpenedFile::Other);
        assert_eq!(of(&zip(&[b"words.txt"]), None), OpenedFile::Other);
        // a damaged one goes to its own import, which says what is wrong
        assert_eq!(of(&cut(), Some("words.youmopack")), OpenedFile::Pack);
        assert_eq!(of(&zip(&[b"settings.json"]), Some("youmo_2026.YOUMOBACKUP")), OpenedFile::Backup);
        assert_eq!(of(&cut(), Some("youmopack")), OpenedFile::Other);
        // the content before the name
        assert_eq!(of(&zip(&[MANIFEST.as_bytes()]), Some("x.youmopack")), OpenedFile::Backup);
        // no zip, nothing, a picture, a zip cut inside its first header
        assert_eq!(text("你好 ni'hao\n", None), OpenedFile::Other);
        assert_eq!(of(&[], None), OpenedFile::Other);
        assert_eq!(of(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], None), OpenedFile::Other);
        assert_eq!(of(&cut(), None), OpenedFile::Other);
        // an entry's name in GBK
        let gbk = zip(&[b"\xb4\xca\xbf\xe2.txt"]);
        assert_eq!(of(&gbk, None), OpenedFile::Other);
        assert_eq!(of(&gbk, Some("x.youmopack")), OpenedFile::Pack);
    }

    // @Uat("ST-372")
    #[test]
    fn a_dictionary_is_told_by_its_name_alone() {
        for name in
            ["words.txt", "a.b.SCEL", "libime.dict", "mine.fxlb", "rime.dict.yaml", "/x/words.TXT", "off.txt.disable"]
        {
            assert_eq!(text("你好 ni'hao\n", Some(name)), OpenedFile::Dictionary, "{name}");
            assert_eq!(of(&cut(), Some(name)), OpenedFile::Dictionary, "{name}");
        }
        for name in ["notes.md", "txt", "default.yaml", "dict.yaml", "a.disable", "", "a."] {
            assert_eq!(text("你好 ni'hao\n", Some(name)), OpenedFile::Other, "{name}");
        }
    }

    // @Uat("ST-535", "ST-536", "ST-537", "SP-125")
    #[test]
    fn a_theme_by_its_first_entry_a_layout_by_its_root_then_by_their_names() {
        assert_eq!(of(&zip(&[b"theme.xml", b"key.png"]), None), OpenedFile::Theme);
        assert_eq!(of(&zip(&[b"key.png", b"theme.xml"]), None), OpenedFile::Other);
        // a scheme by its first section, or by its name
        assert_eq!(text("\u{feff}; 群友的\r\n[方案]\r\n方案名称=我的小鹤\r\n", None), OpenedFile::Scheme);
        assert_eq!(of(b"; \xC8\xBA\xD3\xD1\r\n[\xB7\xBD\xB0\xB8]\r\n", None), OpenedFile::Scheme, "GBK");
        assert_eq!(text("iu=Q", Some("mine.YOUMOSP")), OpenedFile::Scheme);
        assert_eq!(text("你好\n[方案]\n", None), OpenedFile::Other);
        // a 3.0 theme's first entry says nothing: its name does, damaged ones too
        assert_eq!(of(&zip(&[b"mine.json"]), Some("mine.theme")), OpenedFile::Theme);
        assert_eq!(of(&zip(&[b"mine.json"]), None), OpenedFile::Other);
        assert_eq!(of(&cut(), Some("mine.THEME")), OpenedFile::Theme);
        assert_eq!(text("", Some("a.theme")), OpenedFile::Theme);
        // a layout by its root, past the declaration and what is said before it
        for t in [
            "<keyboard id=\"a\">",
            "\u{feff}<?xml version=\"1.0\"?>\n<!-- <theme> > -->\r\n<!--a--><keyboard\n id=\"a\"/>",
            "<keyboard/>",
        ] {
            assert_eq!(text(t, None), OpenedFile::Layout, "{t}");
            assert_eq!(text(t, Some("a.txt")), OpenedFile::Layout, "{t}");
        }
        // in UTF-16, with its mark and without
        let wide: Vec<u8> = "\u{feff}<keyboard id=\"a\"/>".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!((of(&wide, None), of(&wide[2..], None)), (OpenedFile::Layout, OpenedFile::Layout));
        // other text is not one, unless its name says so
        for t in ["<keyboards>", "<keyboard", "<LinearLayout>", "<!-- <keyboard> ", "<?xml", "x<keyboard>", "<svg/>"] {
            assert_eq!(text(t, None), OpenedFile::Other, "{t}");
            assert_eq!(text(t, Some("a.layout")), OpenedFile::Layout, "{t}");
        }
        // past what a layout may hold it is not looked for
        assert_eq!(text(&(" ".repeat(HEAD) + "<keyboard>"), None), OpenedFile::Other);
    }
}
