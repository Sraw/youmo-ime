use youmo_board::field::{EditorTraits, ReturnSend, newline_commits, return_sends};

/// Long-press Return's 换行 and the clipboard's ⏎ in a field of IME Kit's inputPattern [pattern] whose Return is a new
/// line, or sends: [newline_commits](youmo_board::field::newline_commits)'s line break, never the field's action, what is
/// typed committed first. IME Kit tells no more than the pattern and Return (ArkUI's chat TextArea and one-line TextInput
/// both tell NONE), so a chat is a field of text whose Return sends. `key`: Return's key, where Return is the new line
/// (ArkWeb drops an inserted '\n' and takes the key); `text`: '\n' typed, in a chat or a MULTILINE field whatever its
/// Return; `return`: Return's own (search, done, go, a field of code), the clipboard's ⏎ too. HarmonyOS tells a
/// keyboard of no terminal's raw keys.
pub fn by(pattern: i32, return_is_newline: bool, sends: bool) -> &'static str {
    // NONE, TEXT, MULTILINE: not number, phone, email, URL, password, name
    let text = matches!(pattern, -1..=1);
    // MULTILINE says it takes lines whatever its Return, as Android's multi-line flag
    let lines = return_is_newline || pattern == 1 || sends && text;
    let commits = newline_commits(&EditorTraits { is_multi_line: lines, ..Default::default() });
    match (commits, return_is_newline) {
        (false, _) => "return",
        (true, true) => "key",
        (true, false) => "text",
    }
}

/// 回车键直接发送 ([return_sends](youmo_board::field::return_sends)) in a field of IME Kit's inputPattern [pattern] whose
/// Return is a new line, of [app]: the action it is to run, `None` to leave the new line. IME Kit tells neither a send
/// kept off Return nor what Android's QQ and WeChat mark their chat boxes by, so theirs is a box of lines with no
/// placeholder (a Moments post, a comment say what to write there).
pub fn sends(pattern: i32, app: &str, placeholder: &str) -> Option<i32> {
    let package = match app {
        "com.tencent.wechat" => "com.tencent.mm",
        "com.tencent.mqq" => "com.tencent.mobileqq",
        _ => return None,
    };
    let chat = placeholder.is_empty();
    let traits = EditorTraits {
        is_multi_line: true,
        is_plain_text: matches!(pattern, -1..=1),
        // as Android's chat boxes declare themselves
        no_enter_action: true,
        ime_action: Some(DONE),
        no_suggestions: chat,
        takes_content: chat,
        ..Default::default()
    };
    match return_sends(&traits, package) {
        // IME Kit's ENTER_KEY_TYPE_SEND is Android's number too
        Some(ReturnSend::Action(id)) => Some(id),
        _ => None,
    }
}

/// IME Kit's ENTER_KEY_TYPE_DONE, Android's IME_ACTION_DONE.
const DONE: i32 = 6;

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("KB-470")
    #[test]
    fn return_sends_only_in_a_known_chat_box() {
        for app in ["com.tencent.wechat", "com.tencent.mqq"] {
            for pattern in [-1, 0, 1] {
                assert_eq!(Some(4), sends(pattern, app, ""), "{app} {pattern}");
            }
            assert_eq!(None, sends(1, app, "这一刻的想法…"), "{app}: a post");
            // number, phone, email, URL, password, a one-time code
            for pattern in [2, 3, 5, 6, 7, 8, 13] {
                assert_eq!(None, sends(pattern, app, ""), "{app} {pattern}");
            }
        }
        assert_eq!(None, sends(1, "com.example.notes", ""));
        // Android's names are not HarmonyOS's
        assert_eq!(None, sends(1, "com.tencent.mm", ""));
    }

    // @Uat("KB-370")
    #[test]
    fn a_chat_box_breaks_the_line_and_never_sends() {
        // ArkUI's TextArea with enterKeyType(Send): NONE, Return 发送 (KB-370 on the emulator)
        assert_eq!("text", by(-1, false, true));
        assert_eq!("text", by(0, false, true));
        assert_eq!("text", by(1, false, true));
        // Return a new line: Return's key, which ArkWeb takes as it drops a '\n'
        assert_eq!("key", by(-1, true, false));
        assert_eq!("key", by(5, true, false));
        // search, done, go, next: Return's own, as a field of code that sends
        assert_eq!("return", by(-1, false, false));
        assert_eq!("return", by(0, false, false));
        // MULTILINE whose Return is done or go: still a field of lines
        assert_eq!("text", by(1, false, false));
        for code in [2, 3, 5, 6, 7, 8, 10, 13] {
            assert_eq!("return", by(code, false, true));
            assert_eq!("return", by(code, false, false));
        }
    }
}
