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
    /// `english_field`); every other field goes by the user's settings.
    var code: Bool { password || kind != "text" }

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
