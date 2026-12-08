/// Why the keyboard shows a notice instead of its keys, as Android's PackGateView: without 完全访问 a device keeps it
/// out of the App Group, where the text pack is; then a pack missing (or not one this build trusts), then one too old
/// or too new for this build, or damaged.
enum KeyboardGate: Equatable {
    case fullAccess
    case noPack
    case badPack
    /// The oldest version this build takes.
    case needsUpdate(Int32)
    /// The pack's version.
    case needsNewerApp(Int32)

    /// nil: the keys. [packThere] and [packRefused] (the engine opened, else why not) are not asked without 完全访问
    /// (the group cannot be read then).
    static func of(fullAccess: Bool, packThere: () -> Bool, packRefused: () -> KeyboardGate?) -> KeyboardGate? {
        if !fullAccess { return .fullAccess }
        if !packThere() { return .noPack }
        return packRefused()
    }

    /// A pack that did not open: the engine's reason for its head, else damaged.
    static func refused(_ g: PackGate?) -> KeyboardGate {
        switch g {
        case .unsigned: return .noPack
        case .needsUpdate(let version): return .needsUpdate(version)
        case .needsNewerApp(let version): return .needsNewerApp(version)
        case .damaged, nil: return .badPack
        }
    }

    var title: String {
        switch self {
        case .fullAccess: return "需要「允许完全访问」才能打字"
        case .noPack: return "需要导入文字包才能打字"
        case .badPack: return "文字包已损坏，请重新导入"
        case .needsUpdate(let v): return "文字包需要更新到 v\(v)"
        case .needsNewerApp(let v): return "文字包 v\(v) 是给更新版应用的：请更新幽默输入法"
        }
    }

    var hint: String {
        switch self {
        case .fullAccess: return "设置 → 通用 → 键盘 → 键盘 → 幽默输入法，打开「允许完全访问」"
        case .noPack, .badPack, .needsUpdate: return "打开幽默输入法 App，点「导入文字包」"
        case .needsNewerApp: return "更新幽默输入法 App 后再打字"
        }
    }

    static let switchLabel = "切换输入法"
}
