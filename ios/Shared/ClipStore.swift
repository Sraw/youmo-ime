import os
import UIKit

/// The clipboard's settings under the shared table's keys, as on Android.
struct ClipSettings: Equatable {
    static let onKey = "clipboard_enable", limitKey = "clipboard_limit", usedFirstKey = "clipboard_move_used_first"
    static let returnsKey = "clipboard_return_after_paste", pageKey = "clipboard_page"
    static let offersKey = "clipboard_suggestion", masksKey = "clipboard_mask_sensitive", cleansKey = "clipboard_clear_urls"
    /// 无上限.
    static let unlimited = Int(Int32.max)

    var on = true
    var limit = 10
    var usedFirst = true
    var returns = true
    var favorites = false
    /// 显示剪贴板提示, with the history on.
    var offers = true
    /// 隐藏敏感信息.
    var masks = true
    /// 去除链接中的跟踪参数.
    var cleans = true

    init(_ settings: UserDefaults? = Shared.settings) {
        func flag(_ key: String) -> Bool { settings?.object(forKey: key) as? Bool ?? true }
        on = flag(Self.onKey)
        limit = min(max(settings?.object(forKey: Self.limitKey) as? Int ?? 10, 0), Self.unlimited)
        usedFirst = flag(Self.usedFirstKey)
        returns = flag(Self.returnsKey)
        offers = on && flag(Self.offersKey)
        masks = flag(Self.masksKey)
        cleans = flag(Self.cleansKey)
        favorites = settings?.string(forKey: Self.pageKey) == "Favorites"
    }

    /// 最近 keeps what is copied.
    var keeps: Bool { on && limit > 0 }

    /// 记录剪贴板历史. As Android's, what is copied from then on: not what was while it was off.
    static func turn(on: Bool) {
        Shared.settings?.set(on, forKey: onKey)
        if on { PasteMarks.seen = UIPasteboard.general.changeCount }
    }
}

/// The pasteboard's changes the keyboard read, or was reading. They are counted anew once the phone restarts.
enum PasteMarks {
    static var seen: Int? {
        get { get("clipboard.seen") }
        set { set("clipboard.seen", newValue) }
    }

    static var trying: Int? {
        get { get("clipboard.trying") }
        set { set("clipboard.trying", newValue) }
    }

    /// The change the bar offered last and when it first did, by the clock (ms); 0 once used or put away.
    static var offered: (count: Int, at: Int64)? {
        get {
            guard let mark = Shared.settings?.array(forKey: "clipboard.offered"), mark.count == 3, let count = mark[0] as? Int,
                  let at = mark[2] as? NSNumber, mark[1] as? String == session else { return nil }
            return (count, at.int64Value)
        }
        set { Shared.settings?.set(newValue.map { [$0.count, session, NSNumber(value: $0.at)] as [Any] }, forKey: "clipboard.offered") }
    }

    // this boot of the phone: no clock in it, which the user may set and kern.boottime follows
    static var session: String {
        var size = 0
        if sysctlbyname("kern.bootsessionuuid", nil, &size, nil, 0) == 0, size > 1 {
            var at = [CChar](repeating: 0, count: size)
            if sysctlbyname("kern.bootsessionuuid", &at, &size, nil, 0) == 0 { return String(cString: at) }
        }
        // not given: when the phone started, by the clock
        var at = timeval(), size2 = MemoryLayout<timeval>.size
        return sysctlbyname("kern.boottime", &at, &size2, nil, 0) == 0 ? "boot \(at.tv_sec)" : ""
    }

    private static func get(_ key: String) -> Int? {
        guard let mark = Shared.settings?.array(forKey: key), mark.count == 2, let count = mark[0] as? Int,
              let at = mark[1] as? String, at == session, !at.isEmpty else { return nil }
        return count
    }

    private static func set(_ key: String, _ count: Int?) {
        Shared.settings?.set(count.map { [$0, session] as [Any] }, forKey: key)
    }
}

/// The clipboard's and the quick phrases' files in the App Group, which the app and the keyboard both write
/// (lib/engine-rs/kept): each change is made under a lock to the file as it is then, and replaces it whole.
enum ClipStore {
    private static var dir: URL? { Shared.container?.appendingPathComponent("clipboard") }

    static var clips: Clips? {
        guard let clips = kept() else { return nil }
        _ = takeIn(clips)
        return clips
    }

    /// [clips], with why a restore's favourites wait still, or once that they did not read: of one wait for the lock.
    static func opened() -> (clips: Clips, waits: String?, lost: String?)? {
        kept().map {
            let waits = takeIn($0)
            return ($0, waits, waits == nil ? lost($0) : nil)
        }
    }

    private static func kept() -> Clips? {
        guard let dir else { return nil }
        keepHere(dir)
        return Clips(dir: dir.path)
    }

    /// Why a restore's favourites wait still, the clips being shown without them; nil for none waiting.
    private static func takeIn(_ clips: Clips) -> String? {
        guard clips.restored() else { return nil }
        do { try change { try clips.takeIn() } } catch {
            Shared.log.error("clipboard, restored: \(String(describing: error), privacy: .public)")
            return "上次恢复的收藏还没放进来：" + words(error).said
        }
        return nil
    }

    /// Why they wait, or once that they did not read; nil for nothing to say.
    static func restored(_ clips: Clips) -> String? { takeIn(clips) ?? lost(clips) }

    private static func lost(_ clips: Clips) -> String? {
        clips.lost() ? "上次恢复的收藏读不出，没有放进来，可以把那份备份再恢复一次" : nil
    }

    /// Which of youmo-kept's troubles [e] is; the system's no to being kept from suspension with the lock is its being busy.
    static func trouble(_ e: Error) -> Trouble? {
        if case TypingError.Kept(let trouble) = e { return trouble }
        return (e as? CocoaError)?.code == .fileLocking ? .busy : nil
    }

    /// Why the clipboard did not do as asked, for a notice; the panel's with nothing else to show. A clear is named only of
    /// one that does not read: of any other the user would lose what is whole.
    static func words(_ e: Error) -> (said: String, title: String, hint: String, id: String) {
        switch trouble(e) {
        case .busy: return ("剪贴板正忙，过一会儿再试", "剪贴板正忙", "过一会儿再打开", "clip-busy")
        case .full: return ("存储空间不够，剪贴板存不下：腾出一些空间再试", "存储空间不够", "腾出一些空间再打开", "clip-full")
        case .unread:
            return ("剪贴板现在读不出，过一会儿再试", "剪贴板读不出", "过一会儿再打开；一直这样的话，在 App 的「剪贴板」里全部清空", "clip-unread")
        case nil: return ("剪贴板现在用不了，过一会儿再试", "剪贴板现在用不了", "过一会儿再打开，还不行就重启手机", "clip-failed")
        }
    }

    /// Out of iCloud's and a computer's backups, as Android's clipboard is: a password copied would go along, and stay there
    /// once cleared here; the log (Journal) too. Said of the directory, made if missing: one put in its place (a restore) is to be told again.
    static func keepHere(_ dir: URL) {
        do {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            if try dir.resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup == true { return }
            var dir = dir, out = URLResourceValues()
            out.isExcludedFromBackup = true
            try dir.setResourceValues(out)
        } catch {
            Shared.log.error("\(dir.lastPathComponent, privacy: .public) in backups: \(String(describing: error), privacy: .public)")
        }
    }

    /// Android's data directory of the host's modules: `data/quickphrase.d` is in it.
    static var host: String? { Shared.container?.appendingPathComponent("host").path }

    static var now: Int64 { Int64(KeyClock.date().timeIntervalSince1970 * 1000) }

    /// [f] with the process kept from suspension: it takes a lock in the App Group, which iOS kills a suspended process for.
    /// Not done, and thrown, where the system does not grant that.
    static func change<T>(by activity: Activity = expiring, _ f: () throws -> T) throws -> T {
        let told = DispatchSemaphore(value: 0), done = DispatchSemaphore(value: 0)
        let granted = Granted()
        activity { expired in
            if !expired { granted.grant() }
            told.signal()
            if !expired { done.wait() }
        }
        defer { done.signal() }
        guard told.wait(timeout: .now() + .milliseconds(300)) == .success, granted.isGranted else {
            throw CocoaError(.fileLocking)
        }
        let out = try f()
        // a lock waited for may have made the directory anew
        if let dir { keepHere(dir) }
        return out
    }

    /// OSAllocatedUnfairLock's Bool, which iOS 15 does not have.
    private final class Granted: @unchecked Sendable {
        private let lock = NSLock()
        private var granted = false

        func grant() { lock.lock(); granted = true; lock.unlock() }

        var isGranted: Bool { lock.lock(); defer { lock.unlock() }; return granted }
    }

    /// Its block is called once the process is kept from suspension, or with true where it is not or no longer.
    typealias Activity = (@escaping (Bool) -> Void) -> Void

    static let expiring: Activity = {
        ProcessInfo.processInfo.performExpiringActivity(withReason: "a shared file written", using: $0)
    }

    /// For what the main thread need not wait for, in order.
    static let later = DispatchQueue(label: "youmo.kept", qos: .utility)
}
