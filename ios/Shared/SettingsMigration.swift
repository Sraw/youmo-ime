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
}
