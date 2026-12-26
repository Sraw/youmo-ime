import Foundation

/// What a keyboard without 允许完全访问 says: what it cannot do, why, and where to turn it on.
enum FullAccess {
    static let place = "设置 → 通用 → 键盘 → 键盘 → 幽默输入法"

    /// Above the keys: [settings], whether the app's settings are read.
    static func learning(settings: Bool) -> String {
        settings ? "没开「允许完全访问」，不学新词：可在系统设置 → 键盘里打开"
            : "没开「允许完全访问」，不学新词，App 里的设置也读不到：可在系统设置 → 键盘里打开"
    }

    static let copying = "要在系统设置里给键盘「允许完全访问」才能复制"
    static let clearing = "没开「允许完全访问」，键盘改不了词库：在 App 里清"
    static let adding = "没开「允许完全访问」，键盘存不了快速输入：在 App 里添加"
    static let deleting = "没开「允许完全访问」，键盘改不了快速输入：在 App 里删"
    static let unlisting = "没开「允许完全访问」，键盘改不了自定义短语和常用词：在 App 里删"
    static let feedback = "没开「允许完全访问」，iOS 不让键盘振动、出按键音"
    static let unkept = "没开「允许完全访问」，改动不保存"
    static let clipboardTitle = "没开「允许完全访问」，用不了剪贴板"
    static let clipboardHint = "没有它，iOS 不让键盘读剪贴板、也不让存记录。在 \(place) 里打开"

    private static let timesKey = "full_access_said"

    /// Whether to say [learning] as a field starts: three times at most, as the first key takes it away; anew once it was
    /// on. Kept in the extension's own defaults, which it may always write.
    static func says(readOnly: Bool, in own: UserDefaults = .standard) -> Bool {
        guard readOnly else {
            if own.object(forKey: timesKey) != nil { own.removeObject(forKey: timesKey) }
            return false
        }
        let times = own.integer(forKey: timesKey)
        guard times < 3 else { return false }
        own.set(times + 1, forKey: timesKey)
        return true
    }

    #if DEBUG
    static func resetForTests() { UserDefaults.standard.removeObject(forKey: timesKey) }
    #endif
}
