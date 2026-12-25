import UIKit

/// The field being typed in kept above a keyboard that grows under it (another one, ours taller than the system's, or
/// ours with a row more). SwiftUI's forms take the new height into their inset, but scroll to the field only as it gets
/// the focus.
enum FieldInSight {
    private static weak var typed: UIView?
    private static let room: CGFloat = 8

    static func watch() {
        // the focus moved with the keyboard already up may change no frame
        for began in [UITextField.textDidBeginEditingNotification, UITextView.textDidBeginEditingNotification] {
            NotificationCenter.default.addObserver(forName: began, object: nil, queue: .main) { note in
                guard let field = note.object as? UIView else { return }
                // SwiftUI's own scroll to it first
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
                    if field.isFirstResponder { typed = field }
                }
            }
        }
        NotificationCenter.default.addObserver(forName: UIResponder.keyboardDidChangeFrameNotification, object: nil, queue: .main) { note in
            guard let end = note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect else { return }
            let now = typedIn
            defer { typed = now }
            // just focused: SwiftUI's to scroll to
            guard let field = now, field === typed else { return }
            // the form has its new inset by then, and an alert has moved up
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) {
                if field.isFirstResponder { show(field, above: end) }
            }
        }
    }

    /// The field with the focus.
    static var typedIn: UIView? {
        UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows).lazy.compactMap(focused).first
    }

    private static func focused(_ v: UIView) -> UIView? {
        v.isFirstResponder ? v : v.subviews.lazy.compactMap(focused).first
    }

    /// [field], or the line typed in where it is taller than what is left, brought above [keyboard] (on the screen).
    static func show(_ field: UIView, above keyboard: CGRect) {
        guard let screen = field.window?.screen,
              // not one floating on an iPad, nor one gone
              keyboard.height > 0, keyboard.minY < screen.bounds.maxY, keyboard.maxY >= screen.bounds.maxY,
              let scroll = sequence(first: field, next: \.superview).dropFirst().lazy.compactMap({ $0 as? UIScrollView }).first
        else { return }
        let top = scroll.convert(keyboard, from: screen.coordinateSpace).minY - room
        var at = field.convert(field.bounds, to: scroll)
        if at.height > top - scroll.bounds.minY - scroll.adjustedContentInset.top, let input = field as? UITextInput,
           let caret = input.selectedTextRange.map({ input.caretRect(for: $0.end) }), caret.minY.isFinite, caret.maxY.isFinite {
            at = field.convert(caret, to: scroll)
        }
        guard at.maxY > top else { return }
        scroll.setContentOffset(CGPoint(x: scroll.contentOffset.x, y: scroll.contentOffset.y + at.maxY - top), animated: true)
    }
}
