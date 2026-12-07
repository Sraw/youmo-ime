import Foundation
import os

/// What the app and the keyboard share, all in the App Group's container: the text pack, the settings, and what
/// the keyboard learns (which the app lists and deletes from).
enum Shared {
    // YOUMO_APP_GROUP in project.yml, through Info.plist: a group not signed for would lose the pack and words quietly
    static let group: String = {
        guard let g = Bundle.main.object(forInfoDictionaryKey: "YoumoAppGroup") as? String, !g.isEmpty else {
            preconditionFailure("no YoumoAppGroup in Info.plist")
        }
        return g
    }()
    static let log = Logger(subsystem: "io.github.sraw.youmo", category: "typing")

    static var container: URL? {
        FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
    }

    static var pack: URL? { container?.appendingPathComponent("text.youmopack") }

    static var settings: UserDefaults? { UserDefaults(suiteName: group) }

    /// `LOW`, `MEDIUM` or `HIGH`: which sentence models the keyboard runs.
    static let modelLevelKey = "modelLevel"
    // the user's choice (12-06); ~5 MB more of a keyboard's footprint than MEDIUM, the limit not known (port-ios.md)
    static let defaultModelLevel = "HIGH"

    static var modelLevel: String {
        settings?.string(forKey: modelLevelKey) ?? defaultModelLevel
    }

    /// Where what the keyboard learns is kept (`learn.log` and the rest, as on Android), with `engine.lock` beside
    /// it: one process at a time opens an engine on it (the Rust typist takes the lock).
    static func learningDir() -> URL? {
        guard let dir = container?.appendingPathComponent("engine", isDirectory: true) else { return nil }
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    private static var storeWanted: CFNotificationName { CFNotificationName("\(group).store-wanted" as CFString) }

    /// The app is about to open the learning store: told to the keyboard's process, which lets go of it.
    static func wantStore() {
        CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(), storeWanted, nil, nil, true)
    }

    private static var wanted: (() -> Void)?

    /// [f] on the main thread whenever the app is about to open the store.
    static func onStoreWanted(_ f: @escaping () -> Void) {
        wanted = f
        CFNotificationCenterAddObserver(CFNotificationCenterGetDarwinNotifyCenter(), nil, { _, _, _, _, _ in
            DispatchQueue.main.async { Shared.wanted?() }
        }, storeWanted.rawValue, nil, .deliverImmediately)
    }

    /// How long the keyboard waits for the app to let go of the learning store, on the main thread: the app holds
    /// it for one listing or deletion at a time.
    static let keyboardLockWaitMs: UInt32 = 500
    /// How long the app waits for the keyboard, off the main thread: a keyboard closing its engine as it hides.
    static let appLockWaitMs: UInt32 = 5000

    static var offsetMs: Int32 { Int32(TimeZone.current.secondsFromGMT() * 1000) }

    /// The process's footprint as jetsam counts it (dirty and compressed memory; mapped pack pages it can drop are
    /// not), now and at its peak.
    static func footprint() -> (now: UInt64, peak: UInt64) {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<natural_t>.size)
        let kr = withUnsafeMutablePointer(to: &info) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
            }
        }
        return kr == KERN_SUCCESS ? (info.phys_footprint, UInt64(max(info.ledger_phys_footprint_peak, 0))) : (0, 0)
    }
}
