import UIKit

#if DEBUG
/// The UI tests' line to the real document proxy, past the keys: with `debug-proxy/on` in the App Group, the keyboard
/// shown runs each `debug-proxy/<n>.cmd` (one JSON command, written whole by a rename) and answers in `<n>.out`. What a
/// harness's fake proxy does is held to what the real one does through it (testProxySmoke, testFieldNews).
final class DebugProxy {
    private weak var controller: KeyboardViewController?
    private let news: () -> [Int]
    private var timer: KeyTimer?

    init(_ controller: KeyboardViewController, news: @escaping () -> [Int]) {
        self.controller = controller
        self.news = news
    }

    private static var dir: URL? { Shared.container?.appendingPathComponent("debug-proxy", isDirectory: true) }

    func start() {
        guard timer == nil, let dir = Self.dir, FileManager.default.fileExists(atPath: dir.appendingPathComponent("on").path)
        else { return }
        timer = KeyClock.after(0.05, repeats: true, common: true) { [weak self] in self?.look(in: dir) }
    }

    func stop() {
        timer?.invalidate()
        timer = nil
    }

    // the lowest numbered first: the test's counter, not this controller's (each showing has another)
    private func look(in dir: URL) {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: dir.path)) ?? []
        guard let n = names.compactMap({ $0.hasSuffix(".cmd") ? Int($0.dropLast(4)) : nil }).min() else { return }
        let cmd = dir.appendingPathComponent("\(n).cmd")
        guard let data = try? Data(contentsOf: cmd) else { return }
        try? FileManager.default.removeItem(at: cmd)
        let c = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
        let out = c.map(answer) ?? ["error": "not JSON"]
        if let bytes = try? JSONSerialization.data(withJSONObject: out) {
            let tmp = dir.appendingPathComponent("\(n).out.tmp")
            try? bytes.write(to: tmp)
            try? FileManager.default.moveItem(at: tmp, to: dir.appendingPathComponent("\(n).out"))
        }
    }

    private func answer(_ c: [String: Any]) -> [String: Any] {
        guard let controller else { return ["error": "no keyboard"] }
        let proxy = controller.proxy
        // as the keyboard's own writes are: a change told meanwhile is not taken for the user's
        controller.writing = true
        defer { controller.writing = false }
        switch c["op"] as? String {
        case "insert": proxy.insertText(c["text"] as? String ?? "")
        case "delete": for _ in 0..<(c["times"] as? Int ?? 1) { proxy.deleteBackward() }
        case "move": proxy.adjustTextPosition(byCharacterOffset: c["by"] as? Int ?? 0)
        case "read", "news": break
        case "life": return ["life": DebugLife.events, "total": DebugLife.total]
        default: return ["error": "unknown op \(c["op"] ?? "")"]
        }
        let t = FieldTraits(proxy)
        let id = #selector(getter: UITextDocumentProxy.documentIdentifier)
        let doc = proxy.responds(to: id) ? (proxy.perform(id)?.takeUnretainedValue() as? UUID)?.uuidString : nil
        return [
            "before": proxy.documentContextBeforeInput ?? NSNull(), "after": proxy.documentContextAfterInput ?? NSNull(),
            "selected": proxy.selectedText ?? NSNull(), "doc": doc ?? NSNull(), "news": news(),
            "traits": [
                "content": t.content?.rawValue ?? NSNull(), "keyboard": t.keyboard.rawValue, "returnKey": t.returnKey.rawValue,
                "capitals": t.capitals.rawValue, "corrects": proxy.autocorrectionType != .no && proxy.spellCheckingType != .no, "secret": t.secret.map { $0 as Any } ?? NSNull(),
            ] as [String: Any],
        ]
    }
}

/// The controllers' calls as UIKit makes them, each by its controller's number in this process: what a harness's
/// hide and show are held to.
enum DebugLife {
    private(set) static var events: [String] = []
    /// How many were ever noted: the last 400 alone are kept, so a count of them would stop moving.
    private(set) static var total = 0
    private static var made = 0

    /// The next controller's number.
    static func number() -> Int {
        made += 1
        return made
    }

    static func note(_ n: Int, _ call: String) {
        events.append("\(n) \(call)")
        total += 1
        if events.count > 400 { events.removeFirst(events.count - 400) }
    }
}
#endif
