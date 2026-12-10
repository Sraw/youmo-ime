import SwiftUI

/// A word text as a page shows it. It is written over the file it was read from alone: one not read, or changed since,
/// stays as it is.
struct TextPage {
    let file: WordText
    var container: URL? = Shared.container
    /// nil: not read.
    private(set) var text: String?

    init(_ file: WordText, in container: URL? = Shared.container) {
        self.file = file
        self.container = container
    }

    mutating func read() throws -> String {
        text = nil
        let now = try file.read(in: container)
        text = now
        return now
    }

    mutating func write(_ next: String) throws {
        guard let text else { throw TypingError.Failed(message: "没读出原来的，先不改") }
        guard try file.read(in: container) == text else { throw TypingError.Failed(message: "刚在别处改过，再改一次") }
        try file.write(next, in: container)
        self.text = next
    }
}

/// A file picked by the user, perhaps a provider's still to be downloaded.
enum PickedFile {
    /// [f] on [url] once it is there whole (coordinated, as iCloud and others need): not on the main thread.
    static func with<T>(_ url: URL, _ f: (URL) throws -> T) throws -> T {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        var coordination: NSError?
        var read: Result<T, Error>?
        NSFileCoordinator().coordinate(readingItemAt: url, options: [], error: &coordination) { at in
            read = Result { try f(at) }
        }
        guard let read else { throw coordination ?? CocoaError(.fileReadUnknown) }
        return try read.get()
    }

    /// Its bytes, refused past [max].
    static func data(_ url: URL, max: Int = 8 << 20) throws -> Data {
        try with(url) { at in
            let file = try FileHandle(forReadingFrom: at)
            defer { try? file.close() }
            let data = try file.read(upToCount: max + 1) ?? Data()
            if data.count > max { throw TypingError.Failed(message: "文件太大") }
            return data
        }
    }

    /// [work] off the main thread, [done] back on it.
    static func run<T>(_ work: @escaping () throws -> T, done: @escaping (Result<T, Error>) -> Void) {
        DispatchQueue.global(qos: .userInitiated).async {
            let r = Result { try work() }
            DispatchQueue.main.async { done(r) }
        }
    }
}

/// The words listed, with what a search compares made once: for other threads than the main one.
struct WordIndex {
    let words: [UserWord]
    private let keys: [(text: String, pinyin: String)]
    private let recent: [Int]

    init(_ words: [UserWord] = []) {
        self.words = words
        keys = words.map { (Self.key($0.text), Self.key($0.pinyin)) }
        recent = words.indices.sorted { words[$0].order > words[$1].order }
    }

    private static func key(_ s: String) -> String { s.lowercased().filter { !$0.isWhitespace && $0 != "'" } }

    /// Android's searchWords: the text or the pinyin without its spaces, those starting with it first.
    func found(_ query: String, recentFirst: Bool) -> [UserWord] {
        let q = Self.key(query), order = recentFirst ? recent : Array(words.indices)
        if q.isEmpty { return order.map { words[$0] } }
        var starts: [UserWord] = [], holds: [UserWord] = []
        for i in order {
            if keys[i].text.hasPrefix(q) || keys[i].pinyin.hasPrefix(q) {
                starts.append(words[i])
            } else if keys[i].text.contains(q) || keys[i].pinyin.contains(q) {
                holds.append(words[i])
            }
        }
        return starts + holds
    }
}

/// Which of the pages over one model are on the screen. One over another comes before that one goes, and a jump of the
/// back button's menu takes several away telling the top one alone.
struct PageVisits {
    private var shown: Set<String> = []
    var none: Bool { shown.isEmpty }

    mutating func came(_ page: String) { shown.insert(page) }

    mutating func went(_ page: String) { shown.remove(page) }
}

/// A change just made, with the [text] its file had before.
struct Undo: Equatable {
    let said: String
    let text: String
}

extension View {
    /// Android's bar under a list after a change: what was done, and 撤销, for a while.
    func offering(_ undo: Binding<Undo?>, _ takeBack: @escaping (Undo) -> Void) -> some View {
        safeAreaInset(edge: .bottom) {
            if let u = undo.wrappedValue {
                HStack {
                    Text(u.said).lineLimit(2).accessibilityIdentifier("undoSaid")
                    Spacer()
                    Button("撤销") {
                        undo.wrappedValue = nil
                        takeBack(u)
                    }
                    .accessibilityIdentifier("undo")
                }
                .padding()
                .background(.bar)
            }
        }
        .task(id: undo.wrappedValue) {
            guard undo.wrappedValue != nil, (try? await Task.sleep(nanoseconds: 8_000_000_000)) != nil else { return }
            undo.wrappedValue = nil
        }
    }
}

/// [problem] told over whatever page is shown: the one it came of was left.
func tellAnywhere(_ problem: String) {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    guard var top = scenes.lazy.compactMap({ $0.keyWindow?.rootViewController }).first else { return }
    while let over = top.presentedViewController { top = over }
    let alert = UIAlertController(title: problem, message: nil, preferredStyle: .alert)
    alert.addAction(UIAlertAction(title: "好", style: .default))
    top.present(alert, animated: true)
}
