import Foundation

/// The user's words for a keyboard without 允许完全访问: those added, pinned, blocked and learned and the aux code table,
/// copied from the App Group as the engine opens, since it writes where it reads them. In the extension's own temporary
/// directory, which no backup takes; what was changed in it is kept nowhere.
///
/// Each is its maker's alone: locked (`<name>.lock`) from before the first file to its end, which the system lets go of
/// with the process however it ends. One not locked is one left behind ([sweep]).
final class WordsCopy {
    static let root = FileManager.default.temporaryDirectory.appendingPathComponent("words", isDirectory: true)
    // the learning backups are the app's alone; a restore that did not read is set aside for the app to tell of
    private static let left: Set = ["backups", "learn.restore.unreadable"]

    /// What the engine opens on.
    let dir: URL
    private let name: String
    // -1 once dropped
    private var lock: Int32
    private let turn = NSLock()

    /// nil: it cannot be made; the engine then has none of the words.
    init?() {
        let fm = FileManager.default
        try? fm.createDirectory(at: Self.root, withIntermediateDirectories: true)
        // another's sweep may take a lock just made and not yet held
        var name = "", held: Int32?
        for _ in 0..<3 where held == nil {
            name = UUID().uuidString
            held = Self.hold(name)
        }
        guard let held else { return nil }
        (self.name, lock) = (name, held)
        dir = Self.root.appendingPathComponent("\(name)/engine", isDirectory: true)
        do { try fm.createDirectory(at: dir, withIntermediateDirectories: true) } catch {
            drop()
            return nil
        }
        guard let from = Shared.container?.appendingPathComponent("engine", isDirectory: true) else { return }
        for file in (try? fm.contentsOfDirectory(atPath: from.path)) ?? [] where !Self.left.contains(file) {
            do {
                try fm.copyItem(at: from.appendingPathComponent(file), to: dir.appendingPathComponent(file))
            } catch {
                // a file the app took away meanwhile, or a store not read before the first unlock
                Shared.log.error("\(file, privacy: .public) not copied: \(String(describing: error), privacy: .private)")
                Journal.error("words not copied", error)
            }
        }
    }

    /// 双拼's schemes as the app has them now: the copy was made as the engine opened.
    func schemes() {
        guard let from = Shared.container?.appendingPathComponent("engine/shuangpin", isDirectory: true) else { return }
        let fm = FileManager.default, to = dir.appendingPathComponent("shuangpin", isDirectory: true)
        guard fm.fileExists(atPath: from.path), !fm.contentsEqual(atPath: from.path, andPath: to.path) else { return }
        do {
            try? fm.removeItem(at: to)
            try fm.copyItem(at: from, to: to)
        } catch {
            Shared.log.error("schemes not copied: \(String(describing: error), privacy: .private)")
        }
    }

    deinit { drop() }

    /// Deleted; any thread, and again does nothing.
    func drop() {
        turn.withLock {
            guard lock >= 0 else { return }
            Self.remove(name)
            close(lock)
            lock = -1
        }
    }

    /// Those whose process ended before it could delete them; another process's, still typed on, stay.
    static func sweep() {
        let there = (try? FileManager.default.contentsOfDirectory(atPath: root.path)) ?? []
        for name in Set(there.map { ($0 as NSString).deletingPathExtension }) {
            guard let lock = hold(name) else { continue }
            remove(name)
            close(lock)
        }
    }

    private static func lockFile(_ name: String) -> URL { root.appendingPathComponent(name + ".lock") }

    /// The lock on [name], open; nil where another has it, or took it away as it was opened.
    private static func hold(_ name: String) -> Int32? {
        let fd = open(lockFile(name).path, O_RDWR | O_CREAT | O_CLOEXEC, 0o600)
        guard fd >= 0 else { return nil }
        var s = stat()
        guard flock(fd, LOCK_EX | LOCK_NB) == 0, fstat(fd, &s) == 0, s.st_nlink > 0 else {
            close(fd)
            return nil
        }
        return fd
    }

    private static func remove(_ name: String) {
        // the lock last: without it what is left of the copy would be no one's
        try? FileManager.default.removeItem(at: root.appendingPathComponent(name, isDirectory: true))
        try? FileManager.default.removeItem(at: lockFile(name))
    }
}
