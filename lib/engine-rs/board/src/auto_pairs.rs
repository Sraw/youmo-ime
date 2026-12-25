// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Paired marks (ime-core's `AutoPairs`): the closer put in with the opener, stepped over when typed, deleted with an
//! empty pair's opener. Its state lives here; what writes goes through [EditingSession].

use unicode_properties::{GeneralCategory as G, UnicodeGeneralCategory};

use crate::editor::Editor;
use crate::session::EditingSession;

/// Opener and closer, in Kotlin's order.
pub const PAIRS: [(u16, u16); 26] = [
    (b'(' as u16, b')' as u16),
    (b'[' as u16, b']' as u16),
    (b'{' as u16, b'}' as u16),
    (b'"' as u16, b'"' as u16),
    (0xff08, 0xff09),
    (0x3010, 0x3011),
    (0x3014, 0x3015),
    (0xff3b, 0xff3d),
    (0xff5b, 0xff5d),
    (0x300c, 0x300d),
    (0x300e, 0x300f),
    (0x300a, 0x300b),
    (0x3008, 0x3009),
    (0x201c, 0x201d),
    (0x2018, 0x2019),
    (0x3016, 0x3017),
    (0x3018, 0x3019),
    (0x2768, 0x2769),
    (0x2772, 0x2773),
    (0x2774, 0x2775),
    (0x27e8, 0x27e9),
    (0x275b, 0x275c),
    (0x275d, 0x275e),
    (0x00ab, 0x00bb),
    (0x2039, 0x203a),
    (0xff02, 0xff02),
];
const QUOTES: [(u16, u16); 2] = [(0x201c, 0x201d), (0x2018, 0x2019)];

pub fn closer_of(opener: u16) -> Option<u16> {
    PAIRS.iter().find(|p| p.0 == opener).map(|p| p.1)
}

pub fn opener_of(closer: u16) -> Option<u16> {
    PAIRS.iter().rev().find(|p| p.1 == closer).map(|p| p.0)
}

pub fn quote_closer(c: u16) -> Option<u16> {
    QUOTES.iter().find(|p| p.0 == c).map(|p| p.1)
}

/// An opener and its closer, typed whole (a key's `“”`).
pub fn is_pair(text: &[u16]) -> bool {
    text.len() == 2 && closer_of(text[0]) == Some(text[1])
}

/// A key's text [EditingSession::type_paired] may take: one unit, or a whole pair. Longer texts go in as they are.
pub fn types_as_key(text: &[u16]) -> bool {
    text.len() == 1 || is_pair(text)
}

/// The end of [commit] that may open or close a pair, empty for none: the mark a mark's key [key] typed, after a candidate
/// or before English's space (Android is given the candidate and the mark apart), or else all of a pick. [top]: the closer
/// the next one typed steps over.
pub fn mark_of<'a>(commit: &'a str, key: &str, top: Option<u16>) -> &'a str {
    let mut mark = commit;
    if key.len() == 1 && key.as_bytes()[0].is_ascii_punctuation() {
        mark = commit.trim_end_matches(' ').char_indices().next_back().map_or("", |(at, _)| &commit[at..]);
    }
    let text: Vec<u16> = mark.encode_utf16().collect();
    let Some(&first) = text.first() else { return "" };
    let closes = top.is_some() && (Some(first) == top || (text.len() == 1 && quote_closer(first) == top));
    if (text.len() == 1 && closer_of(first).is_some()) || is_pair(&text) || closes { mark } else { "" }
}

fn category(code_point: u32) -> G {
    char::from_u32(code_point).map_or(G::Surrogate, |c| c.general_category())
}

/// Kotlin's `Char.isWhitespace` (Java's `isWhitespace` or `isSpaceChar`).
fn is_whitespace(c: u16) -> bool {
    matches!(c, 0x09..=0x0d | 0x1c..=0x1f)
        || matches!(category(u32::from(c)), G::SpaceSeparator | G::LineSeparator | G::ParagraphSeparator)
}

/// `UnicodePunctuation`: Java's seven punctuation categories.
fn is_unicode_punctuation(c: u16) -> bool {
    matches!(
        category(u32::from(c)),
        G::ConnectorPunctuation
            | G::DashPunctuation
            | G::OpenPunctuation
            | G::ClosePunctuation
            | G::InitialPunctuation
            | G::FinalPunctuation
            | G::OtherPunctuation
    )
}

fn punctuation(c: u16) -> bool {
    is_unicode_punctuation(c) || closer_of(c).is_some() || opener_of(c).is_some()
}

/// Whether a quote typed after `before` closes one rather than opens one.
fn quote_closes(before: Option<&[u16]>) -> bool {
    let Some(before) = before.filter(|b| !b.is_empty()) else { return false };
    let n = before.len();
    let last =
        if n >= 2 && crate::text::is_low_surrogate(before[n - 1]) && crate::text::is_high_surrogate(before[n - 2]) {
            0x10000 + ((u32::from(before[n - 2]) - 0xd800) << 10) + (u32::from(before[n - 1]) - 0xdc00)
        } else {
            u32::from(before[n - 1])
        };
    let letter_or_digit = matches!(
        category(last),
        G::UppercaseLetter
            | G::LowercaseLetter
            | G::TitlecaseLetter
            | G::ModifierLetter
            | G::OtherLetter
            | G::DecimalNumber
    );
    letter_or_digit
        || matches!(category(last), G::ClosePunctuation | G::FinalPunctuation | G::OtherPunctuation)
        || (last < 0x10000 && opener_of(last as u16).is_some())
}

#[derive(Clone, Copy, Debug)]
struct OpenPair {
    closer: u16,
    opened: i32,
}

#[derive(Debug, Default)]
pub struct AutoPairs {
    pairs: Vec<OpenPair>,
    /// Its cursor report still to come; see [AutoPairs::cursor_reported].
    stepped_over_with_opener: bool,
}

impl AutoPairs {
    /// One put in here till its closer is typed, or one typed to step over a closer till the next report.
    pub fn quote_open(&self) -> bool {
        self.stepped_over_with_opener || self.pairs.iter().any(|p| p.closer == 0x201d || p.closer == 0x2019)
    }

    /// A pair fcitx put in itself (成对输入), remembered as one put in here.
    pub fn committed(&mut self, text: &[u16], cursor: i32, start: i32) {
        if cursor == 1 && is_pair(text) {
            self.pairs.push(OpenPair { closer: text[1], opened: start + 1 });
        }
    }

    pub fn forget(&mut self) {
        self.pairs.clear();
    }

    /// The pairs stay where all of it is inside the innermost (English's space taken back before a `)`).
    pub(crate) fn deleted_before(&mut self, cursor: i32, units: i32) {
        if let Some(top) = self.pairs.last() {
            if cursor - units < top.opened {
                self.pairs.clear();
            }
        }
    }

    /// A step over with “ stops counting as [AutoPairs::quote_open]: the service, seeing that fall, resets fcitx's count.
    pub(crate) fn cursor_reported(&mut self) {
        self.stepped_over_with_opener = false;
    }

    /// The closer the next one typed steps over.
    pub fn top(&self) -> Option<u16> {
        self.pairs.last().map(|p| p.closer)
    }

    /// Whether `cursor` is just after the innermost's opener.
    pub fn opened_at(&self, cursor: i32) -> bool {
        self.pairs.last().is_some_and(|p| p.opened == cursor)
    }

    /// The innermost alone, the ones around it kept.
    pub fn forget_top(&mut self) {
        self.pairs.pop();
    }

    /// The field counts its places from elsewhere now (iOS shows a window of the text around the cursor).
    pub fn shift(&mut self, by: i32) {
        self.pairs.iter_mut().for_each(|p| p.opened += by);
    }
}

impl<E: Editor> EditingSession<E> {
    fn plain_cursor(&self) -> bool {
        self.editor.is_available() && self.composing.is_empty() && self.selection.latest().is_empty()
    }

    /// True if handled as a pair or a step over (of a longer text, over its first, the rest committed after). A whole
    /// pair ([is_pair]) goes in with the cursor between, whatever is around it: nothing is added to it.
    pub fn type_paired(&mut self, text: &[u16]) -> bool {
        if text.is_empty() || !self.plain_cursor() {
            return false;
        }
        // before the step over: `""` typed inside `"|"` is a pair of its own
        if is_pair(text) {
            let at = self.selection.latest().start;
            self.commit_text(text, 1);
            self.pairs.pairs.push(OpenPair { closer: text[1], opened: at + 1 });
            return true;
        }
        if text.len() > 1 {
            return self.steps_over_first(text);
        }
        let c = text[0];
        let top = self.pairs.top();
        let closer = closer_of(c);
        let closes = top.is_some_and(|t| c == t || quote_closer(c) == Some(t));
        if !closes && closer.is_none() {
            return false;
        }
        let Some(after) = self.editor.text_after_cursor(1) else { return false };
        let after = after.first().copied();
        if closes && after == top {
            self.pairs.pairs.pop();
            if quote_closer(c).is_some() {
                self.pairs.stepped_over_with_opener = true;
            }
            self.apply_selection_offset(1, 1);
            return true;
        }
        let Some(closer) = closer else { return false };
        if after.is_some_and(|a| !is_whitespace(a) && !punctuation(a)) {
            return false;
        }
        if c == closer && quote_closes(self.editor.text_before_cursor(2).as_deref()) {
            return false;
        }
        let at = self.selection.latest().start;
        self.commit_text(&[c, closer], 1);
        self.pairs.pairs.push(OpenPair { closer, opened: at + 1 });
        true
    }

    fn steps_over_first(&mut self, text: &[u16]) -> bool {
        let Some(top) = self.pairs.top() else { return false };
        if text[0] != top {
            return false;
        }
        if self.editor.text_after_cursor(1).and_then(|a| a.first().copied()) != Some(top) {
            return false;
        }
        self.pairs.pairs.pop();
        self.apply_selection_offset(1, 1);
        self.commit_text(&text[1..], -1);
        true
    }

    /// What of `typed`, put in last, is before the cursor: of a pair typed whole and still empty, its opener.
    pub fn before_cursor<'a>(&self, typed: &'a str) -> &'a str {
        let pair: Vec<u16> = typed.encode_utf16().collect();
        if is_pair(&pair) && self.pairs.opened_at(self.selection.latest().start) {
            &typed[..typed.chars().next().map_or(0, char::len_utf8)]
        } else {
            typed
        }
    }

    /// Before the caller's Backspace: an empty pair's closer is deleted first.
    pub fn backspace_pair(&mut self) {
        let Some(top) = self.pairs.pairs.last().copied() else { return };
        if !self.plain_cursor() || self.selection.latest().start != top.opened {
            return;
        }
        let opener = opener_of(top.closer);
        self.pairs.pairs.pop();
        let before = self.editor.text_before_cursor(1);
        if before.as_deref().filter(|b| b.len() == 1).map(|b| b[0]) != opener
            || self.editor.text_after_cursor(1).and_then(|a| a.first().copied()) != Some(top.closer)
        {
            return;
        }
        self.editor.delete_surrounding_text(0, 1, true);
    }
}

#[cfg(test)]
mod tests {
    use super::{is_pair, mark_of, types_as_key};
    use crate::fake::FakeEditor;
    use crate::field::EditorTraits;
    use crate::session::EditingSession;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn which_texts_a_key_types_as_a_pair() {
        for (text, pair, as_key) in [
            ("“”", true, true),
            ("()", true, true),
            ("\"\"", true, true),
            ("＂＂", true, true),
            ("(", false, true),
            ("”“", false, false),
            ("“你”", false, false),
            ("ab", false, false),
            ("😀", false, false),
            ("", false, false),
        ] {
            assert_eq!((is_pair(&u(text)), types_as_key(&u(text))), (pair, as_key), "{text}");
        }
        // a pick of a whole pair is paired as one typed
        assert_eq!(mark_of("“”", "", None), "“”");
        assert_eq!(mark_of("“你”", "", None), "");
    }

    fn typing() -> EditingSession<FakeEditor> {
        let mut s = EditingSession::new(FakeEditor::new(&[], 0, false));
        s.selection.reset_to(0, 0);
        s
    }

    fn type_text(s: &mut EditingSession<FakeEditor>, text: &str) {
        if !s.type_paired(&u(text)) {
            s.commit_text(&u(text), -1);
        }
    }

    fn shown(s: &EditingSession<FakeEditor>) -> String {
        let (before, after) = s.editor.text().split_at(s.editor.selection().0 as usize);
        format!("{}|{}", String::from_utf16_lossy(before), String::from_utf16_lossy(after))
    }

    // @Uat("KB-26", "PAN-30")
    #[test]
    fn a_bracket_comes_in_pairs_the_cursor_between() {
        let mut s = typing();
        type_text(&mut s, "（");
        assert_eq!("（|）", shown(&s));
    }

    // @Uat("KB-27", "PAN-31", "PAN-34")
    #[test]
    fn the_closing_bracket_steps_over_the_one_there() {
        let mut s = typing();
        for text in ["（", "你", "）"] {
            type_text(&mut s, text);
        }
        assert_eq!("（你）|", shown(&s));
    }

    // @Uat("KB-28", "PAN-30")
    #[test]
    fn a_backspace_right_after_deletes_the_pair() {
        let mut s = typing();
        type_text(&mut s, "（");
        s.backspace_pair();
        assert!(s.backspace(&EditorTraits { accepts_delete_surrounding: true, ..Default::default() }));
        assert_eq!("|", shown(&s));
    }

    #[test]
    fn a_whole_pair_goes_in_with_the_cursor_between_and_nests_in_its_own_kind() {
        let mut s = EditingSession::new(FakeEditor::new(&u("词"), 0, false));
        s.selection.reset_to(0, 0);
        assert!(s.type_paired(&u("《》")));
        assert_eq!((String::from_utf16_lossy(s.editor.text()), s.selection.latest().start), ("《》词".into(), 1));
        assert!(s.pairs.opened_at(1));
        let mut q = EditingSession::new(FakeEditor::new(&[], 0, false));
        q.selection.reset_to(0, 0);
        assert!(q.type_paired(&u("\"")));
        assert!(q.type_paired(&u("\"\"")));
        assert_eq!((String::from_utf16_lossy(q.editor.text()), q.selection.latest().start), ("\"\"\"\"".into(), 2));
        assert!(q.type_paired(&u("\"")) && q.type_paired(&u("\"")));
        assert_eq!(q.selection.latest().start, 4);
    }
}
