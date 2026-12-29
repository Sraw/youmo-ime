import UIKit

/// A held candidate's menu over the keys: Android's CandidateLearningMenu, its card ([CandidateCard]) at the top.
final class CandidateMenu: UIView {
    /// What VoiceOver calls the long press that opens it.
    static let action = "词的操作"

    private static let fits = UILayoutPriority(740)
    private let lines = UIStackView()
    private let scroll = ButtonScroll()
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
        // the keys the card's edge cuts are behind it, not drawn wrong
        let dim = UIControl()
        dim.addAction(UIAction { _ in closed() }, for: .touchUpInside)
        dim.backgroundColor = UIColor.black.withAlphaComponent(0.25)
        let card = UIView()
        card.backgroundColor = look.color("background", .secondarySystemBackground)
        card.layer.cornerRadius = 12
        card.layer.borderWidth = 0.5
        card.layer.borderColor = look.quiet.withAlphaComponent(0.4).cgColor
        card.layer.shadowOpacity = 0.3
        card.layer.shadowRadius = 8
        card.layer.shadowOffset = CGSize(width: 0, height: 2)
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
            t.font = .panel(16, .medium)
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
        for v in [dim, outside, card] { addSubview(v) }
        for v in [dim, outside, card, scroll, all] { v.translatesAutoresizingMaskIntoConstraints = false }
        // as high as its lines, which give way a little before one is half out of sight
        let whole = scroll.heightAnchor.constraint(equalTo: all.heightAnchor)
        whole.priority = Self.fits
        NSLayoutConstraint.activate([
            dim.leadingAnchor.constraint(equalTo: leadingAnchor),
            dim.trailingAnchor.constraint(equalTo: trailingAnchor),
            dim.topAnchor.constraint(equalTo: topAnchor),
            dim.bottomAnchor.constraint(equalTo: bottomAnchor),
            outside.leadingAnchor.constraint(equalTo: card.trailingAnchor),
            outside.trailingAnchor.constraint(equalTo: trailingAnchor),
            outside.topAnchor.constraint(equalTo: topAnchor),
            outside.bottomAnchor.constraint(equalTo: bottomAnchor),
            card.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 6),
            card.topAnchor.constraint(equalTo: topAnchor, constant: 2),
            card.bottomAnchor.constraint(lessThanOrEqualTo: bottomAnchor, constant: -2),
            scroll.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 16),
            scroll.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -16),
            scroll.topAnchor.constraint(equalTo: card.topAnchor, constant: 6),
            scroll.bottomAnchor.constraint(equalTo: card.bottomAnchor, constant: -4),
            whole,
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
                said.font = .panel(15)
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
            b.titleLabel?.font = .panel(16)
            b.setTitleColor(look.text, for: .normal)
            b.contentHorizontalAlignment = .leading
            b.accessibilityIdentifier = "menu-\(item.label)"
            b.heightAnchor.constraint(greaterThanOrEqualToConstant: 34).isActive = true
            // larger words take of their own margin first
            b.setContentCompressionResistancePriority(Self.fits - 10, for: .vertical)
            let high = b.heightAnchor.constraint(equalToConstant: 40)
            high.priority = Self.fits - 10
            high.isActive = true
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
