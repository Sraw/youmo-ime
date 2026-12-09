import UIKit

/// A held candidate's menu over the keys: Android's CandidateLearningMenu without its word card, which the typist has not.
final class CandidateMenu: UIView {
    /// What VoiceOver calls the long press that opens it.
    static let action = "词的操作"

    private let lines = UIStackView()
    private let scroll = UIScrollView()
    private let look: PanelLook
    private let act: (Int32) -> Void
    private let closed: () -> Void

    /// [act]: a line tapped, by its id; [closed] once there is nothing more to choose, or a tap beside the card.
    init(_ text: String, _ items: [HeldLine], look: PanelLook, act: @escaping (Int32) -> Void, closed: @escaping () -> Void) {
        self.look = look
        self.act = act
        self.closed = closed
        super.init(frame: .zero)
        accessibilityIdentifier = "candidate-menu"
        accessibilityViewIsModal = true
        let outside = UIButton(type: .custom, primaryAction: UIAction { _ in closed() })
        outside.accessibilityLabel = "取消"
        outside.accessibilityIdentifier = "menu-outside"
        let card = UIView()
        card.backgroundColor = look.color("background", .secondarySystemBackground)
        let title = UILabel()
        title.text = text
        title.font = .systemFont(ofSize: 16, weight: .medium)
        title.textColor = look.text
        title.accessibilityTraits = .header
        lines.axis = .vertical
        scroll.plainInKeyboard()
        scroll.addSubview(lines)
        let all = UIStackView(arrangedSubviews: [title, scroll])
        all.axis = .vertical
        all.spacing = 4
        card.addSubview(all)
        for v in [outside, card] { addSubview(v) }
        for v in [outside, card, all, lines] { v.translatesAutoresizingMaskIntoConstraints = false }
        NSLayoutConstraint.activate([
            outside.leadingAnchor.constraint(equalTo: card.trailingAnchor),
            outside.trailingAnchor.constraint(equalTo: trailingAnchor),
            outside.topAnchor.constraint(equalTo: topAnchor),
            outside.bottomAnchor.constraint(equalTo: bottomAnchor),
            card.leadingAnchor.constraint(equalTo: leadingAnchor),
            card.topAnchor.constraint(equalTo: topAnchor),
            card.bottomAnchor.constraint(equalTo: bottomAnchor),
            card.widthAnchor.constraint(equalTo: widthAnchor, multiplier: 0.75),
            all.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 20),
            all.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -20),
            all.topAnchor.constraint(equalTo: card.topAnchor, constant: 10),
            all.bottomAnchor.constraint(equalTo: card.bottomAnchor),
            lines.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            lines.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
            lines.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            lines.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            lines.widthAnchor.constraint(equalTo: scroll.frameLayoutGuide.widthAnchor),
        ])
        show(items)
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    private func show(_ items: [HeldLine]) {
        lines.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for item in items {
            guard item.enabled else {
                let said = UILabel()
                said.text = item.label
                said.font = .systemFont(ofSize: 15)
                said.textColor = look.color("candidateComment", .secondaryLabel)
                said.numberOfLines = 0
                said.accessibilityIdentifier = "menu-said"
                lines.addArrangedSubview(said)
                continue
            }
            let b = UIButton(type: .system, primaryAction: UIAction { [weak self] _ in
                guard let self else { return }
                if item.then.isEmpty { self.closed() } else { self.show(item.then) }
                self.act(item.id)
            })
            b.setTitle(item.label, for: .normal)
            b.titleLabel?.font = .systemFont(ofSize: 16)
            b.setTitleColor(look.text, for: .normal)
            b.contentHorizontalAlignment = .leading
            b.accessibilityIdentifier = "menu-\(item.label)"
            b.heightAnchor.constraint(equalToConstant: 40).isActive = true
            lines.addArrangedSubview(b)
        }
        scroll.contentOffset = .zero
        UIAccessibility.post(notification: .layoutChanged, argument: lines.arrangedSubviews.first)
    }

    override func accessibilityPerformEscape() -> Bool {
        closed()
        return true
    }
}
