//! What a turn of the system's open and close switch says of 中 and 英. Our own 英 leaves the switch open: a program with
//! an input context of the old kind, as gVim, passes no key on while it is closed, nor the Shift that would turn it back.

/// 中 or 英 from now on, and what a closed switch goes back to as it is opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Says {
    pub chinese: bool,
    /// None: it is open.
    pub closed: Option<bool>,
}

/// `open`: the switch as it is now; `keys`: Ctrl+Space is held, so that it is the user who turns; `shown`: 中 till now;
/// `closed`: as the turn before left it. Ctrl+Space turns 中 and 英 over whatever the switch was; a program's closing,
/// as gVim's at Esc, is 英, and its opening again what was typed in before.
pub fn says(open: bool, keys: bool, shown: bool, closed: Option<bool>) -> Says {
    match (open, keys) {
        (true, true) => Says { chinese: true, closed: None },
        (true, false) => Says { chinese: closed.unwrap_or(true), closed: None },
        (false, true) if !shown => Says { chinese: true, closed: None },
        (false, _) => Says { chinese: false, closed: Some(shown) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // each turn's switch and keys, from 中 or 英 with the switch open: what is typed in after each
    fn typed(from: bool, turns: &[(bool, bool)]) -> Vec<bool> {
        let mut now = Says { chinese: from, closed: None };
        let each = turns.iter().map(|&(open, keys)| {
            now = says(open, keys, now.chinese, now.closed);
            now.chinese
        });
        each.collect()
    }

    const BY_KEYS: bool = true;
    const BY_PROGRAM: bool = false;

    #[test]
    fn ctrl_space_turns_over_each_time() {
        assert_eq!(typed(true, &[(false, BY_KEYS), (true, BY_KEYS), (false, BY_KEYS)]), [false, true, false]);
        // the switch is open in our own 英, and is opened again after
        assert_eq!(typed(false, &[(false, BY_KEYS), (false, BY_KEYS), (true, BY_KEYS)]), [true, false, true]);
        assert_eq!(typed(false, &[(false, BY_PROGRAM), (true, BY_KEYS)]), [false, true]);
    }

    #[test]
    fn a_program_that_closes_it_and_opens_it_again_goes_on_as_it_was() {
        assert_eq!(typed(true, &[(false, BY_PROGRAM), (true, BY_PROGRAM)]), [false, true]);
        assert_eq!(typed(false, &[(false, BY_PROGRAM), (true, BY_PROGRAM)]), [false, false]);
        assert_eq!(typed(false, &[(true, BY_PROGRAM)]), [true], "one that never closed it here wants 中");
    }

    #[test]
    fn only_a_turn_to_chinese_or_an_opening_leaves_it_open() {
        assert_eq!(says(false, BY_KEYS, false, None).closed, None);
        assert_eq!(says(false, BY_KEYS, true, None).closed, Some(true));
        assert_eq!(says(false, BY_PROGRAM, false, None).closed, Some(false));
    }
}
