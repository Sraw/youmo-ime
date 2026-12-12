import UIKit

/// What a field says of itself. Each trait is optional to the one asked; one not answered is as Android has a field
/// without that flag, but from a field that does not say whether it is secret nothing is learned.
struct FieldTraits: Equatable {
    var content: UITextContentType?
    var keyboard = UIKeyboardType.default
    var returnKey = UIReturnKeyType.default
    var capitals = UITextAutocapitalizationType.none
    var corrects = true
    var secret: Bool?

    init(_ t: UITextInputTraits) {
        content = t.textContentType ?? nil
        keyboard = t.keyboardType ?? .default
        returnKey = t.returnKeyType ?? .default
        capitals = t.autocapitalizationType ?? .none
        corrects = t.autocorrectionType != .no && t.spellCheckingType != .no
        secret = t.isSecureTextEntry
    }

    /// A password, shown as it is typed or not.
    var password: Bool { secret == true || [.password, .newPassword].contains(content) }

    /// What is typed here may be learned: as Android keeps these out.
    var learned: Bool {
        secret == false && !password && ![.username, .oneTimeCode, .creditCardNumber].contains(content)
    }

    /// The capitals a sentence's start wants. Not said is `.sentences` too, which in these fields no one meant.
    var starts: UITextAutocapitalizationType {
        let code = password || [.username, .oneTimeCode].contains(content) || kind != "text"
        return code && capitals == .sentences ? .none : capitals
    }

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
}
