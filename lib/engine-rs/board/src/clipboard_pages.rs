// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The clipboard panel's two pages and an entry's menu (ime-core's `ClipboardPages` and `ClipboardExcerpt`).

use std::collections::HashSet;
use std::hash::Hash;

/// What was copied, and the copies the user keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardPage {
    Recent,
    Favorites,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardShows {
    List,
    /// Nothing to list: [FavoritesEmpty] says why on the favourites' page.
    Empty,
    /// History off: the recent page asks for it on.
    EnableListening,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FavoritesEmpty {
    LongPressARecent,
    TurnOnHistory,
    LimitIsZero,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardAction {
    Favorite,
    Unfavorite,
    MoveFirst,
    Split,
    Edit,
    SaveQuickPhrase,
    Share,
    Delete,
    /// 收藏到…, a second menu ([crate::clip_folders::targets]).
    FavoriteTo,
    /// 移到分类, a second menu, of the entry's favourite.
    MoveTo,
}

impl ClipboardAction {
    /// In a screen reader's actions menu without the long press.
    pub fn read_out(self) -> bool {
        matches!(self, Self::Favorite | Self::FavoriteTo | Self::Unfavorite | Self::MoveTo | Self::MoveFirst)
    }
}

/// What is said of a favourite no longer one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfavorited {
    Dropped,
    Moved,
    Merged,
}

/// `remembered` unless something was copied since the panel was left (`copies_at_leave` counts copies taken; both restart at
/// 0 with the process), when the copy is wanted under the finger. Back from 切词: the page it left.
pub fn opening(
    remembered: ClipboardPage,
    copies_at_leave: i64,
    copies: i64,
    listening: bool,
    back_from: Option<ClipboardPage>,
) -> ClipboardPage {
    let copied = listening && copies > copies_at_leave;
    back_from.unwrap_or(if copied { ClipboardPage::Recent } else { remembered })
}

/// The favourites stay usable with history off: they are not history.
pub fn shows(page: ClipboardPage, listening: bool, empty: bool) -> ClipboardShows {
    if page == ClipboardPage::Recent && !listening {
        ClipboardShows::EnableListening
    } else if empty {
        ClipboardShows::Empty
    } else {
        ClipboardShows::List
    }
}

/// The way to a favourite is a long press in 最近: says how when that page cannot hold one.
pub fn favorites_empty(listening: bool, limit: i32) -> FavoritesEmpty {
    match (listening, limit) {
        (false, _) => FavoritesEmpty::TurnOnHistory,
        (true, 0) => FavoritesEmpty::LimitIsZero,
        (true, _) => FavoritesEmpty::LongPressARecent,
    }
}

/// Locked, a paste leaves the panel open for the next; else the setting says. With it off a paste stays anyway: no lock to
/// offer.
pub fn returns_after_paste(locked: bool, return_after_paste: bool) -> bool {
    return_after_paste && !locked
}

/// The panel's ⏎, for pastes on lines of their own: while a paste stays, in every field. It does what long-press
/// Return's 换行 does there: a line break in a chat, never its 发送; Return's own in a field of one line.
pub fn shows_enter(locked: bool, return_after_paste: bool) -> bool {
    !returns_after_paste(locked, return_after_paste)
}

/// What a search looks through: the page it was opened on first; 最近 only while the history is on, as its page shows; each
/// `text` once. None `masked`: dots found by letters would give away what they hide.
pub fn searched<'a, T, K: Eq + Hash>(
    page: ClipboardPage,
    listening: bool,
    recent: &'a [T],
    favorites: &'a [T],
    masked: impl Fn(&T) -> bool,
    text: impl Fn(&'a T) -> K,
) -> Vec<&'a T> {
    let recent = if listening { recent } else { &[] };
    let [first, then] = if page == ClipboardPage::Favorites { [favorites, recent] } else { [recent, favorites] };
    let mut seen = HashSet::new();
    first.iter().chain(then).filter(|e| !masked(e)).filter(|e| seen.insert(text(e))).collect()
}

/// `moved` to 最近, or there already; `dropped` where 最近 would hide it: the history off or its limit 0.
pub fn unfavorited(dropped: bool, moved: bool) -> Unfavorited {
    match (dropped, moved) {
        (true, _) => Unfavorited::Dropped,
        (false, true) => Unfavorited::Moved,
        (false, false) => Unfavorited::Merged,
    }
}

/// An entry's long-press menu. `masked`: shown as dots, its pieces would show it; `sensitive`: never quick input, offered on
/// every keyboard. A favourite goes by 取消收藏, not 删除; one of 最近 shown as `starred`, in a search, is one already.
pub fn actions(page: ClipboardPage, sensitive: bool, masked: bool, first: bool, starred: bool) -> Vec<ClipboardAction> {
    use ClipboardAction::*;
    let recent = page == ClipboardPage::Recent;
    let all = [
        (recent && !starred, Favorite),
        (recent && !starred, FavoriteTo),
        (!recent || starred, Unfavorite),
        (!recent || starred, MoveTo),
        (!recent && !first, MoveFirst),
        (!masked, Split),
        (true, Edit),
        (!sensitive, SaveQuickPhrase),
        (true, Share),
        (recent, Delete),
    ];
    all.into_iter().filter(|a| a.0).map(|a| a.1).collect()
}

pub const EXCERPT_LINES: usize = 4;
pub const EXCERPT_CHARS: usize = 128;

/// What a card shows of its entry, to reduce render time of very long text: no more of it is looked at than `lines` full lines
/// of `chars` and their breaks; a masked one, in bullets, keeps its line breaks.
pub fn excerpt(text: &[u16], mask: bool, lines: usize, chars: usize) -> Vec<u16> {
    // a very long text is not scanned to its end, yet the lines after a long one still show
    let mut rest = &text[..text.len().min(lines * (chars + 1))];
    let mut out = Vec::new();
    for _ in 0..lines {
        let line_break = rest.iter().position(|&c| c == u16::from(b'\n'));
        let mut end = line_break.unwrap_or(rest.len()).min(chars);
        // not into a surrogate pair: half of one is drawn as a box
        if end > 0 && (0xD800..0xDC00).contains(&rest[end - 1]) {
            end -= 1;
        }
        let shown = &rest[..end];
        out.extend(shown.iter().map(|&c| if mask { 0x2022 } else { c }));
        let Some(line_break) = line_break else { break };
        out.push(u16::from(b'\n'));
        rest = &rest[line_break + 1..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_falling_inside_a_surrogate_pair_leaves_it_whole() {
        let text: Vec<u16> = "ab😀c".encode_utf16().collect();
        assert_eq!(String::from_utf16(&excerpt(&text, false, 4, 3)).unwrap(), "ab");
        assert_eq!(String::from_utf16(&excerpt(&text, false, 4, 4)).unwrap(), "ab😀");
    }

    #[test]
    fn one_of_最近_starred_is_unfavourited_not_favourited_again() {
        use ClipboardAction::{Delete, Edit, Favorite, FavoriteTo, MoveTo, Share, Split, Unfavorite};
        let menu = |starred| actions(ClipboardPage::Recent, true, false, true, starred);
        assert_eq!(menu(false), [Favorite, FavoriteTo, Split, Edit, Share, Delete]);
        assert_eq!(menu(true), [Unfavorite, MoveTo, Split, Edit, Share, Delete]);
    }

    #[test]
    fn the_enter_key_shows_while_a_paste_stays() {
        assert!(shows_enter(true, true));
        // no lock offered: a paste stays anyway
        assert!(shows_enter(false, false));
        assert!(shows_enter(true, false));
        assert!(!shows_enter(false, true));
    }
}
