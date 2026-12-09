#if DEBUG
import SwiftUI
import WebKit

/// The tests' page with a field, its body as `-webField <html>` gives it.
struct TestWebField: UIViewRepresentable {
    let html: String

    func makeUIView(context: Context) -> WKWebView {
        let web = WKWebView()
        web.loadHTMLString("<meta name=viewport content='width=device-width'><body style='font-size:24px'>\(html)", baseURL: nil)
        return web
    }

    func updateUIView(_: WKWebView, context: Context) {}
}
#endif
