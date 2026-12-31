//! Which presses of the mouse may have moved the cursor, by the button's state alone: it turns over at each press.

use std::cell::Cell;

/// The state as it was when it was last looked at.
#[derive(Debug, Default)]
pub struct Clicks(Cell<i16>);

impl Clicks {
    /// A press on our own window, which leaves the cursor where it is.
    pub fn ours(&self, state: i16) {
        self.0.set(state);
    }

    /// At a key: whether there was a press since. `over`: whether the mouse is over the program typed in, asked only
    /// where there was one, as each key of a keyboard on the screen is a press too. Two presses are as none.
    pub fn moved(&self, state: i16, over: impl FnOnce() -> bool) -> bool {
        self.0.replace(state) != state && over()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_since_the_last_key_is_told_once() {
        let clicks = Clicks::default();
        assert!(!clicks.moved(0, || panic!("nothing was pressed")));
        assert!(clicks.moved(1, || true));
        assert!(!clicks.moved(1, || true));
        assert!(clicks.moved(0, || true));
    }

    #[test]
    fn a_press_on_our_own_window_is_none_whatever_it_does_there() {
        let clicks = Clicks::default();
        // the second of a double click picks nothing
        clicks.ours(1);
        clicks.ours(0);
        clicks.ours(1);
        assert!(!clicks.moved(1, || true));
        assert!(clicks.moved(0, || true), "and one in the program after it is one");
    }

    #[test]
    fn a_key_of_a_keyboard_on_the_screen_is_no_press_in_the_program() {
        let clicks = Clicks::default();
        for state in [1, 0, 1] {
            assert!(!clicks.moved(state, || false));
        }
        assert!(!clicks.moved(1, || true), "nor later");
        assert!(clicks.moved(0, || true));
    }
}
