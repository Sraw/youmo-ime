import UIKit
import UniformTypeIdentifiers

struct SystemPasteboard: Pasteboard {
    var changeCount: Int { UIPasteboard.general.changeCount }
    var types: [[String]] { UIPasteboard.general.types(forItemSet: nil) ?? [] }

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

    func looks(_ told: @escaping (ClipTake.Kind) -> Void) {
        let numbers: Set<PartialKeyPath<UIPasteboard.DetectedValues>> = [\.number, \.phoneNumbers]
        let links: Set<PartialKeyPath<UIPasteboard.DetectedValues>> = [\.probableWebURL, \.links, \.emailAddresses]
        // which match, not what they are (detectValues): that is a read, and the user is told of it
        UIPasteboard.general.detectPatterns(for: numbers.union(links).union([\.postalAddresses])) { found in
            guard case .success(let found) = found else { return told(.text) }
            told(!found.isDisjoint(with: links) ? .link : found.contains(\.postalAddresses) ? .address
                : !found.isDisjoint(with: numbers) ? .number : .text)
        }
    }

    /// By way of a file, whose size is known before it is read: a whole book as a string would end the keyboard.
    func text(most: Int) -> ClipTake.Copy {
        let items = UIPasteboard.general.itemProviders
        // rich text is parsed whole, at many times its size
        let richMost = min(most, ClipTake.mostBytes)
        var html: [Int: Loaded] = [:]
        // an item that gave no text leaves the next one's, its rich text or the address to be read
        for (i, item) in items.enumerated() {
            if Self.plainOfHtml(item.registeredTypeIdentifiers) {
                let loaded = Self.load(item, UTType.html.identifier, most: richMost)
                html[i] = loaded
                if Self.htmlFirst(loaded) { continue }
            }
            let plain = item.registeredTypeIdentifiers.filter { id in
                id == UTType.text.identifier || UTType(id)?.conforms(to: .plainText) == true
            }
            guard let type = plain.first(where: { $0 == UTType.utf8PlainText.identifier }) ?? plain.first else { continue }
            let copy = Self.read(item, type, most: most)
            if copy != .none { return copy }
        }
        // only rich text, as some apps and web views copy: its text, as Android's coerceToText
        for (i, item) in items.enumerated() {
            guard let type = item.registeredTypeIdentifiers.first(where: { Self.rich($0) != nil }) else { continue }
            let copy = Self.read(item, type, most: richMost, loaded: type == UTType.html.identifier ? html[i] : nil)
            if copy != .none { return copy }
        }
        return UIPasteboard.general.url.map { .text($0.absoluteString) } ?? .none
    }

    /// An item's file read: its [bytes], or in [copy] why there are none; [named]: HTML too long, which names its charset.
    private struct Loaded {
        var bytes: Data?
        var copy = ClipTake.Copy.none
        var named = false
    }

    /// The item's plain text is passed over for its [html]: it is the system's own, which reads HTML that names no charset by
    /// the phone's language, UTF-8 as GBK on a Chinese one. Kept where the HTML is in another charset, which only the
    /// system reads, or too long but naming one.
    private static func htmlFirst(_ html: Loaded) -> Bool {
        html.bytes.map(ClipTake.readsHtml) ?? (html.copy == .slow || html.copy == .long && !html.named)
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

    private static func load(_ item: NSItemProvider, _ type: String, most: Int) -> Loaded {
        let done = DispatchSemaphore(value: 0)
        var loaded = Loaded()
        // the file is there for as long as the block runs
        item.loadFileRepresentation(forTypeIdentifier: type) { url, error in
            defer { done.signal() }
            guard let url, let size = try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize else {
                Shared.log.error("paste: \(String(describing: error), privacy: .public)")
                if let error { Journal.error("paste failed", error) } else { Journal.error("paste: nothing came") }
                return
            }
            if size > most {
                loaded.copy = .long
                // the head of a page, where it names one
                let head = (try? FileHandle(forReadingFrom: url))?.readData(ofLength: 4096)
                loaded.named = head.map(ClipTake.namesCharset) ?? false
            } else {
                loaded.bytes = try? Data(contentsOf: url)
            }
        }
        // a provider that never calls back would leave the panel reading for good, and this copy never kept
        guard done.wait(timeout: .now() + 10) == .success else {
            Shared.log.error("paste: no file in 10 s")
            Journal.error("paste: no file in 10 s")
            return Loaded(copy: .slow)
        }
        return loaded
    }

    /// [loaded]: the same, read already.
    private static func read(_ item: NSItemProvider, _ type: String, most: Int, loaded: Loaded? = nil) -> ClipTake.Copy {
        let loaded = loaded ?? load(item, type, most: most)
        var copy = loaded.copy
        if let bytes = loaded.bytes {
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
