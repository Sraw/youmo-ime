import SwiftUI

/// What the keyboard learned, listed and changed through the engine as Android's word pages do. Each listing or change
/// opens an engine on the learning store and closes it, on one background thread, holding the store's lock only that long: the keyboard opens its own at its next
/// showing and sees the change.
enum LearnedWords {
    private static let queue = DispatchQueue(label: "io.github.sraw.youmo.words")
    // each waits appLockWaitMs
    private static let asks = 4
    /// What helps: shown again, the keyboard has CPU and hears the app; hidden, it lets go.
    static let busy = "键盘还占着词库：随便点一个输入框弹出键盘，再收起，然后重新打开这一页"
    /// Shown while the keyboard is asked again.
    static let waiting = "键盘还占着词库，在等它放开…"

    /// [f] on an engine over the App Group's store, on the queue's thread (made and closed on it, as the engine
    /// wants); the result back on the main thread. Kept running in the background meanwhile: an app suspended
    /// holding the store's lock is killed (0xdead10cc). [clearing]: 清空's, which a list that did not read does not stop.
    /// The keyboard is asked for the store again while it has not let go: one whose host ended is told nothing, and in
    /// the background may get no CPU to hear the app. [waiting]: told, on the main thread, that it was asked in vain.
    static func run<T>(clearing: Bool = false, _ f: @escaping (Keyboard) throws -> T, waiting: (() -> Void)? = nil,
                       done: @escaping (Result<T, Error>) -> Void) {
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
                for left in (0..<asks).reversed() {
                    guard let pack = Shared.pack, FileManager.default.fileExists(atPath: pack.path) else {
                        throw TypingError.Failed(message: "还没有文字包")
                    }
                    guard use.begin() else { throw TypingError.Failed(message: "没读到词库，请再试一次") }
                    defer { use.finish() }
                    Shared.wantStore()
                    guard let store = Shared.learningDir() else { throw TypingError.Failed(message: "App Group 不可用") }
                    AddressBackups.register(learning: store)
                    let file = Shared.stamp(pack)
                    let engine: Keyboard
                    do {
                        engine = try Keyboard.onStore(data: pack.path, userDir: store.path, offsetMs: Shared.offsetMs,
                                                      lockWaitMs: Shared.appLockWaitMs, clearing: clearing,
                                                      assets: EngineFiles.directory?.path)
                    } catch TypingError.Busy where left > 0 {
                        if let waiting { DispatchQueue.main.async(execute: waiting) }
                        continue
                    } catch TypingError.Failed where left > 0 && PackImport.gaveWay(pack, file) {
                        continue
                    }
                    defer {
                        KeptAside.shared.ask(engine)
                        if (try? engine.close(timeoutMs: 5000)) != true { _ = engine.letGo(timeoutMs: 10000) }
                    }
                    // a clear saves a backup where it is on, as an engine opens
                    try engine.setAutoBackup(on: Shared.autoBackup)
                    try engine.tellStored()
                    return try f(engine)
                }
                // not reached: the last ask's Busy is thrown from the loop
                throw TypingError.Busy
            }
            DispatchQueue.main.async {
                done(result)
                end()
            }
        }
    }

    /// [f] after the word pages' work asked for before it and before what is asked for later; [done] on the main thread.
    static func inTurn<T>(_ name: String, _ f: @escaping () -> T, done: @escaping (T) -> Void) {
        let task = BackgroundTask(name)
        queue.async {
            let result = f()
            DispatchQueue.main.async {
                done(result)
                task.end()
            }
        }
    }

    /// [f] on an engine over the pack alone, with the keyboard's own files and no learning: what a page asks of the
    /// dictionary, the keyboard left as it is.
    static func dictionary<T>(_ f: @escaping (Keyboard) throws -> T, done: @escaping (Result<T, Error>) -> Void) {
        queue.async {
            let result = Result { () throws -> T in
                let engine = try onPack()
                defer { _ = try? engine.close(timeoutMs: 1000) }
                return try f(engine)
            }
            DispatchQueue.main.async { done(result) }
        }
    }

    private static func onPack() throws -> Keyboard {
        guard let pack = Shared.pack, FileManager.default.fileExists(atPath: pack.path) else {
            throw TypingError.Failed(message: "还没有文字包")
        }
        let file = Shared.stamp(pack)
        do {
            guard let engine = try Opener().open(data: pack.path, assets: EngineFiles.directory?.path, userDir: nil,
                                                 offsetMs: Shared.offsetMs, lockWaitMs: 0)
            else { throw TypingError.Failed(message: "文字包打不开") }
            return engine
        } catch where PackImport.gaveWay(pack, file) {
            return try onPack()
        }
    }

    static func describe(_ e: Error) -> String {
        switch e {
        case TypingError.Busy: return busy
        case _ where ClipStore.trouble(e) != nil: return ClipStore.trouble(e).map(troubleSaid(trouble:)) ?? ""
        case TypingError.Failed(let message): return message
        default: return e.localizedDescription
        }
    }
}

/// Learning the engine could not read and set aside as the app opened it, told on the pages that show the learning: the
/// keyboard's next engine finds the rest alone and has nothing to tell.
final class KeptAside: ObservableObject {
    static let shared = KeptAside()
    @Published var found = false

    func ask(_ engine: Keyboard) {
        guard engine.takeKeptAside() else { return }
        DispatchQueue.main.async { self.found = true }
    }

    /// The learning restored or cleared: nothing more to restore. After [ask] of the engine that did it.
    func over() {
        DispatchQueue.main.async { self.found = false }
    }
}

struct KeptAsideNote: View {
    @ObservedObject private var aside = KeptAside.shared

    var body: some View {
        if aside.found {
            Text("学习记录有读不出来的内容：原文件已另存一份，读得出的部分照常使用，其余学到的词这次用不上了。想找回以前学到的词，可以在「学习备份」里恢复。")
                .font(.footnote).accessibilityIdentifier("keptAside")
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

