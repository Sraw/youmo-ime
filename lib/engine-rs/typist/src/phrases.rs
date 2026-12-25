//! 自定义短语's import, as Android's `PinyinCustomPhraseFragment` has it.

use crate::typist::{PhraseLine, phrases_of};
use std::collections::HashSet;
use youmo_engine::user::word_lists;

/// The whole list is written at each save and read by the engine at each start.
pub const MAX_PHRASES: usize = 5000;

/// A file's phrases to go after the list, and how many more had no room.
#[derive(Debug, PartialEq, Eq)]
pub struct PhraseImport {
    pub added: Vec<PhraseLine>,
    pub over: usize,
}

/// [bytes], a user's file, as far as [list] does not have its phrases yet, on or off alike; an error for one that is no
/// text.
pub fn import_phrases(list: &[PhraseLine], bytes: &[u8]) -> Result<PhraseImport, String> {
    let same = |p: &PhraseLine| (p.key.clone(), p.order.unsigned_abs(), p.value.clone());
    let mut have: HashSet<_> = list.iter().map(same).collect();
    let mut added: Vec<PhraseLine> =
        phrases_of(&word_lists::picked_text(bytes)?).into_iter().filter(|p| have.insert(same(p))).collect();
    let room = MAX_PHRASES.saturating_sub(list.len());
    let over = added.len().saturating_sub(room);
    added.truncate(room);
    Ok(PhraseImport { added, over })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(key: &str, order: i32, value: &str) -> PhraseLine {
        PhraseLine { key: key.into(), order, value: value.into() }
    }

    #[test]
    fn a_file_adds_what_the_list_lacks_whatever_its_encoding() {
        let list = [line("ni", -1, "泥")];
        let made = |bytes: &[u8]| import_phrases(&list, bytes).unwrap().added;
        let new = [line("ni", 2, "你")];
        assert_eq!(made("ni,1=泥\nni,2=你\nni,2=你\n".as_bytes()), new, "one turned off is there");
        assert_eq!(made(b"ni,1=\xc4\xe0\r\nni,2=\xc4\xe3\r\n"), new, "GBK");
        let utf16: Vec<u8> = "\u{feff}ni,2=你\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(made(&utf16), new);
        assert_eq!(import_phrases(&list, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"), Err(word_lists::NOT_TEXT.into()));
    }

    #[test]
    fn an_import_stops_at_the_limit_and_says_how_many_are_left() {
        let list = |n: usize| (1..=n as i32).map(|i| line("a", i, "x")).collect::<Vec<_>>();
        let made = import_phrases(&list(MAX_PHRASES - 1), b"b,1=1\nb,2=2\nb,3=3\n").unwrap();
        assert_eq!((made.added, made.over), (vec![line("b", 1, "1")], 2));
        let full = import_phrases(&list(MAX_PHRASES + 5), b"b,1=1\n").unwrap();
        assert_eq!((full.added, full.over), (vec![], 1));
    }
}
