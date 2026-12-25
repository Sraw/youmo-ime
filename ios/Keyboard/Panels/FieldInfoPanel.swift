import UIKit

/// 编辑器信息检查器 over the keys, as Android's EditorInfoWindow: what the field says of itself. Nothing in it is written
/// down, and nothing typed is in it.
final class FieldInfoPanel: UIView {
    private let closed: () -> Void

    init(_ t: UITextInputTraits, look: PanelLook, closed: @escaping () -> Void) {
        self.closed = closed
        super.init(frame: .zero)
        backgroundColor = look.color("keyboard", .secondarySystemBackground)
        accessibilityIdentifier = "field-info"
        accessibilityViewIsModal = true
        func label(_ text: String, _ font: UIFont, _ ink: UIColor) -> UILabel {
            let l = UILabel()
            (l.text, l.font, l.textColor, l.numberOfLines) = (text, font, ink, 0)
            return l
        }
        let title = label("编辑器信息检查器", .boldSystemFont(ofSize: 16), look.text)
        title.accessibilityTraits = .header
        let rows = FieldTraits.lines(t).map { l -> UIView in
            let value = label(l.value, .systemFont(ofSize: 13), look.text)
            value.accessibilityIdentifier = "field-\(l.name)"
            value.accessibilityLabel = "\(l.name)：\(l.value)"
            let name = label(l.name, .systemFont(ofSize: 13), look.quiet)
            name.isAccessibilityElement = false
            let row = UIStackView(arrangedSubviews: [name, value])
            row.distribution = .fillEqually
            row.spacing = 8
            return row
        }
        let all = UIStackView(arrangedSubviews: [title] + rows)
        all.axis = .vertical
        all.spacing = 6
        var c = UIButton.Configuration.plain()
        c.title = "关闭"
        c.baseForegroundColor = look.text
        let close = UIButton(configuration: c, primaryAction: UIAction { _ in closed() })
        close.accessibilityIdentifier = "field-info-close"
        lay(all, over: close, insets: UIEdgeInsets(top: 8, left: 12, bottom: 0, right: 12), spacing: 4)
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func accessibilityPerformEscape() -> Bool {
        closed()
        return true
    }
}
