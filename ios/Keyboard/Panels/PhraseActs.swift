import Foundation

/// 快速输入's own entries changed from the keyboard: each change under the lock the app's page takes too, to the files as
/// they are then (youmo-kept's Phrases). No editor opens here: words are changed in the app.
enum PhraseActs {
    typealias Say = (_ text: String, _ undo: (() -> Void)?) -> Void

    static let edit = "在幽默输入法 App 的「快速输入」里编辑"
    static let nothing = "没有可存的：先选中或复制要存的字，再点「＋添加」"
    static let cut = "选中的字太多，键盘读不全，没存：在幽默输入法 App 的「快速输入」里添加"
    private static let words = ["commit": "上屏", "copy": "复制", "edit": "编辑", "delete": "删除"]
    static let refused = ["already": "快速输入里已经有这一条", "blank": "内容不能为空", "long": "超过 5000 字，存不成快速输入",
                                  "sensitive": "敏感内容不存成快速输入"]

    /// Below the engine's ids: -1 the first.
    static func lines(_ m: PhraseMenu) -> [HeldLine] {
        m.acts.enumerated().map {
            HeldLine(id: Int32(-1 - $0.offset), label: words[$0.element] ?? $0.element, enabled: true, listed: false, then: [])
        }
    }

    /// False, and said, where the files do not read or are not written.
    static func change(_ say: Say, _ f: (QuickPhrases) throws -> Void) -> Bool {
        do {
            guard let host = ClipStore.host else { throw CocoaError(.fileReadNoPermission) }
            try ClipStore.change { try f(QuickPhrases(host: host)) }
            return true
        } catch {
            Shared.log.error("quick phrases: \(String(describing: error), privacy: .private)")
            say("快速输入现在读不出或存不下，过一会儿再试", nil)
            return false
        }
    }

    /// [shows]: the start of it said too, where the user did not see what is saved.
    static func save(_ text: String, sensitive: Bool, folder: String = "", shows: Bool = false, _ host: ClipboardPanel.Host) {
        let say = host.say
        var saved: SavedPhrase?
        guard change(say, {
            saved = try $0.saveText(text: text, sensitive: sensitive, note: ClipWords.phraseNote, folder: folder, now: ClipStore.now)
        }), let saved else { return }
        guard let phrase = saved.phrase else { return say(refused[saved.said] ?? "", nil) }
        host.phrases()
        let line = text.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        say("已存为快速输入" + (shows ? "：\(line.prefix(12))\(line.count > 12 ? "…" : "")" : "")) {
            if change(say, { _ = try $0.remove(phrase: phrase) }) { host.phrases() }
        }
    }
}
