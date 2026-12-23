//! A composition's text: what the text service wrote there, and what the program put in meanwhile.

use std::ops::Range;

const SPACE: u16 = b' ' as u16;

/// Where `written` is in `now`, the composition's text: the part before its cursor and the part after it. Between them is
/// what the program put in there. None: the program changed the rest too.
pub fn own(written: &str, cursor: u32, now: &[u16]) -> Option<(Range<usize>, Range<usize>)> {
    let written: Vec<u16> = written.encode_utf16().collect();
    let (before, after) = written.split_at_checked(cursor as usize)?;
    let from = now.len().checked_sub(after.len()).filter(|&f| f >= before.len())?;
    // a web page may keep a space as one that does not break
    let same = |ours: &[u16], there: &[u16]| ours.iter().zip(there).all(|(a, b)| a == b || *a == SPACE && *b == 0xa0);
    (same(before, &now[..before.len()]) && same(after, &now[from..])).then_some((0..before.len(), from..now.len()))
}

/// Without the spaces the engine puts between syllables.
pub fn letters(text: &str) -> String {
    text.chars().filter(|c| *c != ' ').collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(written: &str, cursor: u32, now: &str) -> Option<[String; 3]> {
        let now: Vec<u16> = now.encode_utf16().collect();
        let (before, after) = own(written, cursor, &now)?;
        Some([before.clone(), before.end..after.start, after].map(|r| String::from_utf16(&now[r]).unwrap()))
    }

    #[test]
    fn what_the_program_put_in_is_told_from_what_was_typed() {
        let told = |a: &str, b: &str, c: &str| Some([a, b, c].map(str::to_owned));
        assert_eq!(parts("ni hao", 6, "ni hao"), told("ni hao", "", ""));
        assert_eq!(parts("ni hao", 6, "ni haohello world"), told("ni hao", "hello world", ""));
        assert_eq!(parts("ni hao", 2, "ni hao hao"), told("ni", " hao", " hao"));
        assert_eq!(parts("ni hao", 6, "ni\u{a0}hao"), told("ni\u{a0}hao", "", ""));
        assert_eq!(parts("", 0, "x y"), told("", "x y", ""));
        assert_eq!(parts("ni hao", 6, "Ni hao"), None);
        assert_eq!(parts("ni hao", 6, "ni ha"), None);
        assert_eq!(parts("ni", 9, "ni"), None);
    }
}
