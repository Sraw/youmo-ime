import Foundation

/// The user's themes in the App Group (`themes/<id>/`, as a backup restores them) and the settings that name the one
/// shown, as Android's (lib/engine-rs/settings).
enum ThemeStore {
    static let followKey = "follow_system_dark_mode"
    static let lightKey = "light_mode_theme"
    static let darkKey = "dark_mode_theme"
    static let normalKey = "normal_mode_theme"
    static let slotKeys = [lightKey, darkKey, normalKey]

    static var dir: URL? { Shared.container?.appendingPathComponent("themes", isDirectory: true) }

    private(set) static var themes: Themes? = open()

    private static func open() -> Themes? { Shared.container.map { Themes.keyboard(home: $0.path, own: Shared.guardDir) } }

    #if DEBUG
    static func resetForTests() { themes = open() }
    #endif

    static func slots(_ s: UserDefaults?) -> ThemeSlots {
        ThemeSlots(follow: s?.object(forKey: followKey) as? Bool, light: s?.string(forKey: lightKey),
                   dark: s?.string(forKey: darkKey), normal: s?.string(forKey: normalKey))
    }

    /// The settings naming the user's theme [id] back to their defaults; whether any did.
    @discardableResult
    static func drop(_ id: String, from s: UserDefaults?) -> Bool {
        let named = slotKeys.filter { s?.string(forKey: $0).flatMap { themeUserId(slot: $0) } == id }
        named.forEach { s?.removeObject(forKey: $0) }
        return !named.isEmpty
    }
}
