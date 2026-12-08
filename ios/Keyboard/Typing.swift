import Foundation
import os

/// The engine of this keyboard process, made on the main thread when the keyboard shows and closed when it hides or
/// its host app goes to the background (the engine refuses other threads). Closing lets go of the learning store in
/// the App Group, so the app can list and delete learned words while the keyboard is away, and a keyboard suspended
/// by iOS holds no lock there (which iOS kills it for: 0xdead10cc). An ended host app tells the keyboard nothing, so
/// it is also closed when the app asks for the store and before a suspension ([Held]). A pack that failed is not
/// retried until it changes.
final class Typing {
    static let shared = Typing()

    private init() {
        Shared.onStoreWanted { Typing.shared.storeWanted() }
    }

    struct Shown {
        var commit = ""
        var deleteBefore = 0
        var preedit = ""
        var candidates: [String] = []
        var predicting = false
        var hasPreviousPage = false
        var hasNextPage = false
        var handedBack = false
        /// The nine keys' syllables for what is typed, and the list's id a pick names ([syllableKey]).
        var syllables: [String] = []
        var syllablesId: Int32 = 0

        static let empty = Shown()

        init() {}

        init(_ r: KeyReply) {
            commit = r.commit
            deleteBefore = Int(r.deleteBefore)
            preedit = r.preedit
            candidates = r.candidates
            predicting = r.predicting
            hasPreviousPage = r.hasPreviousPage
            hasNextPage = r.hasNextPage
            handedBack = r.handedBack
            syllables = r.syllables
            syllablesId = r.syllablesId
        }
    }

    private struct PackId: Equatable {
        let inode: UInt64
        let modified: Date
        let size: UInt64
    }

    private var engine: Keyboard?
    // the engine's punctuation keys: the app's table, alike for every engine
    private var marks: [String: String]?
    /// Tries a pack that failed again only once an import changed it; a busy store gives memory alone.
    private let opener = Opener()
    private var level: String?
    /// Pinyin by the nine keys: told to each engine opened.
    private var nine = false
    /// The controller showing the keyboard: one hiding after another showed does not close the other's engine.
    private var owner: ObjectIdentifier?
    /// Memory ran short in this process: HIGH runs as MEDIUM for the rest of its life.
    private var eased = false
    /// Why there is no engine, for the bar; nil when typing works. The gate says it first: the bar shows it only when
    /// the pack changed between the gate's look and a key.
    private(set) var problem: String? = Typing.noPack
    /// The gate for the pack as last opened; nil when it opened.
    private(set) var refused: KeyboardGate? = .noPack
    /// Engines opened in this process (the tests count the reopens an import makes).
    private(set) var opens = 0
    /// The engine keeps what it learns: false when the learning store did not open (the app had it past the wait,
    /// or it may not be had): memory alone this showing; the next showing tries again.
    private(set) var keeps = false
    /// A closed engine whose writes outlasted the wait, the store still held by this process until they end.
    private var lingering: Keyboard?
    /// The engine's hold on the learning store, from its open to the end of its writes; nil without a store.
    private var held: Held?
    /// The app took the store while the keyboard was up: reopened without waiting for it, from memory until it is
    /// had again at a key with nothing on the bar, or at a reset (the main thread is not held up while the app
    /// lists or deletes). Not tried in the first second after the app asked: the app is to have it first.
    private var retryStore = false
    private var wantedAt = Date.distantPast
    /// Something on the bar (pinyin, candidates or predictions): a reopen would lose it, and the tap meant for it.
    private var composing = false

    private var storeCooling: Bool { retryStore && Date().timeIntervalSince(wantedAt) < 1 }
    /// Told when the engine was closed under the keyboard: what the bar shows is of it no more.
    var dropped: (() -> Void)?

    private static let noPack = "没有文字包：在幽默输入法 App 里导入"

    private func packId() -> PackId? {
        guard let path = Shared.pack?.path,
              let a = try? FileManager.default.attributesOfItem(atPath: path),
              let inode = (a[.systemFileNumber] as? NSNumber)?.uint64Value,
              let modified = a[.modificationDate] as? Date,
              let size = (a[.size] as? NSNumber)?.uint64Value
        else { return nil }
        return PackId(inode: inode, modified: modified, size: size)
    }

    /// [owner] shows the keyboard: its hiding closes the engine, another's does not.
    func own(_ owner: AnyObject) {
        self.owner = ObjectIdentifier(owner)
    }

    /// The engine opened if it is not: nil, else the gate to show.
    func opened() -> KeyboardGate? {
        prepare()
        return engine == nil ? refused ?? .badPack : nil
    }

    private func prepare() {
        if engine == nil { open() }
        guard let engine else { return }
        engine.setOffset(offsetMs: Shared.offsetMs)
        let set = Shared.modelLevel
        let want = eased && set == "HIGH" ? "MEDIUM" : set
        if want != level {
            do {
                try engine.setModelLevel(level: want)
                level = want
            } catch {
                Shared.log.error("model level: \(String(describing: error), privacy: .public)")
            }
        }
    }

    private func open() {
        guard let id = packId(), let pack = Shared.pack else {
            problem = Typing.noPack
            refused = .noPack
            return
        }
        let t0 = Date()
        // just after the app asked for the store: memory alone, not taking it before the app does
        let cooling = storeCooling
        do {
            // the wait is for the app: writes of ours that outlasted the close's 2 s would outlast it too
            let wait = lingering == nil && !retryStore ? Shared.keyboardLockWaitMs : 0
            guard let opened = try opener.open(data: pack.path, userDir: cooling ? nil : Shared.learningDir()?.path,
                                               offsetMs: Shared.offsetMs, lockWaitMs: wait)
            else { return }
            engine = opened
            keeps = opened.keeps()
            if opened.holdsStore() {
                // a busy store opens on memory alone: still to be had again
                retryStore = false
                held = Held(store: opened) { [weak self] in
                    self?.close()
                    self?.dropped?()
                }
            }
            problem = nil
            refused = nil
            opens += 1
            level = nil
            if nine { _ = try? opened.setNine(nine: true) }
            Shared.log.notice("engine opened in \(Int(Date().timeIntervalSince(t0) * 1000)) ms, \(id.size) bytes")
        } catch {
            problem = "文字包打不开，请在幽默输入法 App 里重新导入"
            refused = KeyboardGate.refused(packGate(path: pack.path))
            Shared.log.error("open failed: \(String(describing: error), privacy: .public)")
        }
    }

    /// [owner] hid the keyboard: as [close], unless another controller showed it since.
    func endField(owner: AnyObject) {
        guard self.owner == ObjectIdentifier(owner) else { return }
        self.owner = nil
        close()
    }

    /// The engine closed after its writes, the learning store let go; reopened at the next key if still shown.
    func close() {
        guard let old = engine else { return }
        engine = nil
        let held = self.held
        self.held = nil
        if (try? old.close(timeoutMs: 2000)) == true {
            held?.end()
            return
        }
        Shared.log.error("the engine's writes outlasted the wait: the store kept until they end")
        lingering = old
        // still kept from suspension meanwhile (told it is to be suspended, the store is let go 2.5 s later)
        DispatchQueue.global(qos: .utility).async {
            _ = old.letGo(timeoutMs: 20000)
            held?.end()
            DispatchQueue.main.async {
                if self.lingering === old { self.lingering = nil }
            }
        }
    }

    /// The app opens the store (its word page): ours goes first, even mid-word, as the app is what is in use.
    private func storeWanted() {
        guard held != nil else { return }
        close()
        retryStore = true
        wantedAt = Date()
        composing = false
        dropped?()
    }

    /// Memory runs short (a keyboard over its limit is replaced by the system's): the large model no longer runs.
    func ease() {
        guard !eased else { return }
        eased = true
        Shared.log.error("memory warning at \(self.footprintLine(), privacy: .public): HIGH runs as MEDIUM")
        if engine != nil { prepare() }
    }

    /// nil: no engine, the key types itself.
    /// Each punctuation key's mark as a key typed through the engine commits it: none before it first opened, where
    /// keys type themselves. The table does not change, so a close in between keeps it.
    func punctuation() -> [String: String] {
        if marks == nil, let engine { marks = engine.punctuationKeys() }
        return marks ?? [:]
    }

    func key(_ name: String, learning: Bool) -> Shown? {
        call { try $0.key(key: name, learning: learning) }
    }

    func pick(_ index: Int, learning: Bool) -> Shown? {
        call { try $0.pick(index: Int32(index), learning: learning) }
    }

    /// The list's first candidate committed whatever page is shown, the rest of what is typed dropped.
    func commitFirst(learning: Bool) -> Shown? {
        call { try $0.commitFirst(learning: learning) }
    }

    /// Pinyin by the nine keys or by letters: what is typed goes, as on a switch of input method.
    func setNine(_ on: Bool) -> Shown? {
        guard on != nine else { return nil }
        nine = on
        return call(clears: true) { try $0.setNine(nine: on) }
    }

    func reset() -> Shown? {
        call(clears: true) { try $0.reset() }
    }

    func footprintLine() -> String {
        let f = Shared.footprint()
        let mb = { (b: UInt64) in Double(b) / 1_048_576 }
        // jetsam's limit: what is left before it, none where there is no limit (the simulator)
        let left = UInt64(os_proc_available_memory())
        let limit = left == 0 ? "-" : String(format: "%.1f", mb(f.now + left))
        let mapped = (try? engine?.mapped()) ?? []
        return String(format: "footprint %.1f MB, peak %.1f, limit %@, level %@, mapped %@", mb(f.now), mb(f.peak),
                      limit, level ?? "-", mapped.joined(separator: " "))
    }

    /// [clears]: [f] drops what the bar shows anyway (a reopen before it loses nothing).
    private func call(clears: Bool = false, _ f: (Keyboard) throws -> KeyReply) -> Shown? {
        if retryStore && engine != nil && (clears || !composing) && !storeCooling { close() }
        // closed while shown (the host app went to the background and came back)
        if engine == nil && owner != nil { prepare() }
        guard let engine else { return nil }
        do {
            #if DEBUG
            let t0 = DispatchTime.now().uptimeNanoseconds
            #endif
            let shown = Shown(try f(engine))
            composing = !shown.preedit.isEmpty || !shown.candidates.isEmpty
            #if DEBUG
            Shared.log.notice("keytime \((DispatchTime.now().uptimeNanoseconds - t0) / 1000) us")
            if !shown.commit.isEmpty {
                Shared.log.notice("\(self.footprintLine(), privacy: .public)")
            }
            #endif
            return shown
        } catch {
            // as Android's host: the engine's state dropped, the key typed as if there were none
            Shared.log.error("key failed: \(String(describing: error), privacy: .public)")
            _ = try? engine.reset()
            return nil
        }
    }
}

/// The process kept from suspension while it holds the learning store ([end] once let go of). Told it expires,
/// [suspending] closes the engine; writes outlasting that go on without the lock, but an engine still open (the main
/// thread stuck) keeps the store, as its close could write over the app's: killed holding it, it writes nothing more.
final class Held {
    private let released = DispatchSemaphore(value: 0)
    private let lock = NSLock()
    private var done = false

    init(store: Keyboard, suspending: @escaping () -> Void) {
        ProcessInfo.processInfo.performExpiringActivity(withReason: "learning store held") { expired in
            guard expired else {
                self.released.wait()
                return
            }
            Shared.log.notice("to be suspended with the store held: closing")
            DispatchQueue.main.async(execute: suspending)
            // the suspension comes ~5 s after this on a device: a close's writes get 2.5 s, the close itself ~4 s
            let start = DispatchTime.now().uptimeNanoseconds
            while self.released.wait(timeout: .now() + 0.1) == .timedOut {
                let waited = Double(DispatchTime.now().uptimeNanoseconds - start) / 1e9
                if waited >= 2.5 {
                    _ = store.letGo(timeoutMs: 0)
                    if !store.holdsStore() {
                        self.end()
                        return
                    }
                }
                if waited >= 4 {
                    Shared.log.error("to be suspended with the engine still open: the store kept")
                    return
                }
            }
        }
    }

    /// The store let go of: the process may be suspended.
    func end() {
        let first = lock.withLock {
            defer { done = true }
            return !done
        }
        guard first else { return }
        // one for each block that may be waiting: the activity's own, and the one told it expires
        released.signal()
        released.signal()
    }
}
