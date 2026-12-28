import UIKit

/// What a field says of itself. Each trait is optional to the one asked; one not answered is as Android has a field
/// without that flag, but from a field that does not say whether it is secret nothing is learned.
struct FieldTraits: Equatable {
    var content: UITextContentType?
    var keyboard = UIKeyboardType.default
    var returnKey = UIReturnKeyType.default
    var capitals = UITextAutocapitalizationType.none
    var secret: Bool?

    init(_ t: UITextInputTraits) {
        content = t.textContentType ?? nil
        keyboard = t.keyboardType ?? .default
        returnKey = t.returnKeyType ?? .default
        capitals = t.autocapitalizationType ?? .none
        secret = t.isSecureTextEntry
    }

    /// A password, shown as it is typed or not.
    var password: Bool { secret == true || [.password, .newPassword].contains(content) }

    /// What is typed here may be learned: as Android keeps these out.
    var learned: Bool {
        secret == false && !password && ![.username, .oneTimeCode, .creditCardNumber].contains(content)
    }

    /// A password, a URL or an email: English suggests, corrects and capitalises nothing there (the board's
    /// `english_field`); every other field goes by the user's settings, a username's too, though iOS tells a field that
    /// says nothing `.sentences`: one rule on every platform.
    var code: Bool { password || kind != "text" }

    /// A one-time code's: words are offered, but what is typed goes in as it is and no sentence starts there, as on
    /// HarmonyOS.
    var corrects: Bool { content != .oneTimeCode }

    /// The scene's and the engine's name for it.
    var kind: String {
        switch keyboard {
        // Safari's address bar: Android's browsers mark theirs a URI field
        case .URL, .webSearch: return "url"
        case .emailAddress: return "email"
        default: return "text"
        }
    }

    var number: Bool { [.numberPad, .decimalPad, .phonePad, .asciiCapableNumberPad].contains(keyboard) }

    /// It opens on the number board. A web page's `type=number` says only that it would have digits and marks, as other
    /// fields may that take words: the letters are a key away, and it types and learns as any.
    var numbersFirst: Bool { number || keyboard == .numbersAndPunctuation }

    /// A password's, a number's, a phone's or a code's: typed as it is, so two quick spaces stay two, as on Android and HarmonyOS.
    var typedAsIs: Bool { password || number || content == .oneTimeCode }
}

/// 编辑器信息检查器's.
extension FieldTraits {
    // UIKit gives no names at run time: its enums' in order
    private static let keyboards = ["default", "asciiCapable", "numbersAndPunctuation", "URL", "numberPad", "phonePad", "namePhonePad",
                                    "emailAddress", "decimalPad", "twitter", "webSearch", "asciiCapableNumberPad"]
    private static let returns = ["default", "go", "google", "join", "next", "route", "search", "send", "yahoo", "done", "emergencyCall", "continue"]
    private static let capitals = ["none", "words", "sentences", "allCharacters"]
    private static let ways = ["default", "no", "yes"]

    /// What [t] answers of itself, never its text.
    static func lines(_ t: UITextInputTraits) -> [(name: String, value: String)] {
        func named(_ names: [String], _ raw: Int?) -> String {
            raw.map { names.indices.contains($0) ? "\(names[$0]) (\($0))" : "\($0)" } ?? "—"
        }
        func said(_ on: Bool?) -> String { on.map { "\($0)" } ?? "—" }
        return [
            ("keyboardType", named(keyboards, t.keyboardType?.rawValue)),
            ("textContentType", (t.textContentType ?? nil)?.rawValue ?? "—"),
            ("returnKeyType", named(returns, t.returnKeyType?.rawValue)),
            ("isSecureTextEntry", said(t.isSecureTextEntry)),
            ("autocapitalizationType", named(capitals, t.autocapitalizationType?.rawValue)),
            ("autocorrectionType", named(ways, t.autocorrectionType?.rawValue)),
            ("spellCheckingType", named(ways, t.spellCheckingType?.rawValue)),
            ("smartQuotesType", named(ways, t.smartQuotesType?.rawValue)),
            ("smartDashesType", named(ways, t.smartDashesType?.rawValue)),
            ("enablesReturnKeyAutomatically", said(t.enablesReturnKeyAutomatically)),
        ]
    }
}
