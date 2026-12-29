import Foundation

/// Settings kept under names of this app's own, moved once to the shared schema's keys and values
/// (lib/engine-rs/settings): a backup carries a setting by those.
enum SettingsMigration {
    private static let renamed: [(old: String, key: String, values: [String: String])] = [
        ("modelLevel", "ModelLevel", ["LOW": "Low", "MEDIUM": "Medium", "HIGH": "High"]),
        ("pinyinKeyboard", "pinyin_keyboard", ["Full": "Full", "NineKeys": "NineKeys"]),
    ]

    /// Run by the app and the keyboard each, whichever starts first after an update; a value already under the
    /// schema's key is newer and stays. The old one goes last: ended in between, the next start finishes.
    static func run(_ settings: UserDefaults) {
        for (old, key, values) in renamed {
            guard let was = settings.object(forKey: old) else { continue }
            if settings.object(forKey: key) == nil, let value = (was as? String).flatMap({ values[$0] }) {
                settings.set(value, forKey: key)
            }
            settings.removeObject(forKey: old)
        }
    }

    private static let layouts = ["pinyin_keyboard_layout", "shuangpin_keyboard_layout", "english_keyboard_layout",
                                  "table_keyboard_layout", "number_keyboard_layout", "symbols_panel_layout"]

    /// What 0.8.0 took from the user's layouts in [home] for a key's long press and swipes, made the user's settings once
    /// (file_gestures.rs); a restored backup of 0.8.0's again.
    static func moveLayoutGestures(_ settings: UserDefaults, home: URL, restored: Bool = false) {
        // a restore half done may have put its settings and not its layouts yet
        if !restored, FileManager.default.fileExists(atPath: home.appendingPathComponent(".youmo-restore").path) { return }
        let text = { (key: String) in settings.string(forKey: key) ?? "" }
        guard let now = layoutGestures(home: home.path, used: layouts.map(text), lists: text("key_lists"),
                                       swipes: text("key_swipes")) else { return }
        // the lists last: ended in between, the next start has only them to do, which do not hang on the swipes
        settings.set(now.swipes, forKey: "key_swipes")
        settings.set(now.lists, forKey: "key_lists")
    }
}
