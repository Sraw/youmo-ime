import Foundation

/// The engine of this keyboard process, made on the main thread when the keyboard shows and closed when it hides or
/// its host app goes to the background (the engine refuses other threads). Closing lets go of the learning store in
/// the App Group, so the app can list and delete learned words while the keyboard is away, and a keyboard suspended
/// by iOS holds no lock there (which iOS kills it for). A new import is seen at the next showing; a pack that failed
/// is not retried until it changes.
final class Typing {
    static let shared = Typing()

    struct Shown {
        var commit = ""
        var deleteBefore = 0
        var preedit = ""
        var candidates: [String] = []
        var predicting = false
        var hasPreviousPage = false
        var hasNextPage = false
        var handedBack = false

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
        }
    }

    private struct PackId: Equatable {
        let inode: UInt64
        let modified: Date
        let size: UInt64
    }

    private var engine: Keyboard?
    /// Tries a pack that failed again only once an import changed it; a busy store gives memory alone.
    private let opener = Opener()
    private var level: String?
    /// The controller showing the keyboard: one hiding after another showed does not close the other's engine.
    private var owner: ObjectIdentifier?
    /// Memory ran short in this process: HIGH runs as MEDIUM for the rest of its life.
    private var eased = false
    /// Why there is no engine, for the bar; nil when typing works.
    private(set) var problem: String? = Typing.noPack
    /// The engine keeps what it learns: false when the learning store did not open (the app had it past the wait,
    /// or it may not be had): memory alone this showing; the next showing tries again.
    private(set) var keeps = false
    /// A closed engine whose writes outlasted the wait, the store still held by this process until they end.
    private var lingering: Keyboard?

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

    /// [owner] shows the keyboard.
    func startField(owner: AnyObject) {
        self.owner = ObjectIdentifier(owner)
        prepare()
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
            return
        }
        let t0 = Date()
        do {
            // the wait is for the app: writes of ours that outlasted the close's 2 s would outlast it too
            guard let opened = try opener.open(data: pack.path, userDir: Shared.learningDir()?.path,
                                               offsetMs: Shared.offsetMs,
                                               lockWaitMs: lingering == nil ? Shared.keyboardLockWaitMs : 0)
            else { return }
            engine = opened
            keeps = opened.keeps()
            problem = nil
            level = nil
            Shared.log.notice("engine opened in \(Int(Date().timeIntervalSince(t0) * 1000)) ms, \(id.size) bytes")
        } catch {
            problem = "文字包打不开，请在幽默输入法 App 里重新导入"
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
        if (try? old.close(timeoutMs: 2000)) == true { return }
        Shared.log.error("the engine's writes outlasted the wait: the store kept until they end")
        lingering = old
        // the process kept awake while the store is held; told it is to be suspended, it lets go at once
        ProcessInfo.processInfo.performExpiringActivity(withReason: "learned words written") { expired in
            _ = old.letGo(timeoutMs: expired ? 0 : 20000)
            DispatchQueue.main.async {
                if self.lingering === old { self.lingering = nil }
            }
        }
    }

    /// Memory runs short (a keyboard over its limit is replaced by the system's): the large model no longer runs.
    func ease() {
        guard !eased else { return }
        eased = true
        Shared.log.error("memory warning at \(self.footprintLine(), privacy: .public): HIGH runs as MEDIUM")
        if engine != nil { prepare() }
    }

    /// nil: no engine, the key types itself.
    func key(_ name: String, learning: Bool) -> Shown? {
        call { try $0.key(key: name, learning: learning) }
    }

    func pick(_ index: Int, learning: Bool) -> Shown? {
        call { try $0.pick(index: Int32(index), learning: learning) }
    }

    func reset() -> Shown? {
        call { try $0.reset() }
    }

    func footprintLine() -> String {
        let mb = Double(Shared.footprintBytes()) / 1_048_576
        let mapped = (try? engine?.mapped()) ?? []
        return String(format: "footprint %.1f MB, level %@, mapped %@", mb, level ?? "-", mapped.joined(separator: " "))
    }

    private func call(_ f: (Keyboard) throws -> KeyReply) -> Shown? {
        // closed while shown (the host app went to the background and came back)
        if engine == nil && owner != nil { prepare() }
        guard let engine else { return nil }
        do {
            let shown = Shown(try f(engine))
            #if DEBUG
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
