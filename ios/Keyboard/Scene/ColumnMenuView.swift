import UIKit

/// A held column item's menu over the keys, as Android's: it stays after the finger lifts, one of its lines tapped or a
/// tap beside it closing it.
final class ColumnMenuView: UIView {
    struct Line {
        var op: String
        var text: String
        var enabled: Bool
    }

    private static let row: CGFloat = 44, least: CGFloat = 168
    private static let icons = ["front": "arrow.up.to.line", "edit": "pencil", "remove": "trash"]
    private let card = UIView()
    private let item: CGRect
    private let closed: () -> Void
    private let lines: UIStackView

    /// [item]: the held one, which the card goes beside.
    init(_ lines: [Line], item: CGRect, look: PanelLook, act: @escaping (String) -> Void, closed: @escaping () -> Void) {
        self.item = item
        self.closed = closed
        self.lines = UIStackView(arrangedSubviews: lines.map { l in
            var c = UIButton.Configuration.plain()
            var t = AttributedString(l.text)
            t.font = .systemFont(ofSize: 16)
            c.attributedTitle = t
            c.titleLineBreakMode = .byTruncatingTail
            c.image = Self.icons[l.op].flatMap { UIImage(systemName: $0, withConfiguration: UIImage.SymbolConfiguration(pointSize: 15)) }
            c.imagePadding = 10
            c.baseForegroundColor = look.text
            c.contentInsets = NSDirectionalEdgeInsets(top: 0, leading: 14, bottom: 0, trailing: 14)
            let b = UIButton(configuration: c, primaryAction: UIAction { _ in act(l.op) })
            b.contentHorizontalAlignment = .leading
            b.isEnabled = l.enabled
            b.alpha = l.enabled ? 1 : 0.4
            b.accessibilityIdentifier = "column-menu-\(l.op)"
            return b
        })
        super.init(frame: .zero)
        accessibilityIdentifier = "column-menu"
        accessibilityViewIsModal = true
        let outside = UIButton(type: .custom, primaryAction: UIAction { _ in closed() })
        outside.accessibilityLabel = "取消"
        outside.accessibilityIdentifier = "menu-outside"
        outside.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(outside)
        card.backgroundColor = look.color("background", .secondarySystemBackground)
        card.layer.cornerRadius = 12
        card.layer.borderWidth = 0.5
        card.layer.borderColor = look.quiet.withAlphaComponent(0.4).cgColor
        card.layer.shadowOpacity = 0.3
        card.layer.shadowRadius = 8
        card.layer.shadowOffset = CGSize(width: 0, height: 2)
        self.lines.axis = .vertical
        self.lines.distribution = .fillEqually
        self.lines.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        card.addSubview(self.lines)
        addSubview(card)
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    // on the column's wider side, the item's row first where it fits
    override func layoutSubviews() {
        super.layoutSubviews()
        let n = CGFloat(lines.arrangedSubviews.count)
        let widest = lines.arrangedSubviews.map { $0.intrinsicContentSize.width }.max() ?? 0
        let right = item.minX <= bounds.width - item.maxX
        let room = right ? bounds.width - item.maxX : item.minX
        let size = CGSize(width: min(max(Self.least, widest), room), height: min(Self.row * n, bounds.height))
        card.frame = CGRect(x: right ? item.maxX : item.minX - size.width, y: max(0, min(item.minY, bounds.height - size.height)),
                            width: size.width, height: size.height)
        lines.frame = card.bounds
    }

    override func accessibilityPerformEscape() -> Bool {
        closed()
        return true
    }
}
