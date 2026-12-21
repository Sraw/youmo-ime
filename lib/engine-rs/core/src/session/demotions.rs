// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 往后排 (`Demotions`): the words the user demoted moved off the first page, once, as a list is made. The host acts
//! on the indexes it fetched, so nothing before `frozen` moves; what is read later only goes after.

use std::collections::HashSet;

/// `place`: [list] with the [demoted] ones of its first [page] (from [frozen] on), and those the rest moving up would
/// bring onto it, moved to [page], keeping their order; to the end where the list is shorter. [anchored] ones keep
/// their places, the others go round them.
pub fn place<T: Clone>(
    list: &[T],
    frozen: usize,
    page: usize,
    demoted: impl Fn(&T) -> bool,
    anchored: impl Fn(&T) -> bool,
) -> Vec<T> {
    let head = page.min(list.len());
    if frozen >= head {
        return list.to_vec();
    }
    let mut moving = Vec::new();
    let mut shown = frozen;
    for (i, x) in list.iter().enumerate().skip(frozen) {
        if shown == page {
            break;
        }
        if anchored(x) {
            // one past the page stays there
            shown += usize::from(i < page);
        } else if demoted(x) {
            moving.push(i);
        } else {
            shown += 1;
        }
    }
    if moving.is_empty() {
        return list.to_vec();
    }
    let gone: HashSet<usize> = moving.iter().copied().collect();
    let fixed: HashSet<usize> = (frozen..list.len()).filter(|i| !gone.contains(i) && anchored(&list[*i])).collect();
    let others: Vec<&T> =
        (frozen..list.len()).filter(|i| !gone.contains(i) && !fixed.contains(i)).map(|i| &list[i]).collect();
    let to = page.max(frozen);
    // the free places before [to] are filled first, by those that stay
    let before = (frozen..to).filter(|i| !fixed.contains(i)).count().min(others.len());
    let mut order = others[..before]
        .iter()
        .copied()
        .chain(moving.iter().map(|&i| &list[i]))
        .chain(others[before..].iter().copied());
    (0..list.len())
        .map(
            |i| if i < frozen || fixed.contains(&i) { list[i].clone() } else { order.next().expect("a place").clone() },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::place;
    use crate::table::session_tests::agree;

    #[test]
    fn the_first_pages_demoted_go_past_it_and_what_was_handed_out_stays() {
        let list: Vec<char> = "abcdefghij".chars().collect();
        let rows = [
            ("the first page's demoted go past it", "bcdefghaij", "a", 0, "", 10),
            ("several go past it in their order", "acdfghibej", "eb", 0, "", 10),
            ("one already past the first page stays", "abcdefghij", "i", 0, "", 10),
            ("one past it stays, one on it goes", "bcdefghaij", "ai", 0, "", 10),
            ("one right past it does not move up onto it", "bcdefgiahj", "ah", 0, "", 10),
            ("what was handed out stays", "abcdefghij", "a", 7, "", 10),
            ("the rest of the page: past it, never before what is handed out", "abcefghdij", "ad", 3, "", 10),
            ("one after what was handed out goes past the page", "abcdeghfij", "f", 5, "", 10),
            ("one handed out past the page stays", "abcdefghij", "h", 9, "", 10),
            ("c at its order 3: the others go round it", "bdcefghaij", "a", 0, "c", 10),
            ("h at its order 8, where a would go: a after it", "bcdefgihaj", "a", 0, "h", 10),
            ("i would move up past h at its order", "bcdefgjhai", "ai", 0, "h", 10),
            ("a phrase demoted stays where its order put it", "abcdefghij", "c", 0, "c", 10),
            ("a short list puts it last", "bcda", "a", 0, "", 4),
            ("a short list puts them last in their order", "bdac", "ac", 0, "", 4),
            ("nothing demoted", "abcdefghij", "", 0, "", 10),
        ];
        agree(rows.map(|(why, placed, demoted, frozen, anchored, of)| {
            let out = place(&list[..of], frozen, 7, |&c| demoted.contains(c), |&c| anchored.contains(c));
            (why, out.into_iter().collect(), placed.to_string())
        }));
    }
}
