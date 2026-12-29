import SwiftUI

/// How the input methods' keyboards draw the swipes set, upright and turned (Android's SwipeFates): each keyboard made as
/// the keyboard makes it, off the main thread, the last asked for alone told.
final class SwipeFates: ObservableObject {
    @Published private(set) var seen: KeyboardsSeen?
    private static let line = DispatchQueue(label: "swipe fates", qos: .userInitiated)
    private var asked = 0

    /// Every keyboard's keys with [swipes] for `key_swipes`, once nothing else is asked for [after] a moment.
    func ask(_ settings: SwipeSettings, swipes: String? = nil, after: Double = 0, dark: Bool) {
        asked += 1
        let n = asked
        let screen = ScreenRoom.size, below = ScreenRoom.below
        Self.line.asyncAfter(deadline: .now() + after) { [weak self] in
            guard let self, DispatchQueue.main.sync(execute: { self.asked == n }) else { return }
            let seen = Self.made(settings, swipes: swipes ?? settings.swipes, screen: screen, below: below, dark: dark)
            DispatchQueue.main.async { if self.asked == n { self.seen = seen } }
        }
    }

    static let boards = ["qwerty": "全键盘", "nine": "九键", "k14": "14 键", "k18": "18 键", "zhuyin-nine": "注音九键",
                         "zhuyin": "注音全键盘", "luan17": "乱序17", "stroke": "笔画"]

    static func made(_ settings: SwipeSettings, swipes: String, screen: CGSize, below: [Double], dark: Bool) -> KeyboardsSeen? {
        guard let home = Shared.container,
              let source = ThemeSource.shown(systemDark: dark, packs: ThemeDrawing.packs) else { return nil }
        let drawing = ThemeDrawing(source)
        let stored = SettingValues.stored()
        let made = methodKeyboards(home: home.path, methods: InputMethod.list(Shared.settings?.string(forKey: InputMethod.listKey)), stored: stored)
        let names = made.map { $0.name.isEmpty ? boards[$0.board] ?? $0.board : $0.name }
        let style = SizeStyle(Shared.settings), scheme = Schemes.stored
        let options = EngineOptions.set(made.map { labelsKey($0.im) }, in: Shared.settings)
        return KeyboardsSeen(seen: zip(made, names).map { m, name in
            let labels = options[labelsKey(m.im)] ?? "None"
            let size = { (turned: Bool) in turned ? CGSize(width: screen.height, height: screen.width) : screen }
            let compact = [false, true].map { drawing.compact(size($0), below: below[$0 ? 1 : 0], style: style) }
            let fates = { (turned: Bool) -> [String: KeyFates] in
                do {
                    return try drawing.fates(m, size(turned), below: below[turned ? 1 : 0], style: style, labels: labels, settings: settings,
                                             swipes: swipes, scheme: scheme)
                } catch {
                    Shared.log.error("swipe fates: \(String(describing: error), privacy: .private)")
                    return [:]
                }
            }
            // named by its input method where two show the same kind
            let label = names.filter { $0 == name }.count > 1 ? "\(name)（\(InputMethod.name(m.im))）" : name
            return KeyboardFates(label: label, upright: fates(false), turned: fates(true), 
                                 roots: labels == "Roots" && m.letters == "Text" && !compact.contains(true))
        })
    }

    // engine-wubi's 按键显示 is Wubi/KeyLabels
    private static func labelsKey(_ im: String) -> String {
        let names = ["engine-wubi": "Wubi", "engine-cangjie": "Cangjie", "engine-wubipinyin": "WubiPinyin"]
        return "\(names[im] ?? im)/KeyLabels"
    }

    /// What is told of a way not drawn as set, in Android's words.
    static func said(_ n: SwipeFateNote) -> String {
        let text: String
        if n.roots {
            text = "字根占了位置，键上不显示（滑动照常有效）"
        } else if n.upright == n.turned {
            switch n.upright {
            case .shortened(let t): text = "画不下，键上显示为「\(t)」"
            case .sign: text = "画不下，键上显示为图标"
            default: text = "画不下，键上不显示（滑动照常有效）"
            }
        } else {
            text = "竖拿\(part(n.upright))，横拿\(part(n.turned))"
        }
        return n.on.map { "\($0)：\(text)" } ?? text
    }

    private static func part(_ f: SwipeFate?) -> String {
        switch f {
        case nil, .asSet: return "照常显示"
        case .shortened(let t): return "显示为「\(t)」"
        case .sign: return "显示为图标"
        case .dropped: return "不显示（滑动照常有效）"
        }
    }

    /// Whether a way is drawn at all: on, and not placed 无.
    static func drawn(_ s: SwipeSettings, up: Bool) -> Bool { up ? s.up && s.upAt != "None" : s.down && s.downAt != "None" }
}

extension SwipeFate {
    init(_ f: MarkFate) {
        switch f {
        case .asSet: self = .asSet
        case .shortened(let t): self = .shortened(text: t)
        case .sign: self = .sign
        case .dropped: self = .dropped
        }
    }
}
