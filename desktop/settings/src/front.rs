//! Whether a window is to ask to come to the front once more.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// It is there.
    There,
    /// Asked again: what was in front still is.
    Ask,
    /// Nothing is in front for the moment.
    Wait,
    /// The user went on to another window, which is theirs.
    Leave,
}

/// The looks at which window is in front after a window asked to be, by the windows' numbers; 0 is none.
pub struct Looks {
    own: isize,
    // in the way at the first look: what the user clicked for it, as a menu, may have closed until then
    first: Option<isize>,
}

impl Looks {
    pub fn new(own: isize) -> Looks {
        Looks { own, first: None }
    }

    /// `there`: whether a window still is. One that is gone gave its place to the next, which nobody chose.
    pub fn at(&mut self, front: isize, there: impl FnOnce(isize) -> bool) -> Next {
        if front != 0 {
            self.first = self.first.filter(|first| *first == front || there(*first));
        }
        match front {
            0 => Next::Wait,
            front if front == self.own => Next::There,
            front if *self.first.get_or_insert(front) == front => Next::Ask,
            _ => Next::Leave,
        }
    }
}

/// Whether `own` has come to the front, by what `front` says at each of `looks` close to each other: twice running, as a
/// menu that closes may take it once more. Where it has, any window after it is the user's choice.
pub fn came(own: isize, looks: u32, mut front: impl FnMut() -> isize) -> bool {
    let mut running = 0;
    (0..looks).any(|_| {
        running = if front() == own { running + 1 } else { 0 };
        running == 2
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(fronts: &[isize]) -> Vec<Next> {
        let mut looks = Looks::new(1);
        fronts.iter().map(|f| looks.at(*f, |_| true)).collect()
    }

    #[test]
    fn a_window_in_the_way_that_closed_leaves_its_place_to_the_next() {
        let mut looks = Looks::new(1);
        assert_eq!(looks.at(2, |_| true), Next::Ask);
        assert_eq!(looks.at(0, |_| false), Next::Wait);
        assert_eq!(looks.at(3, |w| w != 2), Next::Ask);
        assert_eq!(looks.at(4, |w| w != 2), Next::Leave, "the user's choice");
        assert_eq!(looks.at(1, |_| true), Next::There);
    }

    #[test]
    fn the_front_is_asked_for_only_while_the_same_window_has_it() {
        use Next::{Ask, Leave, There, Wait};
        assert_eq!(all(&[1]), [There]);
        assert_eq!(all(&[2, 2, 1]), [Ask, Ask, There]);
        assert_eq!(all(&[2, 3]), [Ask, Leave], "not taken from a third window");
        assert_eq!(all(&[0, 2, 0, 2, 3]), [Wait, Ask, Wait, Ask, Leave]);
    }

    #[test]
    fn a_window_that_came_to_the_front_and_was_left_has_come() {
        let came = |fronts: &[isize]| {
            let mut each = fronts.iter();
            super::came(1, fronts.len() as u32, || *each.next().unwrap())
        };
        assert!(came(&[1, 1, 3]) && came(&[2, 0, 1, 1]) && came(&[1, 2, 1, 1]));
        assert!(!came(&[2, 1]) && !came(&[1, 2, 1, 2]) && !came(&[2, 3, 0]));
    }
}
