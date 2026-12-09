import Foundation

/// The symbol panel's 「最近」 in the App Group, for the app to clear with what was learned: the last used last. Read
/// anew each time, as the other process may have cleared it.
enum RecentSymbols {
    static let limit = 12
    private static let key = "picker_recently_used.symbol"

    /// None while [habits] (用我的输入习惯) is off.
    static func list(in settings: UserDefaults?, habits: Bool) -> [String] {
        habits ? Array((settings?.stringArray(forKey: key) ?? []).suffix(limit)) : []
    }

    static func use(_ symbol: String, in settings: UserDefaults?, habits: Bool) {
        guard habits else { return }
        let kept = list(in: settings, habits: true).filter { $0 != symbol } + [symbol]
        settings?.set(Array(kept.suffix(limit)), forKey: key)
    }

    static func clear(in settings: UserDefaults?) {
        settings?.removeObject(forKey: key)
    }
}
