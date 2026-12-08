import UIKit

/// The keyboard's keys: the Rust engine's scene of a board (the letters, symbols, numbers) in the built-in theme, drawn
/// by [ScenePainter], with the views its slots are left empty for.
/// A tap goes to the key whose box it lands in and on to [tapped] by the key's name; the scene is built in pixels, as
/// Android's, and drawn scaled to points.
final class SceneView: UIView {
    /// The field's return key, which Enter's label and icon follow.
    var returnKey: UIReturnKeyType = .default {
        didSet { if returnKey != oldValue { rebuild() } }
    }
    /// A key by its typing name (a letter, `backspace`, `space`, `enter`, `.`) or its send (`lang`, …).
    var tapped: (String) -> Void = { _ in }
    /// Text typed as it is, past the engine: a symbol picked, the number board's keypad, its side column.
    var typed: (String) -> Void = { _ in }
    /// The nine keys' digit ([asIs] false), or a letter of a long press to go in as it is.
    var nineTapped: (_ key: String, _ asIs: Bool) -> Void = { _, _ in }
    /// The [index]th of the nine keys' syllables shown, of list [id], picked.
    var syllablePicked: (_ index: Int, _ id: Int32) -> Void = { _, _ in }
    /// Pinyin by the nine keys: the letters board is nine.xml's.
    var nine = false {
        didSet { if nine != oldValue { rebuild() } }
    }
    /// Something typed: the nine keys' 1 shows 分词.
    var composing = false {
        didSet { if composing != oldValue && shownBoard == "Nine" { rebuild() } }
    }
    /// The nine keys' syllables for what is typed and their list's id: their side column, the marks when none.
    var syllables: (items: [String], id: Int32) = ([], 0) {
        didSet { if syllables != oldValue { showNineSide() } }
    }
    /// The board by Android's KeyboardWindow names: `Text` (the letters), `Symbol`, `Number`.
    var board = "Text" {
        didSet {
            guard board != oldValue else { return }
            shift = "none"
            if board == "Symbol" { symbols.open() }
            rebuild()
        }
    }

    /// Each punctuation key's mark as the engine types it now (BaseKeyboard.keysPunctuation): what the keys, their
    /// corners, bubbles and long presses show; none where keys type themselves.
    var punctuation: [String: String] = [:] {
        didSet { if punctuation != oldValue { rebuild(force: true) } }
    }

    /// The points above the view (the candidate bar) a long press's keys and a key's bubble may cover.
    var roomAbove: CGFloat = 0 {
        didSet { if roomAbove != oldValue { rebuild(force: true) } }
    }
    /// The theme's colours by name and the ground of the room above (its size; the keyboard's picture carried up under
    /// the bar), told with each scene shown.
    var barLook: ((_ colors: [String: UInt32], _ ground: CALayer) -> Void)?

    #if DEBUG
    // the tests' theme drawn, for them to see it was
    private var testTheme = "pixel"
    private var pictureSize = ""
    #endif
    private let theme: String?
    // the theme's directory, which its files are named in
    private let filesIn: String?
    private let layouts: [String: SceneLayout]
    private let painter: ScenePainter
    // the sizes told stay known to it: a later build measures only new texts
    private let measurer = SceneMeasurer()
    private var themes = ThemeCache<SceneTheme, ThemeFiles>()
    private var sceneTheme: (dark: Bool, theme: SceneTheme)? { themes.shown.map { ($0.dark, $0.theme) } }
    private var built: (size: CGSize, dark: Bool, shift: String, returnKey: UIReturnKeyType, board: String, locked: Bool,
                        composing: Bool, landscape: Bool)?
    private var scene: Scene?
    private var pressed: Int?
    private var repeating: Timer?
    private var shift = "none"
    private var lastShift = Date.distantPast
    // the scene's layers: the base's, one per key (redone alone when pressed), the slots'
    private let sceneLayer = CALayer()
    private var keyLayers: [CALayer] = []
    // the views the scene leaves its slots empty for: the symbol panel's two, the number board's side column
    private var slotViews: [UIView] = []
    private let symbols = SymbolPanel()
    private var shownCategories: [Int] = []
    // the grid's symbols as shown: a pick reorders the recently used, not the grid
    private var shownSymbols: (category: Int, items: [String]) = (0, [])
    private var slotColors: [String: UInt32] = [:]
    // the symbol panel's lock: locked, it stays after a pick (SymbolPanel.returnsAfterPick)
    private var locked = false
    // the long presses of the board as shifted now, by name; the env the last scene was built in, the popups' too
    private var lists: [String: KeyList] = [:]
    private var envJson = ""
    // the bubble or the long press's keys, over the keys and the bar
    private let popLayer = CALayer()
    private var popup: OpenPopup?
    private var longPress: Timer?
    private var downY: CGFloat = 0
    private var swiped = false
    private var fingers = Fingers<ObjectIdentifier>()

    // Backspace held: the first repeat after this, then one every repeatEvery
    private static let repeatAfter = 0.4
    private static let repeatEvery = 0.06
    // Android's double-tap timeout, Shift's double tap to lock
    private static let doubleTap = 0.3
    // the number board's keypad keys type themselves (KP_ keys never pick a candidate)
    private static let keypad = ["KP_Decimal": ".", "KP_Equal": "="]
    // ScrollDefaults' built-in lists of a `scroll` slot; the number board's is the only one a board here names
    private static let scrollLists = ["number": ["+", "-", "*", "/", "%", ",", ":", "(", ")", "#"]]
    // ScrollDefaults' nine side list, the idle nine keys' marks (typed through the engine), four a column
    private static let nineMarks = [",", ".", "?", "!", "…", "、", ":", "~", "@"], nineShow = 4
    // Android's PickerGridView.Density.Panel: 4 by 3 a screen, a longer symbol smaller; PickerSideUi's text
    private static let symbolLanes = 4, symbolRows = 3.0, symbolSize = 24.0, symbolLong = 0.6, sideSize = 15.0
    private static let sideRow = 44.0, sideFade = 153.0 / 255, scrollSize = 16.0
    // HarmonyOS's: a long press, a swipe up's way (pt); popups.rs's keys' least width, height and lift (pt)
    private static let longPressAfter = 0.3, swipeUp: CGFloat = 36
    private static let popupKeyMinWidth = 34.0, popupKeyHeight = 40.0, popupLift = 6.0
    // KeyDefaults' keys whose bubble shows what they commit (. not 。)
    private static let addressRoles: Set = ["slash", "at", "dot", "domain", "semicolon", "star"]

    override init(frame: CGRect) {
        let bundle = Bundle(for: SceneView.self)
        func text(_ name: String, _ ext: String) -> String? {
            bundle.url(forResource: name, withExtension: ext).flatMap { try? String(contentsOf: $0, encoding: .utf8) }
        }
        var themeDir: URL?
        #if DEBUG
        // the tests' themes until themes can be imported, put in the App Group by sim-test.sh: the one a test asks for
        // (test-themes/), else THEME_DIR's (theme/)
        let test = Shared.settings?.string(forKey: Shared.testThemeKey)
        themeDir = Shared.container?.appendingPathComponent(test.map { "test-themes/" + $0 } ?? "theme", isDirectory: true)
        #endif
        if let dir = themeDir,
           let t = try? String(contentsOf: dir.appendingPathComponent("theme.xml"), encoding: .utf8) {
            theme = t
            filesIn = dir.path + "/"
        } else {
            theme = text("pixel", "xml")
            filesIn = nil
        }
        var layouts: [String: SceneLayout] = [:]
        for (board, file) in [("Text", "qwerty"), ("Symbol", "symbols"), ("Number", "number"), ("Nine", "nine")] {
            layouts[board] = text(file, "xml").map { SceneLayout(layout: $0, fragments: [:]) }
        }
        self.layouts = layouts
        let icons = bundle.url(forResource: "youmo-engine-icons", withExtension: "json")
            .flatMap { try? Data(contentsOf: $0) }
            .flatMap { try? JSONDecoder().decode([String: SceneIcon].self, from: $0) }
        painter = ScenePainter(icons: icons ?? [:])
        super.init(frame: frame)
        #if DEBUG
        if filesIn != nil { testTheme = test ?? "theme" }
        #endif
        // two thumbs over each other: Fingers lets the first key go as the second comes down
        isMultipleTouchEnabled = true
        isOpaque = false
        layer.addSublayer(sceneLayer)
        // over the slots' views too, and out over the bar
        popLayer.zPosition = 1
        layer.addSublayer(popLayer)
        clipsToBounds = false
        if theme == nil || layouts.count < 4 { NSLog("youmo scene: the theme or layout is not in the bundle") }
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    private var scale: CGFloat { window?.screen.scale ?? traitCollection.displayScale }
    // the screen's turn: the keys' own box is wider than tall either way
    private var landscape: Bool { (window?.screen).map { $0.bounds.width > $0.bounds.height } ?? false }

    override func layoutSubviews() {
        super.layoutSubviews()
        rebuild()
    }

    override func traitCollectionDidChange(_ previous: UITraitCollection?) {
        super.traitCollectionDidChange(previous)
        rebuild()
    }

    // the letters board is the nine keys for pinyin where chosen
    private var shownBoard: String { board == "Text" && nine ? "Nine" : board }

    private func rebuild(force: Bool = false) {
        let dark = traitCollection.userInterfaceStyle == .dark
        let board = shownBoard
        // the 26 keys' composing is TextBoardState's, true only for its separator setting: not here
        let composing = board == "Nine" && self.composing
        guard bounds.width > 0, bounds.height > 0, let theme, let layout = layouts[board] else { return }
        // out of a window the screen's turn is not known; in one again, didMoveToWindow builds
        guard let screen = window?.screen else {
            if force { built = nil }
            return
        }
        // the first layout, before the system takes the keyboard's height, is the screen's: a picture that size is
        // tens of megabytes, for a board never seen
        if bounds.height > screen.bounds.height * 0.75 {
            if force { built = nil }
            return
        }
        let landscape = landscape
        if !force, let b = built, b.size == bounds.size, b.dark == dark, b.shift == shift, b.returnKey == returnKey,
           b.board == board, b.locked == locked, b.composing == composing,
           b.landscape == landscape { return }
        built = (bounds.size, dark, shift, returnKey, board, locked, composing, landscape)
        let look = Self.returnLook(returnKey)
        let s = scale
        var env: [String: Any] = [
            "width": Double(bounds.width * s), "height": Double(bounds.height * s), "density": Double(s), "dark": dark,
            "landscape": landscape,
            "shift": shift, "input": ["langKey": true, "ime": "pinyin", "composing": composing],
            "states": locked ? ["lock": ["locked"]] : [:],
            // TextKeyboard's comma and period, KeyState's punctuation
            "texts": ["imeName": "拼音", "back": "返回", "returnLabel": look.label, "returnIcon": look.icon,
                      "comma": punctuation[","] ?? ",", "period": punctuation["."] ?? ".", "punctuation": punctuation],
        ]
        if let marks = layout.marks(punctuation: punctuation)?.data(using: .utf8) {
            env["marks"] = try? JSONSerialization.jsonObject(with: marks)
        }
        guard let json = try? JSONSerialization.data(withJSONObject: env), let envJson = String(data: json, encoding: .utf8)
        else { return }
        let started = Date()
        if sceneTheme?.dark != dark {
            // the painter's hold on the shown files let go too, before the next are made
            painter.files = nil
            let filesIn = filesIn
            // no system colours: only Android's Material You theme names any
            themes.show(dark: dark, reading: {
                SceneTheme(text: theme, dark: $0, systemLight: [:], systemDark: [:], filesIn: filesIn)
            }, files: { filesIn == nil ? nil : ThemeFiles($0) })
            painter.files = themes.shown?.files
        }
        guard let t = sceneTheme?.theme else { return }
        self.envJson = envJson
        stopLongPress()
        closePopup()
        lists = Dictionary(layout.keyLists(caps: shift != "none").map { ($0.name, $0) }) { a, _ in a }
        do {
            // each round measures what the last left lacking, all at once
            for _ in 0..<32 {
                switch try SceneBytes.read(sceneBuild(theme: t, layout: layout, env: envJson, measurer: measurer)) {
                case let .scene(scene):
                    self.scene = scene
                    pressed = nil
                    show(scene)
                    placeSlots(scene)
                    barLook?(slotColors, barGround(scene, t))
                    updateAccessibility()
                    NSLog("youmo scene: %d keys in %.0f ms", scene.keys.count, Date().timeIntervalSince(started) * 1000)
                    return
                case let .problems(problems):
                    for p in problems { NSLog("youmo scene refused: %d %@", p.line, p.message) }
                    return
                case let .lacking(texts):
                    measurer.tell(sizes: texts.map(measured))
                }
            }
            NSLog("youmo scene: still lacking sizes after 32 rounds")
        } catch {
            NSLog("youmo scene: %@", String(describing: error))
        }
    }

    // the field's return key kinds by Android's ReturnKeyAppearance (an icon of the scene's, HarmonyOS's labels)
    private static func returnLook(_ k: UIReturnKeyType) -> (icon: String, label: String) {
        switch k {
        case .go, .route, .join, .continue: return ("go", "前往")
        case .google, .yahoo, .search: return ("search", "搜索")
        case .send: return ("send", "发送")
        case .next: return ("next", "下一项")
        case .done, .emergencyCall: return ("done", "完成")
        default: return ("enter", "换行")
        }
    }

    private func measured(_ t: Lacking) -> SceneSize {
        let line = ScenePainter.line(t.text, weight: t.weight, size: t.size, letterSpacing: t.letterSpacing,
                                     face: painter.files?.font(t.font, size: t.size))
        var ascent: CGFloat = 0, descent: CGFloat = 0, leading: CGFloat = 0
        let advance = CTLineGetTypographicBounds(line, &ascent, &descent, &leading)
        var ink = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
        if ink.isNull || ink.isInfinite { ink = .zero }
        // Core Text's y is up from the baseline; the scene's is down
        return SceneSize(
            text: t.text, font: t.font, weight: t.weight, size: t.size, letterSpacing: t.letterSpacing, advance: advance,
            inkLeft: ink.minX, inkTop: -ink.maxY, inkRight: ink.maxX, inkBottom: -ink.minY, top: -ascent, bottom: descent)
    }

    private func show(_ scene: Scene) {
        let started = Date()
        let top = Int((roomAbove * scale).rounded())
        painter.pictures.lay(painter.files?.picture, width: Int((bounds.width * scale).rounded()),
                             height: Int((bounds.height * scale).rounded()) + top, landscape: landscape)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        sceneLayer.frame = bounds
        popLayer.frame = bounds
        sceneLayer.sublayers = nil
        let s = Double(scale)
        painter.pictureTop = top
        painter.add(scene.base, to: sceneLayer, scale: s)
        keyLayers = scene.keys.map { k in
            let l = CALayer()
            l.frame = sceneLayer.bounds
            painter.add(k.ops(pressed: false), to: l, scale: s)
            sceneLayer.addSublayer(l)
            return l
        }
        for slot in scene.slots { painter.add(slot.ops, to: sceneLayer, scale: s) }
        CATransaction.commit()
        NSLog("youmo scene: laid out in %.1f ms", Date().timeIntervalSince(started) * 1000)
    }

    // Android's bar over its board: the keyboard's picture where the scene fills the keyboard with it (else the
    // background colour), then the bar's own ground over that, if any
    private func barGround(_ scene: Scene, _ t: SceneTheme) -> CALayer {
        let ground = CALayer()
        ground.frame = CGRect(x: 0, y: 0, width: bounds.width, height: roomAbove)
        ground.masksToBounds = true
        ground.backgroundColor = UIColor(argb: slotColors["background"] ?? 0).cgColor
        func picture(_ blurDp: Double?, _ brightness: Double?, _ over: Argb?) -> Bool {
            guard let (image, at) = painter.pictures.picture(blurDp: blurDp, brightness: brightness,
                                                             density: Double(scale)) else { return false }
            #if DEBUG
            pictureSize = "\(image.width)x\(image.height)"
            #endif
            let l = CALayer()
            l.contents = image
            l.frame = CGRect(x: at.minX / scale, y: at.minY / scale, width: at.width / scale, height: at.height / scale)
            ground.addSublayer(l)
            if let over { ground.addSublayer(Self.filled(ground.bounds, over)) }
            return true
        }
        for case let .picture(_, blurDp, brightness, over) in scene.base {
            _ = picture(blurDp, brightness, over)
            break
        }
        if let b = t.barBase(scenes: landscape ? ["landscape"] : []), !b.picture || !picture(b.blurDp, b.brightness, b.over) {
            ground.addSublayer(Self.filled(ground.bounds, b.color))
        }
        return ground
    }

    private static func filled(_ frame: CGRect, _ color: Argb) -> CALayer {
        let l = CALayer()
        l.frame = frame
        l.backgroundColor = UIColor(argb: color).cgColor
        return l
    }

    private func press(_ i: Int?) {
        guard let scene, i != pressed else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for (j, down) in [(pressed, false), (i, true)] {
            guard let j, j < keyLayers.count else { continue }
            keyLayers[j].sublayers = nil
            painter.add(scene.keys[j].ops(pressed: down), to: keyLayers[j], scale: Double(scale))
        }
        CATransaction.commit()
        pressed = i
    }

    // MARK: touch

    private func key(at p: CGPoint) -> Int? {
        let x = Double(p.x * scale), y = Double(p.y * scale)
        // a path's box stands for the path: the 26-key layout has none
        return scene?.keys.firstIndex { $0.hit.bounds.contains(x, y) }
    }

    override func willMove(toWindow newWindow: UIWindow?) {
        super.willMove(toWindow: newWindow)
        // the keyboard hidden: UIKit need not tell an extension's view its touches ended
        if newWindow == nil { letGo() }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        rebuild()
    }

    /// What a finger holds let go of, unacted: the field under it changed, or the keyboard went.
    func letGo() {
        _ = fingers.cancel()
        letGo(acting: false)
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        // two in one event: by time, then from the left, not the set's order
        for t in touches.sorted(by: { ($0.timestamp, $0.location(in: self).x) < ($1.timestamp, $1.location(in: self).x) }) {
            // a long press's list is the first finger's to choose from, as on Android: another finger does nothing
            if popup != nil { continue }
            if fingers.down(ObjectIdentifier(t)) { letGo(acting: true) }
            press(at: t.location(in: self))
        }
    }

    private func press(at p: CGPoint) {
        stopRepeat()
        stopLongPress()
        closePopup()
        press(key(at: p))
        downY = p.y
        swiped = false
        guard let i = pressed, let k = scene?.keys[i] else { return }
        // Backspace deletes on the press and repeats while held, as Android's
        if Self.name(k) == "backspace" {
            // a hold begun with something typed stops once that is deleted (Android's BackspaceHold)
            let typing = composing
            tapped("backspace")
            repeating = Timer.scheduledTimer(withTimeInterval: Self.repeatAfter, repeats: false) { [weak self] _ in
                self?.repeating = Timer.scheduledTimer(withTimeInterval: Self.repeatEvery, repeats: true) { _ in
                    guard let self else { return }
                    if typing && !self.composing { self.stopRepeat() } else { self.tapped("backspace") }
                }
            }
            return
        }
        showBubble(k, bubbleText(k))
        if list(of: k) != nil {
            longPress = Timer.scheduledTimer(withTimeInterval: Self.longPressAfter, repeats: false) { [weak self] _ in
                self?.longPress = nil
                self?.openPopup(i)
            }
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let t = touches.first(where: { fingers.holds(ObjectIdentifier($0)) }), let i = pressed,
              let k = scene?.keys[i] else { return }
        let p = t.location(in: self)
        if let grid = popup?.grid {
            let s = Double(scale)
            guard let at = popup?.focus.moveTo(Double(p.x) * s - grid.left, Double(p.y) * s - grid.top),
                  at != popup?.selected else { return }
            popup?.selected = at
            drawPopup()
            return
        }
        let first = first(of: k)
        let swiped = first != nil && downY - p.y > Self.swipeUp
        guard swiped != self.swiped else { return }
        self.swiped = swiped
        stopLongPress()
        showBubble(k, swiped ? first.map { previewOf(k, $0.text) } : bubbleText(k))
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        for t in touches where fingers.up(ObjectIdentifier(t)) { letGo(acting: true) }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        for t in touches where fingers.up(ObjectIdentifier(t)) { letGo(acting: false) }
    }

    // the held key let go of; [acting], as lifted: its popup's pick, its swipe's first, or the key itself
    private func letGo(acting: Bool) {
        stopRepeat()
        stopLongPress()
        let i = pressed, open = popup
        press(nil)
        closePopup()
        guard acting, let i, let k = scene?.keys[i] else { return }
        if let open {
            if open.selected != PopupFocus.cancelled { type(open.items[open.selected], commit: open.commits[open.selected]) }
            return
        }
        if swiped, let first = first(of: k) {
            type(first.text, commit: first.commit)
            return
        }
        act(k)
    }

    private func stopRepeat() {
        repeating?.invalidate()
        repeating = nil
    }

    private func stopLongPress() {
        longPress?.invalidate()
        longPress = nil
    }

    // MARK: popups

    // SceneBehavior's long press: a named key's is its built-in list, another's its layout's `<popup from="list">`;
    // Shift and the like act by name, not by a list
    private func list(of k: KeyNode) -> KeyList? {
        guard scene?.popups != false else { return nil }
        if let name = k.shortcut {
            guard let l = lists[name], !l.items.isEmpty else { return nil }
            return l
        }
        guard k.popupFrom == "list", !k.popupItems.isEmpty else { return nil }
        return KeyList(name: k.id, items: k.popupItems, commits: k.popupItems.map { _ in "key" }, row: 0, first: -1,
                       focus: 0)
    }

    // what a swipe up types: a named key's first, else its layout's swipe-up=
    private func first(of k: KeyNode) -> (text: String, commit: String)? {
        if let name = k.shortcut {
            guard let l = lists[name], l.first >= 0, Int(l.first) < l.items.count else { return nil }
            return (l.items[Int(l.first)], l.commits[Int(l.first)])
        }
        guard let up = k.actions["swipe-up"] else { return nil }
        return (up.hasPrefix("commit:") ? String(up.dropFirst("commit:".count)) : up, "key")
    }

    // SceneBehavior.content: a letter's face, another typing key's character
    private func bubbleText(_ k: KeyNode) -> String? {
        guard scene?.preview != false, KeyPopups.bubbles(k) else { return nil }
        if k.kind == "letter" { return k.label }
        return Self.name(k).map { previewOf(k, $0) } ?? k.label
    }

    // TextKeyboard.previewOf: a mark as the engine types it, but an address's keys show what they commit (. not 。)
    private func previewOf(_ k: KeyNode, _ text: String) -> String {
        text.count != 1 || Self.addressRoles.contains(k.role ?? "") ? text : punctuation[text] ?? text
    }

    /// What PopupKeyboardUi.onTrigger gives, through the engine or past it.
    private func type(_ text: String, commit: String) {
        // T9Keyboard.chosen: a nine key's letter goes in as it is, after the first candidate
        if shownBoard == "Nine", commit == "key", let c = text.first, text.count == 1, c.isASCII, c.isLetter || c.isNumber {
            nineTapped(text, true)
            return
        }
        switch KeyPopups.typed(text, commit: commit) {
        case .nothing: NSLog("youmo scene: the popup's %@ does nothing yet", commit)
        case let .key(k): tapped(k)
        case let .text(t): typed(t)
        }
        if shift == "once" {
            shift = "none"
            rebuild()
        }
    }

    /// The popup's answer, the sizes it lacked told first; nil when refused.
    private func ask(_ call: () -> Data) -> PopupAnswer? {
        do {
            for _ in 0..<32 {
                switch try SceneBytes.readPopup(call()) {
                case let .lacking(texts): measurer.tell(sizes: texts.map(measured))
                case let .problems(problems):
                    for p in problems { NSLog("youmo popup refused: %d %@", p.line, p.message) }
                    return nil
                case let answer: return answer
                }
            }
        } catch {
            NSLog("youmo popup: %@", String(describing: error))
        }
        return nil
    }

    // PopupComponent.place: centred over the key, kept inside the keyboard, its foot on the key's
    private func showBubble(_ k: KeyNode, _ text: String?) {
        clearPop()
        guard let text, !text.isEmpty, let t = sceneTheme?.theme else { return }
        let b = k.bounds
        guard case let .scene(bubble)? = ask({
            scenePreview(theme: t, env: envJson, measurer: measurer, text: text, keyWidth: b.width, size: nil)
        }) else { return }
        let width = Double(bounds.width * scale)
        let left = min(max(b.centerX - bubble.width / 2, 0), max(0, width - bubble.width))
        // an extension draws nothing above its view: a first row's bubble taller than the room over it comes down
        drawPop(bubble, left: left, top: max(b.bottom - bubble.height, -Double(roomAbove * scale)))
    }

    // PopupComponent.showKeyboard with PopupKeyboardUi: the list's keys over the key, the first under the finger
    private func openPopup(_ i: Int) {
        guard pressed == i, let scene, let t = sceneTheme?.theme, let list = list(of: scene.keys[i]) else { return }
        let s = Double(scale)
        let px = { (pt: Double) in (pt * s).rounded(.down) }
        let places = Places(row: Int(list.row), first: Int(list.first), focus: Int(list.focus), count: list.items.count)
        let outer = Box(left: 0, top: -Double(roomAbove) * s, right: Double(bounds.width) * s, bottom: Double(bounds.height) * s)
        let trigger = scene.keys[i].bounds
        let keyHeight = px(Self.popupKeyHeight), lift = px(Self.popupLift)
        // PopupComponent.explicitLabels: a key's mark as the engine types it (letters and digits are in no map)
        let labels = zip(list.items, list.commits).map { t, c in c == "key" ? punctuation[t] ?? t : t }
        var grid = PopupGrid(count: list.items.count, places: places, keyHeight: keyHeight, lift: lift, outer: outer,
                             trigger: trigger)
        guard case let .numbers(sizes)? = ask({
            scenePopupKeys(theme: t, env: envJson, measurer: measurer, labels: labels, columns: Int32(grid.columns),
                           room: outer.width, minWidth: px(Self.popupKeyMinWidth), height: keyHeight)
        }), sizes.count >= 3 else { return }
        grid.place(keyWidth: sizes[0], keyHeight: sizes[1], lift: lift, outer: outer, trigger: trigger)
        popup = OpenPopup(items: list.items, labels: labels, commits: list.commits, grid: grid,
                          focus: grid.focus(keyWidth: sizes[0], keyHeight: sizes[1], trigger: trigger), sizes: sizes,
                          selected: grid.opened)
        if !drawPopup() { closePopup() }
    }

    @discardableResult
    private func drawPopup() -> Bool {
        guard let p = popup, let t = sceneTheme?.theme, case let .scene(keys)? = ask({
            scenePopup(theme: t, env: envJson, measurer: measurer, labels: p.labels,
                       rows: p.grid.keyOrders.map { $0.map(Int32.init) }, width: p.sizes[0], height: p.sizes[1],
                       size: p.sizes[2], selected: Int32(p.selected))
        }) else { return false }
        drawPop(keys, left: p.grid.left, top: p.grid.top)
        return true
    }

    private func closePopup() {
        popup = nil
        clearPop()
    }

    private func clearPop() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        popLayer.sublayers = nil
        CATransaction.commit()
    }

    private func drawPop(_ scene: Scene, left: Double, top: Double) {
        let s = Double(scale)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        popLayer.sublayers = nil
        let l = CALayer()
        l.frame = CGRect(x: left / s, y: top / s, width: scene.width / s, height: scene.height / s)
        painter.add(scene.base, to: l, scale: s)
        for k in scene.keys { painter.add(k.ops(pressed: false), to: l, scale: s) }
        popLayer.addSublayer(l)
        CATransaction.commit()
    }

    /// What Android's TextKeyboard does with a key's send, for what this board has.
    private func act(_ k: KeyNode) {
        let send = k.actions["send"] ?? ""
        if send == "caps" || send == "caps:lock" {
            let now = Date()
            let twice = k.actions["double-tap"]
            let double = twice != nil && now.timeIntervalSince(lastShift) <= Self.doubleTap
            lastShift = double ? .distantPast : now
            if (double ? twice : send) == "caps:lock" {
                shift = shift == "lock" ? "none" : "lock"
            } else {
                shift = shift == "none" ? "once" : "none"
            }
            rebuild()
            return
        }
        lastShift = .distantPast
        if k.role == "reset" {
            tapped("retype")
            return
        }
        if send == "panel-lock" {
            locked.toggle()
            rebuild()
            return
        }
        if send.hasPrefix("layout:") || send == "panel-back" {
            let to = send == "panel-back" ? "Text" : String(send.dropFirst("layout:".count))
            if layouts[to] != nil { board = to }
            return
        }
        if send.hasPrefix("sym:KP_") {
            let k = String(send.dropFirst("sym:".count))
            typed(Self.keypad[k] ?? String(k.dropFirst("KP_".count)))
            return
        }
        guard let name = Self.name(k) else {
            if !send.isEmpty { tapped(send) }
            return
        }
        if name == "backspace" { return }
        if shownBoard == "Nine", name.count == 1, name >= "0", name <= "9" {
            nineTapped(name, false)
            return
        }
        if name.count == 1, name >= "a", name <= "z", shift != "none" {
            tapped(name.uppercased())
            if shift == "once" {
                shift = "none"
                rebuild()
            }
            return
        }
        tapped(name)
    }

    /// The typing name of a key that types: a letter or mark, Backspace, Space, Enter.
    static func name(_ k: KeyNode) -> String? {
        if let role = k.role, ["backspace", "space", "enter"].contains(role) { return role }
        if k.role == "confirm" { return "enter" }
        let send = k.actions["send"] ?? ""
        switch send {
        case "sym:BackSpace": return "backspace"
        case "sym:space": return "space"
        case "sym:Return": return "enter"
        default: break
        }
        let sent = send.hasPrefix("commit:") ? String(send.dropFirst("commit:".count)) : send
        return sent.count == 1 ? sent : nil
    }

    // MARK: slots

    private func placeSlots(_ scene: Scene) {
        // the same symbols in a grid made anew (the lock, the system's dark) stay scrolled where they were
        let last = slotViews.count == 2 ? slotViews.last as? SlotList : nil
        let lastSymbols = shownSymbols
        slotViews.forEach { $0.removeFromSuperview() }
        slotViews = []
        slotColors = sceneTheme?.theme.colors() ?? [:]
        let s = scale
        func frame(_ slot: SlotNode?) -> CGRect? {
            slot.map { CGRect(x: $0.bounds.left / s, y: $0.bounds.top / s, width: $0.bounds.width / s, height: $0.bounds.height / s) }
        }
        if let side = frame(scene.slots.first { $0.kind == "symbol-categories" }),
           let grid = frame(scene.slots.first { $0.kind == "symbol-grid" }) {
            let categories = SlotList(frame: side, lanes: 1, rowHeight: Self.sideRow)
            categories.backgroundColor = color("bar")
            categories.picked = { [weak self] j in
                guard let self else { return }
                symbols.select(shownCategories[j])
                showCategories()
                showSymbols()
            }
            let list = SlotList(frame: grid, lanes: Self.symbolLanes, rowHeight: grid.height / Self.symbolRows)
            list.backgroundColor = color("keyboard")
            list.accessibilityIdentifier = "symbols"
            list.pressed = color("keyPressHighlight")
            list.picked = { [weak self] j in self?.pick(j) }
            slotViews = [categories, list]
            showCategories()
            if let last, lastSymbols.category == symbols.selected {
                showSymbols(lastSymbols.items)
                list.row = last.row
            } else {
                showSymbols()
            }
        }
        if let slot = scene.slots.first(where: { $0.kind == "scroll" && Self.scrollLists[$0.list ?? ""] != nil }),
           let items = Self.scrollLists[slot.list ?? ""], let at = frame(slot) {
            let column = SlotList(frame: at, lanes: 1, rowHeight: at.height / CGFloat(max(1, slot.show)))
            column.pressed = color("keyPressHighlight")
            column.show(items.map { SlotList.Item(text: $0, id: "scroll-\($0)", size: Self.scrollSize, color: color("altKeyText")) })
            column.picked = { [weak self] j in self?.typed(items[j]) }
            slotViews = [column]
        }
        if let slot = scene.slots.first(where: { $0.kind == "nine-side" }), let at = frame(slot) {
            let column = SlotList(frame: at, lanes: 1, rowHeight: at.height / CGFloat(Self.nineShow))
            column.pressed = color("keyPressHighlight")
            column.picked = { [weak self] j in self?.nineSidePicked(j) }
            slotViews = [column]
            showNineSide(column)
        }
        slotViews.forEach(addSubview)
    }

    // Android's ScrollColumn on the nine side: the syllables offered while typing, the marks else
    private var nineSideItems: [String] { composing && !syllables.items.isEmpty ? syllables.items : Self.nineMarks }

    private func showNineSide(_ column: SlotList? = nil) {
        guard shownBoard == "Nine", let list = column ?? slotViews.first as? SlotList else { return }
        let marks = composing && !syllables.items.isEmpty ? [:] : punctuation
        list.show(nineSideItems.enumerated().map { i, t in
            SlotList.Item(text: marks[t] ?? t, id: "nine-side-\(i)", size: Self.scrollSize, color: color("keyText"))
        })
    }

    private func nineSidePicked(_ j: Int) {
        let items = nineSideItems
        guard items.indices.contains(j) else { return }
        if composing && !syllables.items.isEmpty {
            syllablePicked(j, syllables.id)
        } else {
            tapped(items[j])
        }
    }

    private func color(_ name: String, _ alpha: CGFloat? = nil) -> UIColor {
        let c = UIColor(argb: slotColors[name] ?? 0xFF80_8080)
        return alpha.map { c.withAlphaComponent($0) } ?? c
    }

    // Android's PickerSideUi: the categories in words down the side, the one shown in the keyboard's colour as its tab
    private func showCategories() {
        guard let list = slotViews.first as? SlotList else { return }
        shownCategories = symbols.categories.indices.filter { symbols.shows($0) }
        list.show(shownCategories.map { i in
            let on = i == symbols.selected
            return SlotList.Item(
                text: symbols.categories[i].name, id: "category-\(symbols.categories[i].id)", size: Self.sideSize, bold: on,
                color: color("keyText", on ? nil : Self.sideFade), background: on ? color("keyboard") : .clear)
        }, keepOffset: true)
    }

    private func showSymbols(_ kept: [String]? = nil) {
        guard slotViews.count == 2, let list = slotViews.last as? SlotList else { return }
        shownSymbols = (symbols.selected, kept ?? symbols.symbols(symbols.selected))
        list.show(shownSymbols.items.map {
            SlotList.Item(text: $0, id: "symbol-\($0)", size: Self.symbolSize * ($0.unicodeScalars.count > 1 ? Self.symbolLong : 1),
                          color: color("keyText"))
        })
    }

    private func pick(_ j: Int) {
        let shown = shownSymbols.items
        guard shown.indices.contains(j) else { return }
        symbols.use(shown[j])
        typed(shown[j])
        // locked, the panel stays: the recently used are there to go to now
        if locked { showCategories() } else { board = "Text" }
    }

    // MARK: accessibility (VoiceOver, and the UI tests' `key-<name>`)

    private func updateAccessibility() {
        guard let scene else { return }
        let s = scale
        accessibilityElements = scene.keys.map { k in
            let e = UIAccessibilityElement(accessibilityContainer: self)
            let b = k.bounds
            e.accessibilityFrameInContainerSpace = CGRect(x: b.left / s, y: b.top / s, width: b.width / s, height: b.height / s)
            e.accessibilityLabel = k.a11y.isEmpty ? (k.label ?? k.id) : k.a11y
            e.accessibilityTraits = [.button, .keyboardKey]
            let name = Self.name(k).map { ["." : "period", ",": "comma"][$0] ?? $0 } ?? k.id
            e.accessibilityIdentifier = "key-\(name)"
            #if DEBUG
            if name == "space" {
                e.accessibilityValue = "\(testTheme) \(landscape ? "landscape" : "portrait") \(pictureSize)"
            }
            #endif
            return e
        } + slotViews
    }
}

extension UIColor {
    convenience init(argb: UInt32) {
        let c = { (shift: UInt32) in CGFloat((argb >> shift) & 0xFF) / 255 }
        self.init(red: c(16), green: c(8), blue: c(0), alpha: c(24))
    }
}

// a long press's keys as shown: its items, where they are, the finger's focus and the keys' width, height, text size
private struct OpenPopup {
    var items: [String]
    var labels: [String]
    var commits: [String]
    var grid: PopupGrid
    var focus: PopupFocus
    var sizes: [Double]
    var selected: Int
}
