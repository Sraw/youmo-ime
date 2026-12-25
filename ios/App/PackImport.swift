import Foundation

/// The text pack into the App Group: checked through into `.part` (written STORED), opened once by the engine (a file that is not a
/// text pack says so now, not at the first key), then renamed over the old one. A keyboard still typing on the old
/// pack keeps reading the file it opened.
enum PackImport {
    // a pack put in place, or a useless one deleted: never the new one taken for the old
    private static let placing = NSLock()
    private static var part: URL? { Shared.importedPack?.appendingPathExtension("part") }

    /// What the pack page says of the installed pack: its version and size, or why the keyboard cannot use it.
    static func status() -> String {
        guard let pack = Shared.pack else { return "App Group 不可用" }
        guard FileManager.default.fileExists(atPath: pack.path) else { return "还没有文字包" }
        let passed = Shared.brokenPack != nil && pack == Shared.bundledPack && imported ? "；导入的打不开，没有用它" : ""
        return describe(Result { try installedPack(path: pack.path) }, bundled: pack == Shared.bundledPack) + passed
    }

    static func describe(_ installed: Result<PackInfo, Error>, bundled: Bool = false) -> String {
        switch installed {
        case .success(let p): return "\(bundled ? "自带" : "已导入") v\(p.version)（\(p.size / 1_000_000) MB）"
        case .failure(let e): return "文字包不能用（\(said(e))），请重新导入"
        }
    }

    /// The engine's reason as it says it, without the error's Swift dress.
    static func said(_ e: Error) -> String {
        if case TypingError.Failed(let m) = e { return m }
        return String(describing: e)
    }

    /// The same file however it is spelled: symlinks resolved, and /private/var as /var (iOS hands out both).
    static func canonical(_ url: URL) -> String {
        let p = url.resolvingSymlinksInPath().standardizedFileURL.path
        return p.hasPrefix("/private/") ? String(p.dropFirst("/private".count)) : p
    }

    /// A file the system copied into the app's container for 用其他应用打开 or the share sheet (Documents/Inbox, or
    /// tmp/<bundle id>-Inbox for a scene's app): removed once read, else a second 300 MB copy is kept for nothing. Only
    /// such a copy comes to onOpenURL inside [home]: the app lends the system none of its own files (no file sharing,
    /// no opening in place; PackImportTests holds Info.plist to that). Not told by its scope: the copy has one too.
    static func isSystemCopy(_ url: URL, home: URL) -> Bool {
        let h = canonical(home)
        return canonical(url).hasPrefix(h.hasSuffix("/") ? h : h + "/")
    }

    /// The system's copies an import cut short left behind (the app killed meanwhile): both inboxes emptied. Not at
    /// start: a launch to open a file has its copy there before onOpenURL comes.
    static func sweepInboxes() {
        let fm = FileManager.default
        let list = { (d: URL) in (try? fm.contentsOfDirectory(at: d, includingPropertiesForKeys: nil)) ?? [] }
        let inboxes = fm.urls(for: .documentDirectory, in: .userDomainMask).map { $0.appendingPathComponent("Inbox") }
            + list(fm.temporaryDirectory).filter { $0.lastPathComponent.hasSuffix("-Inbox") }
        for f in inboxes.flatMap(list) {
            try? fm.removeItem(at: f)
        }
    }

    /// One was imported, there to be deleted.
    static var imported: Bool { Shared.importedPack.map { FileManager.default.fileExists(atPath: $0.path) } ?? false }

    /// An imported pack the app's own has caught up with, or this app no longer reads, after an update: 300 MB nothing
    /// reads. Only where the app's own [opens].
    static func dropSuperseded(opens: (URL) -> Bool = opens) {
        guard imported, let pack = Shared.importedPack, let bundled = Shared.bundledPack, let own = bundledVersion,
              superseded(pack, by: own), opens(bundled) else { return }
        placing.withLock {
            if superseded(pack, by: own) { try? FileManager.default.removeItem(at: pack) }
        }
    }

    /// As the app starts, off the main thread: what is of no use deleted, and an imported pack that does not open passed
    /// over, as the keyboard did, so that the app says so and reads the app's own.
    static func look() {
        dropSuperseded()
        if let pack = Shared.pack, pack == Shared.importedPack, Shared.bundledPack != nil { _ = gaveWay(pack, Shared.stamp(pack)) }
    }

    /// An engine did not open with [pack], [opened] its stamp just before, on the user's words: whether it was the pack's
    /// doing (not the words', nor want of room) and another takes its place, or one was imported since.
    static func gaveWay(_ pack: URL, _ opened: String?) -> Bool {
        placing.withLock { (Shared.stamp(pack) != opened || !opens(pack)) && Shared.passOver(pack, opened) }
    }

    private static func superseded(_ pack: URL, by own: Int32) -> Bool {
        switch packGate(path: pack.path) {
        case nil: return ((try? installedPack(path: pack.path))?.version).map { $0 <= own } ?? false
        case .needsUpdate, .unsigned: return true
        // a newer app's: for after the next update
        case .needsNewerApp, .damaged: return false
        }
    }

    static func opens(_ pack: URL) -> Bool {
        guard let probe = try? Keyboard(data: pack.path, userDir: nil, offsetMs: Shared.offsetMs, lockWaitMs: 0) else { return false }
        _ = try? probe.close(timeoutMs: 1000)
        return true
    }

    private static func refuseSuperseded(_ pack: URL) throws {
        guard let own = bundledVersion, let version = (try? installedPack(path: pack.path))?.version, version <= own else { return }
        throw TypingError.Failed(message: "App 自带的文字包（v\(own)）不比它旧，不用导入")
    }

    private static var bundledVersion: Int32? { Shared.bundledPack.flatMap { try? installedPack(path: $0.path) }?.version }

    /// Takes the imported pack away; a keyboard that is up is told, lets go of the file it opened and goes on with the
    /// app's own, or shows the gate without one. Says why it failed, nil when it did not.
    static func delete() -> String? {
        guard let pack = Shared.importedPack else { return "App Group 不可用" }
        if unlink(pack.path) != 0 && errno != ENOENT {
            return "删除失败：\(String(cString: strerror(errno)))"
        }
        Shared.packChanged()
        return nil
    }

    static func dropPartial() {
        if let part { try? FileManager.default.removeItem(at: part) }
    }

    /// Runs off the main thread; the probe's engine is made and closed on this one thread, as the engine wants.
    /// [opened]: the URL came to onOpenURL. Says why it failed, nil when it did not.
    static func run(from source: URL, opened: Bool = false) -> String? {
        let scoped = source.startAccessingSecurityScopedResource()
        let fm = FileManager.default
        let copy = opened && isSystemCopy(source, home: URL(fileURLWithPath: NSHomeDirectory()))
        if opened {
            // where a device puts the system's copy, to see that it is removed
            Shared.log.notice("opened \(source.path, privacy: .public), scoped \(scoped), the system's copy \(copy)")
        }
        defer {
            if scoped { source.stopAccessingSecurityScopedResource() }
            if copy { try? fm.removeItem(at: source) }
        }
        guard let pack = Shared.importedPack, let part else { return "App Group 不可用" }
        do {
            try? fm.removeItem(at: part)
            // refused before a byte is written: not a text pack, no room, or older than the one installed (its
            // signature read again by this build's keys)
            let free = (try? pack.deletingLastPathComponent()
                .resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey]))?
                .volumeAvailableCapacityForImportantUsage ?? Int64.max
            let installed = fm.fileExists(atPath: pack.path) ? (try? installedPack(path: pack.path))?.version : nil
            // read through as Android's import checks it (signature, every file's hash) and written as the build
            // makes packs (STORED, mapped in place), whatever zip it came as; coordinated: a provider's file
            // (iCloud and others) is downloaded whole before it is read
            var coordination: NSError?
            var copied: Error?
            NSFileCoordinator().coordinate(readingItemAt: source, options: [], error: &coordination) { url in
                do {
                    // before 300 MB are copied, where its head reads without
                    try refuseSuperseded(url)
                    _ = try checkPack(path: url.path, out: part.path, free: UInt64(max(free, 0)), installed: installed)
                } catch { copied = error }
            }
            if let e = coordination ?? copied { throw e }
            try refuseSuperseded(part)
            let probe = try Keyboard(data: part.path, userDir: nil, offsetMs: Shared.offsetMs, lockWaitMs: 0)
            _ = try? probe.close(timeoutMs: 1000)
            // rename(2), not FileManager's replace: a keyboard holding the old pack open keeps its inode
            if placing.withLock({ rename(part.path, pack.path) }) != 0 { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
            Shared.packChanged()
            return nil
        } catch {
            try? fm.removeItem(at: part)
            Shared.log.error("import failed: \(String(describing: error), privacy: .private)")
            Journal.error("pack not imported", error)
            return "导入失败：\(said(error))"
        }
    }
}
