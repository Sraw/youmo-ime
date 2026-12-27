import UIKit

/// The bar with nothing typed: Android's IdleUi, the menu key first (unless the user took it off), those pinned at the left,
/// the toolbar's buttons while it is open, those pinned at the right. Which, where and how wide is the board crate's.
final class Toolbar: UIView {
    /// Android's key of a bar button this keyboard has and its words (ToolbarWorks, which 工具栏按钮 offers).
    static let names = Dictionary(uniqueKeysWithValues: ToolbarWorks.names.map { ($0.key, $0.name) })
    /// The engine's toggles by what each turns on (ToolbarButtonLooks.toggle), for ⋯'s cells and VoiceOver: lit while it is.
    static let toggles = ["trad_simp": "繁体", "full_width": "全角", "punctuation": "中文标点"]
    static func onSaid(_ on: Bool) -> String { on ? "已开" : "已关" }
    static let more = "more", menu = "menu"
    private static let back = "back"
    static func feedbackSaid(_ key: String, on: Bool) -> String {
        (key == "key_sound" ? "按键音" : "振动") + (on ? "：开" : "：关")
    }
    // KawaiiBarComponent.MIN_TOUCH_DP
    static let button: CGFloat = 44

    var tapped: (String) -> Void = { _ in }
    /// A button held: the menu of where it goes, or its own (🌐 pinned) as the crate says.
    var pressed: (String) -> Void = { _ in }
    /// An arrow held down and let go: its steps one slide, as the editing panel's arrows.
    var held: (Bool) -> Void = { _ in }
    private static let arrows: Set<String> = ["cursor_left", "cursor_right"]
    // TextEditPanel's
    private static let repeatAfter = 0.4, repeatEvery = 0.05
    private var timer: KeyTimer?
    /// ⋯'s panel: the toolbar's with no room on it, then its own.
    private(set) var panel: [BarButton] = []
    private let fold: BarFold
    private var buttons: [String: ToolButton] = [:]
    // what the theme writes, as the buttons were made for it
    private var dressed: ThemeLooks?
    /// The address suggestions, in the room the folded toolbar leaves.
    let addresses = AddressRow()

    private var shown: (width: CGFloat, state: String, stored: String, works: [String], lit: String)?
    /// What a long press's pin is measured against: the bar's buttons the keyboard has, its width, the menu key there.
    private(set) var room: (works: [String], row: Int32, menu: Bool) = ([], 0, true)
    private(set) var moreOnly = false
    /// Over the whole bar, both sides' buttons too (idle_bar.rs covers): the first slot is the arrow back, [backed] told of
    /// its tap, and the right's last stays.
    var over: UIView? {
        didSet {
            guard over !== oldValue else { return }
            oldValue?.removeFromSuperview()
            if let over { addSubview(over) }
            setNeedsLayout()
        }
    }
    var backed: () -> Void = {}
    /// The digits, made as they are asked for; over all of the bar.
    var digits: () -> SceneView? = { nil }
    private(set) var row: SceneView?
    /// Where what it shows starts: under the code row, or at the bar's top while it fills that. The buttons' touch is all
    /// the bar's height.
    private var top: CGFloat = 0
    // arrows held repeat where pinned; on the toolbar they have the menu
    private var repeating: Set<String> = []

    // those of [names] the input method has now: Android's ToolbarConfig.Situation
    private func offered(_ key: String, _ toggles: [BarToggle]) -> Bool {
        switch key {
        case "keyboard": return KeyboardPicker.offered(Typing.shared.im, scheme: Typing.shared.scheme)
        case "trad_simp", "full_width", "punctuation": return toggles.contains { $0.key == key }
        case "word_hint": return Typing.shared.wordHintsHere
        case "number_row": return fold.offersNumberRow()
        default: return true
        }
    }

    /// [fold]: open or shut as the user left it, past this showing.
    init(fold: BarFold) {
        self.fold = fold
        super.init(frame: .zero)
        accessibilityIdentifier = "toolbar"
        addresses.isHidden = true
        addresses.offered = { [weak self] in
            self?.fold.addresses(offered: $0)
            self?.setNeedsLayout()
        }
        addSubview(addresses)
        // VoiceOver's user has the menu key at once, not at the next layout
        NotificationCenter.default.addObserver(self, selector: #selector(voiceOverChanged), name: UIAccessibility.voiceOverStatusDidChangeNotification, object: nil)
    }

    @objc private func voiceOverChanged() { setNeedsLayout() }

    required init?(coder: NSCoder) { fatalError("made in code") }

    // as the theme's toolbar has them in the scenes on
    private func tint(lit: Bool) -> UIColor {
        let sizes = (superview as? CandidateBar)?.iconSizes
        return (lit ? sizes?.onIcon : sizes?.icon).map { UIColor(argb: $0) } ?? (lit ? look.accent : look.quiet)
    }

    var look = PanelLook() {
        didSet {
            for (key, b) in buttons { b.tintColor = tint(lit: key == "habits" && !Shared.useHabits) }
            addresses.look = look
        }
    }

    /// Whether the keyboard is one-handed.
    var oneHanded: () -> Bool = { false }
    /// The width of its buttons, told at each layout.
    var celled: (CGFloat) -> Void = { _ in }

    /// The buttons of a bar [width] wide, and what they were worked out from.
    private func slots(_ width: CGFloat) -> (slots: BarSlots, stored: String, works: [String], menu: Bool) {
        let stored = Shared.settings?.string(forKey: "toolbar_buttons") ?? ""
        let toggles = Typing.shared.toggles
        let works = Self.names.keys.filter { offered($0, toggles) }.sorted()
        let setting = Shared.settings?.object(forKey: "toolbar_expand_button") as? Bool ?? true
        let menu = barMenuShown(setting: setting, screenReader: UIAccessibility.isVoiceOverRunning)
        let s = barSlots(stored: stored, works: works, row: Int32(width), preferred: Int32(Self.button), menuHidden: !menu,
                         digits: fold.offersNumberRow())
        return (s, stored, works, menu)
    }

    /// The width of its buttons in a bar [width] wide.
    func cell(in width: CGFloat) -> CGFloat { CGFloat(slots(width).slots.cell) }

    override func layoutSubviews() {
        super.layoutSubviews()
        let (s, stored, works, menuShown) = slots(bounds.width)
        let toggles = Typing.shared.toggles
        let wordHint = EngineOptions.set(["EnglishSuggest"], in: Shared.settings)["EnglishSuggest"] != "False"
        let habits = Shared.useHabits
        let feedback = ["key_sound", "vibration"].map { ($0, KeyboardPanels.feedbackLit($0)) }
        let oneHanded = oneHanded()
        let lit = toggles.map { "\($0.key)=\($0.on)" }.joined(separator: ",") + ",word_hint=\(wordHint),habits=\(habits),one_handed=\(oneHanded)" +
            feedback.map { ",\($0.0)=\($0.1)" }.joined()
        // s.menu is off too while there is nothing to open, which a button moved there brings back
        let everything = barSlots(stored: stored, works: Self.names.keys.sorted(), row: Int32(bounds.width), preferred: Int32(Self.button), menuHidden: !menuShown)
        room = (ToolbarWorks.withPins(works, everything), Int32(bounds.width), menuShown)
        moreOnly = s.moreOnly
        // counts only with no menu key on the bar
        let even = !menuShown && Shared.settings?.object(forKey: ToolbarWorks.evenKey) as? Bool ?? false
        fold.evenly(even: even)
        let open = fold.open(moreOnly: s.moreOnly)
        // evenly spaced, the bar has no middle for the address suggestions: they cover it
        let covered = over != nil || fold.addressesShown()
        let cell = CGFloat(s.cell)
        if bounds.width > 0 { celled(cell) }
        let lead = CGFloat((s.menu ? 1 : 0) + s.left.count)
        // no code while it is shown (KeyboardPanels.barIdle), but a notice there may be
        let bar = superview as? CandidateBar
        let fills = toolbarFills(on: bar?.style.toolbarFills ?? false, rowInKeyboard: true, rowEmpty: bar?.notice == nil, toolbarShown: !covered)
        bar?.rowFilled = fills
        top = fills ? 0 : bar?.codeHeight ?? 0
        let high = max(0, bounds.height - top)
        let all = CGRect(x: cell, y: top, width: max(0, bounds.width - cell * (s.pinned.isEmpty ? 1 : 2)), height: high)
        addresses.frame = covered ? all : CGRect(x: cell * lead, y: top, width: max(0, bounds.width - cell * (lead + CGFloat(s.pinned.count))), height: high)
        // of the empty bar, where its buttons leave room
        addresses.folded = over == nil && (covered || !open && !even && s.addresses)
        over?.frame = all
        let digits = fold.numberRowShown()
        over?.isHidden = digits
        if digits { addresses.folded = false }
        showRow(digits ? CGRect(x: 0, y: top, width: bounds.width, height: high) : nil)
        let state = "\(open),\(digits),\(over != nil),\(covered),\(menuShown),\(even),\(top),\(high),\(bar?.iconSizes.all ?? 100),\(bar?.iconSizes.icon ?? 0),\(bar?.iconSizes.onIcon ?? 0),\((bar?.iconSizes.own ?? [:]).sorted { $0.key < $1.key })"
        let theme = bar?.theme ?? ThemeLooks()
        if let shown, shown == (bounds.width, state, stored, works, lit), dressed == theme { return }
        guard bounds.width > 0 else { return }
        shown = (bounds.width, state, stored, works, lit)
        dressed = theme
        panel = s.panel
        let first = s.moreOnly ? BarButton(key: Self.more, icon: Self.more) : BarButton(key: Self.menu, icon: menuIcon(open: open))
        var placed: [(BarButton, CGFloat)] = s.menu ? [(first, 0)] : []
        placed += s.left.enumerated().map { ($1, cell * CGFloat($0 + (s.menu ? 1 : 0))) }
        if open { placed += s.toolbar.enumerated().map { ($1, cell * (lead + CGFloat($0))) } }
        let right = bounds.width - cell * CGFloat(s.pinned.count)
        placed += s.pinned.enumerated().map { ($1, right + cell * CGFloat($0)) }
        let spots = even && !open && !covered
            ? barSpread(row: bounds.width, cell: cell, left: UInt32(s.left.count), right: UInt32(s.pinned.count), petStart: 0, petEnd: 0) : []
        if covered { placed = [(BarButton(key: Self.back, icon: menuIcon(open: false)), 0)] + placed.suffix(s.pinned.isEmpty ? 0 : 1) }
        if digits { placed = [] }
        let sides = Set((s.left + s.pinned).map(\.key))
        var gone = buttons
        for (i, (b, x)) in placed.enumerated() {
            // an arrow made for the other place is made anew
            if Self.arrows.contains(b.key), repeating.contains(b.key) != sides.contains(b.key), let old = gone.removeValue(forKey: b.key) {
                old.removeFromSuperview()
                buttons[b.key] = nil
            }
            let v = gone.removeValue(forKey: b.key) ?? made(b.key, repeats: sides.contains(b.key))
            let toggle = toggles.first { $0.key == b.key }
            let on = b.key == "word_hint" ? wordHint : feedback.first { $0.0 == b.key }?.1
            let icon = on.map { barIcon(key: b.key, on: $0) } ?? toggle?.icon ?? b.icon
            // habits off is lit, as Android's: the keyboard is not as the user left it. A toggle is told by its icon alone
            // here, and lit in ⋯
            let lit = b.key == "habits" && !habits
            v.setImage(theme.icon(icon, side: bar?.iconSide(icon, cell: cell, row: high) ?? PanelIcon.side, tint: tint(lit: lit)), for: .normal)
            v.ground = .init(theme.shell, lit: lit, most: bar?.lineHeight ?? high)
            if let toggle {
                v.accessibilityLabel = Self.toggles[b.key]
                v.accessibilityValue = Self.onSaid(toggle.on)
            }
            if b.key == "one_handed" { v.accessibilityValue = Self.onSaid(oneHanded) }
            if b.key == "word_hint" { v.accessibilityLabel = wordHint ? "单词提示：开" : "单词提示：关" }
            if let on, b.key != "word_hint" { v.accessibilityLabel = Self.feedbackSaid(b.key, on: on) }
            if b.key == "habits" { v.accessibilityLabel = habits ? "不用我的输入习惯" : "恢复我的输入习惯" }
            v.tintColor = tint(lit: lit)
            if spots.isEmpty {
                v.contentEdgeInsets = UIEdgeInsets(top: top, left: 0, bottom: 0, right: 0)
                v.frame = CGRect(x: x, y: 0, width: cell, height: bounds.height)
            } else {
                // the icon in its slot, the touch up to the middle of the gaps
                let p = spots[i]
                v.contentEdgeInsets = UIEdgeInsets(top: top, left: p.at - p.from, bottom: 0, right: p.to - p.at - cell)
                v.frame = CGRect(x: p.from, y: 0, width: p.to - p.from, height: bounds.height)
            }
            if b.key == Self.back { v.accessibilityLabel = moreOnly ? "返回工具栏" : "展开工具栏" }
            if b.key == Self.menu { v.accessibilityLabel = open ? "隐藏工具栏" : "展开工具栏" }
        }
        for (key, v) in gone {
            v.removeFromSuperview()
            buttons[key] = nil
        }
        // left to right, whatever was made first
        var read: [UIView] = placed.compactMap { buttons[$0.0.key] }
        if let row { read = [row] } else if covered { read.insert(over ?? addresses, at: 1) } else { read.append(addresses) }
        accessibilityElements = read
    }

    /// The number row is all that is read of the bar.
    override func accessibilityPerformEscape() -> Bool {
        guard row != nil else { return super.accessibilityPerformEscape() }
        fold.askNumberRow(asked: false)
        setNeedsLayout()
        return true
    }

    private func showRow(_ at: CGRect?) {
        guard let at else {
            row?.removeFromSuperview()
            row = nil
            return
        }
        if row == nil, let made = digits() {
            row = made
            addSubview(made)
        }
        row?.roomAbove = at.minY
        if row?.frame != at { row?.frame = at }
    }

    /// The menu key's tap, there or taken off: the 工具栏 command's.
    func menuTapped() {
        if over != nil { return goBack() }
        fold.menuTapped(now: KeyClock.now())
        setNeedsLayout()
    }

    // to the toolbar, or the bar at rest where it has nothing to open
    private func goBack() {
        guard over != nil else {
            fold.menuTapped(now: KeyClock.now())
            return setNeedsLayout()
        }
        backed()
        // a copy offered under the sum
        if over != nil { return setNeedsLayout() }
        if !moreOnly, !fold.open(moreOnly: false) { fold.menuTapped(now: KeyClock.now()) }
        setNeedsLayout()
    }

    // the empty code row over the suggestions is theirs to tap too, as over the buttons
    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        super.hitTest(bounds.contains(point) ? under(point) : point, with: event)
    }

    private func under(_ p: CGPoint) -> CGPoint { CGPoint(x: p.x, y: max(p.y, top)) }

    private lazy var swipe: UIPanGestureRecognizer = {
        let g = UIPanGestureRecognizer(target: self, action: #selector(swiped(_:)))
        g.delegate = self
        return g
    }()

    @objc private func swiped(_ g: UIPanGestureRecognizer) {
        guard g.state == .ended else { return }
        let t = g.translation(in: self)
        guard barSwipedAcross(x: t.x, y: t.y, threshold: max(Self.button, 40)) else { return }
        let at = g.location(in: self), from = CGPoint(x: at.x - t.x, y: at.y - t.y)
        // ⌄ swiped sideways, as Android's
        if fold.offersNumberRow(), buttons["hide"]?.frame.contains(from) == true { return tapped("number_row") }
        if fold.swiped(now: KeyClock.now()) { setNeedsLayout() }
    }

    private let hold = ButtonHold()

    private func made(_ key: String, repeats: Bool) -> ToolButton {
        if gestureRecognizers?.contains(swipe) != true { addGestureRecognizer(swipe) }
        let b: ToolButton
        if Self.arrows.contains(key) && repeats {
            b = ToolButton(type: .system)
            b.addAction(UIAction { [weak self] _ in self?.down(key) }, for: .touchDown)
            b.addAction(UIAction { [weak self] _ in self?.stop() }, for: [.touchUpInside, .touchUpOutside, .touchCancel])
            repeating.insert(key)
        } else {
            repeating.remove(key)
            b = ToolButton(type: .system, primaryAction: UIAction { [weak self] _ in
                guard let self else { return }
                if self.hold.ended() { return }
                if key == Self.back {
                    self.goBack()
                } else if key == Self.menu {
                    self.fold.menuTapped(now: KeyClock.now())
                    self.setNeedsLayout()
                } else {
                    self.tapped(key)
                }
            })
        }
        if ![Self.menu, Self.back, "number_row"].contains(key) && !(Self.arrows.contains(key) && repeats) {
            hold.on(b) { [weak self] in self?.pressed(key) }
        }
        b.tintColor = tint(lit: false)
        b.accessibilityIdentifier = "bar-\(key == Self.back ? Self.menu : key)"
        b.accessibilityLabel = key == Self.more ? "更多" : Self.names[key]
        buttons[key] = b
        addSubview(b)
        return b
    }

    private func down(_ key: String) {
        stop()
        held(true)
        tapped(key)
        timer = KeyClock.after(Self.repeatAfter) { [weak self] in
            self?.timer = KeyClock.after(Self.repeatEvery, repeats: true) { self?.tapped(key) }
        }
    }

    private func stop() {
        guard let t = timer else { return }
        t.invalidate()
        timer = nil
        held(false)
    }

    // a keyboard hidden while an arrow is held may get no touch's end: the repeat would go on in the next field
    override func willMove(toWindow newWindow: UIWindow?) {
        if newWindow == nil { stop() }
        super.willMove(toWindow: newWindow)
    }
}

extension Toolbar: UIGestureRecognizerDelegate {
    // only a clearly sideways move, as Android's intercept: a tap that wobbles up or down stays its button's, an arrow
    // held keeps stepping, and the address row scrolls sideways itself
    override func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard g === swipe else { return super.gestureRecognizerShouldBegin(g) }
        let t = swipe.translation(in: self)
        guard over == nil, row == nil, timer == nil, abs(t.x) >= 2 * abs(t.y) else { return false }
        return addresses.isHidden || !addresses.frame.contains(under(g.location(in: self)))
    }
}

/// Buttons held for a menu, on the keys' clock, as the arrows' repeat, so a test steps it; the tap that ends a hold is not one.
final class ButtonHold {
    private var holding: KeyTimer?
    private var done = false
    private static let after = 0.5

    func on(_ b: UIButton, _ held: @escaping () -> Void) {
        b.addAction(UIAction { [weak self] _ in self?.start(held) }, for: .touchDown)
        b.addAction(UIAction { [weak self] _ in self?.stop() }, for: [.touchUpOutside, .touchCancel, .touchDragExit])
    }

    /// At a button's tap: whether it ends a hold.
    func ended() -> Bool {
        stop()
        defer { done = false }
        return done
    }

    private func start(_ held: @escaping () -> Void) {
        stop()
        done = false
        holding = KeyClock.after(Self.after) { [weak self] in
            self?.holding = nil
            self?.done = true
            held()
        }
    }

    private func stop() {
        holding?.invalidate()
        holding = nil
    }
}

/// ⋯'s panel over the keys (StatusAreaWindow), four across. What Android's opens of the app's pages is told: a keyboard may
/// not open its app.
final class MorePanel: UIView {
    struct Cell {
        var key: String
        var name: String
        /// empty: ⓘ, which no theme draws
        var icon: String
        var on = false
        /// Whether it is on, said by VoiceOver beside a name that does not change.
        var toggles = false
        var act: () -> Void
    }

    private let closed: () -> Void
    private let hold = ButtonHold()
    private let look: PanelLook
    private var made: [(button: UIButton, cell: Cell, height: NSLayoutConstraint)] = []
    private let all: UIStackView
    private let rows = UIStackView()
    private var row: CGFloat = 0

    /// A row as ever: a name in two lines under a lit button's ground.
    private static var usual: CGFloat { max(72, 42 + 2 * UIFont.panel(12).lineHeight) }
    /// A low one's: a smaller ground over a name in one line.
    private static let lowLit: CGFloat = 30
    private static var least: CGFloat { lowLit + 6 + UIFont.panel(12).lineHeight }

    /// How high a row of [count] is in [room], by Android's rule (StatusAreaGrid): as ever where all fit, lower to fit
    /// them, but never under [least], else as ever and scrolled.
    static func rowHeight(_ room: CGFloat, rows count: Int) -> CGFloat {
        let each = (room / CGFloat(max(1, count))).rounded(.down)
        return each >= least && each < usual ? each : usual
    }

    // a button on, on a ground as Android's
    private static func lit(_ icon: String, _ look: PanelLook, side: CGFloat) -> UIImage? {
        let ink = look.color("genericActiveForeground", .white)
        guard let image = look.theme.icon(icon, tint: ink) else { return nil }
        return UIGraphicsImageRenderer(size: CGSize(width: side, height: side)).image { r in
            look.color("genericActiveBackground", .tintColor).setFill()
            r.cgContext.fillEllipse(in: CGRect(x: 0, y: 0, width: side, height: side))
            (image.renderingMode == .alwaysOriginal ? image : image.withTintColor(ink))
                .draw(at: CGPoint(x: (side - image.size.width) / 2, y: (side - image.size.height) / 2))
        }.withRenderingMode(.alwaysOriginal)
    }

    /// [held]: a cell's long press, by its key. [saved]: what is learned reaches the disk.
    init(_ cells: [Cell], look: PanelLook, saved: Bool, held: @escaping (String) -> Void, closed: @escaping () -> Void) {
        self.closed = closed
        self.look = look
        all = UIStackView(arrangedSubviews: [rows])
        super.init(frame: .zero)
        backgroundColor = look.color("keyboard", .secondarySystemBackground)
        accessibilityIdentifier = "more-panel"
        accessibilityViewIsModal = true
        rows.axis = .vertical
        for from in stride(from: 0, to: cells.count, by: 4) {
            let row = UIStackView()
            row.distribution = .fillEqually
            for i in from..<from + 4 {
                guard i < cells.count else {
                    row.addArrangedSubview(UIView())
                    continue
                }
                let cell = cells[i]
                let b = UIButton(configuration: .plain(), primaryAction: UIAction { [weak self] _ in
                    if self?.hold.ended() != true { cell.act() }
                })
                hold.on(b) { held(cell.key) }
                b.accessibilityIdentifier = "more-\(cell.key)"
                b.accessibilityLabel = cell.name
                if cell.toggles { b.accessibilityValue = Toolbar.onSaid(cell.on) }
                b.accessibilityCustomActions = [UIAccessibilityCustomAction(name: "改按钮位置") { _ in
                    held(cell.key)
                    return true
                }]
                let height = b.heightAnchor.constraint(equalToConstant: Self.usual)
                height.isActive = true
                made.append((b, cell, height))
                row.addArrangedSubview(b)
            }
            rows.addArrangedSubview(row)
        }
        let told = UILabel()
        told.text = "主题、输入法和其他设置在幽默输入法 App 里。"
        told.font = .panel(13)
        told.textColor = look.quiet
        told.textAlignment = .center
        // in larger words two lines were cut by 关闭
        told.adjustsFontSizeToFitWidth = true
        told.minimumScaleFactor = 0.6
        let close = UIButton(type: .system, primaryAction: UIAction { _ in closed() })
        close.setTitle("关闭", for: .normal)
        close.titleLabel?.font = .panel(16)
        close.setTitleColor(look.text, for: .normal)
        close.accessibilityIdentifier = "more-close"
        close.heightAnchor.constraint(equalToConstant: 44).isActive = true
        all.addArrangedSubview(told)
        if !saved {
            // Android's learning_not_saving
            let line = UILabel()
            line.text = "学到的词现在没在保存：只记在内存里，输入法被系统停止或手机重启后就会丢失。清出一些存储空间后会照常保存；还不行就重启手机。"
            line.font = .panel(12)
            line.textColor = look.text
            line.numberOfLines = 0
            line.accessibilityIdentifier = "more-not-saved"
            all.insertArrangedSubview(line, at: 0)
        }
        all.axis = .vertical
        all.spacing = 8
        lay(all, over: close, insets: UIEdgeInsets(top: 12, left: 8, bottom: 0, right: 8), spacing: 4)
        dress(Self.usual)
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard bounds.width > 0, let scroll = all.superview, let close = subviews.last else { return }
        // what is under and over the rows: the line of the settings, the notice
        let others = all.arrangedSubviews.filter { $0 !== rows }.reduce(0) {
            $0 + $1.systemLayoutSizeFitting(CGSize(width: scroll.bounds.width, height: 0), withHorizontalFittingPriority: .required,
                                            verticalFittingPriority: .fittingSizeLevel).height + all.spacing
        }
        let room = bounds.height - scroll.frame.minY - 4 - close.bounds.height - others
        dress(Self.rowHeight(room, rows: rows.arrangedSubviews.count))
    }

    /// The cells for a row that high; where it is a low one, a name in one line, smaller where it is long.
    private func dress(_ high: CGFloat) {
        guard high != row else { return }
        row = high
        let low = high < Self.usual, width = bounds.width / 4 - 8
        for (b, cell, height) in made {
            height.constant = high
            var c = UIButton.Configuration.plain()
            c.image = cell.on ? Self.lit(cell.icon, look, side: low ? Self.lowLit : 36)
                : cell.icon.isEmpty ? UIImage(systemName: "info.circle") : look.theme.icon(cell.icon, tint: look.quiet)
            c.imagePlacement = .top
            // the ground's edge takes the gap's room
            c.imagePadding = cell.on ? 0 : low ? 3 : 6
            c.contentInsets.top = 0
            // 不用我的输入习惯 in two lines on a 375 pt screen, in the largest text
            c.contentInsets.leading = 1
            c.contentInsets.trailing = 1
            c.contentInsets.bottom = cell.on && !low ? 6 : 0
            var name = AttributedString(cell.name), font = UIFont.panel(12)
            if low {
                let long = (cell.name as NSString).size(withAttributes: [.font: font]).width
                if long > width { font = font.withSize(font.pointSize * width / long) }
                c.titleLineBreakMode = .byClipping
            }
            name.font = font
            name.foregroundColor = look.text
            c.attributedTitle = name
            c.baseForegroundColor = look.quiet
            b.configuration = c
        }
    }

    override func accessibilityPerformEscape() -> Bool {
        closed()
        return true
    }
}
