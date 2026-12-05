// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 往后排 (`Demotions`): the words the user demoted moved off the first page, once, as a list is made. The host acts
//! on the indexes it fetched, so nothing before `frozen` moves; what is read later only goes after.

use std::collections::HashSet;

/// `place`: [list] with the [demoted] ones of its first [page] (from [frozen] on) moved to [page] (or [frozen], if
/// later), keeping their order, the rest moved up; to the end where the list is shorter. [anchored] ones keep their
/// places, the others go round them.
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
    let moving: Vec<usize> = (frozen..head).filter(|&i| demoted(&list[i]) && !anchored(&list[i])).collect();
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

    #[test]
    fn moves_demoted_to_the_page_end() {
        let list = vec![1, 2, 3, 4, 5, 6, 7];
        assert_eq!(place(&list, 0, 5, |&x| x == 1 || x == 3, |_| false), vec![2, 4, 5, 6, 7, 1, 3]);
    }

    #[test]
    fn short_list_moves_to_the_end() {
        assert_eq!(place(&[1, 2, 3], 0, 5, |&x| x == 1, |_| false), vec![2, 3, 1]);
    }

    #[test]
    fn frozen_places_stay() {
        let list = vec![1, 2, 3, 4, 5, 6];
        assert_eq!(place(&list, 1, 3, |&x| x == 1 || x == 2, |_| false), vec![1, 3, 4, 2, 5, 6]);
        // frozen past the page: nothing moves
        assert_eq!(place(&list, 3, 3, |_| true, |_| false), list);
    }

    #[test]
    fn anchored_keep_their_places() {
        let list = vec![1, 2, 3, 4, 5, 6];
        // 3 is anchored; 1 moves past the page of 4, the rest go round 3
        assert_eq!(place(&list, 0, 4, |&x| x == 1 || x == 3, |&x| x == 3), vec![2, 4, 3, 5, 1, 6]);
    }
}
