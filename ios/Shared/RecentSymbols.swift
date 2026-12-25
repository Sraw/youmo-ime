import Foundation

/// The symbol panel's 「最近」 in the App Group, for the app to clear with what was learned: the last used last, each with
/// its time (epoch ms). Read anew each time, as the other process may have cleared it.
enum RecentSymbols {
    static let limit = 12
    private static let key = "picker_recently_used.symbol"
    // another at each clearing, kept with the list (RecentStore's way): a list written by a process that read it before
    // the app cleared it is under an older one, and is none
    private static let clearings = "picker_recently_used.symbol.clearings"

    // one value: never seen half written
    private static func kept(_ settings: UserDefaults?) -> (picks: [(text: String, at: Int64)], under: Int) {
        let under = settings?.integer(forKey: clearings) ?? 0
        let value = settings?.object(forKey: key)
        var (texts, times) = ([String](), [Int64]())
        if let d = value as? [String: Any], d["clearings"] as? Int == under {
            (texts, times) = (d["texts"] as? [String] ?? [], d["times"] as? [Int64] ?? [])
        } else if under == 0, let old = value as? [String] {
            // as kept before the count, never cleared since
            texts = old
        }
        // an older build's have none: as of long ago
        if times.count != texts.count { times = texts.map { _ in 0 } }
        return (Array(zip(texts, times).suffix(limit)), under)
    }

    private static func put(_ picks: [(text: String, at: Int64)], under: Int, _ settings: UserDefaults?) {
        settings?.set(["texts": picks.map(\.text), "times": picks.map(\.at), "clearings": under], forKey: key)
    }

    /// None while [habits] (用我的输入习惯) is off.
    static func list(in settings: UserDefaults?, habits: Bool) -> [String] {
        habits ? kept(settings).picks.map(\.text) : []
    }

    static func use(_ symbol: String, at: Date = KeyClock.date(), in settings: UserDefaults?, habits: Bool) {
        guard habits else { return }
        let (picks, under) = kept(settings)
        let next = picks.filter { $0.text != symbol } + [(symbol, Int64(at.timeIntervalSince1970 * 1000))]
        put(next.suffix(limit), under: under, settings)
    }

    /// What was used at [from] (epoch ms) or later forgotten; 0: all.
    static func clear(from: Int64 = 0, in settings: UserDefaults?) {
        let (picks, under) = kept(settings)
        settings?.set(under + 1, forKey: clearings)
        put(picks.filter { $0.at < from }, under: under + 1, settings)
    }
}
