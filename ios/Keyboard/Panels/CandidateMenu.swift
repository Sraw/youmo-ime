import UIKit

/// A held candidate's menu over the keys: Android's CandidateLearningMenu, its card ([CandidateCard]) at the top.
final class CandidateMenu: UIView {
    /// What VoiceOver calls the long press that opens it.
    static let action = "词的操作"

    private let lines = UIStackView()
    private let scroll = UIScrollView()
    private let look: PanelLook
    private let act: (Int32) -> Void
    private let closed: () -> Void
    private var narrow: NSLayoutConstraint?, wide: NSLayoutConstraint?

    /// [act]: a line tapped, by its id; [closed] once there is nothing more to choose, or a tap beside the card;
    /// [card]: the head in place of [text], [carded] a tap on it, answered with the head shown after it.
    init(_ text: String, _ items: [HeldLine], card head: CardHead?, look: PanelLook, act: @escaping (Int32) -> Void,
         carded: @escaping (CandidateCard.Tap) -> CardHead?, closed: @escaping () -> Void) {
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
        let title: UIView
        if let head {
            // weak: the card's own tap holds this
            weak var shown: CandidateCard?
            let c = CandidateCard(head, look: look) { [weak self] tap in
                guard let next = carded(tap) else { return }
                shown?.show(next)
                self?.widen(CandidateCard.wide(next))
            }
            shown = c
            title = c
        } else {
            let t = UILabel()
            t.text = text
            t.font = .systemFont(ofSize: 16, weight: .medium)
            t.textColor = look.text
            t.accessibilityTraits = .header
            title = t
        }
        lines.axis = .vertical
        scroll.plainInKeyboard()
        // the card scrolls with the lines: a character's may be taller than the keys
        let all = UIStackView(arrangedSubviews: [title, lines])
        all.axis = .vertical
        all.spacing = 4
        scroll.addSubview(all)
        card.addSubview(scroll)
        for v in [outside, card] { addSubview(v) }
        for v in [outside, card, scroll, all] { v.translatesAutoresizingMaskIntoConstraints = false }
        NSLayoutConstraint.activate([
            outside.leadingAnchor.constraint(equalTo: card.trailingAnchor),
            outside.trailingAnchor.constraint(equalTo: trailingAnchor),
            outside.topAnchor.constraint(equalTo: topAnchor),
            outside.bottomAnchor.constraint(equalTo: bottomAnchor),
            card.leadingAnchor.constraint(equalTo: leadingAnchor),
            card.topAnchor.constraint(equalTo: topAnchor),
            card.bottomAnchor.constraint(equalTo: bottomAnchor),
            scroll.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 20),
            scroll.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -20),
            scroll.topAnchor.constraint(equalTo: card.topAnchor, constant: 10),
            scroll.bottomAnchor.constraint(equalTo: card.bottomAnchor),
            all.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            all.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
            all.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            all.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            all.widthAnchor.constraint(equalTo: scroll.frameLayoutGuide.widthAnchor),
        ])
        // the menu's, wider for a character's or a word's card
        narrow = card.widthAnchor.constraint(equalTo: widthAnchor, multiplier: 0.75)
        wide = card.widthAnchor.constraint(equalTo: widthAnchor, multiplier: 0.9)
        widen(head.map(CandidateCard.wide) ?? false)
        show(items)
    }

    private func widen(_ on: Bool) {
        (on ? narrow : wide)?.isActive = false
        (on ? wide : narrow)?.isActive = true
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
