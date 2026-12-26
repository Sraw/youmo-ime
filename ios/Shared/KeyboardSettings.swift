import Foundation

/// The App Group's settings as the shared table's values (ffi-ios settings_door.rs).
enum SettingValues {
    /// What is set of the table's keys; [engine]: of the engine's options alone.
    static func stored(engine: Bool = false, in settings: UserDefaults? = Shared.settings) -> [String: SettingValue] {
        var out: [String: SettingValue] = [:]
        for key in settingKeys(engine: engine) {
            if let v = settings?.object(forKey: key).flatMap(value) { out[key] = v }
        }
        return out
    }

    /// [key]'s value as the keyboard has it: what is stored, else the table's default.
    static func now(_ key: String, in settings: UserDefaults? = Shared.settings) -> SettingValue? {
        settingRows(stored: stored(in: settings), facts: [])[key]?.value
    }

    static func put(_ key: String, _ value: SettingValue, in settings: UserDefaults? = Shared.settings) {
        switch value {
        case .bool(let on): settings?.set(on, forKey: key)
        case .int(let number): settings?.set(Int(number), forKey: key)
        case .float(let number): settings?.set(number, forKey: key)
        case .text(let text): settings?.set(text, forKey: key)
        }
    }

    private static func value(_ any: Any) -> SettingValue? {
        if let text = any as? String { return .text(text: text) }
        guard let n = any as? NSNumber else { return nil }
        if CFGetTypeID(n) == CFBooleanGetTypeID() { return .bool(on: n.boolValue) }
        return CFNumberIsFloatType(n) ? .float(number: n.doubleValue) : .int(number: n.int64Value)
    }
}

extension Keyboard {
    /// The engine's settings as stored, for an engine of the app's: the learning a restore left may wait for them, as
    /// 0.7.3's table order moves by the 调频 stored with it.
    func tellStored(in settings: UserDefaults? = Shared.settings) throws {
        try setOptions(level: Shared.modelLevel, options: engineOptions(stored: SettingValues.stored(engine: true, in: settings)))
    }
}

extension Shared {
    static let useHabitsKey = "learning.use_habits"

    /// 用我的输入习惯.
    static var useHabits: Bool { settings?.object(forKey: useHabitsKey) as? Bool ?? true }
    /// 九键's 按键字母, as Android keeps them (2–9's letters, comma-separated; none: a phone's).
    static var nineLetters: String { settings?.string(forKey: "t9_letters") ?? "" }

    static let autoBackupKey = "learning.auto_backup"

    /// 自动备份.
    static var autoBackup: Bool { settings?.object(forKey: autoBackupKey) as? Bool ?? true }

    /// 按键时弹出显示字符.
    static var bubbles: Bool { settings?.object(forKey: "popup_on_key_press") as? Bool ?? true }

    /// 中文键盘字母大小写, as the scene names it.
    static var letterCase: String {
        let set = settings?.string(forKey: "letter_case")?.lowercased() ?? ""
        return ["lower", "upper"].contains(set) ? set : "shift"
    }

    /// 长按延迟, in seconds; one no page sets is kept to what a finger can do.
    static var longPressAfter: Double { longPressAfter(in: settings) }

    static func longPressAfter(in settings: UserDefaults?) -> Double {
        let ms = settings?.object(forKey: "keyboard_long_press_delay") as? Int ?? 300
        return Double(min(max(ms, 100), 1000)) / 1000
    }
}

/// The word pages' texts in the App Group, each the engine's own format where a backup has it. The app
/// writes them, whole, and the keyboard deletes from 自定义短语 and 常用词 (kept's `Lists`); one that does not read is never
/// written over.
enum WordText: String, CaseIterable {
    case phrases = "pinyin/customphrase"
    case commonWords = "pinyin/commonwords.txt"
    case rareChars = "pinyin/rarechars.txt"

    /// Their directory in the container, with the files of a backup's this app only keeps.
    static let home = "host"

    /// Empty where there is none yet.
    func read(in container: URL? = Shared.container) throws -> String {
        do {
            return try String(contentsOf: url(container), encoding: .utf8)
        } catch CocoaError.fileReadNoSuchFile {
            return ""
        }
    }

    func write(_ text: String, in container: URL? = Shared.container) throws {
        let url = try url(container)
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data(text.utf8).write(to: url, options: .atomic)
    }

    /// What changes with the file: its inode (an atomic write's is new), size and time; nil where it cannot be read.
    func stamp(in container: URL? = Shared.container) -> String? {
        guard let url = try? url(container) else { return nil }
        guard let a = try? FileManager.default.attributesOfItem(atPath: url.path) else {
            return FileManager.default.fileExists(atPath: url.path) ? nil : "none"
        }
        let at = (a[.modificationDate] as? Date)?.timeIntervalSince1970 ?? 0
        return "\(a[.systemFileNumber] ?? "") \(a[.size] ?? "") \(at)"
    }

    private func url(_ container: URL?) throws -> URL {
        guard let container else { throw CocoaError(.fileReadNoPermission) }
        return container.appendingPathComponent(Self.home, isDirectory: true).appendingPathComponent(rawValue)
    }
}

/// What the keyboard's engine is told of the settings, read at each showing.
struct KeyboardSettings: Equatable {
    var level: String
    var options: [String: String] = [:]
    var habits = true
    var autoBackup = true
    var nineLetters = ""
    var sentenceCaps = true
    var texts: [WordText: String] = [:]
    /// 并入基础词库: the base's dictionaries as the app compiled them.
    var merged = KeyboardSettings.noneMerged

    // as last read in this process: one that does not read now is typed on with
    private static var lastTexts: [WordText: String] = [:]
    // each file as last read: one not changed since is not read again at each showing
    private static var lastStamps: [WordText: String] = [:]
    static let noneMerged = MergedSeen(path: nil, stamp: "", token: "", stale: false)
    // the compiled file is read whole for its header: again only when the directory or the pack is another
    private static var lastMerged: (key: String, seen: MergedSeen)?

    #if DEBUG
    static func resetForTests() {
        lastTexts = [:]
        lastStamps = [:]
        lastMerged = nil
    }
    #endif

    private static func readMerged() -> MergedSeen {
        guard let dir = Shared.dictionariesDir, let pack = Shared.pack else { return noneMerged }
        let keys: [URLResourceKey] = [.contentModificationDateKey, .fileSizeKey]
        let files = (try? FileManager.default.contentsOfDirectory(at: dir, includingPropertiesForKeys: keys)) ?? []
        if files.isEmpty { return noneMerged }
        let packAt = (try? pack.resourceValues(forKeys: Set(keys)))?.contentModificationDate?.timeIntervalSince1970 ?? 0
        let key = files.map { f -> String in
            let v = try? f.resourceValues(forKeys: Set(keys))
            return "\(f.lastPathComponent) \(v?.fileSize ?? -1) \(v?.contentModificationDate?.timeIntervalSince1970 ?? 0)"
        }.sorted().joined(separator: "\n") + "\n\(packAt)"
        if let last = lastMerged, last.key == key { return last.seen }
        // not read: typed on with the last read, read again at the next showing
        guard let seen = mergedSeen(dir: dir.path, pack: pack.path) else { return lastMerged?.seen ?? noneMerged }
        lastMerged = (key, seen)
        return seen
    }

    private static func readTexts() -> [WordText: String] {
        for t in WordText.allCases {
            let stamp = t.stamp()
            if let stamp, lastStamps[t] == stamp { continue }
            do {
                let text = try t.read()
                lastTexts[t] = text.isEmpty ? nil : text
                lastStamps[t] = stamp
            } catch {
                Shared.log.error("\(t.rawValue, privacy: .public) not read: \((error as NSError).code)")
                Journal.error("a setting not read", error)
            }
        }
        return lastTexts
    }

    static func read(level: String) -> KeyboardSettings {
        KeyboardSettings(level: level, options: engineOptions(stored: SettingValues.stored(engine: true)),
                         habits: Shared.useHabits, autoBackup: Shared.autoBackup, nineLetters: Shared.nineLetters,
                         sentenceCaps: Shared.englishAutoCaps, texts: readTexts(), merged: readMerged())
    }

    /// As an engine opens: its level is still to be told.
    static let opened = KeyboardSettings(level: "")

    /// Tells [engine] what is not as it has it ([was]; nil: not known). False where it did not take it all.
    func tell(_ engine: Keyboard, was: KeyboardSettings?) -> Bool {
        var took = true
        func attempt(_ what: StaticString, _ f: () throws -> Void) {
            do { try f() } catch {
                took = false
                // what an error says may quote the user's own words
                Shared.log.error("settings: \(what, privacy: .public) not taken: \(String(describing: error), privacy: .private)")
                Journal.error("a setting not taken", error)
            }
        }
        // before anything typed is learned
        if habits != was?.habits { attempt("habits") { try engine.setUseHabits(on: habits) } }
        if autoBackup != was?.autoBackup { attempt("backups") { try engine.setAutoBackup(on: autoBackup) } }
        if nineLetters != was?.nineLetters { attempt("nine letters") { try engine.setNineLetters(text: nineLetters) } }
        if sentenceCaps != was?.sentenceCaps { attempt("sentence caps") { try engine.setSentenceCaps(on: sentenceCaps) } }
        if level != was?.level || options != was?.options {
            attempt("options") { try engine.setOptions(level: level, options: options) }
        }
        if texts != was?.texts || merged != was?.merged {
            attempt("texts") {
                try engine.setAdditionsMerged(phrases: texts[.phrases] ?? "", commonWords: texts[.commonWords] ?? "",
                                              rareChars: texts[.rareChars] ?? "", merged: merged)
            }
        }
        return took
    }
}
