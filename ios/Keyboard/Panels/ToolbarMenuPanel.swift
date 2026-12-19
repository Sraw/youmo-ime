import UIKit

/// A bar button's long press over the keys, as Android's popup: where it goes (the board crate's choices), or cancel.
final class ToolbarMenuPanel: UIView {
    private let closed: () -> Void

    init(name: String, choices: [String], look: PanelLook, chosen: @escaping (String) -> Void, closed: @escaping () -> Void) {
        self.closed = closed
        super.init(frame: .zero)
        backgroundColor = look.color("keyboard", .secondarySystemBackground)
        accessibilityIdentifier = "toolbar-menu"
        accessibilityViewIsModal = true
        let all = UIStackView()
        all.axis = .vertical
        all.alignment = .leading
        all.spacing = 4
        all.translatesAutoresizingMaskIntoConstraints = false
        addSubview(all)
        NSLayoutConstraint.activate([
            all.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 8),
            all.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -8),
            all.topAnchor.constraint(equalTo: topAnchor, constant: 8),
        ])
        let title = UILabel()
        title.text = name
        title.font = .boldSystemFont(ofSize: 16)
        title.textColor = look.text
        title.accessibilityTraits = .header
        all.addArrangedSubview(title)
        func line(_ text: String, _ id: String, _ act: @escaping () -> Void) -> UIButton {
            var c = UIButton.Configuration.plain()
            var t = AttributedString(text)
            t.font = .systemFont(ofSize: 16)
            t.foregroundColor = look.text
            c.attributedTitle = t
            c.contentInsets = NSDirectionalEdgeInsets(top: 10, leading: 8, bottom: 10, trailing: 8)
            let b = UIButton(configuration: c, primaryAction: UIAction { _ in act() })
            b.accessibilityIdentifier = id
            return b
        }
        for choice in choices {
            all.addArrangedSubview(line(ToolbarWorks.choices[choice] ?? choice, "toolbar-\(choice)") { chosen(choice) })
        }
        all.addArrangedSubview(line("取消", "toolbar-menu-cancel", closed))
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func accessibilityPerformEscape() -> Bool {
        closed()
        return true
    }
}
