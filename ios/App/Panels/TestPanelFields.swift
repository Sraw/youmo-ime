#if DEBUG
import AuthenticationServices
import SwiftUI

/// The panels' tests (`-testPanels YES`): a password shown as it is typed, only once asked for (the system keeps our
/// keyboard out of the fields beside it too), and copies no test runner can make. `-fillClips <n>`: that many of 最近, `0` none;
/// `zh`, `en`: as much of it as there is room for, in the longest texts.
struct TestPanelFields: View {
    @State private var password = ""
    @State private var asked = false
    @State private var search = ""

    init() { Self.filled }

    // once: the view is made again at every letter typed in the page
    private static let filled: Void = {
        guard let fill = UserDefaults.standard.string(forKey: "fillClips") else { return }
        let texts = Self.texts(fill), n = texts.count
        for key in [ClipSettings.limitKey, ClipSettings.pageKey, ClipSettings.onKey] { Shared.settings?.removeObject(forKey: key) }
        PasteMarks.seen = UIPasteboard.general.changeCount
        guard let dir = Shared.container?.appendingPathComponent("clipboard") else { return }
        let clips: [[String: Any]] = texts.enumerated().map { ["id": $0 + 1, "text": $1, "favorite": false, "time": $0 + 1] }
        let all: [String: Any] = ["v": 1, "next": n + 1, "clips": clips]
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try? JSONSerialization.data(withJSONObject: all).write(to: dir.appendingPathComponent("clips.json"), options: .atomic)
        if n > 3 { Shared.settings?.set(ClipSettings.unlimited, forKey: ClipSettings.limitKey) }
    }()

    private static func texts(_ fill: String) -> [String] {
        if let n = Int(fill) {
            return (0..<n).map { "第 \($0) 条 " + String(repeating: "剪贴板里的一段文字 clip ", count: 1 + $0 % 12) }
        }
        // 2 MB: UTF-8's three bytes a 汉字, one a letter
        let (piece, sizes) = fill == "zh" ? ("剪贴板里的一段文字。", Array(repeating: 100_000, count: 6) + [99_000])
            : ("clipboard text ", Array(repeating: 100_000, count: 20) + [97_000])
        return sizes.enumerated().map { i, size in
            String("\(i) \(String(repeating: piece, count: size / piece.count + 1))".prefix(size - 10))
        }
    }

    var body: some View {
        if asked, let kind = UserDefaults.standard.string(forKey: "eyeField") {
            EyeField(kind: kind).frame(height: 40)
        } else if asked {
            TextField("明文密码", text: $password)
                .textContentType(.password)
                .accessibilityIdentifier("passwordField")
        } else {
            Button("密码框") { asked = true }.accessibilityIdentifier("askPassword")
        }
        // an alert of the system's over the keyboard, the field keeping it: one it asks again every time
        Button("系统弹框") { SystemAlert.shared.ask() }.accessibilityIdentifier("askSystem")
        Button("复制保密的") {
            UIPasteboard.general.items = [["public.utf8-plain-text": "hush", "org.nspasteboard.ConcealedType": Data()]]
        }
        .accessibilityIdentifier("copySecret")
        Button("复制文件") {
            UIPasteboard.general.items = [["public.file-url": URL(fileURLWithPath: "/tmp/a.png")]]
        }
        .accessibilityIdentifier("copyFile")
        // Return is 搜索 here: a "\n" searches, the clipboard's ⏎'s too. Only when asked (`-searchField YES`):
        // a row more moves where the other tests scroll the page to
        if UserDefaults.standard.bool(forKey: "searchField") {
            TextField("搜索框", text: $search)
                .submitLabel(.search)
                .accessibilityIdentifier("searchField")
        }
    }
}

/// A password with an eye beside it, as native apps have it (`-eyeField password`, `newPassword`, `none`: its content type).
private struct EyeField: UIViewRepresentable {
    let kind: String

    func makeUIView(context: Context) -> UIStackView {
        let f = UITextField()
        f.isSecureTextEntry = true
        f.borderStyle = .roundedRect
        f.textContentType = ["password": .password, "newPassword": .newPassword][kind]
        f.accessibilityIdentifier = "eyeField"
        let eye = UIButton(type: .system, primaryAction: UIAction(title: "显示密码") { [weak f] _ in f?.isSecureTextEntry.toggle() })
        eye.accessibilityIdentifier = "eye"
        return UIStackView(arrangedSubviews: [f, eye])
    }

    func updateUIView(_: UIStackView, context: Context) {}
}

/// “…”想要使用“example.com”登录: refused by the test, so nothing is opened.
private final class SystemAlert: NSObject, ASWebAuthenticationPresentationContextProviding {
    static let shared = SystemAlert()
    private var session: ASWebAuthenticationSession?

    func ask() {
        guard let url = URL(string: "https://example.com") else { return }
        session = ASWebAuthenticationSession(url: url, callbackURLScheme: "youmo-test") { _, _ in }
        session?.presentationContextProvider = self
        session?.start()
    }

    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first ?? ASPresentationAnchor()
    }
}
#endif
