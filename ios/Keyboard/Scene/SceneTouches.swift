import UIKit

extension KeyTouches: TouchRules {
    static func point(id: Int32, x: Float, y: Float) -> TouchPoint { TouchPoint(id: id, x: x, y: y) }

    func take() -> (acts: [Touched], wakeAt: Int64) {
        let left = acts()
        return (left.acts, left.wakeAt)
    }
}

/// What a key's touch asks past the keys themselves.
enum KeyGesture {
    /// A finger on the space or ⌫, or off it.
    case held(Bool)
    case cancelled
    case cursor(Int)
    /// Down, up negative.
    case lines(Int)
    case deleteBegin, deleteMove(Int), deleteLines(Int), deleteEnd
    /// What is typed dropped.
    case reset
    case command(String)
    /// 笔画筛选's, one of `hspnz`.
    case stroke(String)
    /// 声调筛选's, 1–4.
    case tone(Int)
    /// An input method picked from the finger's menu.
    case method(String)
    /// The space held long, where 长按空格 does something here: which of its choices.
    case spaceHeld(String)
    case glide(path: [Float], centres: [GlideKey], shift: Bool, capsLock: Bool)
}

/// A finger as the scene reads it: UIKit's touch, or the harness's.
struct SceneFinger {
    let id: ObjectIdentifier
    /// In the scene's view.
    let at: CGPoint
    /// Uptime in s, as a touch's timestamp.
    let time: TimeInterval
    /// Where it was since the last event, the older first (UIKit's coalesced touches, the touch itself not among them).
    var past: () -> [CGPoint] = { [] }
}

/// The scene's keys under the fingers, by youmo-board's rules: what each touch shows (the pressed keys, their bubbles, the
/// long press's keys, a glide's line) and does.
final class SceneTouches {
    private unowned let view: SceneView
    private var fingers: KeyFingers<KeyTouches>?
    private var density: CGFloat = 0
    // a key drawn as another stays the finger's that is on it
    private var keysOf: [UInt32: KeyNode] = [:]
    // where each is among the scene's keys
    private var places: [UInt32: Int] = [:]
    private var pressed: Set<UInt32> = []
    private var down = CGPoint.zero
    // ⌫ held from pinyin on the bar: its repeats, queued while the app changes its text, are for the bar alone
    private var heldForBar = false
    private var bubbles: [UInt32: Bubble] = [:]
    // let go, and there still for the least time a bubble shows
    private var staying: [(bubble: Bubble, timer: KeyTimer)] = []
    // on their way out: ended as the next bubble comes, which waits for none
    private var fading: [(layer: CALayer, timer: KeyTimer)] = []
    private var lastBubbleAt = Int64.min / 2
    // by the key whose finger opened it
    private var popups: [UInt32: OpenPopup] = [:]
    // as the last finger came down
    private var strokeLift: String?
    private var clock: Int64 = 0
    private let trail = CAShapeLayer()
    private var line = CGMutablePath()
    var feedback = KeyFeedback()
    var settings = KeySettings() {
        didSet {
            feedback.settings = settings
            if settings.keySwipes != oldValue.keySwipes { fingers?.rules.setSwipes(text: settings.keySwipes) }
            let drawn = { (s: KeySettings) in [s.keySwipes, s.keyLists, s.scrollLists, s.spaceHold, "\(s.langKey)"] }
            if drawn(settings) != drawn(oldValue) { view.marksChanged() }
        }
    }
    /// The field and the input method read glides.
    var glides = false
    /// The input method's candidates can be kept by strokes.
    var filters = false
    /// 筛选方式 is tones and the input method has them: a line drawn is a tone, its trail in the keys' text colour.
    var tones: () -> Bool = { false }
    var password = false
    /// A line break may go into the field.
    var multiLine = false
    /// The number row put away by a finger that went [far] to the right, as it lifts (Android's NumberRow.checkGesture).
    var putAway: (far: CGFloat, done: () -> Void)?
    private var swiping: (id: ObjectIdentifier, from: CGFloat, away: Bool)?
    #if DEBUG
    /// The longest a touch that began took to come here, in ms.
    private(set) var latest = 0
    #endif

    // popups.rs's keys' least width, height and lift, a menu's lift (pt)
    private static let keyMinWidth = 34.0, keyHeight = 40.0, lift = 6.0, menuLift = 52.0
    // Popups.menuKeys' cell of words (pt)
    private static let methodCell: CGFloat = 84
    // GlideInput's line (pt)
    private static let trailWidth: CGFloat = 6, trailAlpha: Float = 0xB0 / 0xFF
    // KeyDefaults' keys whose bubble shows what they commit (. not 。)
    private static let addressRoles: Set = ["slash", "at", "dot", "domain", "semicolon", "star"]
    // KeyState::ALL's index of Disabled: a faded key takes no touch
    private static let disabled: UInt8 = 4
    // pinyin's, 双拼's and the tables' nine keys; the 14 and 18 keys; where a stroke is drawn (Android: not English's nine keys nor zhuyin's)
    private static let nines: Set = ["Nine", "ShuangpinNine", "TableNine"]
    private static let grouped: Set = ["Pinyin14", "Pinyin18", "Shuangpin14", "Shuangpin18", "Table14", "Table18"]
    private static let stroked = nines.union(grouped).union(["Text", "Luan17"])

    init(_ view: SceneView) {
        self.view = view
        trail.fillColor = nil
        trail.lineWidth = Self.trailWidth
        trail.lineCap = .round
        trail.lineJoin = .round
        trail.opacity = Self.trailAlpha
    }

    /// The engine's report: something in the code area or not.
    func typed(_ composing: Bool) {
        fingers?.rules.typed(composing: composing)
    }

    func resetTyping() {
        fingers?.rules.resetTyping()
    }

    // MARK: UIKit's touches

    private func made() -> KeyFingers<KeyTouches> {
        if let fingers, density == view.scale { return fingers }
        density = view.scale
        let f = KeyFingers(KeyTouches(density: Float(density)), live: { [unowned self] in live },
                           act: { [unowned self] in act($0) }, touching: { [unowned self] in view.touching($0) })
        f.rules.setSwipes(text: settings.keySwipes)
        fingers = f
        return f
    }

    private var live: TouchLive {
        TouchLive(clock: clock, longPressMs: settings.longPressMs, up: settings.up, down: settings.down, spaceMoves: settings.spaceMoves,
                  glide: glides && settings.glide && ["Text", "Nine"].contains(view.shownBoard),
                  strokeLift: strokeLift, plainKeys: settings.plainKeys, tones: strokeLift != nil && tones(),
                  left: settings.left, right: settings.right,
                  glideSetting: settings.glide, guard: settings.guardTyping, nine: Self.nines.contains(view.shownBoard),
                  composing: view.composing, password: password,
                  multiLine: multiLine, inField: Typing.shared.english,
                  // VoiceOver takes two fingers itself
                  gestures: UIAccessibility.isVoiceOverRunning ? nil : settings.gestures)
    }

    private func tellTime() {
        if !settings.keySwipes.isEmpty { clock = LiveVariables.clock() }
    }

    private func ms(_ t: TimeInterval) -> Int64 { Int64(t * 1000) }

    private func px(_ p: CGPoint) -> (x: Float, y: Float) { (Float(p.x * density), Float(p.y * density)) }

    /// [down]: every finger on the view now, these among them.
    func began(_ touches: [SceneFinger], down ids: Set<ObjectIdentifier>) {
        #if DEBUG
        for t in touches { latest = max(latest, Int(KeyClock.now() - ms(t.time))) }
        #endif
        if putAway != nil, swiping?.away != true, let t = touches.first { swiping = (t.id, t.at.x, false) }
        tellTime()
        // whether something is typed is the touches' TypingClock's, told by [typed]
        let drawn = filters && !password && Self.stroked.contains(view.shownBoard)
        strokeLift = drawn ? settings.strokeLift : nil
        // two in one event: by time, then from the left, not the set's order
        for t in touches.sorted(by: { ($0.time, $0.at.x) < ($1.time, $1.at.x) }) {
            view.effects.touchedAt = t.at
            let at = px(t.at)
            fingers?.down(t.id, x: at.x, y: at.y, time: ms(t.time), down: ids)
        }
    }

    /// [time]: the event's, which may be later than each finger's.
    func moved(_ touches: [SceneFinger], time event: TimeInterval) {
        guard let fingers, let first = touches.first else { return }
        if let putAway, let s = swiping {
            if !s.away, let t = touches.first(where: { $0.id == s.id }), t.at.x - s.from > putAway.far {
                swiping?.away = true
                // the key under it types nothing
                letGo()
            }
            if swiping?.away == true { return }
        }
        let time = ms(event)
        let gliding = live.glide || strokeLift != nil
        if touches.count == 1, !gliding {
            let at = px(first.at)
            fingers.moved(first.id, x: at.x, y: at.y, time: time)
            return
        }
        fingers.moved(touches.map { t in
            let at = px(t.at)
            let past = gliding ? t.past().map(px) : []
            return .init(touch: t.id, x: at.x, y: at.y, past: past)
        }, time: time)
    }

    func ended(_ touches: [SceneFinger]) {
        guard let fingers else { return }
        if let s = swiping, s.away {
            guard touches.contains(where: { $0.id == s.id }) else { return }
            swiping = nil
            putAway?.done()
            return
        }
        // a swipe's variables are typed as they are now
        tellTime()
        for t in touches.sorted(by: { fingers.order($0.id) < fingers.order($1.id) }) {
            let at = px(t.at)
            fingers.up(t.id, x: at.x, y: at.y, time: ms(t.time))
        }
    }

    func cancelled(_ touches: [SceneFinger]) {
        swiping = nil
        for t in touches { fingers?.lost(t.id) }
    }

    /// Every finger let go of, unacted.
    func letGo() {
        fingers?.cancel()
        clear()
    }

    private func clear() {
        popups.keys.forEach { view.live.none("popup \($0)") }
        bubbles.keys.forEach { view.live.none("bubble \($0)") }
        popups = [:]
        bubbles = [:]
        staying.forEach { $0.timer.invalidate() }
        staying = []
        fading.forEach { $0.timer.invalidate() }
        fading = []
        quietly {
            view.popLayer.sublayers = nil
        }
    }

    // MARK: a screen reader's actions

    /// The scene's key [i]'s swipes that run something now, as a screen reader's actions.
    func actions(key i: Int) -> [KeyAction] {
        guard let fingers, let n = places.first(where: { $0.value == i })?.key else { return [] }
        clock = LiveVariables.clock()
        return fingers.asked { $0.actions(key: n) }
    }

    /// One of [actions] picked: done as the swipe's lift would.
    func runAction(key i: Int, way: UInt8) {
        guard let fingers, let n = places.first(where: { $0.value == i })?.key else { return }
        clock = LiveVariables.clock()
        fingers.run { $0.runAction(key: n, way: way, now: $1) }
    }

    // MARK: the keys

    /// The scene drawn now, no key pressed in it yet.
    func show(_ scene: Scene) {
        if density != view.scale { letGo() }
        let numbers = made().rules.keys(keys: scene.keys.map(spec))
        places = Dictionary(zip(numbers, scene.keys.indices)) { a, _ in a }
        // the ones a finger may still be on
        keysOf = keysOf.filter { pressed.contains($0.key) || bubbles[$0.key] != nil || popups[$0.key] != nil }
        for (n, k) in zip(numbers, scene.keys) { keysOf[n] = k }
        for n in pressed { if let i = places[n] { view.draw(key: i, pressed: true) } }
    }

    /// Its [i]th key's corner says another: whether it is pressed.
    func turned(key i: Int, _ k: KeyNode) -> Bool {
        guard let n = places.first(where: { $0.value == i })?.key else { return false }
        keysOf[n] = k
        return pressed.contains(n)
    }

    private func spec(_ k: KeyNode) -> TouchKey {
        let send = k.actions["send"] ?? ""
        let picks = list(of: k) != nil
        let letters = Self.nines.contains(view.shownBoard) ? view.nineKeyLetters[send] ?? ""
            : Self.grouped.contains(view.shownBoard) ? k.letters
            : send.count == 1 && send >= "a" && send <= "z" ? send : ""
        let kind: TouchKind = send == "sym:BackSpace" ? .backspace : send == "sym:space" ? .space : .plain
        return TouchKey(
            def: ([k.id] + k.actions.map { "\($0.key)=\($0.value)" }.sorted()).joined(separator: " "),
            // a path's box stands for the path: no layout here has one
            hit: Self.box(k.hit.bounds), cell: Self.box(k.bounds), kind: kind, shortcut: k.shortcut, first: first(of: k) != nil,
            long: send == "lang" || roots(of: k) != nil || picks || Self.longCommand(k) != nil || !k.menu.isEmpty && !keyMenu(actions: k.menu).items.isEmpty
                || locks(k) || Self.locksCaps(k) || kind == .space && spaceHeld(stored: settings.spaceHold) != nil,
            picks: picks, doubleTap: k.actions["double-tap"] != nil,
            bubble: bubbleText(k) != nil, letters: letters, stroked: Self.nines.contains(view.shownBoard) && send == "1",
            disabled: k.states.contains(Self.disabled))
    }

    private static func box(_ b: Box) -> TouchBox {
        TouchBox(left: Float(b.left), top: Float(b.top), right: Float(b.right), bottom: Float(b.bottom))
    }

    private func act(_ t: Touched) {
        if t.key == 0 {
            board(t.act)
            return
        }
        guard let k = keysOf[t.key] else { return }
        switch t.act {
        case let .pressed(on):
            if on { pressed.insert(t.key) } else { pressed.remove(t.key) }
            if let i = places[t.key] { view.draw(key: i, pressed: on) }
            if moves(k) { view.gesture(.held(on)) }
            if on, k.actions["send"] == "sym:BackSpace" { heldForBar = view.composing }
            if on, k.effect != nil, feedback.fx.moving { view.effects.press(k, scale: density, files: view.painter.files) }
        case let .feel(longPress):
            if longPress { feedback.buzz(longPress: true) } else { feedback.press(sound(k), layoutSound: k.sound, kind: k.kind, own: k.ownSound) }
        case .reached: feedback.buzz(longPress: false)
        case let .click(x, y):
            down = CGPoint(x: CGFloat(x) / density, y: CGFloat(y) / density)
            view.act(k, k.actions["send"] ?? "", places[t.key].flatMap(touch))
        case .doubleTap: view.act(k, k.actions["double-tap"] ?? "", nil)
        case .repeat: view.tapped(heldForBar ? "backspace-bar" : "backspace", nil)
        case .bubble:
            // 连按's letter the nine key types now
            let run = view.board == "Text" ? view.letterKeys?.peek(send: k.actions["send"] ?? "",
                                                                   time: KeyClock.now()) : nil
            bubble(t.key, k, run ?? bubbleText(k))
        case .bubbleFirst:
            let f = first(of: k)
            bubble(t.key, k, f.map { previewOf(k, $0.text) }, words: true, template: f?.template)
        case let .bubbleCommand(command): bubble(t.key, k, CommandNames.all[command], words: true)
        case let .bubbleText(text, template): bubble(t.key, k, text, words: true, template: template)
        case .bubbleGone: bubbleGone(t.key)
        case .long: long(t.key, k)
        case let .menu(command, disabled, down):
            if command == "choose_input_method" { methodsMenu(t.key, k, down) } else { editingMenu(t.key, k, down, disabled) }
        case let .popupMove(x, y):
            slid(t.key, x, y)
        case let .popupUp(cancelled):
            if cancelled, moves(k) { view.gesture(.cancelled) }
            lifted(t.key, cancelled)
        case .first: if let f = first(of: k) { type(f.text, commit: f.commit) }
        case let .command(command): view.gesture(.command(command))
        case let .press(c): view.press(c)
        case let .text(text): type(text, commit: "as-is")
        case let .cursor(steps): view.gesture(.cursor(Int(steps)))
        case let .lines(lines): view.gesture(.lines(Int(lines)))
        case .deleteBegin: view.gesture(.deleteBegin)
        case let .deleteMove(steps): view.gesture(.deleteMove(Int(steps)))
        case let .deleteLines(lines): view.gesture(.deleteLines(Int(lines)))
        case .deleteEnd: view.gesture(.deleteEnd)
        case .reset: view.gesture(.reset)
        case .stroke, .tone, .twoFinger, .trail, .trailGone, .glided: break
        }
    }

    private func moves(_ k: KeyNode) -> Bool { ["sym:BackSpace", "sym:space"].contains(k.actions["send"]) }

    private func sound(_ k: KeyNode) -> KeyFeedback.Sound {
        if k.actions["send"] == "sym:BackSpace" { return .delete }
        return k.kind == "letter" || SceneView.name(k)?.count == 1 ? .letter : .function
    }

    private func board(_ act: TouchAct) {
        switch act {
        case let .trail(from, points):
            quietly {
                if from == 0 {
                    line = CGMutablePath()
                    let tone = strokeLift != nil && tones()
                    trail.strokeColor = UIColor(argb: view.colors[tone ? "keyText" : "accentKey"] ?? 0).cgColor
                    view.popLayer.addSublayer(trail)
                }
                for i in stride(from: 0, to: points.count - 1, by: 2) {
                    let p = CGPoint(x: CGFloat(points[i]) / density, y: CGFloat(points[i + 1]) / density)
                    if line.isEmpty { line.move(to: p) } else { line.addLine(to: p) }
                }
                // the layer keeps a path of its own only where it is another object
                trail.path = line.copy()
            }
        case .trailGone: quietly { trail.removeFromSuperlayer() }
        case let .glided(path, centres): view.glided(path, centres)
        case let .stroke(stroke): view.gesture(.stroke(stroke))
        case let .tone(tone): view.gesture(.tone(Int(tone)))
        case let .twoFinger(command): view.gesture(.command(command))
        default: break
        }
    }

    private func long(_ n: UInt32, _ k: KeyNode) {
        if k.actions["send"] == "lang" {
            view.langHeld()
        } else if k.actions["send"] == "sym:space" {
            if let held = spaceHeld(stored: settings.spaceHold) { view.gesture(.spaceHeld(held)) }
        } else if locks(k) {
            view.toggleNumberLock()
        } else if Self.locksCaps(k) {
            view.act(k, Self.capsLock, nil)
        } else if let roots = roots(of: k) {
            // shown large till the key is let go, with nothing to pick and nothing typed
            bubble(n, k, roots)
        } else if let list = list(of: k) {
            openPopup(n, k.bounds, list)
        } else if let command = Self.longCommand(k) {
            view.gesture(.command(command))
        } else if !k.menu.isEmpty {
            let menu = keyMenu(actions: k.menu)
            guard !menu.items.isEmpty else { return }
            openPopup(n, k.bounds, KeyList(name: k.id, items: menu.items, commits: menu.commits, row: 0, first: -1, focus: 0),
                      menu: (0, false, []))
        }
    }

    // a letter layout's panel-lock locks nothing
    private func locks(_ k: KeyNode) -> Bool { view.board == "Number" && k.actions["long-press"] == "panel-lock" }

    private static let capsLock = "caps:lock"

    private static func locksCaps(_ k: KeyNode) -> Bool { functionLongPress(id: k.id) == capsLock }

    // 123's and 符's, as every keyboard's on Android
    private static func longCommand(_ k: KeyNode) -> String? {
        ["unicode": "unicode", "quickphrase": "quick_input"][functionLongPress(id: k.id)]
    }

    private func editingMenu(_ n: UInt32, _ k: KeyNode, _ down: Bool, _ disabled: [Int32]) {
        let menu = editMenu()
        let list = KeyList(name: k.id, items: menu.commands.map { CommandNames.all[$0] ?? $0 },
                           commits: menu.commands.map { "command:" + $0 }, row: 0, first: -1, focus: 0)
        openPopup(n, k.bounds, list, menu: (menu.start, down, disabled))
    }

    private func methodsMenu(_ n: UInt32, _ k: KeyNode, _ down: Bool) {
        let menu = methodMenu(enabled: Typing.shared.enabled, current: Typing.shared.im,
                              fit: UInt32(max(0, view.bounds.width / Self.methodCell)), toward: Typing.shared.quickTarget())
        let list = KeyList(name: k.id, items: menu.methods.map(InputMethod.name) + ["更多…"],
                           commits: menu.methods.map { "method:" + $0 } + ["command:choose_input_method"], row: 0, first: -1,
                           focus: 0)
        openPopup(n, k.bounds, list, menu: (menu.start, down, menu.current.map { [$0] } ?? []))
    }

    private func lifted(_ n: UInt32, _ cancelled: Bool) {
        guard let p = popups[n] else {
            bubbleGone(n)
            return
        }
        closePopup(n)
        let at = Int(p.open.picked())
        guard !cancelled, p.items.indices.contains(at) else { return }
        let commit = p.commits[at]
        if commit.hasPrefix("command:") {
            view.gesture(.command(String(commit.dropFirst("command:".count))))
        } else if commit.hasPrefix("method:") {
            view.gesture(.method(String(commit.dropFirst("method:".count))))
        } else {
            let text = Self.template(p.templates, at).map(LiveVariables.filled) ?? p.items[at]
            if !text.isEmpty { type(text, commit: commit) }
        }
    }

    // the keys as drawn, in whole pixels, and where the finger came down on the [hit]th
    private func touch(_ hit: Int) -> KeyTouch? {
        let board = view.shownBoard
        // a letter keyboard's keys go by their own characters
        let chars = view.typingChars
        guard let scene = view.scene, chars != nil || ["Text", "Luan17"].contains(board) else { return nil }
        let s = Double(density)
        let pt = { (px: Double) in Float(px.rounded() / s) }
        let keys = scene.keys.enumerated().map { i, k in
            DrawnKey(send: chars.map { $0.indices.contains(i) ? $0[i] : "" } ?? k.actions["send"] ?? "",
                     left: pt(k.bounds.left), top: pt(k.bounds.top), right: pt(k.bounds.right), bottom: pt(k.bounds.bottom))
        }
        return KeyTouch(keys: keys, hit: UInt32(hit), x: Float(down.x), y: Float(down.y), nine: false, coded: chars != nil)
    }

    // MARK: what a key's touches show and type

    // a table's key's, where the keys show them all
    private func roots(of k: KeyNode) -> String? {
        guard view.shownBoard == "Text", let name = k.shortcut, name.hasPrefix("full/") else { return nil }
        return view.method.table?.roots[String(name.dropFirst("full/".count))]
    }

    // SceneBehavior's long press: a named key's is its built-in list, another's its layout's `<popup from="list">`;
    // Shift and the like act by name, not by a list
    private func list(of k: KeyNode) -> KeyList? {
        guard view.scene?.popups != false else { return nil }
        if let name = k.shortcut {
            guard let l = view.lists[name], !l.items.isEmpty else { return nil }
            return l
        }
        guard k.popupFrom == "list", !k.popupItems.isEmpty else { return nil }
        return KeyList(name: k.id, items: k.popupItems, commits: k.popupItems.map { _ in "key" }, row: 0, first: -1,
                       focus: 0)
    }

    // what a swipe toward it types: a named key's first
    private func first(of k: KeyNode) -> (text: String, commit: String, template: String?)? {
        if let name = k.shortcut {
            guard let l = view.lists[name], l.first >= 0, Int(l.first) < l.items.count else { return nil }
            let i = Int(l.first), template = Self.template(l.templates, i)
            return (template.map(LiveVariables.filled) ?? l.items[i], l.commits[i], template)
        }
        return nil
    }

    // SceneBehavior.content: a letter's face, another typing key's character
    private func bubbleText(_ k: KeyNode) -> String? {
        guard settings.bubbles, view.scene?.preview != false,
              keyBubbles(role: k.role, kind: k.kind, label: k.label, preview: k.actions["preview"]) else { return nil }
        if k.kind == "letter" { return k.label }
        let send = k.actions["send"] ?? ""
        if let text = SceneView.committed(send) { return text }
        if send.hasPrefix("code:"), case let .code(_, plain)? = layoutTap(action: send) { return plain.isEmpty ? k.label : plain }
        return SceneView.name(k).map { previewOf(k, $0) } ?? k.label
    }

    // TextKeyboard.previewOf: a mark as the engine types it, but an address's keys show what they commit (. not 。)
    private func previewOf(_ k: KeyNode, _ text: String) -> String {
        text.count != 1 || Self.addressRoles.contains(k.role ?? "") ? text : view.punctuation[text] ?? text
    }

    private static let shortcut = "action:shortcut:"

    /// What PopupKeyboardUi.onTrigger gives, through the engine or past it. [picked]: by a swipe or a long press.
    func type(_ text: String, commit: String, picked: Bool = true) {
        if commit.hasPrefix(Self.shortcut) { return view.shortcut(String(commit.dropFirst(Self.shortcut.count))) }
        if view.board == "Text", commit == "key", let sent = view.letterKeys?.picked(text: text, spells: view.spells) {
            view.boardSent(sent, nil)
            view.shiftUsed()
            return
        }
        // T9Keyboard.chosen: a nine key's letter goes in as it is, after the first candidate; so does 笔画's, else a stroke
        if view.lettersAreCodes, commit == "key", let c = text.first, text.count == 1, c.isASCII,
           c.isLetter || c.isNumber {
            view.typed(text)
            return
        }
        switch KeyPopups.typed(text, commit: commit) {
        case .nothing: NSLog("youmo scene: the popup's %@ does nothing yet", commit)
        case let .key(k): view.tapped((picked ? KeyPopups.picked : "") + k, nil)
        case let .text(t): view.typed(t)
        }
        view.shiftUsed()
    }

    #if DEBUG
    /// What was announced of the popups, the tests'.
    var said: [String] = []

    /// The list a held key shows, as drawn, and the one the finger is on; the tests' (it is a layer, no element).
    var shownPopup: (labels: [String], picked: Int?)? {
        popups.values.first.map { p in (p.labels, p.labels.indices.contains(Int(p.open.picked())) ? Int(p.open.picked()) : nil) }
    }
    /// How wide each key or cell of it is, in px.
    var shownCell: Double? { popups.values.first?.sizes.first }
    /// The keys whose bubble is up.
    var shownBubbles: Int { bubbles.count }
    /// Those on their way: still for their least time, and fading.
    var leavingPops: (staying: Int, fading: Int) { (staying.count, fading.count) }
    /// The popups' layers that move now.
    var movingPops: Int { (view.popLayer.sublayers ?? []).filter(LayerMotion.moving).count }
    var trailShown: Bool { trail.superlayer != nil }
    #endif

    // MARK: bubbles and popups, over the keys and the bar

    // PopupComponent.place: centred over the key, kept inside the keyboard, its foot on the key's; [words]: what a swipe
    // gives, fitted where it is more than a character
    private func bubble(_ n: UInt32, _ k: KeyNode, _ text: String?, words: Bool = false, template: String? = nil) {
        // the key's own bubble says something else now: in its place, with no motion of its own
        let was = bubbles[n]?.key == k.id ? bubbles[n] : nil
        if was == nil { bubbleGone(n) } else { view.live.none("bubble \(n)") }
        for i in staying.indices.reversed() where staying[i].bubble.key == k.id {
            let b = staying.remove(at: i)
            b.timer.invalidate()
            quietly { b.bubble.layer.removeFromSuperlayer() }
        }
        let clock = LiveVariables.clock()
        let text = template.map { fillIn(template: $0, clock: clock) } ?? text
        guard let text, !text.isEmpty, let t = view.sceneTheme?.theme else { return bubbleGone(n, atOnce: true) }
        let b = k.bounds
        guard case let .scene(bubble)? = view.ask({
            words ? scenePreviewWords(theme: t, env: view.envJson, measurer: view.measurer, text: text, keyWidth: b.width)
                : scenePreview(theme: t, env: view.envJson, measurer: view.measurer, text: text, keyWidth: b.width, size: nil)
        }) else { return bubbleGone(n, atOnce: true) }
        let width = Double(view.bounds.width * density)
        let left = min(max(b.centerX - bubble.width / 2, 0), max(0, width - bubble.width))
        // an extension draws nothing above its view: a first row's bubble taller than the room over it comes down
        let l = layer(bubble, left: left, top: max(b.bottom - bubble.height, -Double(view.roomAbove * density)))
        let now = KeyClock.now()
        var shown = was ?? Bubble(key: k.id)
        shown.shownAt = now
        quietly {
            shown.layer.sublayers = [l]
            if was == nil { view.popLayer.addSublayer(shown.layer) }
        }
        if was == nil {
            endFades()
            shown.going = comes(shown.layer, "preview", b, since: now - lastBubbleAt)
        }
        lastBubbleAt = now
        bubbles[n] = shown
        guard let template else { return }
        view.live.show("bubble \(n)", [template], clock: clock) { [weak self] in self?.bubble(n, k, text, words: words, template: template) }
    }

    // a list's [i]th item's, of variables
    private static func template(_ of: [String], _ i: Int) -> String? {
        of.indices.contains(i) && !of[i].isEmpty ? of[i] : nil
    }

    /// The popup's items of variables said as they are now, its keys where they were.
    private func turn(_ n: UInt32) {
        guard var p = popups[n] else { return }
        let clock = LiveVariables.clock()
        for i in p.items.indices {
            guard let template = Self.template(p.templates, i) else { continue }
            p.items[i] = fillIn(template: template, clock: clock)
            p.labels[i] = p.items[i]
        }
        popups[n] = p
        draw(p)
        tell(n, p, clock)
    }

    private func tell(_ n: UInt32, _ p: OpenPopup, _ clock: Int64) {
        view.live.show("popup \(n)", p.templates.filter { !$0.isEmpty }, clock: clock) { [weak self] in self?.turn(n) }
    }

    // [atOnce]: another popup takes its place
    private func bubbleGone(_ n: UInt32, atOnce: Bool = false) {
        guard let b = bubbles.removeValue(forKey: n) else { return }
        view.live.none("bubble \(n)")
        let stays = atOnce ? 0 : bubbleStays(sinceMs: KeyClock.now() - b.shownAt)
        guard stays > 0 else { return leaves(b.layer, atOnce ? nil : b.going) }
        staying.append((b, KeyClock.after(Double(stays) / 1000) { [weak self] in
            guard let self else { return }
            staying.removeAll { $0.bubble.layer === b.layer }
            leaves(b.layer, b.going)
        }))
    }

    // [layer] over a key at [key] comes as its theme and the settings have it; how it is to go
    private func comes(_ layer: CALayer, _ widget: String, _ key: Box, since: Int64 = 0) -> PopupMove? {
        let themes = feedback.fx.moving
        // a bubble has no motion but the theme's
        guard let t = view.sceneTheme?.theme, themes || widget != "preview" else { return nil }
        let m = popupMoves(theme: t, env: view.envJson, widget: widget, sinceMs: since, themes: themes, still: feedback.fx.still)
        if let c = m.coming {
            let s = CGFloat(density)
            LayerMotion.come(layer, c, about: CGPoint(x: CGFloat(key.centerX) / s, y: CGFloat(key.centerY) / s))
        }
        return m.going
    }

    // gone at once with no motion, or with VoiceOver on, whose touch a fading one would still take
    private func leaves(_ layer: CALayer, _ going: PopupMove?) {
        guard let going, going.ms > 0, feedback.fx.moving, !UIAccessibility.isVoiceOverRunning else {
            return quietly { layer.removeFromSuperlayer() }
        }
        quietly { LayerMotion.go(layer, going) }
        fading.append((layer, KeyClock.after(Double(going.ms) / 1000 * LayerMotion.slower) { [weak self] in
            self?.fading.removeAll { $0.layer === layer }
            layer.removeFromSuperlayer()
        }))
    }

    private func endFades() {
        guard !fading.isEmpty else { return }
        quietly {
            for f in fading {
                f.timer.invalidate()
                f.layer.removeFromSuperlayer()
            }
        }
        fading = []
    }

    // PopupComponent.showKeyboard with PopupKeyboardUi: the list's keys over the key, the first under the finger; a menu's
    // in one row, the [start]th over the key
    private func openPopup(_ n: UInt32, _ key: Box, _ list: KeyList,
                           menu: (start: UInt32, down: Bool, disabled: [Int32])? = nil) {
        guard let t = view.sceneTheme?.theme else { return }
        let s = Double(density)
        let px = { (pt: Double) in (pt * s).rounded(.down) }
        let outer = Box(left: 0, top: -Double(view.roomAbove) * s, right: Double(view.bounds.width) * s,
                        bottom: Double(view.bounds.height) * s)
        let count = UInt32(list.items.count)
        let keyHeight = px(Self.keyHeight), lift = Int32(px(Self.lift))
        let clock = LiveVariables.clock()
        let items = list.items.enumerated().map { i, t in
            Self.template(list.templates, i).map { fillIn(template: $0, clock: clock) } ?? t
        }
        // PopupComponent.explicitLabels: a key's mark as the engine types it (letters and digits are in no map)
        let labels = zip(items, list.commits).map { t, c in c == "key" ? view.punctuation[t] ?? t : t }
        let keys = PopupKeys(count: count, row: list.row, first: list.first, focus: list.focus, keyHeight: Int32(keyHeight),
                             lift: lift, outer: Self.box(outer), trigger: Self.box(key), centred: list.centred)
        guard case let .numbers(sizes)? = view.ask({
            menu == nil ? scenePopupKeys(theme: t, env: view.envJson, measurer: view.measurer, labels: labels,
                                         columns: keys.columns(), room: keys.room() ?? outer.width, minWidth: px(Self.keyMinWidth), height: keyHeight)
                : sceneMenuKeys(theme: t, env: view.envJson, measurer: view.measurer, labels: labels, commits: list.commits)
        }), sizes.count >= 3 else { return }
        let open = menu.map {
            PopupOpen.menu(count: count, cellWidth: sizes[0], cellHeight: sizes[1], lift: Int32(px(Self.menuLift)), start: $0.start,
                           down: $0.down, outer: Self.box(outer), trigger: Self.box(key), disabled: $0.disabled)
        } ?? keys.open(keyWidth: sizes[0])
        bubbleGone(n, atOnce: true)
        closePopup(n, atOnce: true)
        var p = OpenPopup(items: items, labels: labels, commits: list.commits, templates: list.templates, open: open, sizes: sizes,
                          off: menu?.disabled)
        // over another finger's bubble
        p.layer.zPosition = 1
        guard draw(p) else { return }
        p.going = comes(p.layer, menu == nil ? "popup" : "menu", key)
        popups[n] = p
        say(p)
        tell(n, p, clock)
    }

    /// Its keys are no elements of VoiceOver's: the finger is held on the key that opened it, and it slides to them.
    private func say(_ p: OpenPopup) {
        let text = p.open.said(labels: p.labels)
        #if DEBUG
        said.append(text)
        #endif
        UIAccessibility.post(notification: .announcement, argument: text)
    }

    @discardableResult
    private func draw(_ p: OpenPopup) -> Bool {
        guard let t = view.sceneTheme?.theme, case let .scene(keys)? = view.ask({
            if let off = p.off {
                return sceneMenu(theme: t, env: view.envJson, measurer: view.measurer, labels: p.labels, commits: p.commits,
                                 order: p.open.rows().first ?? [], selected: p.open.selected(), disabled: off)
            }
            return scenePopup(theme: t, env: view.envJson, measurer: view.measurer, labels: p.labels, rows: p.open.rows(),
                              width: p.sizes[0], height: p.sizes[1], size: p.sizes[2], selected: p.open.picked())
        }) else { return false }
        let l = layer(keys, left: Double(p.open.left()), top: Double(p.open.top()))
        quietly {
            p.layer.sublayers = [l]
            if p.layer.superlayer == nil { view.popLayer.addSublayer(p.layer) }
        }
        return true
    }

    private func closePopup(_ n: UInt32, atOnce: Bool = false) {
        guard let p = popups.removeValue(forKey: n) else { return }
        view.live.none("popup \(n)")
        leaves(p.layer, atOnce ? nil : p.going)
    }

    private func slid(_ n: UInt32, _ x: Float, _ y: Float) {
        guard let p = popups[n], p.open.moved(x: x, y: y) else { return }
        if p.open.selected() >= 0 { feedback.buzz(longPress: false) }
        draw(p)
        say(p)
    }

    // MARK: a symbol of the symbol panel held

    // no key's number
    private static let symbol = UInt32.max

    /// Its variants over its cell [at] (px); false for a symbol without.
    func holdSymbol(_ symbol: String, at: Box) -> Bool {
        let items = symbolPopup(symbol: symbol)
        guard !items.isEmpty else { return false }
        openPopup(Self.symbol, at, KeyList(name: symbol, items: items, commits: items.map { _ in "as-is" }, row: 0, first: -1, focus: 0))
        guard popups[Self.symbol] != nil else { return false }
        feedback.buzz(longPress: true)
        return true
    }

    /// The finger at [x], [y] (px).
    func symbolMoved(x: CGFloat, y: CGFloat) { slid(Self.symbol, Float(x), Float(y)) }

    /// The variant let go on; nil where none, or [cancelled].
    func symbolLifted(cancelled: Bool = false) -> String? {
        guard let p = popups[Self.symbol] else { return nil }
        closePopup(Self.symbol)
        let at = Int(p.open.picked())
        return !cancelled && p.items.indices.contains(at) ? p.items[at] : nil
    }

    private func layer(_ scene: Scene, left: Double, top: Double) -> CALayer {
        let s = Double(density)
        let l = CALayer()
        l.frame = CGRect(x: left / s, y: top / s, width: scene.width / s, height: scene.height / s)
        view.painter.add(scene.base, to: l, scale: s)
        for k in scene.keys { view.painter.add(k.ops(pressed: false), to: l, scale: s) }
        return l
    }

    private func quietly(_ f: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        f()
        CATransaction.commit()
    }
}

// a long press's keys or a menu as shown; the keys' width, height and text size
private struct OpenPopup {
    let layer = CALayer()
    var items: [String]
    var labels: [String]
    var commits: [String]
    /// The variables texts of [items], empty where it is none.
    var templates: [String]
    var open: PopupOpen
    var sizes: [Double]
    // a menu's faded cells; nil for a long press's keys
    var off: [Int32]?
    var going: PopupMove?
}

// a key's bubble as shown: its layer the same as its text changes
private struct Bubble {
    let layer = CALayer()
    let key: String
    var shownAt: Int64 = 0
    var going: PopupMove?
}
