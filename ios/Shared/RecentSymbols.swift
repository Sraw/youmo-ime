import Foundation

/// The symbol panel's 「最近」 in the App Group, for the app to clear with what was learned: the last used last. Read
/// anew each time, as the other process may have cleared it.
enum RecentSymbols {
    static let limit = 12
    private static let key = "picker_recently_used.symbol"
    // another at each clearing, kept with the list (RecentStore's way): a list written by a process that read it before
    // the app cleared it is under an older one, and is none
    private static let clearings = "picker_recently_used.symbol.clearings"

    // one value: never seen half written
    private static func kept(_ settings: UserDefaults?) -> (texts: [String], under: Int) {
        let under = settings?.integer(forKey: clearings) ?? 0
        let value = settings?.object(forKey: key)
        if let d = value as? [String: Any], d["clearings"] as? Int == under { return (d["texts"] as? [String] ?? [], under) }
        // as kept before the count, never cleared since
        if under == 0, let old = value as? [String] { return (old, under) }
        return ([], under)
    }

    /// None while [habits] (用我的输入习惯) is off.
    static func list(in settings: UserDefaults?, habits: Bool) -> [String] {
        habits ? Array(kept(settings).texts.suffix(limit)) : []
    }

    static func use(_ symbol: String, in settings: UserDefaults?, habits: Bool) {
        guard habits else { return }
        let (texts, under) = kept(settings)
        let next = texts.suffix(limit).filter { $0 != symbol } + [symbol]
        settings?.set(["texts": Array(next.suffix(limit)), "clearings": under], forKey: key)
    }

    static func clear(in settings: UserDefaults?) {
        settings?.set((settings?.integer(forKey: clearings) ?? 0) + 1, forKey: clearings)
        settings?.removeObject(forKey: key)
    }
}
