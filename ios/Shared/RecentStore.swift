import Foundation

/// The emoji panels' 「最近」 in the App Group, for the app to clear with what was learned. Read anew each time, as the other
/// process may have cleared it.
enum RecentStore {
    enum Panel: String, CaseIterable {
        case emoji = "Emoji"
        case emoticon = "Emoticon"

        // PickerGridView.Density.recentLimit: one screen
        var limit: UInt32 { self == .emoji ? 21 : 12 }
        fileprivate var key: String { "picker_recently_used.\(rawValue)" }
    }

    /// 用我的输入习惯: off, nothing is shown nor kept.
    static func habits(in settings: UserDefaults? = Shared.settings) -> Bool {
        settings?.object(forKey: "learning.use_habits") as? Bool ?? true
    }

    // another at each clearing: what the other process read before it and writes after is told by the one it was read under
    private static let clearings = "picker_recently_used.clearings"

    // one value: never seen half written
    private static func kept(_ panel: Panel, _ settings: UserDefaults?) -> (picks: RecentPicks, under: Int) {
        let k = settings?.dictionary(forKey: panel.key)
        let under = settings?.integer(forKey: clearings) ?? 0
        guard let k, k["clearings"] as? Int == under else { return (RecentPicks(texts: [], times: []), under) }
        return (RecentPicks(texts: k["texts"] as? [String] ?? [], times: k["times"] as? [Int64] ?? []), under)
    }

    private static func put(_ picks: RecentPicks, under: Int, _ panel: Panel, _ settings: UserDefaults?) {
        settings?.set(["texts": picks.texts, "times": picks.times, "clearings": under], forKey: panel.key)
    }

    /// Newest first.
    static func shown(_ panel: Panel, in settings: UserDefaults? = Shared.settings) -> [String] {
        recentShown(kept: kept(panel, settings).picks, limit: panel.limit, habits: habits(in: settings))
    }

    static func use(_ text: String, _ panel: Panel, at: Date = KeyClock.date(), in settings: UserDefaults? = Shared.settings) {
        let ms = Int64(at.timeIntervalSince1970 * 1000)
        let (picks, under) = kept(panel, settings)
        if let next = recentUsed(kept: picks, limit: panel.limit, text: text, at: ms, habits: habits(in: settings)) {
            put(next, under: under, panel, settings)
        }
    }

    /// What was used at [from] (epoch ms) or later forgotten; 0: all.
    static func clear(from: Int64 = 0, in settings: UserDefaults? = Shared.settings) {
        let left = Panel.allCases.map { ($0, recentCleared(kept: kept($0, settings).picks, from: from)) }
        let under = (settings?.integer(forKey: clearings) ?? 0) + 1
        settings?.set(under, forKey: clearings)
        for (panel, picks) in left { put(picks, under: under, panel, settings) }
    }
}
