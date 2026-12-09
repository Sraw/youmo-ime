import Foundation

/// A key as the engine is given it, and as it types itself when there is no engine (nil: nothing; an engine's own code
/// is never text).
struct KeyPress: Equatable {
    var name: String
    var plain: String?

    /// T9Keyboard.resolve: while typing each digit is its code ([code], the engine's) and 1 the separator; idle, 2–9
    /// start the spelling and 1, 0 type themselves (1 its first mark).
    static func nine(_ key: String, composing: Bool, code: (UInt32) -> String?) -> KeyPress {
        if key == "1" { return composing ? KeyPress(name: "'", plain: key) : KeyPress(name: ",", plain: ",") }
        if key == "0" && !composing { return KeyPress(name: key, plain: key) }
        return KeyPress(name: UInt32(key).flatMap(code) ?? key, plain: key)
    }
}

enum KeyPopups {
    // KeyDefaults.TYPING_ROLES and typing(): a key that shows a bubble, unless its preview= says otherwise
    private static let typingRoles: Set = ["comma", "period", "slash", "at", "dot", "domain", "semicolon", "star"]

    static func bubbles(_ key: KeyNode) -> Bool {
        switch key.actions["preview"] {
        case "on": return true
        case "off": return false
        default: return typingRoles.contains(key.role ?? "") || (key.kind == "letter" && !(key.label ?? "").isEmpty)
        }
    }

    /// What a popup's or a swipe's item types (Android's PopupKeyboardUi.onTrigger): one character through the engine
    /// as a key, more as text; a keypad's digit as a keypad key; an action nothing yet.
    enum Typed: Equatable {
        case key(String)
        case text(String)
        case nothing
    }

    static func typed(_ text: String, commit: String) -> Typed {
        if commit.hasPrefix("action:") { return .nothing }
        if commit.hasPrefix("keypad:") { return .key(commit) }
        return commit == "key" && text.count == 1 ? .key(text) : .text(text)
    }
}
