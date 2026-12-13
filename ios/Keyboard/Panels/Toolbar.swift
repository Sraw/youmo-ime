import UIKit

/// The bar with nothing typed: Android's IdleUi, the menu key first, the toolbar's buttons while it is open, those the user
/// keeps at the right always. Which, where and how wide is the board crate's.
final class Toolbar: UIView {
    /// Android's key of a bar button this keyboard has and its words (ToolbarWorks, which 工具栏按钮 offers).
    static let names = Dictionary(uniqueKeysWithValues: ToolbarWorks.names.map { ($0.key, $0.name) })
    /// The engine's toggles' names in a state (ToolbarButtonLooks.said), for ⋯'s cells and VoiceOver.
    static func said(_ t: BarToggle) -> String {
        switch t.key {
        case "trad_simp": return t.on ? "繁体" : "简体"
        case "full_width": return t.on ? "全角" : "半角"
        case "punctuation": return t.on ? "中文标点" : "英文标点"
        default: return names[t.key] ?? ""
        }
    }
    static let more = "more", menu = "menu"
    static func feedbackSaid(_ key: String, on: Bool) -> String {
        (key == "key_sound" ? "按键音" : "振动") + (on ? "：开" : "：关")
    }
    // KawaiiBarComponent.MIN_TOUCH_DP
    private static let button: CGFloat = 44

    var tapped: (String) -> Void = { _ in }
    /// An arrow held down and let go: its steps one slide, as the editing panel's arrows.
    var held: (Bool) -> Void = { _ in }
    private static let arrows: Set<String> = ["cursor_left", "cursor_right"]
    // TextEditPanel's
    private static let repeatAfter = 0.4, repeatEvery = 0.05
    private var timer: Timer?
    /// The toolbar's with no room on it, for ⋯'s panel.
    private(set) var overflow: [BarButton] = []
    private let fold: BarFold
    private var buttons: [String: UIButton] = [:]
    /// The address suggestions, in the room the folded toolbar leaves.
    let addresses = AddressRow()

    /// Whether [key]'s button is on the bar now; nil before it is laid out.
    func placed(_ key: String) -> Bool? { shown == nil ? nil : buttons[key] != nil }
    private var shown: (width: CGFloat, open: Bool, stored: String, works: [String], lit: String)?

    // those of [names] the input method has now: Android's ToolbarConfig.Situation
    private func offered(_ key: String, _ toggles: [BarToggle]) -> Bool {
        switch key {
        case "keyboard": return KeyboardPicker.offered(Typing.shared.im, scheme: Typing.shared.scheme)
        case "trad_simp", "full_width", "punctuation": return toggles.contains { $0.key == key }
        case "word_hint": return Typing.shared.wordHintsHere
        default: return true
        }
    }

    /// [fold]: open or shut as the user left it, past this showing.
    init(fold: BarFold) {
        self.fold = fold
        super.init(frame: .zero)
        accessibilityIdentifier = "toolbar"
        addresses.isHidden = true
        addSubview(addresses)
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    var look = PanelLook() {
        didSet {
            for (key, b) in buttons { b.tintColor = key == "habits" && !Shared.useHabits ? look.accent : look.quiet }
            addresses.look = look
        }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let stored = Shared.settings?.string(forKey: "toolbar_buttons") ?? ""
        let toggles = Typing.shared.toggles
        let works = Self.names.keys.filter { offered($0, toggles) }.sorted()
        let wordHint = EngineOptions.set(["EnglishSuggest"], in: Shared.settings)["EnglishSuggest"] != "False"
        let habits = Shared.useHabits
        let feedback = ["key_sound", "vibration"].map { ($0, KeyboardPanels.feedbackLit($0)) }
        let lit = toggles.map { "\($0.key)=\($0.on)" }.joined(separator: ",") + ",word_hint=\(wordHint),habits=\(habits)" +
            feedback.map { ",\($0.0)=\($0.1)" }.joined()
        let s = barSlots(stored: stored, works: works, row: Int32(bounds.width), preferred: Int32(Self.button))
        let open = fold.open(moreOnly: s.moreOnly)
        let cell = CGFloat(s.cell)
        addresses.frame = CGRect(x: cell, y: 0, width: max(0, bounds.width - cell * CGFloat(1 + s.pinned.count)), height: bounds.height)
        addresses.folded = !open
        if let shown, shown == (bounds.width, open, stored, works, lit) { return }
        guard bounds.width > 0 else { return }
        shown = (bounds.width, open, stored, works, lit)
        overflow = s.overflow
        let first = s.moreOnly ? BarButton(key: Self.more, icon: Self.more) : BarButton(key: Self.menu, icon: menuIcon(open: open))
        var placed: [(BarButton, CGFloat)] = [(first, 0)]
        if open { placed += s.toolbar.enumerated().map { ($1, cell * CGFloat($0 + 1)) } }
        let right = bounds.width - cell * CGFloat(s.pinned.count)
        placed += s.pinned.enumerated().map { ($1, right + cell * CGFloat($0)) }
        var gone = buttons
        for (b, x) in placed {
            let v = gone.removeValue(forKey: b.key) ?? made(b.key)
            let toggle = toggles.first { $0.key == b.key }
            let on = b.key == "word_hint" ? wordHint : feedback.first { $0.0 == b.key }?.1
            let icon = on.map { barIcon(key: b.key, on: $0) } ?? toggle?.icon ?? b.icon
            v.setImage(PanelIcon.named(icon), for: .normal)
            if let toggle { v.accessibilityLabel = Self.said(toggle) }
            if b.key == "word_hint" { v.accessibilityLabel = wordHint ? "单词提示：开" : "单词提示：关" }
            if let on, b.key != "word_hint" { v.accessibilityLabel = Self.feedbackSaid(b.key, on: on) }
            // habits off is lit, as Android's: the keyboard is not as the user left it
            if b.key == "habits" { v.accessibilityLabel = habits ? "不用我的输入习惯" : "恢复我的输入习惯" }
            v.tintColor = b.key == "habits" && !habits ? look.accent : look.quiet
            v.frame = CGRect(x: x, y: 0, width: cell, height: bounds.height)
            if b.key == Self.menu { v.accessibilityLabel = open ? "隐藏工具栏" : "展开工具栏" }
        }
        for (key, v) in gone {
            v.removeFromSuperview()
            buttons[key] = nil
        }
        // left to right, whatever was made first
        accessibilityElements = placed.compactMap { buttons[$0.0.key] } + [addresses]
    }

    private func made(_ key: String) -> UIButton {
        let b: UIButton
        if Self.arrows.contains(key) {
            b = UIButton(type: .system)
            b.addAction(UIAction { [weak self] _ in self?.down(key) }, for: .touchDown)
            b.addAction(UIAction { [weak self] _ in self?.stop() }, for: [.touchUpInside, .touchUpOutside, .touchCancel])
        } else {
            b = UIButton(type: .system, primaryAction: UIAction { [weak self] _ in
                guard let self else { return }
                if key == Self.menu {
                    self.fold.menuTapped()
                    self.setNeedsLayout()
                } else {
                    self.tapped(key)
                }
            })
        }
        b.tintColor = look.quiet
        b.accessibilityIdentifier = "bar-\(key)"
        b.accessibilityLabel = Self.names[key] ?? "状态区域"
        buttons[key] = b
        addSubview(b)
        return b
    }

    private func down(_ key: String) {
        stop()
        held(true)
        tapped(key)
        timer = Timer.scheduledTimer(withTimeInterval: Self.repeatAfter, repeats: false) { [weak self] _ in
            self?.timer = Timer.scheduledTimer(withTimeInterval: Self.repeatEvery, repeats: true) { _ in self?.tapped(key) }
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

/// ⋯'s panel over the keys (StatusAreaWindow), four across. What Android's opens of the app's pages is told: a keyboard may
/// not open its app.
final class MorePanel: UIView {
    struct Cell {
        var key: String
        var name: String
        var icon: String
        var on = false
        var act: () -> Void
    }

    private let closed: () -> Void

    init(_ cells: [Cell], look: PanelLook, closed: @escaping () -> Void) {
        self.closed = closed
        super.init(frame: .zero)
        backgroundColor = look.color("keyboard", .secondarySystemBackground)
        accessibilityIdentifier = "more-panel"
        accessibilityViewIsModal = true
        let rows = UIStackView()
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
                var c = UIButton.Configuration.plain()
                c.image = PanelIcon.named(cell.icon)
                c.imagePlacement = .top
                c.imagePadding = 6
                var name = AttributedString(cell.name)
                name.font = .systemFont(ofSize: 12)
                name.foregroundColor = look.text
                c.attributedTitle = name
                c.baseForegroundColor = cell.on ? look.accent : look.quiet
                let b = UIButton(configuration: c, primaryAction: UIAction { _ in cell.act() })
                b.accessibilityIdentifier = "more-\(cell.key)"
                b.accessibilityLabel = cell.name
                b.heightAnchor.constraint(equalToConstant: 72).isActive = true
                row.addArrangedSubview(b)
            }
            rows.addArrangedSubview(row)
        }
        let told = UILabel()
        told.text = "主题、输入法和其他设置在幽默输入法 App 里。"
        told.font = .systemFont(ofSize: 13)
        told.textColor = look.quiet
        told.textAlignment = .center
        told.numberOfLines = 0
        let close = UIButton(type: .system, primaryAction: UIAction { _ in closed() })
        close.setTitle("关闭", for: .normal)
        close.titleLabel?.font = .systemFont(ofSize: 16)
        close.setTitleColor(look.text, for: .normal)
        close.accessibilityIdentifier = "more-close"
        close.heightAnchor.constraint(equalToConstant: 44).isActive = true
        let all = UIStackView(arrangedSubviews: [rows, told, close])
        all.axis = .vertical
        all.spacing = 12
        all.translatesAutoresizingMaskIntoConstraints = false
        addSubview(all)
        NSLayoutConstraint.activate([
            all.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 8),
            all.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -8),
            all.topAnchor.constraint(equalTo: topAnchor, constant: 12),
        ])
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func accessibilityPerformEscape() -> Bool {
        closed()
        return true
    }
}
