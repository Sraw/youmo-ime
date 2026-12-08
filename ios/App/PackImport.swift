import Foundation

/// The text pack into the App Group: checked through into `.part` (written STORED), opened once by the engine (a file that is not a
/// text pack says so now, not at the first key), then renamed over the old one. A keyboard still typing on the old
/// pack keeps reading the file it opened.
enum PackImport {
    private static var part: URL? { Shared.pack?.appendingPathExtension("part") }

    /// What the pack page says of the installed pack: its version and size, or why the keyboard cannot use it.
    static func status() -> String {
        guard let pack = Shared.pack else { return "App Group 不可用" }
        guard FileManager.default.fileExists(atPath: pack.path) else { return "还没有文字包" }
        return describe(Result { try installedPack(path: pack.path) })
    }

    static func describe(_ installed: Result<PackInfo, Error>) -> String {
        switch installed {
        case .success(let p): return "已导入 v\(p.version)（\(p.size / 1_000_000) MB）"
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

    static var installed: Bool { Shared.pack.map { FileManager.default.fileExists(atPath: $0.path) } ?? false }

    /// Takes the pack away; a keyboard that is up is told, lets go of the file it opened and shows the gate. Says why
    /// it failed, nil when it did not.
    static func delete() -> String? {
        guard let pack = Shared.pack else { return "App Group 不可用" }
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
        guard let pack = Shared.pack, let part else { return "App Group 不可用" }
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
                    _ = try checkPack(path: url.path, out: part.path, free: UInt64(max(free, 0)), installed: installed)
                } catch { copied = error }
            }
            if let e = coordination ?? copied { throw e }
            let probe = try Keyboard(data: part.path, userDir: nil, offsetMs: Shared.offsetMs, lockWaitMs: 0)
            _ = try? probe.close(timeoutMs: 1000)
            // rename(2), not FileManager's replace: a keyboard holding the old pack open keeps its inode
            if rename(part.path, pack.path) != 0 { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
            Shared.packChanged()
            return nil
        } catch {
            try? fm.removeItem(at: part)
            Shared.log.error("import failed: \(String(describing: error), privacy: .private)")
            return "导入失败：\(said(error))"
        }
    }
}
