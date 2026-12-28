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
    /// [touch]: where the finger was, for a letter or a nine key.
    var tapped: (_ name: String, _ touch: KeyTouch?) -> Void = { _, _ in }
    /// What a key's swipe, slide or glide asks of the field.
    var gesture: (KeyGesture) -> Void = { _ in }
    /// The input methods' key held.
    var langHeld: () -> Void = {}
    /// The phone has no switch key of its own under the keyboard (`needsInputModeSwitchKey`): 🌐 stays, set off or not.
    var needsLangKey = false {
        didSet { if needsLangKey != oldValue { rebuild() } }
    }
    private var langKey: Bool { needsLangKey || touches.settings.langKey }
    /// The letters' board is back after another, its Shift off.
    var lettersBack: () -> Void = {}
    /// A finger is on the keys, or none now.
    var touching: (Bool) -> Void = { _ in }
    /// Text typed as it is, past the engine: a symbol picked, the number board's keypad, its side column.
    var typed: (String) -> Void = { _ in }
    /// What a key does, in place of [act]: the bar's number row, whose keys are not this view's to answer for.
    var acts: ((KeyNode, String, KeyTouch?) -> Void)?
    /// A press of a letter keyboard past the full one ([letterKeys]).
    var boardSent: (_ sent: BoardSent, _ touch: KeyTouch?) -> Void = { _, _ in }
    /// The nine keys' 1's mark, in place of [boardSent].
    var oneSent: (_ sent: BoardSent) -> Void = { _ in }
    /// A column's list changed, in place of reading the settings again.
    var listsStored: (() -> Void)?
    /// A key other than 1 acts.
    var otherKey: () -> Void = {}
    /// The keys of the letters' keyboard where it is one past the full one; nil where its keys type themselves.
    var letterKeys: LetterKeys? {
        didSet { typingChars = scene.flatMap(chars) }
    }
    /// The table typed with as the keys show it now, on the keyboard [letters]; nil for another input method.
    func tableShown(letters: String) -> TableBoard? {
        Typing.shared.table(compact: compact, shown: letters, own: letterKeys?.ownGroups().isEmpty == false)
    }
    /// English's nine keys guess the word.
    var spells = false
    /// [letterKeys]' typing character of each key drawn, for the taps between neighbours.
    private(set) var typingChars: [String]?
    /// The [index]th of the nine keys' syllables shown, of list [id], picked.
    var syllablePicked: (_ index: Int, _ id: Int32) -> Void = { _, _ in }
    /// What is typed with, which the letters' board follows; [table]: its keys' labels, where it is one.
    struct Method: Equatable {
        var im = InputMethod.pinyin
        var scheme = ""
        /// What 双拼's scheme has on each key, by a layout's binding (`sp-hint:q`).
        var hints: [String: String] = [:]
        /// The keyboard chosen for [im], by `Layout`'s name.
        var letters = "Text"
        var field = "text"
        var table: TableBoard?
    }
    var method = Method() {
        didSet {
            guard method != oldValue else { return }
            looked = nil
            if method.im != oldValue.im {
                sentence.changed()
                shift = "none"
            }
            letGo()
            rebuild(force: true)
        }
    }
    /// Something typed: 分词 in Shift's place or on the nine keys' 1, a table's 确定, Return's own face.
    var composing = false {
        didSet {
            // each report, the same or not: a letter tapped counts as typing till its report comes. English's word is
            // preedit here but no code area on Android, whose guard leaves English alone: so the guard's here too
            touches.typed(composing && !Typing.shared.english)
            guard composing != oldValue else { return }
            looked = nil
            rebuild()
        }
    }
    /// The nine keys' syllables for what is typed and their list's id: their side column, the marks when none.
    var syllables: (items: [String], id: Int32, said: [String]) = ([], 0, []) {
        didSet { if syllables != oldValue { columns.filter(\.nine).forEach(fill) } }
    }
    /// The board by Android's KeyboardWindow names: `Text` (the letters), `Symbol`, `Number`.
    var board = "Text" {
        didSet {
            guard board != oldValue else { return }
            sentence.changed()
            shift = "none"
            atOnce {
                if board == "Symbol" { symbols.open() }
                panels?.boardChanged(board)
                if ["Text", "Number"].contains(board), board != beneath {
                    beneath = board
                    Self.numberPad.shown(numberPad: board == "Number", byUser: true)
                }
                letGo()
                rebuild()
                if board == "Text" { lettersBack() }
            }
        }
    }

    /// The bar's row of digits in a password, a view of its own ([KeyboardPanels]).
    static let numberRow = "NumberRow"
    /// 宽屏时窄键盘旁边's, views of their own too ([SplitKeyboard]).
    static let widePad = "wide-pad", wideColumns = "wide-columns"

    /// The keys a panel is over, `Text` or `Number`, which 返回 shows again.
    private(set) var beneath = "Text"
    /// 数字键盘 kept from field to field, and its lock: past this showing.
    static var numberPad = StickyPad()

    /// The field's own board is the number board (NumberPad.of).
    private(set) var ownPad = false

    /// A field starts: the number board where it has one ([own]) or it was kept over a [plain] field.
    func fieldStarted(plain: Bool, own: Bool, document: String?, kind: String) {
        ownPad = own
        let kept = Self.numberPad.fieldStarted(plain: plain, ownPad: own, document: document, kind: kind)
        beneath = own || kept ? "Number" : "Text"
        startsFields = true
        if Self.numberPad.sameField() { columnsAgain() } else { columnsToStart() }
        board = beneath
        touches.feedback.themeSounds.fieldStarted()
    }

    /// 返回 held on the number board.
    func toggleNumberLock() {
        Self.numberPad.toggleLock()
        rebuild(force: true)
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
    /// The theme's colours by name and the ground of the room above (its size), told with each scene shown.
    var barLook: ((_ colors: [String: UInt32], _ ground: CALayer) -> Void)?

    #if DEBUG
    // the tests' theme drawn, for them to see it was
    private var shownTheme = "pixel"
    private static var alive = 0
    deinit { Self.alive -= 1 }
    #endif
    // by the system's dark; one that cannot be drawn leaves the built-in (brokenTheme)
    private var sources: [Bool: ThemeSource] = [:]
    private var brokenTheme = false
    // by the system's dark too, whose theme may be another
    private var brokenBoards: [Bool: Set<String>] = [:]
    private let layouts = SceneSources.shared.layouts
    let painter: ScenePainter
    // the sizes told stay known to it: a later build measures only new texts
    private(set) var measurer = SceneMeasurer()
    private var scenesKept = KeptScenes<SceneTheme, SceneLayout, Scene>()
    private var themes = ThemeCache<SceneTheme, ThemeFiles>()
    private let drawGuard = SceneSources.shared.drawGuard
    // this view's mark is the guard's, not drawn yet: the guard is shared, and a view going clears its own mark alone
    private var marked = false
    /// 九键's 按键字母 by digit, as the setting was at the last build: drawn and typed so.
    var nineKeyLetters: [String: String] = [:]
    var nineKeyText: String?
    var sceneTheme: (dark: Bool, theme: SceneTheme)? { themes.shown.map { ($0.dark, $0.theme) } }
    private var built: (size: CGSize, dark: Bool, shift: String, returnKey: UIReturnKeyType, board: String, locked: Bool,
                        composing: Bool, landscape: Bool, langKey: Bool, split: Bool)?
    private(set) var scene: Scene?
    /// The fingers on the keys.
    private(set) lazy var touches = SceneTouches(self)
    private var shift = "none"
    private let sentence = SentenceShift()
    // the scene's layers: the base's, one per key (redone alone when pressed), the slots'
    private let sceneLayer = CALayer()
    // the keys and the slots' marks over the ground, moved as one by 单手模式
    private let boardLayer = CALayer()
    private var keyLayers: [CALayer] = []
    // the views the scene leaves its slots empty for: the symbol panel's two, the number board's side column
    private var slotViews: [UIView] = []
    private var symbolSide: SlotList?, symbolGrid: SlotList?
    private var columns: [Column] = []
    // what each column showed and how far down, past its keyboard's going
    private var columnPlaces: [String: (shows: String, row: CGFloat)] = [:]
    // the same past the controller's going, each showing being another: the keys' alone, not a pad's beside them
    private static var columnsLeft: [String: (shows: String, row: CGFloat)] = [:]
    private var startsFields = false
    private var columnIcons: [String: UIImage] = [:]
    private static let mostIcons = 24
    private var columnMenuView: ColumnMenuView?
    private var columnMenuOn: Column?
    private let symbols = SymbolPanel(store: Shared.settings) { Shared.useHabits }
    /// What is used in this field may be among the recently used.
    var keepsRecent: () -> Bool = { true }
    /// The boards with a panel: their views and their keys' states.
    weak var panels: KeyboardPanels?
    /// Where a column's menu goes on a view that is no board of the panels': [SplitKeyboard]'s side.
    weak var menuPanels: KeyboardPanels?
    func statesChanged() { rebuild(force: true) }
    private var shownCategories: [Int] = []
    // the grid's symbols as shown: a pick reorders the recently used, not the grid
    private var shownSymbols: (category: Int, items: [String]) = (0, [])
    private var slotColors: [String: UInt32] = [:]
    // the symbol panel's lock: locked, it stays after a pick (SymbolPanel.returnsAfterPick)
    private var symbolsLocked: Bool {
        get { Shared.settings?.bool(forKey: "symbol_panel_locked") ?? false }
        set { Shared.settings?.set(newValue, forKey: "symbol_panel_locked") }
    }
    private var locked: Bool { board == "Number" ? Self.numberPad.locked() : symbolsLocked }
    // the long presses of the board as shifted now, by name; the env the last scene was built in, the popups' too
    private(set) var lists: [String: KeyList] = [:]
    private(set) var envJson = ""
    // the nine keys' 1 as last drawn
    private var nineOneMarks: [String] = []
    /// The bubbles, the long press's keys and a glide's line, over the keys and the bar.
    let popLayer = CALayer()
    /// The theme's ripples and particles, over the keys.
    let effects = KeyEffects()

    // the number board's keypad keys type themselves
    private static let keypad = ["KP_Decimal": ".", "KP_Equal": "="]
    // ScrollDefaults' nine side list, the idle nine keys' marks (typed through the engine), four a column
    private static let nineShow = 4
    // Android's PickerGridView.Density.Panel: 4 by 3 a screen, a longer symbol smaller; PickerSideUi's text
    private static let symbolLanes = 4, symbolRows = 3.0, symbolSize = 24.0, symbolLong = 0.6, sideSize = 15.0
    // from so many characters (`https://`) a symbol takes two cells, as Android's
    private static let symbolWide = 8
    private static let sideRow = 44.0, sideFade = 153.0 / 255, scrollSize = 16.0, columnIcon = 24.0
    /// 键盘高度 紧凑's smaller text and no corner marks; 大小与样式's key style over the theme's (JSON).
    var compact = false {
        didSet { if compact != oldValue { rebuild(force: true) } }
    }
    var keyStyleJson: String? {
        didSet { if keyStyleJson != oldValue { rebuild(force: true) } }
    }
    /// 单手模式: full, left or right.
    var oneHanded = "full" {
        didSet { if oneHanded != oldValue { rebuild(force: true) } }
    }
    private(set) lazy var hands = OneHanded(self)
    /// What holds these keys; nil for the keys beside them and the bar's.
    var split: SplitKeyboard? { (superview as? SplitKeyboard).flatMap { $0.side === self ? nil : $0 } }
    /// 中文键盘字母大小写 (Shared.letterCase).
    var letterCase = "shift" {
        didSet { if letterCase != oldValue { rebuild(force: true) } }
    }

    override init(frame: CGRect) {
        painter = ScenePainter(icons: SceneSources.shared.icons)
        super.init(frame: frame)
        #if DEBUG
        Self.alive += 1
        #endif
        isMultipleTouchEnabled = true
        isOpaque = false
        layer.addSublayer(sceneLayer)
        layer.addSublayer(effects.layer)
        // over the slots' views too, and out over the bar
        popLayer.zPosition = 1
        layer.addSublayer(popLayer)
        clipsToBounds = false
        if layouts.count < 6 { NSLog("youmo scene: a layout is not in the bundle") }
    }

    private func source(systemDark: Bool) -> ThemeSource? {
        if let kept = sources[systemDark] { return kept }
        let packs = Bundle(for: SceneView.self).url(forResource: "themes", withExtension: nil)
        var source = brokenTheme ? ThemeSource.builtIn("pixel", dark: systemDark, packs: packs)
            : ThemeSource.shown(systemDark: systemDark, packs: packs)
        #if DEBUG
        // the tests' themes, put in the App Group by sim-test.sh: the one a test asks for (test-themes/), else
        // THEME_DIR's (theme/)
        let test = Shared.settings?.string(forKey: Shared.testThemeKey)
        let dir = Shared.container?.appendingPathComponent(test.map { "test-themes/" + $0 } ?? "theme", isDirectory: true)
        if let t = dir.flatMap({ ThemeSource.read($0, dark: systemDark) }) { source = t }
        shownTheme = source?.user ?? source?.filesIn.map { URL(fileURLWithPath: $0).lastPathComponent } ?? "pixel"
        #endif
        sources[systemDark] = source
        return source
    }

    /// The app changed the theme, or the settings that choose it.
    func themeChanged() {
        split?.side?.themeChanged()
        brokenTheme = false
        brokenBoards = [:]
        dropTheme()
        columnsToStart()
        rebuild(force: true)
    }

    private func dropTheme() {
        sources = [:]
        painter.files = nil
        effects.stop()
        themes = ThemeCache()
        // another theme's font of the same name has other sizes
        measurer = SceneMeasurer()
        scenesKept = KeptScenes()
        SceneSources.shared.dropThemes()
    }

    // the scene just laid out is on the screen: past Core Animation's own commit, an observer of order 2000000
    private func drewAfterCommit() {
        let o = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, false, 2_000_001) {
            [weak self, drawGuard] _, _ in
            drawGuard?.drew()
            self?.marked = false
            UserLayouts.shared.drew()
        }
        CFRunLoopAddObserver(CFRunLoopGetMain(), o, .commonModes)
    }

    /// The keyboard or its host goes: what a finger holds is let go of, and the process may end at any moment, which is
    /// not the doing of a theme not yet on the screen.
    func leaves() {
        letGo()
        closeColumnMenu()
        // begun anew when shown again
        let layout = UserLayouts.shared.hidden()
        let unmarked = marked && drawGuard?.hidden() == true
        marked = false
        if unmarked || layout { built = nil }
        // after: whether the user's layouts were hidden is told once
        split?.side?.leaves()
    }

    func memoryShort() {
        split?.side?.memoryShort()
        scenesKept = KeptScenes()
        painter.files?.letGoOfUnshown()
        effects.stop()
        touches.feedback.themeSounds.memoryShort()
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    var scale: CGFloat { window?.screen.scale ?? traitCollection.displayScale }
    // the screen's turn: the keys' own box is wider than tall either way
    private var landscape: Bool { (window?.screen).map { $0.bounds.width > $0.bounds.height } ?? false }

    override func layoutSubviews() {
        super.layoutSubviews()
        hands.layout()
        rebuild()
    }

    override func traitCollectionDidChange(_ previous: UITraitCollection?) {
        super.traitCollectionDidChange(previous)
        rebuild()
    }

    // asked by every touch's move and key: one call to Rust till [method] or [composing] change, which drop it
    private var looked: Letters?
    private var look: Letters {
        if let looked { return looked }
        let l = letters(im: method.im, scheme: method.scheme, shown: method.letters, composing: composing)
        looked = l
        return l
    }
    /// The letters' syllables are in the code row, not in a column of theirs.
    var rowSyllables: Bool { look.rowSyllables }
    /// Letters and digits on the keys shown are an input method's codes.
    var lettersAreCodes: Bool { ["Nine", "Stroke"].contains(shownBoard) }
    var colors: [String: UInt32] { slotColors }

    // the letters' board is the input method's own
    var shownBoard: String { board == "Text" ? look.board : board }
    /// The letters' board, shown or under a panel.
    var lettersBoard: String { look.board }
    /// What a keyboard's ground is drawn of, the lowest first.
    var groundColors: [CGColor] {
        var over: Argb?
        for case let .picture(_, _, _, o?) in scene?.base ?? [] { over = o }
        return [slotColors["background"], over].compactMap { $0.map { UIColor(argb: $0).cgColor } }
    }

    /// English's Shift at a sentence's start: [wants] the field wants a capital here.
    func startSentence(_ wants: Bool) {
        guard ["Text", "EnglishNine"].contains(shownBoard) else { return }
        let next = sentence.next(shift: shift, wants: wants)
        if next != shift {
            shift = next
            rebuild()
        }
    }

    /// The user's layouts may be others now.
    func layoutsChanged() { rebuild() }

    /// The keys' corners are others.
    func marksChanged() { rebuild(force: true) }

    /// What of the keys, the columns and the popups is of variables, and the bar's and the panels'.
    let live = LiveVariables()
    /// A panel is over the keys.
    var covered = false {
        didSet {
            guard covered != oldValue else { return }
            tellCorners(corners?.clock ?? 0)
            columns.forEach(tell)
        }
    }
    // what the keys drawn are built again from as a corner's variables turn: all but the marks, and those at a time
    private var corners: (layout: SceneLayout, env: [String: Any], marks: (Int64) -> Any?, templates: [String], clock: Int64)?

    private func tellCorners(_ clock: Int64) {
        live.show("keys", covered ? [] : corners?.templates ?? [], clock: clock) { [weak self] in self?.turnCorners() }
    }

    // the keys whose corner says another, and no other: no size nor place is another
    private func turnCorners() {
        guard let c = corners, let t = sceneTheme?.theme, let was = scene else { return }
        let clock = LiveVariables.clock()
        let marks = c.marks(clock)
        guard let json = Self.json(c.env, marks: marks), let now = try? made(t, c.layout, json), now.keys.count == was.keys.count
        else { return rebuild(force: true) }
        envJson = json
        let texts = { (m: Any?) in (m as? [String: Any])?["shortcuts"] as? [String: NSObject] ?? [:] }
        let (old, new) = (texts(c.marks(c.clock)), texts(marks))
        for (i, k) in now.keys.enumerated() {
            guard let name = k.shortcut, ["up", "down", "left", "right"].contains(where: { old["\(name):\($0)"] != new["\(name):\($0)"] }) else { continue }
            scene?.keys[i] = k
            face(key: i, pressed: touches.turned(key: i, k))
            #if DEBUG
            cornersTurned.append(name)
            #endif
        }
        corners?.clock = clock
        tellCorners(clock)
    }

    #if DEBUG
    /// The keys drawn again as time went on, the tests'.
    private(set) var cornersTurned: [String] = []
    #endif

    private static func json(_ env: [String: Any], marks: Any?) -> String? {
        var env = env
        env["marks"] = marks
        // in one order: the same env is the same text, which [scenesKept] knows a scene by
        return (try? JSONSerialization.data(withJSONObject: env, options: .sortedKeys)).flatMap { String(data: $0, encoding: .utf8) }
    }

    private func made(_ t: SceneTheme, _ layout: SceneLayout, _ env: String) throws -> Scene {
        try SceneRounds.scene {
            try SceneBytes.read(sceneBuild(theme: t, layout: layout, env: env, measurer: measurer))
        } tell: { measurer.tell(sizes: $0.map(painter.measured)) }
    }

    #if DEBUG
    /// The builds, and the scenes made for them rather than kept, for the tests.
    private(set) var counts = (built: 0, made: 0)
    #endif

    private var changing = 0
    // whether a build was asked for in [atOnce], and forced
    private var wanted: Bool?

    /// Several of the keys' settings changed in [change] and built once, at its end: the scene drawn is the last one till
    /// then.
    func atOnce(_ change: () -> Void) {
        changing += 1
        change()
        changing -= 1
        guard changing == 0, let force = wanted else { return }
        wanted = nil
        rebuild(force: force)
    }

    private func rebuild(force: Bool = false) {
        guard changing == 0 else {
            wanted = force || wanted == true
            return
        }
        split?.arrange()
        let halves = split?.halves == true
        let dark = traitCollection.userInterfaceStyle == .dark
        let look = look
        let board = self.board == "Text" ? look.board : self.board
        let composing = self.composing
        let own = UserLayouts.shared.drawn(board, im: method.im)
        guard bounds.width > 0, bounds.height > 0, let source = source(systemDark: dark) else { return }
        guard let apps = own?.layout ?? layouts[board] else { return }
        // the theme's own board, where it brings one and a scene could be made of it
        let ofTheme = own == nil && brokenBoards[dark]?.contains(board) != true
        let drawnAs = own.map { "\(board) \($0.key)" } ?? (ofTheme ? board + " of the theme" : board)
        // out of a window the screen's turn is not known; in one again, didMoveToWindow builds
        guard let screen = window?.screen else {
            if force { built = nil }
            return
        }
        // the first layout, before the system takes the keyboard's height, is the screen's: work for a board never seen
        if bounds.height > screen.bounds.height * 0.75 {
            if force { built = nil }
            return
        }
        let landscape = landscape
        if !force, let b = built, b.size == bounds.size, b.dark == dark, b.shift == shift, b.returnKey == returnKey,
           b.board == drawnAs, b.locked == locked, b.composing == composing,
           b.landscape == landscape, b.langKey == langKey, b.split == halves, !board.hasSuffix("Nine") || nineKeyText == Shared.nineLetters { return }
        // the fingers' places are the last size's
        if let b = built, b.size != bounds.size { letGo() }
        // turned, or in the other colours: as Android's keys made anew
        if let b = built, b.size.width != bounds.width || b.dark != dark { columnsToStart() }
        if built?.size != bounds.size || built?.board != drawnAs { painter.files?.letGoOfTinted() }
        built = (bounds.size, dark, shift, returnKey, drawnAs, locked, composing, landscape, langKey, halves)
        // keys beside the letters' draw no layout of the user's: the letters' mark is not theirs to clear
        let firstOfLayout = acts == nil && UserLayouts.shared.begin(own)
        let first = source.key.map { drawGuard?.begin(key: $0, landscape: landscape) ?? false } ?? false
        if source.key == nil, marked { _ = drawGuard?.hidden() }
        marked = first
        #if DEBUG
        if source.key != nil, Shared.settings?.bool(forKey: Shared.testThemeEndsKey) == true { _exit(1) }
        #endif
        let brought = ofTheme ? SceneSources.shared.layout(board, of: source) : nil
        let layout = brought ?? apps
        // ReturnKeyDrawableComponent: plain Return while something is typed
        let returns = Self.returnLook(composing ? .default : returnKey)
        let s = scale
        let keys = touches.settings, caps = shift != "none", clock = LiveVariables.clock()
        lists = Dictionary(layout.keyLists(caps: caps, semicolon: board == "Text" && look.semicolon, split: halves).map { ($0.name, $0) }) { a, _ in a }
        for l in layout.userKeyLists(caps: caps, lists: keys.keyLists, punctuation: punctuation, clock: clock) { lists[l.name] = l }
        let table = self.board == "Text" ? method.table : nil
        let labelled = table?.labels.isEmpty == false
        var input: [String: Any] = ["langKey": langKey, "ime": look.ime, "composing": look.composing, "field": method.field]
        if board == "Number" { input["pad"] = "full" }
        let on = [keys.up, keys.down, keys.left && !keys.glide, keys.right && !keys.glide]
        // a key set to press `;` or `*` stands for the key of it
        let pressed = board == "Text" && (look.semicolon || look.ime == "table")
            ? layout.pressed(swipes: keys.keySwipes, lists: keys.keyLists, on: on) : ""
        if look.semicolon, !pressed.contains(";") { input["schemeTypes"] = ["semicolon"] }
        if look.ime == "table" {
            input["table"] = method.im.replacingOccurrences(of: "engine-", with: "")
            input["roots"] = labelled
            input["tableLookUp"] = table?.lookUpKey ?? false
            input["lookingUp"] = table?.lookingUp ?? false
            input["tableExtra"] = tableExtra(keys: table?.keys ?? "", pressed: pressed)
        }
        input.merge(panels?.input ?? [:]) { _, panel in panel }
        let roots = Dictionary(uniqueKeysWithValues: (table?.labels ?? [:]).map { ("root:\($0.key)", $0.value) }).merging(method.hints) { a, _ in a }
        let punctuation = punctuation, allRoots = table?.roots.isEmpty == false
        var env: [String: Any] = [
            "width": Double(bounds.width * s), "height": Double(bounds.height * s), "density": Double(s), "dark": source.dark,
            // ScenePainter lays the background colour where a theme has a picture
            "pictures": false,
            "landscape": landscape, "compact": compact, "oneHanded": oneHanded, "split": halves,
            "shift": shift, "input": input,
            // the theme's @im= by the input method itself, as on Android: a table's name, every 双拼 scheme
            "typed": sceneTyped(uniqueName: method.im, field: method.field),
            "states": (panels?.states ?? [:]).merging(locked ? ["lock": ["locked"]] : [:]) { a, _ in a },
            // TextKeyboard's comma and period, KeyState's punctuation
            "texts": ["imeName": InputMethod.name(method.im), "back": "返回", "confirm": "确定", "other": roots,
                      "nineLetters": readNineLetters(),
                      "letterCase": method.im == InputMethod.english ? "shift" : letterCase,
                      "a11ySpace": "空格，%1$s", "a11yGrouped": "%1$s，%2$s",
                      "returnLabel": returns.label, "returnIcon": returns.icon,
                      "comma": punctuation[","] ?? ",", "period": punctuation["."] ?? ".", "punctuation": punctuation],
        ]
        let ones = nineOne(punctuation: punctuation, lists: keys.keyLists, scroll: keys.scrollLists,
                           english: method.im == InputMethod.english, field: method.field)
        nineOneMarks = ones
        let letters = shownBoard == "Text"
        let marks = { (clock: Int64) -> Any? in
            var marks: Any?
            if let text = layout.marks(punctuation: punctuation, swipes: keys.keySwipes, lists: keys.keyLists, clock: clock,
                                       letterCorners: labelled && letters, on: on, positions: keys.places)?.data(using: .utf8) {
                marks = try? JSONSerialization.jsonObject(with: text)
                // its roots on them, no other corner
                if labelled, letters { marks = (marks as? [String: Any])?.merging(["charShortcuts": !allRoots]) { $1 } }
            }
            return ones.isEmpty ? marks : (marks as? [String: Any] ?? [:]).merging(["nineOne": ones]) { _, one in one }
        }
        if let k = keyStyleJson?.data(using: .utf8), let style = try? JSONSerialization.jsonObject(with: k) {
            env["keyStyle"] = style
        }
        guard let envJson = Self.json(env, marks: marks(clock)) else { return }
        let started = Date()
        if sceneTheme?.dark != dark {
            // the painter's hold on the shown files let go too, before the next are made
            painter.files = nil
            themes.show(dark: dark, reading: { _ in
                SceneSources.shared.theme(source.text, dark: source.dark, filesIn: source.filesIn)
            }, files: { SceneSources.shared.files(source, $0) })
            painter.files = themes.shown?.files
        }
        // not built: the next layout tries again
        guard let t = sceneTheme?.theme else { built = nil; return }
        self.envJson = envJson
        do {
            let scene = try scenesKept.scene(t, layout, envJson) {
                #if DEBUG
                counts.made += 1
                #endif
                return try made(t, layout, envJson)
            }
            #if DEBUG
            counts.built += 1
            #endif
            // a finger still on a key types it when lifted
            self.scene = scene
            typingChars = chars(scene)
            show(scene)
            touches.show(scene)
            touches.feedback.themeSounds.use(t) {
                let files = themeSounds(theme: t)
                return { checkedSounds(sounds: files).map { .init(key: $0.key, path: $0.path, ok: $0.ok) } }
            }
            touches.feedback.readySounds()
            placeSlots(scene)
            // most have none: the lists are not read again for them
            let templates = (keys.keySwipes + keys.keyLists).contains("$")
                ? layout.drawnTemplates(swipes: keys.keySwipes, lists: keys.keyLists, on: on) : []
            corners = templates.isEmpty ? nil : (layout, env, marks, templates, clock)
            tellCorners(clock)
            barLook?(slotColors, barGround(scene, t))
            split?.look()
            updateAccessibility()
            if first || firstOfLayout { drewAfterCommit() }
            NSLog("youmo scene: %d keys in %.0f ms", scene.keys.count, Date().timeIntervalSince(started) * 1000)
        } catch {
            NSLog("youmo scene: %@", String(describing: error))
            // keys to type with, whatever they look like
            if let own {
                UserLayouts.shared.refuse(own)
                rebuild(force: true)
            } else if brought != nil {
                brokenBoards[dark, default: []].insert(board)
                rebuild(force: true)
            } else if source.user != nil, !brokenTheme {
                brokenTheme = true
                UserLayouts.shared.tryAgain()
                dropTheme()
                rebuild(force: true)
            } else {
                built = nil
            }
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

    private func show(_ scene: Scene) {
        let started = Date()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        sceneLayer.frame = bounds
        popLayer.frame = bounds
        effects.layer.frame = bounds
        sceneLayer.sublayers = nil
        let s = Double(scale)
        painter.background = sceneTheme?.theme.colors()["background"] ?? 0
        // the bar's own ground is under it
        if board != Self.numberRow { painter.add(scene.base, to: sceneLayer, scale: s) }
        boardLayer.frame = bounds
        boardLayer.sublayers = nil
        sceneLayer.addSublayer(boardLayer)
        keyLayers = scene.keys.map { k in
            let l = CALayer()
            l.frame = boardLayer.bounds
            painter.add(k.ops(pressed: false), to: l, scale: s)
            boardLayer.addSublayer(l)
            return l
        }
        for slot in scene.slots { painter.add(slot.ops, to: boardLayer, scale: s) }
        CATransaction.commit()
        NSLog("youmo scene: laid out in %.1f ms", Date().timeIntervalSince(started) * 1000)
    }

    /// Where keys now at [span] are drawn, a move of them still on.
    func drawn(_ span: LayerMotion.Span) -> LayerMotion.Span { LayerMotion.drawn(span, on: boardLayer) }

    /// The keys, just drawn at [now], come from where they were: their layers alone, nothing drawn again.
    func slide(_ m: HandMove, was: LayerMotion.Span, now: LayerMotion.Span) {
        for l in [boardLayer] + slotViews.map(\.layer) { LayerMotion.move(l, m, was: was, now: now) }
    }

    // Android's bar over its board: the background colour (and what the theme lays over its picture), then the bar's own
    // ground over that, if any
    private func barGround(_ scene: Scene, _ t: SceneTheme) -> CALayer {
        let ground = CALayer()
        ground.frame = CGRect(x: 0, y: 0, width: split?.bounds.width ?? bounds.width, height: roomAbove)
        ground.masksToBounds = true
        ground.backgroundColor = UIColor(argb: slotColors["background"] ?? 0).cgColor
        for case let .picture(_, _, _, over?) in scene.base {
            ground.addSublayer(Self.filled(ground.bounds, over))
            break
        }
        // a picture of the bar's own is the keyboard's carried up: the same background
        if let b = t.barBase(scenes: windowScenes(landscape: landscape, compact: compact, keyStyle: keyStyleJson)) {
            if !b.picture { ground.addSublayer(Self.filled(ground.bounds, b.color)) }
            if b.picture, let over = b.over { ground.addSublayer(Self.filled(ground.bounds, over)) }
        }
        return ground
    }

    private static func filled(_ frame: CGRect, _ color: Argb) -> CALayer {
        let l = CALayer()
        l.frame = frame
        l.backgroundColor = UIColor(argb: color).cgColor
        return l
    }

    // its face alone, whatever motion it is in
    private func face(key i: Int, pressed: Bool) {
        guard let scene, i < keyLayers.count, i < scene.keys.count else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        keyLayers[i].sublayers = nil
        painter.add(scene.keys[i].ops(pressed: pressed), to: keyLayers[i], scale: Double(scale))
        CATransaction.commit()
    }

    func draw(key i: Int, pressed: Bool) {
        guard let scene, i < keyLayers.count, i < scene.keys.count else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        let was = keyLayers[i].sublayers
        face(key: i, pressed: pressed)
        KeyPressMotion.drawn(keyLayers[i], scene.keys[i], pressed: pressed, was: was, scale: scale, moving: touches.feedback.fx.moving)
        CATransaction.commit()
    }

    // MARK: touch

    override func willMove(toWindow newWindow: UIWindow?) {
        super.willMove(toWindow: newWindow)
        // the keyboard hidden: UIKit need not tell an extension's view its touches ended
        if newWindow == nil { leaves() }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        // the system's edge gestures, the window's own recognizers, hold back touches by the screen's edges
        window?.gestureRecognizers?.forEach { $0.delaysTouchesBegan = false }
        rebuild()
        live.seen(window != nil)
    }

    /// What a finger holds let go of, unacted: the field under it changed, or the keyboard went.
    func letGo() {
        split?.side?.letGo()
        touches.letGo()
    }

    /// Another field: nothing typed there.
    func resetTyping() { touches.resetTyping() }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        // one not among these lifted unseen
        let down = (event?.touches(for: self) ?? touches).filter { $0.phase != .ended && $0.phase != .cancelled }
        self.touches.began(fingers(touches, event), down: Set(down.map { ObjectIdentifier($0) }))
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        self.touches.moved(fingers(touches, event), time: event?.timestamp ?? touches.first?.timestamp ?? 0)
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) { self.touches.ended(fingers(touches, nil)) }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) { self.touches.cancelled(fingers(touches, nil)) }

    private func fingers(_ touches: Set<UITouch>, _ event: UIEvent?) -> [SceneFinger] {
        touches.map { t in
            SceneFinger(id: ObjectIdentifier(t), at: t.location(in: self), time: t.timestamp, past: { [weak self] in
                // the last of them is the touch itself
                (event?.coalescedTouches(for: t) ?? []).dropLast().map { $0.location(in: self) }
            })
        }
    }

    func glided(_ path: [Float], _ centres: [GlideKey]) {
        let shift = shownBoard == "Nine" ? "none" : self.shift
        // Shift-once is used up by the field's controller, once the glide typed
        gesture(.glide(path: path, centres: centres, shift: shift == "once", capsLock: shift == "lock"))
    }

    /// Shift's one letter was typed.
    func shiftUsed() {
        guard shift == "once" else { return }
        sentence.changed()
        shift = "none"
        rebuild()
    }

    /// The popup's answer, the sizes it lacked told first; nil when refused.
    func ask(_ call: () -> Data) -> PopupAnswer? {
        do {
            for _ in 0..<32 {
                switch try SceneBytes.readPopup(call()) {
                case let .lacking(texts): measurer.tell(sizes: texts.map(painter.measured))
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

    static func boardKey(_ k: KeyNode, send: String) -> BoardKey {
        BoardKey(id: k.id, send: send, label: k.label ?? "", letters: k.letters)
    }

    private func chars(_ scene: Scene) -> [String]? {
        guard board == "Text", let letterKeys else { return nil }
        return letterKeys.typingChars(keys: scene.keys.map { Self.boardKey($0, send: $0.actions["send"] ?? "") })
    }

    /// What Android's TextKeyboard does with a key's send, for what this board has.
    func act(_ k: KeyNode, _ send: String, _ touch: KeyTouch?) {
        if let acts { return acts(k, send, touch) }
        if send != "1" { otherKey() }
        if board == "Text", let letterKeys {
            let s = Double(scale), b = k.bounds
            let at = touch.map { (x: (Double($0.x) * s - b.left) / max(1, b.width), y: (Double($0.y) * s - b.top) / max(1, b.height)) }
            let now = BoardNow(time: KeyClock.now(), composing: composing,
                               marks: send == "1" ? punctuation : [:], nineOne: nineOneMarks, upper: shift != "none", spells: spells)
            if let sent = letterKeys.press(key: Self.boardKey(k, send: send), x: at?.x ?? 0.5, y: at?.y ?? 0.5, now: now) {
                if send == "1", sent.key.isEmpty { oneSent(sent) } else { boardSent(sent, touch) }
                if sent.started, shift == "once" {
                    sentence.changed()
                    shift = "none"
                    rebuild()
                }
                return
            }
        }
        if send == "caps" || send == "caps:lock" {
            // pressed as ⇧ and lifted once 分词 took its place: that, ⇧ as it was (TextKeyboard.pressed)
            if look.composing, let shown = scene?.keys, shown.contains(where: { $0.id == "apostrophe" }), !shown.contains(where: { $0.id == k.id }) {
                tapped("'", nil)
                return
            }
            sentence.changed()
            if send == "caps:lock" {
                shift = shift == "lock" ? "none" : "lock"
            } else {
                shift = shift == "none" ? "once" : "none"
            }
            rebuild()
            return
        }
        if k.role == "reset" {
            tapped("retype", nil)
            return
        }
        if send.hasPrefix("shortcut:") {
            shortcut(String(send.dropFirst("shortcut:".count)))
            return
        }
        switch layoutTap(action: send) {
        case let .command(name):
            gesture(.command(name))
            return
        // as written whatever Shift is
        case .code:
            tapped(send, nil)
            return
        case nil: break
        }
        if send == "panel-lock" {
            // a letter layout's locks nothing
            if board == "Number" {
                toggleNumberLock()
            } else if board == "Symbol" {
                symbolsLocked.toggle()
                rebuild()
            }
            return
        }
        if let to = panels?.board(send), layouts[to] != nil {
            board = to
            return
        }
        if send.hasPrefix("layout:") || send == "panel-back" {
            let to = send == "panel-back" ? beneath : String(send.dropFirst("layout:".count))
            if layouts[to] != nil { board = to }
            return
        }
        if send.hasPrefix("sym:KP_") {
            let k = String(send.dropFirst("sym:".count))
            digit(Self.keypad[k] ?? String(k.dropFirst("KP_".count)))
            return
        }
        if let text = Self.committed(send) {
            typed(text)
            shiftUsed()
            return
        }
        guard let name = Self.name(k) else {
            if !send.isEmpty {
                // a layout's command without a colon (undo) would be pressed as a key's name
                tapped(send == "lang" || send.contains(":") ? send : "\(send):", nil)
            }
            return
        }
        // 分词 in ⇧'s place, drawn before the typing ended, would type the engine's ‘; the 14 and 18 keys' own always does
        if k.role == "apostrophe", name == "'", !composing, scene?.keys.contains(where: { $0.id == "q" }) == true { return }
        tap(name, touch)
    }

    /// The number board's [text], and the bar's digits: with a word half typed a digit picks, as Android's.
    func digit(_ text: String) {
        if composing, !Typing.shared.english, text.count == 1, ("0"..."9").contains(text) {
            tapped("keypad:" + text, nil)
        } else {
            typed(text)
        }
    }

    private func tap(_ name: String, _ touch: KeyTouch?) {
        if name.count == 1, name >= "a", name <= "z", shift != "none" {
            // used up first, as what it types may start a sentence; drawn after, with what it changes
            if shift == "once" {
                sentence.changed()
                shift = "none"
            }
            tapped(name.uppercased(), touch)
            rebuild()
            return
        }
        tapped(name, touch)
    }

    /// 按键: the key of [c] tapped on a letters' keyboard, on another typed as a swipe's character is.
    func press(_ c: String) {
        if pressTaps(form: ["Text": "full", "Luan17": "luan17"][shownBoard] ?? "") {
            tap(c, nil)
        } else {
            touches.type(c, commit: "key")
        }
    }

    /// A layout's `shortcut:<name>`.
    func shortcut(_ name: String) {
        if let c = pressOf(name: name) { press(c) } else { gesture(.command(name)) }
    }

    /// What a layout's `commit:` types, as it is.
    static func committed(_ send: String) -> String? {
        send.hasPrefix("commit:") ? String(send.dropFirst("commit:".count)) : nil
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
        let sent = committed(send) ?? send
        return sent.count == 1 ? sent : nil
    }

    // MARK: slots

    private func placeSlots(_ scene: Scene) {
        // the same symbols in a grid made anew (the lock, the system's dark) stay scrolled where they were
        let last = symbolGrid
        let lastSymbols = shownSymbols
        let lastViews = slotViews
        slotViews = []
        (symbolSide, symbolGrid) = (nil, nil)
        let lastColumns = columns
        for c in lastColumns { if let shows = c.shows { columnPlaces[c.key] = (shows, c.view.row) } }
        columns = []
        slotColors = sceneTheme?.theme.colors() ?? [:]
        let s = scale
        func frame(_ slot: SlotNode?) -> CGRect? {
            slot.map { CGRect(x: $0.bounds.left / s, y: $0.bounds.top / s, width: $0.bounds.width / s, height: $0.bounds.height / s) }
        }
        func face(_ slot: SlotNode) -> CGRect {
            let b = slot.face(keys: scene.keys)
            return CGRect(x: b.left / s, y: b.top / s, width: b.width / s, height: b.height / s)
        }
        // a panel's board (emoji, the whole list) has the symbol grid's slot for its own view
        let panel = frame(scene.slots.first { $0.kind == "symbol-grid" })
            .flatMap { panels?.view(board, $0, colors: slotColors, landscape: landscape) }
        if panel == nil, let side = frame(scene.slots.first { $0.kind == "symbol-categories" }) {
            let categories = SlotList(frame: side, lanes: 1, rowHeight: Self.sideRow)
            categories.backgroundColor = color("bar")
            categories.picked = { [weak self] j in
                guard let self else { return }
                symbols.select(shownCategories[j])
                showCategories()
                showSymbols()
            }
            slotViews.append(categories)
            symbolSide = categories
            showCategories()
        }
        if panel == nil, let grid = frame(scene.slots.first { $0.kind == "symbol-grid" }) {
            let list = SlotList(frame: grid, lanes: Self.symbolLanes, rowHeight: grid.height / Self.symbolRows)
            list.backgroundColor = color("keyboard")
            list.accessibilityIdentifier = "symbols"
            list.pressed = color("keyPressHighlight")
            list.picked = { [weak self] j in self?.pick(j) }
            list.actions = { [weak self] j in self?.variants(of: j).map { v in
                UIAccessibilityCustomAction(name: v) { [weak self] _ in
                    self?.pick(v)
                    return self != nil
                }
            } ?? [] }
            let hold = UILongPressGestureRecognizer(target: self, action: #selector(symbolHeld(_:)))
            hold.minimumPressDuration = Double(touches.settings.longPressMs) / 1000
            hold.delegate = self
            list.addGestureRecognizer(hold)
            slotViews.append(list)
            symbolGrid = list
            if let last, lastSymbols.category == symbols.selected {
                showSymbols(lastSymbols.items)
                list.row = last.row
            } else {
                showSymbols()
            }
        }
        for slot in scene.slots where slot.kind == "scroll" {
            guard let at = frame(slot), !columnItems(slot.list).isEmpty else { continue }
            place(column: slot.list, nine: false, show: Int(max(1, slot.show)), in: face(slot), slot: at, across: slot.across,
                  was: lastColumns)
        }
        if let slot = scene.slots.first(where: { $0.kind == "nine-side" }), let at = frame(slot) {
            place(column: shownBoard == "EnglishNine" ? "nine-english" : nil, nine: true, show: Self.nineShow, in: face(slot),
                  slot: at, across: false, was: lastColumns)
        }
        for c in lastColumns where !columns.contains(where: { $0.key == c.key }) { live.none("column \(c.key)") }
        if let panel { slotViews = [panel] }
        if let on = columnMenuOn, !columns.contains(where: { $0 === on }) { closeColumnMenu() }
        // a panel's own view stays: taken out, it would let go of the finger in it
        for v in lastViews where !slotViews.contains(v) { v.removeFromSuperview() }
        for v in slotViews where v.superview !== self { addSubview(v) }
    }

    // 滑动列's of the user, else the app's
    private func columnItems(_ list: String?) -> [ColumnItem] {
        scrollItems(list: list, field: method.field, lists: touches.settings.scrollLists,
                    english: method.im == InputMethod.english, marks: punctuation, clock: LiveVariables.clock())
    }

    // the column's items in sight said as they are now, and told of till they are not
    private func tell(_ c: Column) {
        let rows = covered ? [] : c.view.inSight.filter { c.items.indices.contains($0) && c.items[$0].template != nil }
        let clock = LiveVariables.clock()
        if !rows.isEmpty {
            let now = columnItems(c.list)
            guard now.count == c.items.count else { return }
            for i in rows where now[i] != c.items[i] {
                c.items[i] = now[i]
                c.view.retitle(i, now[i].label)
            }
        }
        live.show("column \(c.key)", rows.compactMap { c.items[$0].template }, clock: clock) { [weak self, weak c] in c.map { self?.tell($0) } }
    }

    private func shown(_ item: ColumnItem, id: String, color: UIColor) -> SlotList.Item {
        SlotList.Item(text: item.label, id: id, size: Self.scrollSize, color: color,
                      said: item.icon == nil ? nil : CommandNames.all[item.sent] ?? item.sent,
                      icon: item.icon.flatMap { columnIcon($0, color) }, live: item.template != nil)
    }

    // the same picture for the same icon: a column drawn again has the same items, and a finger keeps its press
    private func columnIcon(_ name: String, _ color: UIColor) -> UIImage? {
        let key = "\(name) \(color)"
        if let kept = columnIcons[key] { return kept }
        if columnIcons.count >= Self.mostIcons { columnIcons = [:] }
        let made = painter.image(name, side: Self.columnIcon, color: color)
        columnIcons[key] = made
        return made
    }

    private func columnPicked(_ item: ColumnItem) {
        if let template = item.template {
            let now = LiveVariables.filled(template)
            if !now.isEmpty { typed(now) }
            return
        }
        switch item.tap {
        case .key: tapped(item.sent, nil)
        case .text: typed(item.sent)
        case .command: if !(item.readsField && touches.password) { gesture(.command(item.sent)) }
        }
    }

    // Android's ScrollColumn on the nine side: the syllables offered while typing, the marks else
    private var offersSyllables: Bool { composing && !syllables.items.isEmpty }

    // MARK: the scroll columns

    private final class Column {
        let key: String, list: String?, nine: Bool, view: SlotList
        /// Its list of `scroll_lists`, or the syllables themselves; another one starts at its top.
        var shows: String?
        var items: [ColumnItem] = []

        init(_ key: String, _ list: String?, nine: Bool, _ view: SlotList) {
            (self.key, self.list, self.nine, self.view) = (key, list, nine, view)
        }
    }

    // the same column drawn again is kept, a finger dragging it too
    private func place(column list: String?, nine: Bool, show: Int, in inside: CGRect, slot: CGRect, across: Bool,
                       was: [Column]) {
        let key = "\(shownBoard) \(columns.count)"
        let c = was.first { $0.key == key && $0.list == list && $0.view.sits(inside, slot: slot, across: across) }
            ?? made(Column(key, list, nine: nine, SlotList(frame: inside, lanes: 1, rowHeight: (across ? inside.width : inside.height) / CGFloat(show),
                                                           slot: slot, across: across)), show)
        columns.append(c)
        slotViews.append(c.view)
        fill(c)
    }

    private func made(_ c: Column, _ show: Int) -> Column {
        c.view.resting = show
        c.view.picked = { [weak self, weak c] j in
            guard let self, let c else { return }
            if c.items.isEmpty {
                if syllables.items.indices.contains(j) { syllablePicked(j, syllables.id) }
            } else if c.items.indices.contains(j) {
                columnPicked(c.items[j])
            }
        }
        c.view.fingers = ColumnFingers(longPressMs: { [weak self] in self?.touches.settings.longPressMs ?? 300 },
                                       items: { [weak c] in c.map { c in c.items.map { "\(c.shows ?? "") \($0.stored)" } } ?? [] },
                                       open: { [weak self, weak c] i in c.flatMap { self?.openMenu($0, i) } ?? false })
        c.view.scrolled = { [weak self, weak c] in
            guard let self, let c else { return }
            tell(c)
            // put away, it is laid out for no size
            if startsFields, window != nil, let shows = c.shows { Self.columnsLeft[c.key] = (shows, c.view.row) }
        }
        c.view.actions = { [weak self, weak c] i in
            guard let self, let c, let menu = menu(c, i) else { return [] }
            return menu.entries().filter(\.enabled).map { e in
                UIAccessibilityCustomAction(name: e.op == "front" ? "移到最前" : e.op == "edit" ? "编辑这一列" : "删除这一项") {
                    [weak self, weak c] _ in
                    guard let self, let c, c.items.indices.contains(i) else { return false }
                    run(menu, e.op, c, named: name(c.items[i]))
                    return true
                }
            }
        }
        return c
    }

    // another list from its top, the same one, edited or drawn again, where it was
    private func fill(_ c: Column) {
        let typing = c.nine && offersSyllables
        let shows = typing ? "syllables " + syllables.items.joined(separator: " ") : columnList(list: c.list, field: method.field)
        let items = typing ? [] : columnItems(c.list)
        if columnMenuOn === c, c.shows != shows || c.items.map(\.timeless) != items.map(\.timeless) { closeColumnMenu() }
        let same = c.shows == shows
        let kept = c.shows == nil ? columnPlaces[c.key].flatMap { $0.shows == shows ? $0.row : nil } : nil
        (c.shows, c.items) = (shows, items)
        // a column kept may be another theme's by now
        c.view.pressed = self.color("keyPressHighlight")
        let color = color(c.nine ? "keyText" : "altKeyText")
        c.view.show(typing ? syllables.items.enumerated().map { i, t in
            SlotList.Item(text: t, id: "nine-side-\(i)", size: Self.scrollSize, color: color,
                          said: syllables.said.indices.contains(i) ? syllables.said[i] : nil)
        } : items.enumerated().map { i, item in shown(item, id: c.nine ? "nine-side-\(i)" : "scroll-\(item.stored)", color: color) },
            keepOffset: same)
        if let kept { put(c, at: kept) }
        tell(c)
    }

    private func put(_ c: Column, at row: CGFloat) {
        c.view.row = CGFloat(scrollRestItem(scrolled: Float(row), itemSize: 1, count: UInt32(c.items.count),
                                            show: UInt32(c.view.resting ?? 1)))
    }

    /// Another field, or keys made anew: every column at its top, a menu open put away.
    private func columnsToStart() {
        closeColumnMenu()
        columnPlaces = [:]
        if startsFields { Self.columnsLeft = [:] }
        for c in columns { c.view.row = 0 }
    }

    /// The same field again: every column where it was left.
    private func columnsAgain() {
        closeColumnMenu()
        columnPlaces.merge(Self.columnsLeft) { $1 }
        for c in columns { if let left = columnPlaces[c.key], left.shows == c.shows { put(c, at: left.row) } }
    }

    private static let scrollLists = "scroll_lists"
    private var storedLists: String { Shared.settings?.string(forKey: Self.scrollLists) ?? "" }

    // of the lists the column shows: the app may have changed the stored ones since
    private func menu(_ c: Column, _ i: Int) -> ColumnMenu? {
        c.items.isEmpty ? nil : c.shows.flatMap { columnMenu(lists: touches.settings.scrollLists, list: $0, index: UInt32(i)) }
    }

    // a command by its name
    private func name(_ item: ColumnItem) -> String { item.icon == nil ? item.label : CommandNames.all[item.sent] ?? item.sent }

    private func openMenu(_ c: Column, _ i: Int) -> Bool {
        guard let panels = panels ?? menuPanels, c.items.indices.contains(i), let menu = menu(c, i) else { return false }
        let entries = menu.entries(), name = name(c.items[i])
        guard !entries.isEmpty else { return false }
        closeColumnMenu()
        touches.feedback.buzz(longPress: true)
        let lines = entries.map { e in
            ColumnMenuView.Line(op: e.op, text: e.op == "front" ? "移到最前" : e.op == "edit" ? "编辑这一列…" : "删除「\(name)」",
                                enabled: e.enabled)
        }
        let v = ColumnMenuView(lines, item: convert(c.view.frame(item: i), from: c.view), keys: self, look: panels.look, act: { [weak self] op in
            self?.closeColumnMenu()
            self?.run(menu, op, c, named: name)
        }, closed: { [weak self] in self?.closeColumnMenu() })
        panels.lay(v, overBar: true, on: self)
        columnMenuView = v
        columnMenuOn = c
        c.view.held = i
        return true
    }

    func closeColumnMenu() {
        split?.side?.closeColumnMenu()
        columnMenuView?.removeFromSuperview()
        columnMenuView = nil
        columnMenuOn?.view.held = nil
        columnMenuOn = nil
    }

    private func run(_ menu: ColumnMenu, _ op: String, _ c: Column, named name: String) {
        if op == "edit" {
            // a keyboard may not open its app: the page is told
            (panels ?? menuPanels)?.say("在幽默输入法 App 的「按键字符和快捷键」里编辑", nil)
            return
        }
        guard let change = menu.change(now: storedLists, shows: c.shows ?? "", op: op) else {
            touches.settings = KeySettings(Shared.settings)
            return
        }
        store(lists: change.lists())
        (panels ?? menuPanels)?.say(op == "remove" ? "已删除「\(name)」" : "已移到最前") { [weak self] in
            guard let self, let back = change.undone(now: storedLists) else { return }
            store(lists: back)
        }
    }

    private func store(lists: String) {
        Shared.settings?.set(lists, forKey: Self.scrollLists)
        // the board beside the keys has theirs
        if let listsStored { return listsStored() }
        touches.settings = KeySettings(Shared.settings)
    }

    private func color(_ name: String, _ alpha: CGFloat? = nil) -> UIColor {
        let c = UIColor(argb: slotColors[name] ?? 0xFF80_8080)
        return alpha.map { c.withAlphaComponent($0) } ?? c
    }

    // Android's PickerSideUi: the categories in words down the side, the one shown in the keyboard's colour as its tab
    private func showCategories() {
        guard let list = symbolSide else { return }
        shownCategories = symbols.categories.indices.filter { symbols.shows($0) }
        list.show(shownCategories.map { i in
            let on = i == symbols.selected
            return SlotList.Item(
                text: symbols.categories[i].name, id: "category-\(symbols.categories[i].id)", size: Self.sideSize, bold: on,
                color: color("keyText", on ? nil : Self.sideFade), background: on ? color("keyboard") : .clear,
                selected: on)
        }, keepOffset: true)
    }

    private func showSymbols(_ kept: [String]? = nil) {
        guard let list = symbolGrid else { return }
        shownSymbols = (symbols.selected, kept ?? symbols.symbols(symbols.selected))
        list.show(shownSymbols.items.map {
            SlotList.Item(text: $0, id: "symbol-\($0)", size: Self.symbolSize * ($0.unicodeScalars.count > 1 ? Self.symbolLong : 1),
                          color: color("keyText"), span: $0.count >= Self.symbolWide ? 2 : 1)
        })
    }

    private func pick(_ j: Int) {
        let shown = shownSymbols.items
        if shown.indices.contains(j) { pick(shown[j]) }
    }

    private func pick(_ symbol: String) {
        if keepsRecent() { symbols.use(symbol) }
        typed(symbol)
        // locked, the panel stays: the recently used are there to go to now
        if locked { showCategories() } else { board = beneath }
    }

    // none for what was used last, as picked
    private func variants(of j: Int) -> [String] {
        guard shownSymbols.category != SymbolPanel.recent, shownSymbols.items.indices.contains(j) else { return [] }
        return symbolPopup(symbol: shownSymbols.items[j])
    }

    // held, slid to a variant and let go on it
    @objc private func symbolHeld(_ g: UILongPressGestureRecognizer) {
        guard let list = symbolGrid else { return }
        let at = g.location(in: self)
        switch g.state {
        case .began: symbolHeld(at: g.location(in: list))
        case .changed: symbolSlid(to: at)
        case .ended, .cancelled, .failed: symbolLet(go: g.state == .ended)
        default: break
        }
    }

    func symbolHeld(at p: CGPoint) {
        guard let list = symbolGrid, let (j, cell) = list.cell(at: p), shownSymbols.items.indices.contains(j) else { return }
        let f = convert(cell, from: list), s = scale
        let key = Box(left: f.minX * s, top: f.minY * s, right: f.maxX * s, bottom: f.maxY * s)
        if touches.holdSymbol(shownSymbols.items[j], at: key) { list.isScrollEnabled = false }
    }

    func symbolSlid(to p: CGPoint) { touches.symbolMoved(x: p.x * scale, y: p.y * scale) }

    func symbolLet(go: Bool) {
        symbolGrid?.isScrollEnabled = true
        if let v = touches.symbolLifted(cancelled: !go) { pick(v) }
    }

    // MARK: accessibility (VoiceOver, and the UI tests' `key-<name>`)

    private func updateAccessibility() {
        guard let scene else { return }
        let s = scale
        let words = keysSpeech(keys: scene.keys.map {
            KeySaid(id: $0.id, role: $0.role, label: $0.label, a11y: $0.a11y, states: Data($0.states), longPress: $0.actions["long-press"])
        }, numberPad: board == "Number")
        accessibilityElements = zip(scene.keys, words).enumerated().map { i, pair in
            let (k, said) = pair
            let e = KeyElement(accessibilityContainer: self)
            // asked as VoiceOver reads the key: the swipes and the field are as they are now
            e.actions = { [weak self] in
                self?.touches.actions(key: i).map { a in
                    UIAccessibilityCustomAction(name: a.words) { [weak self] _ in
                        self?.touches.runAction(key: i, way: a.way)
                        return self != nil
                    }
                } ?? []
            }
            let b = k.bounds
            e.accessibilityFrameInContainerSpace = CGRect(x: b.left / s, y: b.top / s, width: b.width / s, height: b.height / s)
            e.accessibilityLabel = said.label.isEmpty ? k.id : said.label
            e.accessibilityValue = said.value
            e.accessibilityHint = said.held
            e.accessibilityTraits = said.enabled ? [.button, .keyboardKey] : [.button, .keyboardKey, .notEnabled]
            let name = Self.name(k).map { ["." : "period", ",": "comma"][$0] ?? $0 } ?? k.id
            // the board beside the keys has keys of the same names
            e.accessibilityIdentifier = (board.hasPrefix("wide-") ? "side-key-" : "key-") + name
            #if DEBUG
            if name == "space" {
                e.accessibilityValue = "\(shownTheme) \(landscape ? "landscape" : "portrait")" + (painter.files.map(\.imagesDrawn).flatMap { $0 > 0 ? " \($0) images" : nil } ?? "")
            }
            if name == "enter" { e.accessibilityValue = "\(touches.latest)" }
            // for the tests to see what hidden keyboards left: the process, scenes, bars, the footprint's KB
            if name == "backspace" {
                e.accessibilityValue = "\(getpid()) \(Self.alive) \(CandidateBar.alive) \(Shared.footprint().now / 1024)"
            }
            #endif
            return e
        } + slotViews + hands.shown
    }
}

private extension ColumnItem {
    /// A variables text as it is kept, whatever it says now.
    var stored: String { template ?? sent }

    /// Itself, one of variables without what it says now.
    var timeless: ColumnItem {
        var item = self
        if let template { (item.label, item.sent) = (template, template) }
        return item
    }
}

/// A key's element: its swipes that run something are its custom actions (右滑：粘贴), read when VoiceOver asks.
private final class KeyElement: UIAccessibilityElement {
    var actions: () -> [UIAccessibilityCustomAction] = { [] }

    override var accessibilityCustomActions: [UIAccessibilityCustomAction]? {
        get { actions() }
        set {}
    }
}

extension UIColor {
    convenience init(argb: UInt32) {
        let c = { (shift: UInt32) in CGFloat((argb >> shift) & 0xFF) / 255 }
        self.init(red: c(16), green: c(8), blue: c(0), alpha: c(24))
    }
}

extension SceneView: UIGestureRecognizerDelegate {
    /// A symbol without variants is no long press: it is typed as it is let go of.
    override func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard let list = symbolGrid, g.view === list, g is UILongPressGestureRecognizer else { return super.gestureRecognizerShouldBegin(g) }
        return list.cell(at: g.location(in: list)).map { !variants(of: $0.item).isEmpty } ?? false
    }
}
