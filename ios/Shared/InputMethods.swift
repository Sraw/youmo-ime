import Foundation

/// The input methods by Android's names, and the user's list of them.
enum InputMethod {
    static let pinyin = "engine-pinyin", shuangpin = "engine-shuangpin", wubi = "engine-wubi", wubiPinyin = "engine-wubipinyin"
    static let stroke = "engine-stroke", english = "keyboard-us"
    /// Pinyin's nine keys as the engine names them: not in the user's list.
    static let nine = "engine-t9"

    /// Android's im_* names, in its order.
    static let all: [(id: String, name: String)] = [
        (pinyin, "拼音"), (shuangpin, "双拼"), (wubi, "五笔"), ("engine-cangjie", "仓颉"), ("engine-ziranma", "自然码"),
        ("engine-erbi", "二笔"), (wubiPinyin, "五笔拼音"), (stroke, "笔画"), (english, "英文"),
    ]

    /// The user's list, in order, as a JSON list of names.
    static let listKey = "input_methods"
    private static let installed = [pinyin, english]

    static func name(_ id: String) -> String { all.first { $0.id == id }?.name ?? id }

    /// What each is, a line under its name in 添加 (Android's im_*_about).
    static let abouts: [String: String] = Dictionary(uniqueKeysWithValues: [
        (pinyin, "全拼、简拼，整句出字；可换九键、14 键、18 键"),
        (shuangpin, "一个字两个键（小鹤、自然码、微软、首道、乱序17），整句出字"),
        (wubi, "字形码，86 版或 98 版"),
        ("engine-cangjie", "字形码"),
        ("engine-ziranma", "码表式的自然码：每个字按双拼加字形码，按码表出字，没有整句"),
        ("engine-erbi", "字形码"),
        (wubiPinyin, "五笔编码和全拼混着打"),
        (stroke, "按横竖撇点折打字，不会拼音也能用"),
        (english, "一次打一个词，有单词提示和改正"),
    ])

    /// The keyboard in use and the others to change to; none where there is no other.
    static func keyboardLine(_ choices: [(value: String, name: String)], now: String) -> String? {
        guard choices.count > 1, let used = choices.first(where: { $0.value == now }) else { return nil }
        let others = choices.filter { $0.value != now }.map(\.name).joined(separator: "、")
        return "\(used.name)，可换\(others.first?.isASCII == true ? " " : "")\(others)"
    }

    /// 🌐 after a pause back to the one used before (the keyboard's Typing reads it).
    static let quickSwitchKey = "quick_switch_input_methods"

    private static func kept(_ json: String?) -> [String] {
        json.flatMap { try? JSONDecoder().decode([String].self, from: Data($0.utf8)) } ?? []
    }

    /// The names a newer version put there, to be kept with the list.
    static func unknown(_ json: String?) -> [String] {
        kept(json).filter { m in !all.contains { $0.id == m } }
    }

    /// The list [json] keeps, names this version does not have left out; as installed where it keeps none.
    static func list(_ json: String?) -> [String] {
        let kept = kept(json)
        var list: [String] = []
        for m in kept where all.contains(where: { $0.id == m }) && !list.contains(m) { list.append(m) }
        return list.isEmpty ? installed : list
    }

    static func json(_ list: [String]) -> String? {
        (try? JSONEncoder().encode(list)).flatMap { String(data: $0, encoding: .utf8) }
    }

    /// Those 添加 offers: InputMethodCatalog.addOrder, 五笔 first.
    static func addable(_ list: [String]) -> [String] {
        let left = all.map(\.id).filter { !list.contains($0) }
        return left.filter { $0 == wubi } + left.filter { $0 != wubi }
    }
}

/// The engine's settings as the app keeps them: each under the schema's key, a flag `True` or `False`.
enum EngineOptions {
    static let scheme = "ShuangpinProfile"

    /// Those of [keys] that are set, as the engine takes them.
    static func set(_ keys: [String], in settings: UserDefaults?) -> [String: String] {
        var set: [String: String] = [:]
        for k in keys {
            switch settings?.object(forKey: k) {
            case let s as String: set[k] = s
            // a switch bound to the key keeps a Bool
            case let n as NSNumber where CFGetTypeID(n) == CFBooleanGetTypeID(): set[k] = n.boolValue ? "True" : "False"
            case let n as NSNumber: set[k] = n.stringValue
            default: break
            }
        }
        return set
    }
}
