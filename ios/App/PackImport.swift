import Foundation

/// The text pack into the App Group: checked through into `.part` (written STORED), opened once by the engine (a file that is not a
/// text pack says so now, not at the first key), then renamed over the old one. A keyboard still typing on the old
/// pack keeps reading the file it opened.
enum PackImport {
    private static var part: URL? { Shared.pack?.appendingPathExtension("part") }

    static func status() -> String {
        guard let pack = Shared.pack else { return "App Group 不可用" }
        guard let size = (try? FileManager.default.attributesOfItem(atPath: pack.path))?[.size] as? UInt64 else {
            return "还没有文字包"
        }
        return "已导入（\(size / 1_000_000) MB）"
    }

    static func dropPartial() {
        if let part { try? FileManager.default.removeItem(at: part) }
    }

    /// Runs off the main thread; the probe's engine is made and closed on this one thread, as the engine wants.
    static func run(from source: URL) -> String {
        guard let pack = Shared.pack, let part else { return "App Group 不可用" }
        let scoped = source.startAccessingSecurityScopedResource()
        defer { if scoped { source.stopAccessingSecurityScopedResource() } }
        let fm = FileManager.default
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
            return status()
        } catch {
            try? fm.removeItem(at: part)
            Shared.log.error("import failed: \(String(describing: error), privacy: .private)")
            return "导入失败：\(error)"
        }
    }
}
