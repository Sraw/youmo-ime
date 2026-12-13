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

    #if DEBUG
    /// The harness's per test, in place of the App Group's container, settings and the keyboard's bundle.
    static var testContainer: URL?
    static var testSettings: UserDefaults?
    static var testResources: Bundle?
    #endif

    static var container: URL? {
        #if DEBUG
        if let testContainer { return testContainer }
        #endif
        return FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
    }

    /// Where the keyboard's own files are (the engine's, ClearURLs' rules): the extension's bundle.
    static var resources: Bundle {
        #if DEBUG
        if let testResources { return testResources }
        #endif
        return Bundle.main
    }

    static var pack: URL? { container?.appendingPathComponent("text.youmopack") }
    /// 并入基础词库's dictionaries and their compiled file, as Android's `pinyinDicDir`: under the host data, which backups
    /// take and put back (as HarmonyOS keeps them).
    static let dictionariesPath = "host/pinyin/dictionaries"
    static var dictionariesDir: URL? { container?.appendingPathComponent(dictionariesPath, isDirectory: true) }

    /// The settings, each under the shared schema's key with its value (lib/engine-rs/settings), as on Android.
    static var settings: UserDefaults? {
        #if DEBUG
        if let testSettings { return testSettings }
        #endif
        return groupSettings
    }

    private static let groupSettings: UserDefaults? = {
        let settings = UserDefaults(suiteName: group)
        settings.map(SettingsMigration.run)
        return settings
    }()

    /// `Auto`, `Low`, `Medium` or `High`: which sentence models the keyboard runs.
    static let modelLevelKey = "ModelLevel"

    /// The engine's name of the level set.
    static var modelLevel: String { engineLevel(settings?.string(forKey: modelLevelKey)) }

    static func engineLevel(_ set: String?) -> String {
        switch set {
        case "Low": return "LOW"
        case "Medium": return "MEDIUM"
        // Auto, or none set, too: the user's choice (12-06); ~5 MB more of a keyboard's footprint than MEDIUM, the
        // limit not known (port-ios.md)
        default: return "HIGH"
        }
    }

    static func setModelLevel(engine level: String) {
        settings?.set(level.capitalized, forKey: modelLevelKey)
    }

    /// A Debug build's theme from the App Group's test-themes, picked by the UI tests (`-testTheme picture`).
    static let testThemeKey = "testTheme"

    /// A Debug keyboard ends itself as it begins to draw a user's theme (`-testThemeEnds YES`).
    static let testThemeEndsKey = "testThemeEnds"

    /// As it begins to draw a user's layout (`-testLayoutEnds YES`).
    static let testLayoutEndsKey = "testLayoutEnds"

    /// A Debug keyboard's MB left before its limit once the large model is loaded (`-testMemoryLeftMB 1`).
    static let testMemoryLeftKey = "testMemoryLeftMB"

    /// How long a Debug keyboard's 撤销 stays (`-testUndoSeconds 30`): on a loaded Mac the UI tests' tap outlasts its 3 s.
    static let testUndoSecondsKey = "testUndoSeconds"

    /// `Full` (the 26 keys) or `NineKeys`.
    static let pinyinKeyboardKey = "pinyin_keyboard"

    static var nineKeys: Bool {
        settings?.string(forKey: pinyinKeyboardKey) == "NineKeys"
    }

    /// Shift on at a sentence's start in English, a Bool; on where not set.
    static let englishAutoCapsKey = "english_auto_caps"

    static var englishAutoCaps: Bool { settings?.object(forKey: englishAutoCapsKey) as? Bool ?? true }

    static var inputMethods: [String] { InputMethod.list(settings?.string(forKey: InputMethod.listKey)) }

    /// A Debug keyboard's switch to the system's next keyboard, as a phone with a home button has it (`-testSwitchKey YES`).
    static let testSwitchKey = "testSwitchKey"

    /// Where what the keyboard learns is kept (`learn.log` and the rest, as on Android), with `engine.lock` beside
    /// it: one process at a time opens an engine on it (the Rust typist takes the lock).
    static func learningDir() -> URL? {
        guard let dir = container?.appendingPathComponent("engine", isDirectory: true) else { return nil }
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    private static var storeWanted: String { "\(group).store-wanted" }
    private static var packName: String { "\(group).pack-changed" }

    /// The app is about to open the learning store: told to the keyboard's process, which lets go of it.
    static func wantStore() { post(storeWanted) }

    /// [f] on the main thread whenever the app is about to open the store; for the life of the process.
    static func onStoreWanted(_ f: @escaping () -> Void) {
        NotificationCenter.default.addObserver(forName: forwarded(storeWanted), object: nil, queue: .main) { _ in f() }
    }

    /// The app imported or deleted the text pack: told to a keyboard that is up, which opens the new one or shows
    /// the gate without waiting to be shown again.
    static func packChanged() { post(packName) }

    /// Posted on the main thread, in this process's NotificationCenter, whenever the app imported or deleted the pack.
    static var packChangedNote: Notification.Name { forwarded(packName) }

    private static var themeName: String { "\(group).theme-changed" }

    /// The app changed the theme the keyboard draws, its files or the settings that name it.
    static func themeChanged() { post(themeName) }

    static var themeChangedNote: Notification.Name { forwarded(themeName) }

    private static func post(_ name: String) {
        CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(), CFNotificationName(name as CFString),
                                             nil, nil, true)
    }

    private static var forwarding: Set<String> = []

    /// The Darwin notification [name] as a NotificationCenter one: the Darwin center told once per process (it calls
    /// each registration, so one per keyboard controller would run each observer as many times), each observer
    /// gone with its object.
    private static func forwarded(_ name: String) -> Notification.Name {
        if forwarding.insert(name).inserted {
            // the C callback captures nothing: the name it is given is the name to post
            CFNotificationCenterAddObserver(CFNotificationCenterGetDarwinNotifyCenter(), nil, { _, _, name, _, _ in
                guard let name = name?.rawValue as String? else { return }
                DispatchQueue.main.async { NotificationCenter.default.post(name: Notification.Name(name), object: nil) }
            }, name as CFString, nil, .deliverImmediately)
        }
        return Notification.Name(name)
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
