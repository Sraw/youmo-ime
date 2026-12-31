// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The text of a file the user picked, for every import: UTF-8, UTF-16 by its byte order mark or where it plainly is
//! without one, else GB18030 (older Windows). Big5 cannot be told from GBK, and is not guessed at.

use super::charset::{Charset, Step};

/// What a picked file that is no text is refused with.
pub const NOT_TEXT: &str = "这不是文本文件";

const UTF8_MARK: &[u8] = b"\xEF\xBB\xBF";
/// How much of a file's start [utf16] looks at: a reader of a large one needs no more either.
pub const LOOKED_AT: usize = 4096;
// UTF-16 without its mark has ASCII letters, digits, signs and line ends, so many and one unit in so many: a NUL or two
// strayed into other text make fewer
const FEWEST_PLAIN: usize = 4;
const PLAIN_IN: usize = 8;

/// The UTF-16 that the file starting with [head] (all of it, or [LOOKED_AT] bytes at least) is in, and its mark's
/// length.
pub fn utf16(head: &[u8]) -> Option<(Charset, usize)> {
    match head {
        [0xFF, 0xFE, ..] => return Some((Charset::Utf16Le, 2)),
        [0xFE, 0xFF, ..] => return Some((Charset::Utf16Be, 2)),
        _ => {}
    }
    let head = &head[..head.len().min(LOOKED_AT)];
    // no other text has a NUL, which is half of each ASCII character here
    if head.len() % 2 != 0 || !head.contains(&0) {
        return None;
    }
    let (little, big) = (plain_units(head, u16::from_le_bytes), plain_units(head, u16::from_be_bytes));
    let (charset, plain) = if little >= big { (Charset::Utf16Le, little) } else { (Charset::Utf16Be, big) };
    plain.filter(|&n| n >= FEWEST_PLAIN && n * PLAIN_IN >= head.len() / 2).map(|_| (charset, 0))
}

// how many of [head]'s units are plain ASCII; None where one is of no text, as a binary file soon has
fn plain_units(head: &[u8], unit: fn([u8; 2]) -> u16) -> Option<usize> {
    let mut plain = 0;
    let mut chars = char::decode_utf16(head.chunks_exact(2).map(|b| unit([b[0], b[1]]))).peekable();
    while let Some(c) = chars.next() {
        match c {
            Ok('\t' | '\n' | '\r' | ' '..='~') => plain += 1,
            // U+0A00 is a line end read the wrong way round
            Ok('\0'..='\u{9F}' | '\u{A00}' | '\u{FFFE}' | '\u{FFFF}') => return None,
            Ok(_) => {}
            // a pair the end of [head] cuts
            Err(e) if chars.peek().is_none() && e.unpaired_surrogate() < 0xDC00 => {}
            Err(_) => return None,
        }
    }
    Some(plain)
}

/// [bytes] as text whatever they are, a broken sequence a U+FFFD: a word list loses that line alone.
pub fn decode(bytes: &[u8]) -> String {
    if let Some((charset, mark)) = utf16(bytes) {
        return charset.string(&bytes[mark..]);
    }
    std::str::from_utf8(bytes).map_or_else(|_| Charset::Gb18030.string(bytes), str::to_owned)
}

/// [decode], for a list read line by line: an error for one with a NUL, a picture or a pack picked by mistake.
pub fn picked_text(bytes: &[u8]) -> Result<String, String> {
    // UTF-8's mark, which an older Notepad writes, would be part of the first line
    let bytes = bytes.strip_prefix(UTF8_MARK).unwrap_or(bytes);
    let text = match std::str::from_utf8(bytes) {
        Err(_) if utf16(bytes).is_some() => decode(bytes),
        // its broken characters alone are lost, where GB18030 would make others of all
        Err(_) if damaged_utf8(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        Err(_) => cp936(bytes, false).unwrap_or_default(),
        Ok(_) => decode(bytes),
    };
    if text.contains('\0') { Err(NOT_TEXT.into()) } else { Ok(text) }
}

/// [picked_text], for a file taken whole or not at all: None too for one with a byte that is broken in its charset.
pub fn whole_text(bytes: &[u8]) -> Option<String> {
    let strictly = |charset: Charset, from: &[u8]| String::from_utf16(&charset.decode_strict(from)?).ok();
    let text = match (utf16(bytes), bytes.strip_prefix(UTF8_MARK)) {
        (Some((charset, mark)), _) => strictly(charset, &bytes[mark..])?,
        (None, Some(marked)) => std::str::from_utf8(marked).ok()?.to_owned(),
        (None, None) => match std::str::from_utf8(bytes) {
            Ok(text) => text.to_owned(),
            Err(_) if damaged_utf8(bytes) => return None,
            Err(_) => cp936(bytes, true)?,
        },
    };
    (!text.contains('\0')).then_some(text)
}

// GB18030 as Windows' code page 936 has it, where 0x80 alone is the euro sign; a broken sequence a U+FFFD, or None if
// [strict]
fn cp936(bytes: &[u8], strict: bool) -> Option<String> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while !rest.is_empty() {
        let read = match Charset::Gb18030.step(rest, usize::MAX) {
            Step::One(c, n) => {
                out.push(c);
                n
            }
            Step::Two(high, low, n) => {
                out.extend([high, low]);
                n
            }
            Step::Malformed(_) if rest[0] == 0x80 => {
                out.push('€' as u16);
                1
            }
            _ if strict => return None,
            Step::Malformed(n) => {
                out.push(0xFFFD);
                n
            }
            Step::Underflow | Step::Overflow => {
                out.push(0xFFFD);
                break;
            }
        };
        rest = &rest[read..];
    }
    if strict { String::from_utf16(&out).ok() } else { Some(String::from_utf16_lossy(&out)) }
}

/// Whether [bytes] are UTF-8 with a few broken bytes: that may well decode as GB18030, all of it into other characters,
/// while GBK read as UTF-8 breaks about as often as it makes a character of three bytes.
pub fn damaged_utf8(bytes: &[u8]) -> bool {
    const FEW: usize = 2;
    if std::str::from_utf8(bytes).is_ok() || utf16(bytes).is_some() {
        return false;
    }
    let (mut wide, mut broken) = (0, 0);
    let mut rest = bytes;
    while !rest.is_empty() {
        let read = match Charset::Utf8.step(rest, usize::MAX) {
            Step::One(_, n) | Step::Two(_, _, n) => {
                wide += usize::from(n >= 3);
                n
            }
            Step::Malformed(n) => {
                broken += 1;
                n
            }
            Step::Underflow | Step::Overflow => {
                broken += 1;
                break;
            }
        };
        rest = &rest[read..];
    }
    wide >= broken * FEW
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str, to: fn(u16) -> [u8; 2]) -> Vec<u8> {
        text.encode_utf16().flat_map(to).collect()
    }

    fn gbk(text: &str) -> Vec<u8> {
        // the characters these tests type
        text.chars()
            .flat_map(|c| match c {
                '你' => vec![0xC4, 0xE3],
                '好' => vec![0xBA, 0xC3],
                '一' => vec![0xD2, 0xBB],
                '\u{20000}' => vec![0x95, 0x32, 0x82, 0x36],
                c => vec![u8::try_from(c).unwrap()],
            })
            .collect()
    }

    const TEXT: &str = "你=ab\r\n好 cd\r\n一=ef\r\n\u{20000}=gh\r\n";

    #[test]
    fn a_text_reads_the_same_in_each_charset() {
        let marked = format!("\u{feff}{TEXT}");
        for bytes in [
            TEXT.as_bytes().to_vec(),
            marked.as_bytes().to_vec(),
            gbk(TEXT),
            units(&marked, u16::to_le_bytes),
            units(&marked, u16::to_be_bytes),
            units(TEXT, u16::to_le_bytes),
            units(TEXT, u16::to_be_bytes),
        ] {
            assert_eq!(whole_text(&bytes).as_deref(), Some(TEXT), "{bytes:x?}");
            assert_eq!(picked_text(&bytes).as_deref(), Ok(TEXT), "{bytes:x?}");
        }
        assert_eq!((whole_text(b"").as_deref(), picked_text(b"").as_deref()), (Some(""), Ok("")));
    }

    #[test]
    fn a_file_that_is_no_text_is_refused() {
        let files: [&[u8]; 10] = [
            b"PK\x03\x04\x14\0\x06\0\x08\0\0\0!\0\x7C\x6C\x98\x16\x6C\x01\0\0[Content_Types].xml",
            b"\xff\xd8\xff\xe0\x00\x10JFIF\x00\x01",
            b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR",
            b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1\0\0\0\0\0\0\0\0",
            b"a\0b",
            "你=ab\n\0".as_bytes(),
            b"a\0\0\0",
            b"\0\0\0\0",
            b"\x01\0a\0b\0c\0",
            b"\0\x01\0\0\0\x0c\0\x80",
        ];
        for f in files {
            assert_eq!((whole_text(f), picked_text(f)), (None, Err(NOT_TEXT.into())), "{f:x?}");
        }
        // any bytes at all, of a fixed seed
        let mut seed = 0x2545_F491_4F6C_DD1D_u64;
        for size in 64..320 {
            let bytes: Vec<u8> = (0..size)
                .map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    seed.to_le_bytes()[3]
                })
                .collect();
            assert_eq!(whole_text(&bytes), None, "{bytes:x?}");
        }
    }

    #[test]
    fn a_euro_sign_of_windows_is_one_byte_and_never_half_a_character() {
        // 你 €5, then a character whose second byte is 0x80
        let bytes = b"\xC4\xE3 \x805\n\x81\x80=ab\n";
        let read = "你 €5\n亐=ab\n";
        assert_eq!((whole_text(bytes).as_deref(), picked_text(bytes).as_deref()), (Some(read), Ok(read)));
    }

    #[test]
    fn a_broken_byte_refuses_a_whole_text_and_costs_a_list_one_character() {
        let mut cut = gbk("你=ab\n好");
        cut.pop();
        assert_eq!((whole_text(&cut), picked_text(&cut).as_deref()), (None, Ok("你=ab\n\u{fffd}")));
        let odd = [&units("\u{feff}你=ab", u16::to_le_bytes)[..], b"\n"].concat();
        assert_eq!((whole_text(&odd), picked_text(&odd).as_deref()), (None, Ok("你=ab\u{fffd}")));
        assert_eq!(whole_text(b"\xEF\xBB\xBF\xC4\xE3"), None, "marked as UTF-8");
        // 你好 six times and a byte lost, which GB18030 reads as other characters
        let damaged = [&"你好".repeat(6).into_bytes()[..], b"\xE4\xBD"].concat();
        assert!(Charset::Gb18030.decode_strict(&damaged).is_some());
        assert_eq!(whole_text(&damaged), None);
        assert_eq!(picked_text(&damaged), Ok("你好".repeat(6) + "\u{fffd}"));
        let latin = "yh 你好\ncf caf".as_bytes().iter().chain(b"\xE9au lait\nab cd\n").copied().collect::<Vec<_>>();
        assert_eq!((whole_text(&latin), damaged_utf8(&latin)), (None, true));
        assert_eq!(picked_text(&latin).as_deref(), Ok("yh 你好\ncf caf\u{fffd}au lait\nab cd\n"));
    }

    #[test]
    fn utf16_is_told_from_the_start_of_a_large_file() {
        // each start a pair cut in two
        for (lead, to) in [("", u16::to_le_bytes as fn(u16) -> [u8; 2]), ("a", u16::to_be_bytes)] {
            let text = lead.to_owned() + &"\u{20000}=ab\n".repeat(2000);
            let bytes = units(&text, to);
            assert_eq!(utf16(&bytes[..LOOKED_AT]), utf16(&bytes));
            assert_eq!(whole_text(&bytes), Some(text));
        }
    }
}
