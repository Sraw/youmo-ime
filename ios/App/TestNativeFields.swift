#if DEBUG
import SwiftUI
import UIKit

/// The tests' UIKit fields, as native apps have them (`-nativeFields YES`): each clears itself a second after it holds
/// `ok`, as a chat does on send, by setting its text.
struct TestNativeFields: View {
    var body: some View {
        // a second of each kind beside it, for what a move between two alike tells (`-fieldProbe YES`); beside, not
        // below: further down the page the pack's status leaves the screen and the tests' launch cannot read it
        HStack {
            NativeTextField().frame(height: 36)
            if UserDefaults.standard.bool(forKey: "fieldProbe") { NativeTextField(id: "nativeField2").frame(height: 36) }
        }
        HStack {
            NativeTextView().frame(height: 60)
            if UserDefaults.standard.bool(forKey: "fieldProbe") { NativeTextView(id: "nativeView2").frame(height: 60) }
        }
        // the fields iOS gives only a keyboard that says it types ASCII
        NativeTextField(id: "emailField", type: .emailAddress).frame(height: 36)
        NativeTextField(id: "urlField", type: .URL).frame(height: 36)
        NativeTextField(id: "asciiField", type: .asciiCapable).frame(height: 36)
    }
}

private func clearsAfterOk(_ text: String?, _ clear: @escaping () -> Void) {
    guard text?.lowercased() == "ok" else { return }
    DispatchQueue.main.asyncAfter(deadline: .now() + 1) { clear() }
}

private struct NativeTextField: UIViewRepresentable {
    var id = "nativeField"
    var type = UIKeyboardType.default

    func makeUIView(context: Context) -> UITextField {
        let f = UITextField()
        f.accessibilityIdentifier = id
        f.keyboardType = type
        f.borderStyle = .roundedRect
        f.addTarget(context.coordinator, action: #selector(Watch.changed(_:)), for: .editingChanged)
        return f
    }

    func updateUIView(_: UITextField, context: Context) {}

    func makeCoordinator() -> Watch { Watch() }

    final class Watch: NSObject {
        @objc func changed(_ f: UITextField) { clearsAfterOk(f.text) { f.text = "" } }
    }
}

/// A chat's box as many apps have it (`-chatField YES`): its Return says 发送, and a "\n" asked to be let in sends.
struct TestChatField: UIViewRepresentable {
    func makeUIView(context: Context) -> UITextView {
        let v = UITextView()
        v.accessibilityIdentifier = "chatView"
        v.font = .systemFont(ofSize: 17)
        v.returnKeyType = .send
        v.delegate = context.coordinator
        return v
    }

    func updateUIView(_: UITextView, context: Context) {}

    func makeCoordinator() -> Sends { Sends() }

    final class Sends: NSObject, UITextViewDelegate {
        func textView(_ v: UITextView, shouldChangeTextIn _: NSRange, replacementText text: String) -> Bool {
            if text == "\n" { v.text = "" }
            return text != "\n"
        }
    }
}

private struct NativeTextView: UIViewRepresentable {
    var id = "nativeView"

    func makeUIView(context: Context) -> UITextView {
        let v = UITextView()
        v.accessibilityIdentifier = id
        v.font = .systemFont(ofSize: 17)
        v.delegate = context.coordinator
        return v
    }

    func updateUIView(_: UITextView, context: Context) {}

    func makeCoordinator() -> Watch { Watch() }

    final class Watch: NSObject, UITextViewDelegate {
        func textViewDidChange(_ v: UITextView) { clearsAfterOk(v.text) { v.text = "" } }
    }
}
#endif
