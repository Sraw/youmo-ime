import Foundation
import QuartzCore

extension Shared {
    /// What each punctuation key types under a Chinese input method, as the keyboard's 中英文标点 was left.
    static var punctuation: [String: String] { punctuationMarks(config: container?.appendingPathComponent("config").path) }

    /// As the keyboards with [slotKey]'s key have it, [own] a user's layout's text: English's own marks where English alone
    /// shows the key.
    static func punctuation(of slotKey: String, in own: String?) -> [String: String] {
        guard let home = container else { return punctuation }
        let made = methodKeyboards(home: home.path, methods: InputMethod.list(settings?.string(forKey: InputMethod.listKey)),
                                   stored: SettingValues.stored())
        let board = longPressBoard(slotKey: slotKey)
        let showing = slotKey.hasPrefix("fn/") ? made : made.filter { own == nil ? $0.text == nil && $0.board == board : $0.text == own }
        return !showing.isEmpty && showing.allSatisfy { $0.im == InputMethod.english } ? [:] : punctuation
    }
}

/// A theme drawn in the app as the keyboard draws it: its engine, its painter, an iPhone's keys. Throws where the
/// keyboard would fall back to the built-in theme.
final class ThemeDrawing {
    static let size = CGSize(width: 390, height: 230)
    /// The keyboard of an iPhone turned.
    private static let turned = CGSize(width: 844, height: 180)
    static let density = 3.0
    /// The keyboard's boards.
    static let boards = ["qwerty", "nine", "symbols", "number"]
    private static let layouts: [String: SceneLayout] = Dictionary(uniqueKeysWithValues: boards.compactMap { b in
        builtInLayoutText(id: b).map { (b, SceneLayout(layout: $0, fragments: [:])) }
    })
    // the keyboard's own copy of the app's icons
    static let icons: [String: SceneIcon] = keyboardBundle?.url(forResource: "youmo-engine-icons", withExtension: "json")
        .flatMap { try? Data(contentsOf: $0) }.flatMap { try? JSONDecoder().decode([String: SceneIcon].self, from: $0) } ?? [:]

    static let keyboardBundle = Bundle.main.builtInPlugInsURL
        .flatMap { Bundle(url: $0.appendingPathComponent("YoumoKeyboard.appex")) }
    /// The built-in packs, in the keyboard.
    static let packs = keyboardBundle?.url(forResource: "themes", withExtension: nil)

    private let source: ThemeSource
    private let theme: SceneTheme
    private let painter = ScenePainter(icons: icons)
    private let measurer = SceneMeasurer()

    init(_ source: ThemeSource) {
        self.source = source
        theme = SceneTheme(text: source.text, dark: source.dark, systemLight: [:], systemDark: [:], filesIn: source.filesIn)
        painter.files = source.filesIn == nil ? nil : ThemeFiles(theme, copies: source.copies)
        painter.background = theme.colors()["background"] ?? 0
    }

    /// The marks of 中英文标点 as built in: a preview's; [Shared.punctuation] the user's.
    private static let marks = punctuationMarks(config: nil)

    private func env(shift: String, width: CGFloat = size.width, marks: [String: String] = ThemeDrawing.marks) throws -> String {
        let env: [String: Any] = [
            "width": width * Self.density, "height": Self.size.height * Self.density, "density": Self.density,
            "dark": source.dark, "pictures": false, "shift": shift, "input": ["langKey": true, "ime": "pinyin"],
            // as nothing set: a preview's keys are the app's
            "marks": ["nineOne": nineOne(punctuation: marks, lists: "", scroll: "", english: false, field: "")],
            "texts": ["imeName": "拼音", "back": "返回", "returnLabel": "换行", "returnIcon": "enter",
                      "comma": marks[","] ?? ",", "period": marks["."] ?? ".", "punctuation": marks],
        ]
        return String(decoding: try JSONSerialization.data(withJSONObject: env), as: UTF8.self)
    }

    /// [board]'s keys added to [layer]; [pressed]: each as held down.
    func draw(_ board: String, shift: String = "none", pressed: Bool = false, to layer: CALayer) throws {
        try draw(board, env: try env(shift: shift), pressed: pressed, to: layer)
    }

    private func draw(_ board: String, env: String, pressed: Bool, to layer: CALayer) throws {
        guard let layout = Self.layouts[board] else { throw SceneFailure.problems(["no board \(board)"]) }
        try draw(layout, env: env, pressed: pressed, to: layer)
    }

    func draw(_ layout: SceneLayout, shift: String = "none", pressed: Bool = false, to layer: CALayer) throws {
        try draw(layout, env: try env(shift: shift), pressed: pressed, to: layer)
    }

    /// The letters [size] points large as 大小与样式 leaves them.
    func draw(size: CGSize, compact: Bool, split: Bool, keyStyle: String?, to layer: CALayer) throws {
        guard var env = try JSONSerialization.jsonObject(with: Data(try env(shift: "none", width: size.width).utf8)) as? [String: Any]
        else { return }
        env["height"] = size.height * Self.density
        env["compact"] = compact
        env["split"] = split
        env["keyStyle"] = try keyStyle.map { try JSONSerialization.jsonObject(with: Data($0.utf8)) }
        try draw("qwerty", env: String(decoding: try JSONSerialization.data(withJSONObject: env), as: UTF8.self), pressed: false, to: layer)
    }

    var background: CGColor { ScenePainter.color(painter.background) }

    private func draw(_ layout: SceneLayout, env: String, pressed: Bool, to layer: CALayer) throws {
        let scene = try SceneRounds.scene {
            try SceneBytes.read(sceneBuild(theme: theme, layout: layout, env: env, measurer: measurer))
        } tell: { measurer.tell(sizes: $0.map(painter.measured)) }
        layer.backgroundColor = ScenePainter.color(painter.background)
        painter.add(scene.base, to: layer, scale: Self.density)
        for k in scene.keys { painter.add(k.ops(pressed: pressed), to: layer, scale: Self.density) }
        for s in scene.slots { painter.add(s.ops, to: layer, scale: Self.density) }
    }

    private func popup(_ call: () -> Data) throws -> Scene {
        try SceneRounds.scene {
            switch try SceneBytes.readPopup(call()) {
            case let .scene(s): return .scene(s)
            case let .lacking(l): return .lacking(l)
            case let .problems(p): return .problems(p)
            case .numbers: return .problems([])
            }
        } tell: { measurer.tell(sizes: $0.map(painter.measured)) }
    }

    /// The board [slotKey]'s key is on (`t9/5`), or [own], a user's layout's text, upright and [width] points wide.
    /// [lists]: `key_lists` for its keys' marks, as the keyboard has them; none: a layout's own.
    func keyboard(of slotKey: String, in own: String? = nil, width: CGFloat, lists: String? = nil) throws -> (scene: Scene, env: String) {
        let punctuation = Shared.punctuation(of: slotKey, in: own)
        var env = try env(shift: "none", width: width, marks: punctuation)
        let layout: SceneLayout
        if let own {
            layout = userSceneLayout(text: own)
        } else {
            guard let board = longPressBoard(slotKey: slotKey), let text = builtInLayoutText(id: board)
            else { throw SceneFailure.problems(["no board for \(slotKey)"]) }
            layout = SceneLayout(layout: text, fragments: builtInLayoutText(id: "grouped-bottom").map { ["grouped-bottom": $0] } ?? [:])
        }
        if let lists, var drawn = try JSONSerialization.jsonObject(with: Data(env.utf8)) as? [String: Any],
           let marks = try marks(layout, punctuation, SwipeKeysView.read(), lists: lists) {
            drawn["marks"] = marks
            env = String(decoding: try JSONSerialization.data(withJSONObject: drawn), as: UTF8.self)
        }
        let scene = try SceneRounds.scene {
            try SceneBytes.read(sceneBuild(theme: theme, layout: layout, env: env, measurer: measurer))
        } tell: { measurer.tell(sizes: $0.map(painter.measured)) }
        return (scene, env)
    }

    /// The env's `marks`, [settings]' swipes and [lists] on [layout]'s keys.
    private func marks(_ layout: SceneLayout, _ punctuation: [String: String], _ settings: SwipeSettings, lists: String, swipes: String? = nil,
                       labelled: Bool = false, english: Bool = false) throws -> [String: Any]? {
        let ways = SwipeKeysView.ways(), store = Shared.settings
        let places = [settings.upAt, settings.downAt, store?.string(forKey: "swipe_left_position") ?? "Left",
                      store?.string(forKey: "swipe_right_position") ?? "Right"]
        guard let text = layout.marks(punctuation: punctuation, swipes: swipes ?? settings.swipes, lists: lists, clock: clockNow(), letterCorners: labelled,
                                      on: [ways.up, ways.down, ways.left && !ways.glide, ways.right && !ways.glide], positions: places),
              var marks = try JSONSerialization.jsonObject(with: Data(text.utf8)) as? [String: Any] else { return nil }
        marks["nineOne"] = nineOne(punctuation: punctuation, lists: lists, scroll: settings.scroll, english: english, field: "")
        return marks
    }

    /// [m]'s keyboard as it stands in the settings [style] and [store], [screen] wide: how each key's up and down are drawn.
    /// [swipes]: `key_swipes`; [labels]: what a table's letters have on them (None, Names, Roots).
    func fates(_ m: MethodKeyboard, _ screen: CGSize, below: Double, style: SizeStyle, labels: String, settings: SwipeSettings,
               swipes: String, scheme: String) throws -> [String: KeyFates] {
        let asked = letters(im: m.im, scheme: scheme, shown: m.letters, composing: false)
        let room = style.room(screen: screen, below: below, theme: theme, syllables: asked.rowSyllables)
        let turned = screen.width > screen.height
        var width = screen.width - 2 * room.side
        let splits = boardSplits(stored: SizeStyle.stored(Shared.settings, landscape: turned), landscape: turned, width: Int32(screen.width),
                                 boards: Shared.settings?.string(forKey: SizeStyle.boardsKey) ?? "", board: m.own?.id ?? m.board)
        let showing = splitShowing(board: asked.board, stays: m.own?.stays, over: false, clipboard: false, expanded: false)
        // docked at a side: as narrow as the keyboard makes it
        if splits, let place = splitPlace(dock: Shared.settings?.string(forKey: SizeStyle.dockKey) ?? "",
                                          side: Shared.settings?.string(forKey: SizeStyle.wideSideKey) ?? "",
                                          showing: showing, lettersLast: false, width: Int32(width)) { width = Double(place.boardWidth) }
        let english = m.im == InputMethod.english
        // English types its own
        let punctuation = english ? [:] : Shared.punctuation
        guard var env = try JSONSerialization.jsonObject(with: Data(try env(shift: "none", width: width, marks: punctuation).utf8)) as? [String: Any]
        else { return [:] }
        let layout = m.text.map { userSceneLayout(text: $0) }
            ?? SceneLayout(layout: builtInLayoutText(id: m.board) ?? "", fragments: builtInLayoutText(id: "grouped-bottom").map { ["grouped-bottom": $0] } ?? [:])
        let labelled = m.letters == "Text" && labels != "None"
        env["height"] = room.keys * Self.density
        env["compact"] = room.compact
        env["landscape"] = turned
        env["split"] = splits && showing.letters
        env["oneHanded"] = SizeStyle.hand(Shared.settings, landscape: turned, width: width).map { $0.left ? "left" : "right" } ?? "full"
        env["keyStyle"] = try style.keyStyleJson.map { try JSONSerialization.jsonObject(with: Data($0.utf8)) }
        env["typed"] = sceneTyped(uniqueName: m.im, field: "")
        var input: [String: Any] = ["langKey": true, "ime": asked.ime]
        if asked.semicolon { input["schemeTypes"] = ["semicolon"] }
        if asked.ime == "table" { input.merge(["table": "table", "roots": labelled]) { $1 } }
        env["input"] = input
        var texts = env["texts"] as? [String: Any] ?? [:]
        texts["imeName"] = InputMethod.name(m.im)
        // each name is one character: which one makes no difference to the room
        if labelled { texts["other"] = Dictionary(uniqueKeysWithValues: "abcdefghijklmnopqrstuvwxyz".map { ("root:\($0)", "国") }) }
        env["texts"] = texts
        if var marks = try marks(layout, punctuation, settings, lists: settings.lists ?? "", swipes: swipes, labelled: labelled, english: english) {
            if labelled, labels == "Roots", !room.compact { marks["charShortcuts"] = false }
            env["marks"] = marks
        }
        let json = String(decoding: try JSONSerialization.data(withJSONObject: env), as: UTF8.self)
        let scene = try SceneRounds.scene {
            try SceneBytes.read(sceneBuild(theme: theme, layout: layout, env: json, measurer: measurer))
        } tell: { measurer.tell(sizes: $0.map(painter.measured)) }
        return Dictionary(scene.keys.compactMap { k in
            k.shortcut.map { ($0, KeyFates(up: k.fates[true].map(SwipeFate.init), down: k.fates[false].map(SwipeFate.init))) }
        }) { a, _ in a }
    }

    /// Whether [screen]'s keys are 紧凑's, which show no roots.
    func compact(_ screen: CGSize, below: Double, style: SizeStyle) -> Bool {
        style.room(screen: screen, below: below, theme: theme, syllables: false).compact
    }

    /// A long press's keys' width, height and text size, as the keyboard sizes them.
    func popupKeys(_ labels: [String], columns: Int32, room: Double, minWidth: Double, height: Double, env: String) throws -> [Double] {
        while true {
            switch try SceneBytes.readPopup(scenePopupKeys(theme: theme, env: env, measurer: measurer, labels: labels, columns: columns,
                                                           room: room, minWidth: minWidth, height: height)) {
            case let .numbers(n) where n.count >= 3: return n
            case let .lacking(l): measurer.tell(sizes: l.map(painter.measured))
            case let .problems(p): throw SceneFailure.problems(p.map(\.message))
            default: throw SceneFailure.problems([])
            }
        }
    }

    func popup(_ labels: [String], rows: [[Int32]], sizes: [Double], selected: Int32, env: String) throws -> Scene {
        try popup {
            scenePopup(theme: theme, env: env, measurer: measurer, labels: labels, rows: rows, width: sizes[0], height: sizes[1],
                       size: sizes[2], selected: selected)
        }
    }

    func add(_ ops: [Op], to layer: CALayer) { painter.add(ops, to: layer, scale: Self.density) }

    func color(_ name: String) -> CGColor? { theme.colors()[name].map(ScenePainter.color) }

    /// A pressed key's bubble.
    func drawBubble(_ text: String, env: String? = nil, to layer: CALayer) throws {
        let env = try env ?? self.env(shift: "none")
        let scene = try popup { scenePreview(theme: theme, env: env, measurer: measurer, text: text, keyWidth: 100, size: nil) }
        painter.add(scene.base, to: layer, scale: Self.density)
        for k in scene.keys { painter.add(k.ops(pressed: false), to: layer, scale: Self.density) }
    }

    /// [board]'s long-press lists, each in a row.
    private func drawLists(_ board: String, env: String, to layer: CALayer) throws {
        for caps in [false, true] {
            for list in Self.layouts[board]?.keyLists(caps: caps, semicolon: false, split: false) ?? [] where !list.items.isEmpty {
                let row = (0..<list.items.count).map { Int32($0) }
                let scene = try popup {
                    scenePopup(theme: theme, env: env, measurer: measurer, labels: list.items, rows: [row], width: 100,
                               height: 120, size: 60, selected: 0)
                }
                for k in scene.keys { painter.add(k.ops(pressed: false), to: layer, scale: Self.density) }
            }
        }
    }

    /// All the keyboard draws of it (youmo_themes::trial: upright and turned, every Return, the symbols locked, the nine
    /// keys while typing, the long-press lists), to layers no one sees.
    func tryAll() throws {
        CATransaction.begin()
        defer { CATransaction.commit() }
        let all = themeTrials(width: Self.size.width, height: Self.size.height, turnedWidth: Self.turned.width,
                              turnedHeight: Self.turned.height, density: Self.density, dark: source.dark)
        for t in all {
            let layer = CALayer()
            layer.frame = CGRect(origin: .zero, size: Self.size)
            try draw(t.board, env: t.env, pressed: t.pressed, to: layer)
            if t.lists { try drawLists(t.board, env: t.env, to: CALayer()) }
        }
        for text in themeTrialBubbles() { try drawBubble(text, to: CALayer()) }
    }
}
