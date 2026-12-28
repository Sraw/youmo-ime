// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's own folders in the clipboard's 收藏: its row's buttons, the menus that choose and change them, and how a
//! backup's join the phone's. A folder is its name, and theirs is the order shown.

use crate::clipboard_kinds;
use crate::clipboard_pages::ClipboardPage;
use std::collections::HashSet;

/// A button of the filter's row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chip {
    All,
    Folder(String),
    /// 号码, 链接 or 地址 by its bit ([crate::clipboard_kinds]).
    Kind(u8),
    /// ＋, which stays at the row's end as the others scroll.
    New,
}

/// The row of a page whose entries hold the kinds `offered`. 收藏 always has it, so that a folder can come before any
/// favourite and nothing moves as the first one does; 最近 only where there is something to choose.
pub fn chips(page: ClipboardPage, folders: &[String], offered: u8) -> Vec<Chip> {
    let kept = page == ClipboardPage::Favorites;
    let folders = if kept { folders } else { &[] };
    if !kept && offered == 0 {
        return Vec::new();
    }
    let mut row = vec![Chip::All];
    row.extend(folders.iter().cloned().map(Chip::Folder));
    row.extend([1, 2, 4].into_iter().filter(|k| offered & k != 0).map(Chip::Kind));
    row.extend(kept.then_some(Chip::New));
    row
}

/// The filter once the page is read again: a `folder` ("" for none) while it is there, even with nothing in it; else `kind`
/// as [clipboard_kinds::kept].
pub fn kept<'a>(folder: &'a str, kind: u8, folders: &[String], offered: u8) -> (&'a str, u8) {
    match folder {
        "" => ("", clipboard_kinds::kept(kind, offered)),
        f if folders.iter().any(|n| n == f) => (f, 0),
        _ => ("", 0),
    }
}

/// A line of 收藏到… or 移到分类.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// 未分类.
    Out,
    Folder(String),
    /// 新建分类.
    New,
}

/// The lines and which is ticked; `now`: the folder a favourite is in ("" for none), None for 收藏到….
pub fn targets(folders: &[String], now: Option<&str>) -> Vec<(Target, bool)> {
    let out = now.map(|n| (Target::Out, n.is_empty()));
    let each = folders.iter().map(|f| (Target::Folder(f.clone()), now == Some(f)));
    out.into_iter().chain(each).chain([(Target::New, false)]).collect()
}

/// A folder's long-press menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderAction {
    Rename,
    Left,
    Right,
    Delete,
}

pub fn folder_menu(folders: &[String], name: &str) -> Vec<FolderAction> {
    use FolderAction::{Delete, Left, Rename, Right};
    let Some(at) = folders.iter().position(|f| f == name) else { return Vec::new() };
    let all = [(true, Rename), (at > 0, Left), (at + 1 < folders.len(), Right), (true, Delete)];
    all.into_iter().filter(|a| a.0).map(|a| a.1).collect()
}

/// `name` moved `by` places, no further than an end; None where it stays.
pub fn moved(folders: &[String], name: &str, by: i32) -> Option<Vec<String>> {
    let at = folders.iter().position(|f| f == name)?;
    let to = at.saturating_add_signed(by as isize).min(folders.len() - 1);
    (to != at).then(|| {
        let mut out = folders.to_vec();
        let one = out.remove(at);
        out.insert(to, one);
        out
    })
}

/// What a backup can bring the folders to, and how many it has at most.
pub const MOST_OF_A_BACKUP: usize = 1000;

/// The phone's, then the backup's that it has not, while there are fewer than [`MOST_OF_A_BACKUP`].
pub fn merged(phone: &[String], backup: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let most = MOST_OF_A_BACKUP.max(phone.len());
    phone.iter().chain(backup).filter(|f| seen.insert(f.as_str())).take(most).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(of: &[&str]) -> Vec<String> {
        of.iter().map(|n| n.to_string()).collect()
    }

    // @Uat("TB-435", "TB-436", "TB-455")
    #[test]
    fn the_row_has_what_there_is_to_choose_and_a_new_one_at_the_end_of_收藏s() {
        use Chip::{All, Folder, Kind, New};
        let (folders, none) = (names(&["工作", "家"]), names(&[]));
        let kept = |f: &[String], offered| chips(ClipboardPage::Favorites, f, offered);
        let work = || Folder("工作".into());
        assert_eq!(kept(&folders, 5), [All, work(), Folder("家".into()), Kind(1), Kind(4), New]);
        assert_eq!(kept(&folders[..1], 0), [All, work(), New]);
        assert_eq!(kept(&none, 2), [All, Kind(2), New]);
        assert_eq!(kept(&none, 0), [All, New], "with nothing kept too");
        assert_eq!(chips(ClipboardPage::Recent, &folders, 1), [All, Kind(1)]);
        assert_eq!(chips(ClipboardPage::Recent, &folders, 0), []);
    }

    #[test]
    fn a_folder_stays_chosen_while_it_is_there() {
        let folders = names(&["工作"]);
        assert_eq!(kept("工作", 0, &folders, 0), ("工作", 0));
        assert_eq!(kept("家", 0, &folders, 7), ("", 0));
        assert_eq!((kept("", 2, &folders, 3), kept("", 4, &folders, 3)), (("", 2), ("", 0)));
    }

    // @Uat("TB-437")
    #[test]
    fn a_favourites_folder_is_ticked_and_it_can_leave_it() {
        use Target::{Folder, New, Out};
        let folders = names(&["工作", "家"]);
        let (work, home) = (|| Folder("工作".into()), || Folder("家".into()));
        assert_eq!(targets(&folders, None), [(work(), false), (home(), false), (New, false)]);
        assert_eq!(targets(&folders, Some("家")), [(Out, false), (work(), false), (home(), true), (New, false)]);
        assert_eq!(targets(&folders, Some(""))[0], (Out, true));
        assert_eq!(targets(&[], None), [(New, false)]);
    }

    // @Uat("TB-438")
    #[test]
    fn a_folder_moves_no_further_than_an_end() {
        use FolderAction::{Delete, Left, Rename, Right};
        let folders = names(&["a", "b", "c"]);
        assert_eq!(folder_menu(&folders, "a"), [Rename, Right, Delete]);
        assert_eq!(folder_menu(&folders, "b"), [Rename, Left, Right, Delete]);
        assert_eq!(folder_menu(&folders, "c"), [Rename, Left, Delete]);
        assert_eq!((folder_menu(&folders[..1], "a"), folder_menu(&folders, "d")), (vec![Rename, Delete], vec![]));
        assert_eq!(moved(&folders, "a", 1), Some(names(&["b", "a", "c"])));
        assert_eq!(moved(&folders, "c", -1), Some(names(&["a", "c", "b"])));
        assert_eq!([("a", -1), ("c", 1), ("d", 1)].map(|(n, by)| moved(&folders, n, by)), [None, None, None]);
    }

    #[test]
    fn a_backups_folders_follow_the_phones_each_once() {
        let of = |phone, backup| merged(&names(phone), &names(backup));
        assert_eq!(of(&["a", "b"], &["c", "b", "D", "c"]), ["a", "b", "c", "D"]);
        assert_eq!(of(&[], &["x"]), ["x"]);
        let many = |n: usize, of: &str| (0..n).map(|i| format!("{of}{i}")).collect::<Vec<_>>();
        let all = merged(&many(999, "a"), &many(5, "b"));
        assert_eq!((all.len(), all[999].as_str()), (1000, "b0"));
        assert_eq!(merged(&many(1200, "a"), &many(5, "b")), many(1200, "a"), "the phone's own have no limit");
    }
}
