import SwiftUI
import UIKit

/// The words the keyboard learned, listed and deleted through the engine as Android's word page does
/// (`userWords(LEARNED)`, `removeWords`). Each listing or deletion opens an engine on the learning store and closes
/// it, on one background thread, holding the store's lock only that long: the keyboard opens its own at its next
/// showing and sees the change.
enum LearnedWords {
    private static let queue = DispatchQueue(label: "io.github.sraw.youmo.words")

    /// [f] on an engine over the App Group's store, on the queue's thread (made and closed on it, as the engine
    /// wants); the result back on the main thread. Kept running in the background meanwhile: an app suspended
    /// holding the store's lock is killed (0xdead10cc).
    static func run<T>(_ f: @escaping (Keyboard) throws -> T, done: @escaping (Result<T, Error>) -> Void) {
        // both ends on the main thread
        var task = UIBackgroundTaskIdentifier.invalid
        let end = {
            if task != .invalid { UIApplication.shared.endBackgroundTask(task) }
            task = .invalid
        }
        let use = StoreUse()
        // past its time with the store held, the queue ends the task once it lets go: the app may be killed first,
        // which writes nothing more, where a let-go under the engine would leave its close to write unlocked
        task = UIApplication.shared.beginBackgroundTask(withName: "learned words") {
            if use.expire() { end() }
        }
        queue.async {
            let result = Result { () throws -> T in
                guard let pack = Shared.pack, FileManager.default.fileExists(atPath: pack.path) else {
                    throw TypingError.Failed(message: "还没有文字包")
                }
                guard use.begin() else { throw TypingError.Failed(message: "没读到词库，请再试一次") }
                defer { use.finish() }
                Shared.wantStore()
                let engine = try Keyboard(data: pack.path, userDir: Shared.learningDir()?.path,
                                          offsetMs: Shared.offsetMs, lockWaitMs: Shared.appLockWaitMs)
                defer {
                    if (try? engine.close(timeoutMs: 5000)) != true { _ = engine.letGo(timeoutMs: 10000) }
                }
                return try f(engine)
            }
            DispatchQueue.main.async {
                done(result)
                end()
            }
        }
    }
}

/// Whether the queue holds the store, and whether the background time ran out: set on two threads.
private final class StoreUse {
    private let lock = NSLock()
    private var holding = false
    private var expired = false

    /// false once expired: the store is not opened then.
    func begin() -> Bool {
        lock.withLock {
            holding = !expired
            return holding
        }
    }

    func finish() {
        lock.withLock { holding = false }
    }

    /// Whether the task may end now, the store not held.
    func expire() -> Bool {
        lock.withLock {
            expired = true
            return !holding
        }
    }
}

struct WordsView: View {
    @State private var words: [Word] = []
    @State private var note: String? = "读取中…"

    var body: some View {
        List {
            if let note {
                Text(note).font(.footnote).foregroundStyle(.secondary).accessibilityIdentifier("wordsNote")
            }
            // a text may be learned under two readings (多音字)
            ForEach(words, id: \.self) { w in
                HStack {
                    Text(w.text)
                    Spacer()
                    Text(w.pinyin).font(.footnote).foregroundStyle(.secondary)
                }
                .accessibilityElement(children: .combine)
                .accessibilityIdentifier("word-\(w.text)")
                .swipeActions {
                    Button("删除", role: .destructive) { forget(w) }.accessibilityIdentifier("delete-\(w.text)")
                }
            }
        }
        .navigationTitle("学到的词")
        .onAppear { load() }
    }

    /// [after]: shown once listed, else whether there are none.
    private func load(after: String? = nil) {
        LearnedWords.run({ try $0.learnedWords() }) { r in
            switch r {
            case .success(let v):
                words = v
                note = after ?? (v.isEmpty ? "还没有学到的词" : nil)
            case .failure(let e):
                note = describe(e)
            }
        }
    }

    private func forget(_ w: Word) {
        words.removeAll { $0.text == w.text && $0.pinyin == w.pinyin }
        LearnedWords.run({ try $0.forget(text: w.text, pinyin: w.pinyin) }) { r in
            // the page is right already when it is gone from the store; else what is there, and why
            if case .failure(let e) = r { load(after: describe(e)) }
        }
    }

    private func describe(_ e: Error) -> String {
        if case TypingError.Busy = e { return "键盘正在用词库，收起键盘后再试" }
        return "读不了：\(e)"
    }
}
