import UIKit
import UniformTypeIdentifiers

struct SystemPasteboard: Pasteboard {
    var changeCount: Int { UIPasteboard.general.changeCount }
    var types: [[String]] { UIPasteboard.general.types(forItemSet: nil) ?? [] }

    /// By way of a file, whose size is known before it is read: a whole book as a string would end the keyboard.
    func text(most: Int) -> ClipTake.Copy {
        let items = UIPasteboard.general.itemProviders
        // an item that gave no text leaves the next one's, its rich text or the address to be read
        for item in items where !Self.htmlFirst(item, most: min(most, ClipTake.mostBytes)) {
            let plain = item.registeredTypeIdentifiers.filter { id in
                id == UTType.text.identifier || UTType(id)?.conforms(to: .plainText) == true
            }
            guard let type = plain.first(where: { $0 == UTType.utf8PlainText.identifier }) ?? plain.first else { continue }
            let copy = Self.read(item, type, most: most)
            if copy != .none { return copy }
        }
        // only rich text, as some apps and web views copy: its text, as Android's coerceToText
        for item in items {
            guard let type = item.registeredTypeIdentifiers.first(where: { Self.rich($0) != nil }) else { continue }
            // rich text is parsed whole, at many times its size
            let copy = Self.read(item, type, most: min(most, ClipTake.mostBytes))
            if copy != .none { return copy }
        }
        return UIPasteboard.general.url.map { .text($0.absoluteString) } ?? .none
    }

    /// The item's plain text is passed over for its HTML: it is the system's own, which reads HTML that names no charset by
    /// the phone's language, UTF-8 as GBK on a Chinese one. Kept where the HTML is in another charset, which only the
    /// system reads.
    private static func htmlFirst(_ item: NSItemProvider, most: Int) -> Bool {
        guard plainOfHtml(item.registeredTypeIdentifiers) else { return false }
        let (bytes, copy) = load(item, UTType.html.identifier, most: most)
        // HTML too long or too slow is said so when it is read
        return bytes.map(ClipTake.readsHtml) ?? (copy != .none)
    }

    /// The item's plain text is the system's own, made of its HTML and listed after the RTFD it makes too; one the app
    /// copied comes before that.
    private static func plainOfHtml(_ types: [String]) -> Bool {
        guard let html = types.firstIndex(of: UTType.html.identifier), let made = types.firstIndex(of: UTType.flatRTFD.identifier),
              let plain = types.firstIndex(of: UTType.utf8PlainText.identifier) else { return false }
        return html < made && made < plain
    }

    private static func rich(_ type: String) -> NSAttributedString.DocumentType? {
        guard let type = UTType(type) else { return nil }
        return type.conforms(to: .html) ? .html : type.conforms(to: .rtf) ? .rtf : nil
    }

    /// The bytes of the item's [type], or why there are none.
    private static func load(_ item: NSItemProvider, _ type: String, most: Int) -> (bytes: Data?, copy: ClipTake.Copy) {
        let done = DispatchSemaphore(value: 0)
        var copy = ClipTake.Copy.none
        var bytes: Data?
        // the file is there for as long as the block runs
        item.loadFileRepresentation(forTypeIdentifier: type) { url, error in
            defer { done.signal() }
            guard let url, let size = try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize else {
                Shared.log.error("paste: \(String(describing: error), privacy: .public)")
                return
            }
            if size > most {
                copy = .long
            } else {
                bytes = try? Data(contentsOf: url)
            }
        }
        // a provider that never calls back would leave the panel reading for good, and this copy never kept
        guard done.wait(timeout: .now() + 10) == .success else {
            Shared.log.error("paste: no file in 10 s")
            return (nil, .slow)
        }
        return (bytes, copy)
    }

    private static func read(_ item: NSItemProvider, _ type: String, most: Int) -> ClipTake.Copy {
        var (bytes, copy) = load(item, type, most: most)
        if let bytes {
            if let rich = rich(type) {
                copy = Self.text(of: bytes, rich).map { $0.isEmpty ? ClipTake.Copy.none : .text($0) } ?? .none
            } else {
                let wide = UTType(type).map { $0.conforms(to: .utf16PlainText) || $0.conforms(to: .utf16ExternalPlainText) } ?? false
                copy = String(data: bytes, encoding: wide ? .utf16 : .utf8).map { .text($0) } ?? .none
            }
        }
        #if DEBUG
        Shared.log.notice("paste read, \(Typing.shared.footprintLine(), privacy: .public)")
        #endif
        return copy
    }

    private static func text(of bytes: Data, _ type: NSAttributedString.DocumentType) -> String? {
        let text = type == .html
            ? ClipTake.htmlText(bytes)
            : (try? NSAttributedString(data: bytes, options: [.documentType: type, .characterEncoding: String.Encoding.utf8.rawValue],
                                       documentAttributes: nil))?.string
        return text?.trimmingCharacters(in: .whitespacesAndNewlines)
    }
}
