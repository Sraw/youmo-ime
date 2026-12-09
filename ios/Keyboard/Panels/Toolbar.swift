import UIKit

/// The bar with nothing typed: Android's IdleUi, the menu key first, the toolbar's buttons while it is open, those the user
/// keeps at the right always. Which, where and how wide is the board crate's.
final class Toolbar: UIView {
    /// A button of the bar's this keyboard has: Android's key of it and its words; one that comes to work is put here and
    /// in [KeyboardPanels.act]. No voice nor handwriting on iOS; a keyboard there can neither undo in the app nor open its own.
    static let names = ["clipboard": "剪贴板", "quick_input": "快速输入", "emoji": "表情", "hide": "隐藏键盘"]
    static let more = "more", menu = "menu"
    // KawaiiBarComponent.MIN_TOUCH_DP
    private static let button: CGFloat = 44

    var tapped: (String) -> Void = { _ in }
    /// The toolbar's with no room on it, for ⋯'s panel.
    private(set) var overflow: [BarButton] = []
    private let fold: BarFold
    private var buttons: [String: UIButton] = [:]

    /// Whether [key]'s button is on the bar now; nil before it is laid out.
    func placed(_ key: String) -> Bool? { shown == nil ? nil : buttons[key] != nil }
    private var shown: (width: CGFloat, open: Bool, stored: String)?

    /// [fold]: open or shut as the user left it, past this showing.
    init(fold: BarFold) {
        self.fold = fold
        super.init(frame: .zero)
        accessibilityIdentifier = "toolbar"
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    var look = PanelLook() {
        didSet { for b in buttons.values { b.tintColor = look.quiet } }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let stored = Shared.settings?.string(forKey: "toolbar_buttons") ?? ""
        let s = barSlots(stored: stored, works: Array(Self.names.keys), row: Int32(bounds.width), preferred: Int32(Self.button))
        let open = fold.open(moreOnly: s.moreOnly)
        if let shown, shown == (bounds.width, open, stored) { return }
        guard bounds.width > 0 else { return }
        shown = (bounds.width, open, stored)
        overflow = s.overflow
        let cell = CGFloat(s.cell)
        let first = s.moreOnly ? BarButton(key: Self.more, icon: Self.more) : BarButton(key: Self.menu, icon: menuIcon(open: open))
        var placed: [(BarButton, CGFloat)] = [(first, 0)]
        if open { placed += s.toolbar.enumerated().map { ($1, cell * CGFloat($0 + 1)) } }
        let right = bounds.width - cell * CGFloat(s.pinned.count)
        placed += s.pinned.enumerated().map { ($1, right + cell * CGFloat($0)) }
        var gone = buttons
        for (b, x) in placed {
            let v = gone.removeValue(forKey: b.key) ?? made(b.key)
            v.setImage(PanelIcon.named(b.icon), for: .normal)
            v.frame = CGRect(x: x, y: 0, width: cell, height: bounds.height)
            if b.key == Self.menu { v.accessibilityLabel = open ? "隐藏工具栏" : "展开工具栏" }
        }
        for (key, v) in gone {
            v.removeFromSuperview()
            buttons[key] = nil
        }
        // left to right, whatever was made first
        accessibilityElements = placed.compactMap { buttons[$0.0.key] }
    }

    private func made(_ key: String) -> UIButton {
        let b = UIButton(type: .system, primaryAction: UIAction { [weak self] _ in
            guard let self else { return }
            if key == Self.menu {
                self.fold.menuTapped()
                self.setNeedsLayout()
            } else {
                self.tapped(key)
            }
        })
        b.tintColor = look.quiet
        b.accessibilityIdentifier = "bar-\(key)"
        b.accessibilityLabel = Self.names[key] ?? "状态区域"
        buttons[key] = b
        addSubview(b)
        return b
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
