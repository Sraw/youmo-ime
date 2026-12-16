//! The engine's answer made fit to go into a program's field.

use youmo_wire::message::Shown;

/// Its numbers within its text, whatever the engine said. `elevated`: the program has more rights than the engine, whose
/// text could press Enter in it, so nothing that is no character goes in.
pub fn fit(mut shown: Shown, elevated: bool) -> Shown {
    let mut cursor = (shown.preedit_cursor as usize).min(shown.preedit.encode_utf16().count());
    if elevated {
        let mut at = 0;
        let before = cursor;
        for c in shown.preedit.chars() {
            if at < before && c.is_control() {
                cursor -= c.len_utf16();
            }
            at += c.len_utf16();
        }
        shown.preedit.retain(|c| !c.is_control());
        shown.commit.retain(|c| !c.is_control());
    }
    shown.preedit_cursor = cursor as u32;
    shown.cursor_back = shown.cursor_back.min(shown.commit.chars().count() as u32);
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_past_the_text_are_its_end() {
        let shown = |preedit_cursor, cursor_back| Shown {
            preedit: "ni hao".into(),
            commit: "你好".into(),
            preedit_cursor,
            cursor_back,
            ..Shown::default()
        };
        let fitted = fit(shown(u32::MAX, u32::MAX), false);
        assert_eq!((fitted.preedit_cursor, fitted.cursor_back), (6, 2));
        assert_eq!(fit(shown(3, 1), false), shown(3, 1));
    }

    #[test]
    fn no_control_character_goes_into_an_elevated_program() {
        let shown = Shown {
            commit: "format c:\r\n\u{1b}[A\u{9b}你".into(),
            preedit: "\rni\thao".into(),
            preedit_cursor: 4,
            ..Shown::default()
        };
        assert_eq!(fit(shown.clone(), false), shown);
        let fitted = fit(shown, true);
        assert_eq!(fitted.commit, "format c:[A你");
        assert_eq!((fitted.preedit.as_str(), fitted.preedit_cursor), ("nihao", 2));
    }
}
