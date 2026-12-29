import Foundation

/// A key as the engine is given it, and as it types itself when there is no engine (nil: nothing; an engine's own code
/// is never text).
struct KeyPress: Equatable {
    var name: String
    var plain: String?
    /// A swipe's or a long press's: Chinese types it as it is, no key of its code.
    var picked = false
}

enum KeyPopups {
    /// What a popup's or a swipe's item types (Android's PopupKeyboardUi.onTrigger): one character through the engine
    /// as a key, more as text; a keypad's digit as a keypad key; an action nothing yet.
    enum Typed: Equatable {
        case key(String)
        case text(String)
        case nothing
    }

    /// Before the name of a key a swipe or a long press picked (`Key::named`).
    static let picked = "picked:"

    static func typed(_ text: String, commit: String) -> Typed {
        if commit.hasPrefix("action:") { return .nothing }
        if commit.hasPrefix("keypad:") { return .key(commit) }
        return commit == "key" && text.count == 1 ? .key(text) : .text(text)
    }
}
