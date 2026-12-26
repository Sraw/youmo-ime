import UIKit
import UniformTypeIdentifiers

/// A clip's text on its way out, its mark with it.
enum MarkedCopy {
    /// Pieces of a marked clip stay marked.
    static func put(_ text: String, sensitive: Bool) {
        guard sensitive else { return UIPasteboard.general.string = text }
        UIPasteboard.general.items = [[UTType.utf8PlainText.identifier: text, ClipTake.concealed: Data()]]
    }

    /// The share sheet of [text]. Its own 拷贝 leaves the mark out: a marked clip's is put again with it.
    static func sheet(_ text: String, sensitive: Bool) -> UIActivityViewController {
        let sheet = UIActivityViewController(activityItems: [text], applicationActivities: nil)
        sheet.completionWithItemsHandler = { to, done, _, _ in
            if sensitive, done, to == .copyToPasteboard { put(text, sensitive: true) }
        }
        return sheet
    }
}
