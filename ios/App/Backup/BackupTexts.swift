import Foundation

/// What a backup and a restore say, as Android's RestoreTexts: the app does not start again here, the keyboard reads
/// everything anew as it next opens.
enum BackupTexts {
    static let exportSummary = "设置、学到和添加的词、自定义短语、快速输入、主题、布局和剪贴板收藏（不含标了敏感的），存成一个文件。其他手机上的幽默输入法也能从它恢复它有的那些。剪贴板最近记录不带。里面有你学到的词，别随便发给别人"
    private static let nextOpen = "键盘下次打开时生效。"
    private static let busy = "上次恢复还没做完。点「接着做上次恢复」再试一次。"

    static func name(_ kind: BackupKind?) -> String {
        switch kind {
        case .settings: return "设置"
        case .inputMethods: return "输入法列表"
        case .learning: return "学到的词"
        case .englishBlocked: return "屏蔽的英文词"
        case .customPhrase: return "自定义短语"
        case .commonWords: return "常用词"
        case .rareChars: return "生僻字屏蔽"
        case .voiceWriting: return "语音写法"
        case .auxCode: return "辅助码码表"
        case .shuangpin: return "双拼方案"
        case .quickPhrase: return "快速输入"
        case .quickPhraseState: return "快速输入的开关"
        case .dictionary: return "词库"
        case .fcitxConfig: return "标点等配置"
        case .theme: return "主题"
        case .layout: return "布局"
        case .favorites: return "剪贴板收藏"
        case .android: return "iPhone 上用不到的"
        case nil: return "别的内容"
        }
    }

    static func time(_ ms: Int64) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd HH:mm"
        return f.string(from: Date(timeIntervalSince1970: Double(ms) / 1000))
    }

    /// As Android names it: the time in UTC, with no `:`.
    static func fileName(_ now: Date) -> String {
        "youmo_\(ISO8601DateFormatter().string(from: now).replacingOccurrences(of: ":", with: "-")).youmobackup"
    }

    static func confirm(_ p: BackupPreview) -> String {
        let from = ["ios": "iPhone", "windows": "电脑", "macos": "Mac", "linux": "Linux 电脑"][p.platform] ?? "其他手机"
        let lists: [(BackupHow, String)] = [(.replace, "会换成备份里的："), (.clear, "备份里没有、iPhone 上的会清空："), (.merge, "与 iPhone 上现有的合并：")]
        let items = lists.map { how, title -> String in
            // the settings it has are written over the phone's, the others of which stay
            var names: [String] = []
            // 语音写法 is only kept for another phone's backup: there is no voice here to name it for
            for r in p.restore where (r.kind == .settings ? .replace : r.how) == how && r.kind != .voiceWriting && !names.contains(name(r.kind)) {
                names.append(name(r.kind))
            }
            return names.isEmpty ? "" : title + names.joined(separator: "、") + "。"
        }.joined()
        let skipped = p.skip.reduce(0) { $0 + $1.count }
        let skips = skipped > 0 ? "有 \(skipped) 项这台 iPhone 用不上，会跳过（点「详情」看是哪些）。" : ""
        return "这是\(from)上的幽默输入法 \(p.version) 在 \(time(p.created)) 做的备份。\(items)\(skips)"
            + "恢复前的样子留 7 天，可以用「撤销上次恢复」换回去。\(nextOpen)继续吗？"
    }

    static func skipped(_ skips: [BackupSkip]) -> String {
        skips.map { s -> String in
            let kind = name(s.kind), line: String
            switch s.reason {
            case .notOnThisPlatform, .noLearningAccess: line = "\(kind)：这个平台没有"
            case .settingHidden: line = "\(s.count) 项设置：这个平台没有这一项"
            case .unknownSetting: line = "\(s.count) 项设置：要更新的版本才认识"
            case .badValue: line = "\(s.count) 项设置：取值这一版不认"
            case .themeMissing: line = "\(s.count) 项主题设置：那个主题没恢复成，留 iPhone 上的"
            case .newerItem: line = "\(kind)：要更新的版本才能恢复"
            case .badItem: line = "\(kind)：读不出来、不完整或键盘放不下，没有恢复"
            case .tooMany: line = "\(kind)：iPhone 上已有 100 个，没有恢复"
            }
            // a setting's key is no name for the user
            let names = s.kind == .settings ? settingTitles(keys: s.examples, english: false) : s.examples
            return names.isEmpty ? line : "\(line) (\(names.joined(separator: ", "))\(s.count > names.count ? "…" : ""))"
        }.joined(separator: "\n")
    }

    /// What a restore of the backup just made will lack, a line each; empty for nothing.
    static func lacks(_ e: Restores.Exported) -> String {
        lacks(e.summary.lacks, learning: e.learning, favorites: e.favorites)
    }

    /// The settings a backup may find too long, as their page names them.
    private static let lists = ["key_swipes": "按键字符和快捷键", "key_lists": "长按字符", "scroll_lists": "滑动列"]

    static func lacks(_ lacks: [BackupLacks], learning: Bool, favorites: Bool) -> String {
        // the theme a setting names is told of as the theme
        let lines = lacks.filter { $0.kind != .settings || $0.why == .badValue }.map { l -> String in
            if l.kind == .settings { return "设置 (\(lists[l.what] ?? l.what))：取值太长或认不出，没有带上" }
            let what = "\(name(l.kind)) (\(l.what.split(separator: "/").last ?? ""))"
            // not in the file at all
            if l.kind == .learning { return "\(what)：太大，没有备份" }
            return l.why == .tooBig ? "\(what)：这一项太大，恢复时会跳过" : "\(what)：名字不能用，或和另一个只差大小写，没有带上"
        }
        return ((learning ? [] : ["学到的词没有带上：还没有文字包，或它现在打不开"])
            + (favorites ? [] : ["剪贴板收藏没有带上：现在读不了，重启手机后再备份一次"]) + lines).joined(separator: "\n")
    }

    private static func own(_ e: RestoreFailure) -> String {
        switch e {
        case .keyboardBusy: return "键盘还在用学到的词，没等到它放手：什么都没有动。收起键盘，稍后再试"
        case .wordsUnread: return "学到的词现在读不出来：什么都没有动。腾出一些空间，再试一次"
        case .learningBackup: return "这是学到的词的备份，不是「备份全部」的：到「词库与短语 → 导入和导出词库」里选它。什么都没有恢复"
        case .noPack: return "学到的词要用文字包才能换回去：先导入文字包，再撤销。什么都没有动"
        case .clipboardBusy: return "剪贴板或快速输入正忙，没等到：什么都没有动。过一会儿再试"
        case .clipboardFull: return "存储空间不够，剪贴板存不下：什么都没有动。腾出一些空间再试"
        case .clipboardFailed: return "剪贴板现在用不了：什么都没有动。稍后再试，还不行就重启手机"
        case .clipboardUnread:
            return "上次恢复的剪贴板收藏还没放进剪贴板，剪贴板现在读不出：什么都没有恢复。稍后再试；一直这样的话，在「剪贴板」里全部清空（收藏也会删掉），再恢复"
        }
    }

    static func failed(_ e: Error) -> String {
        if let e = e as? RestoreFailure { return own(e) }
        switch e as? BackupFailure {
        case .NotABackup:
            return "这个文件不是幽默输入法的备份。其他手机上 0.7.1 及以前的 .zip 备份这里读不了：先在那台手机上更新、再点一次「备份全部」，用新的 .youmobackup"
        case .NewerFormat: return "这个备份来自更新的版本，请先升级应用"
        case .Corrupt, .BadPath: return "备份不完整：什么都没有恢复"
        case .TooBig: return "文件超过 2 GB，不是本应用的备份"
        case .TooManyEntries: return "备份里的条目太多，不是本应用的备份"
        case .NoRoom: return "备份放不下：iPhone 剩余空间不够"
        case .Busy: return busy
        case .ReadAgain: return "备份要重新读一遍，请再选一次。什么都没有恢复"
        case .NothingToUndo: return "没有可以撤销的恢复"
        case .CrossVolume(let item): return "「\(item)」所在的存储没法和应用数据一起安全地换，什么都没有恢复。请把这句话反馈给我们"
        case .Unwritable(let item): return "iPhone 上的「\(item)」现在写不进去：什么都没有恢复。备份没有问题，重启手机后再试"
        case .Io, .Unavailable, .Invalid, nil: return "没读成，再试一次。什么都没有恢复"
        }
    }

    static func notExported(_ e: Error) -> String {
        if let e = e as? RestoreFailure { return own(e) }
        switch e as? BackupFailure {
        case .Busy: return busy
        case .NoRoom: return "没有备份：iPhone 剩余空间不够"
        case .TooBig, .TooManyEntries: return "没有备份：内容超过 2 GB 或 5 万个文件"
        default: return "没有备份成，再试一次"
        }
    }

    /// Why neither a restore nor an undo can be made now.
    static func waiting(_ p: BackupPending) -> String {
        if p.reason == RestoreTurn.busy {
            return (p.abandoning ? "正在退回恢复前，" : "上次恢复") + "还没做完：键盘还在用学到的词。收起键盘，稍后点「接着做上次恢复」。"
        }
        let room = p.reason == "NoRoom"
        if p.abandoning {
            return room ? "正在退回恢复前，还没做完：存储空间不够。腾出一些空间后，点「接着做上次恢复」。" : "正在退回恢复前，还没做完。点「接着做上次恢复」再试一次。"
        }
        return room ? "上次恢复还没做完：存储空间不够。腾出一些空间后，点「接着做上次恢复」。" : busy
    }

    /// [undone]: Restores.undone's.
    static func restored(tooMany words: UInt64?, undone: (RestoredUndone, from: String)? = nil) -> String {
        "已恢复，键盘下次打开时生效" + (words == 0 ? "" : "\n" + tooMany(words))
            + (undone.map { "\n" + kept($0.0, $0.from) } ?? "")
    }

    /// [words] of a restore's imported ones let go for the keyboard's memory; nil: they could not be.
    static func tooMany(_ words: UInt64?) -> String {
        words.map { "导入的词超过键盘放得下的，有 \($0) 个没有恢复" }
            ?? "导入的词超过键盘放得下的，现在又存不下改动，没能撤掉：腾出空间后到「导入和导出词库」里撤掉几批"
    }

    private static func kept(_ u: RestoredUndone, _ from: String) -> String {
        let names = u.commands.map(command).joined(separator: "、")
        // no other platform by name: the App Store refuses it (2.3.10)
        return "有 \(u.commands.count) 个命令这台手机用不了：\(names)。都留着，\(u.worksOn == from ? "换回原来的手机" : "换到能用它们的手机")照常。"
    }

    /// The bar's buttons Android alone has, by the names of its settings.
    private static let androids = [
        "theme": "主题按钮", "input_method_settings": "输入法设置按钮", "key_settings": "按键设置按钮", "voice_board": "悬浮语音键盘按钮",
    ]

    private static func command(_ key: String) -> String { CommandNames.all[key] ?? androids[key] ?? ToolbarWorks.name(key) }

    static func abandonAsk(_ p: BackupPending) -> String {
        p.unreadable ? "上次恢复的记录读不出来。放弃后 iPhone 保持现在的样子。继续吗？" : "已经换上的会换回恢复前的样子，还没换的不再换。\(nextOpen)继续吗？"
    }

    static func abandoned(_ p: BackupPending) -> String {
        if p.stillPending { return waiting(p) }
        if !p.kept.isEmpty { return "恢复前的旧文件留着，可以在「备份与恢复」里导出。" }
        return p.notBack.contains { ["settings", "input-methods"].contains($0) } ? "设置没能换回，其余已退回恢复前。" : "已退回恢复前。"
    }

    static func undoSummary(_ u: BackupUndoInfo?) -> String {
        u.map { "把 \(time($0.time)) 那次恢复换掉的设置、短语、主题、布局和学到的词换回去（\(time($0.expires)) 前可用）" } ?? "没有可以撤销的恢复"
    }

    static func undoAsk(_ u: BackupUndoInfo) -> String {
        "\(time(u.time)) 恢复以后在这些项上的改动也会一起回到恢复前。"
            + (u.learning == .notUndone ? "学到的词之后又恢复或清过，这次不退。" : "") + "\(nextOpen)继续吗？"
    }
}

extension BackupPending {
    /// Not looked into yet: the keyboard did not let go.
    static let waiting = BackupPending(steps: [], turn: "", settingsJson: nil, inputMethodsJson: nil, stillPending: true, reason: nil,
                                       reasonItem: nil, didSteps: false, fails: 0, canAbandon: false, abandoning: false, notBack: [],
                                       unreadable: false, kept: [])
}

extension BackupPreview {
    /// Without [themes], which the system or the keyboard's memory refused, and the [settings] that choose them.
    mutating func leave(themes: [String], settings: [String]) {
        for (kind, reason, names) in [(BackupKind.theme, BackupSkipReason.badItem, themes), (.settings, .themeMissing, settings)]
        where !names.isEmpty {
            skip.append(BackupSkip(kind: kind, reason: reason, count: Int64(names.count), examples: Array(names.prefix(3))))
            if let i = restore.firstIndex(where: { $0.kind == kind }) { restore[i].count -= Int64(names.count) }
        }
        restore.removeAll { $0.count <= 0 }
    }
}
