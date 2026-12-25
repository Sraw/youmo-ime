import UIKit

/// The head of a held candidate's menu, as Android's CompactLineView, WordCardView and CharCardView; what it shows and
/// where a tap leads is the typist's card.
final class CandidateCard: UIStackView {
    enum Tap {
        case open, pick(UInt32), back, commit, copy(String)
    }

    private let look: PanelLook
    private let tapped: (Tap) -> Void
    private static let text: CGFloat = 16, row: CGFloat = 48, gap: CGFloat = 12
    // CharCardLayout's, of the candidates' text (20)
    private static let charSize: CGFloat = 60, wordSize: CGFloat = 40

    init(_ head: CardHead, look: PanelLook, tapped: @escaping (Tap) -> Void) {
        self.look = look
        self.tapped = tapped
        super.init(frame: .zero)
        axis = .vertical
        alignment = .fill
        accessibilityIdentifier = "card"
        show(head)
    }

    required init(coder: NSCoder) { fatalError("made in code") }

    /// A character's or a word's card, wider than a line.
    static func wide(_ head: CardHead) -> Bool { head.character != nil || head.word != nil }

    func show(_ head: CardHead) {
        arrangedSubviews.forEach { $0.removeFromSuperview() }
        if let back = head.back {
            let b = button(id: "card-back") { [weak self] in self?.tapped(.back) }
            let t = NSMutableAttributedString(string: "‹ ", attributes: [.foregroundColor: look.text])
            t.append(NSAttributedString(string: back, attributes: [.foregroundColor: accent]))
            t.append(NSAttributedString(string: "　" + head.backLine, attributes: [.foregroundColor: look.text]))
            t.addAttribute(.font, value: UIFont.panel(Self.text), range: NSRange(location: 0, length: t.length))
            b.setAttributedTitle(t, for: .normal)
            b.accessibilityLabel = "返回 \(back)"
            addArrangedSubview(b)
        }
        if let c = head.character {
            addArrangedSubview(charCard(c))
        } else if let w = head.word {
            addArrangedSubview(wordCard(w))
        } else {
            addArrangedSubview(line(head))
        }
        guard !head.copy.isEmpty else { return }
        let actions = UIStackView()
        actions.distribution = .fillEqually
        if head.commits {
            actions.addArrangedSubview(action("上屏", id: "card-commit") { [weak self] in self?.tapped(.commit) })
        }
        let copied = head.copied
        actions.addArrangedSubview(action(head.copy, id: "card-copy") { [weak self] in self?.tapped(.copy(copied)) })
        addArrangedSubview(actions)
    }

    private var accent: UIColor { look.color("accentKey", .tintColor) }
    private var faint: UIColor { look.color("candidateComment", .secondaryLabel) }

    private func label(_ text: String, _ color: UIColor, size: CGFloat = CandidateCard.text) -> UILabel {
        let l = UILabel()
        l.text = text
        l.font = size == Self.text ? .panel(size) : .systemFont(ofSize: size)
        l.textColor = color
        return l
    }

    private func button(id: String, _ act: @escaping () -> Void) -> UIButton {
        let b = UIButton(type: .custom, primaryAction: UIAction { _ in act() })
        b.contentHorizontalAlignment = .leading
        b.accessibilityIdentifier = id
        b.heightAnchor.constraint(greaterThanOrEqualToConstant: Self.row).isActive = true
        return b
    }

    private func action(_ title: String, id: String, _ act: @escaping () -> Void) -> UIButton {
        let b = button(id: id, act)
        b.contentHorizontalAlignment = .center
        b.setTitle(title, for: .normal)
        b.setTitleColor(accent, for: .normal)
        b.titleLabel?.font = .panel(Self.text)
        return b
    }

    // a control holding labels: a tap anywhere on it is its
    private func tappable(_ content: UIView, id: String, _ act: (() -> Void)?) -> UIView {
        let c = UIControl()
        c.accessibilityIdentifier = id
        c.isAccessibilityElement = true
        if let act { c.addAction(UIAction { _ in act() }, for: .touchUpInside) }
        content.isUserInteractionEnabled = false
        content.translatesAutoresizingMaskIntoConstraints = false
        c.addSubview(content)
        NSLayoutConstraint.activate([
            content.leadingAnchor.constraint(equalTo: c.leadingAnchor), content.trailingAnchor.constraint(equalTo: c.trailingAnchor),
            content.topAnchor.constraint(equalTo: c.topAnchor), content.bottomAnchor.constraint(equalTo: c.bottomAnchor),
            c.heightAnchor.constraint(greaterThanOrEqualToConstant: Self.row),
        ])
        return c
    }

    private func line(_ head: CardHead) -> UIView {
        let text = label(head.text, accent)
        text.font = .boldSystemFont(ofSize: Self.text)
        text.setContentCompressionResistancePriority(.required, for: .horizontal)
        let reading = label(head.line, faint)
        reading.numberOfLines = head.wraps ? 4 : 1
        reading.lineBreakMode = .byTruncatingTail
        reading.accessibilityIdentifier = "card-line"
        let parts = UIStackView(arrangedSubviews: [text, reading])
        parts.axis = head.wraps ? .vertical : .horizontal
        parts.alignment = head.wraps ? .leading : .center
        parts.spacing = head.wraps ? 0 : Self.text
        parts.isLayoutMarginsRelativeArrangement = true
        parts.directionalLayoutMargins = .init(top: Self.gap, leading: 0, bottom: Self.gap, trailing: 0)
        if !head.opens.isEmpty {
            let more = label("›", faint)
            more.setContentHuggingPriority(.required, for: .horizontal)
            parts.addArrangedSubview(more)
        }
        let opens = !head.opens.isEmpty
        let c = tappable(parts, id: "card-open", opens ? { [weak self] in self?.tapped(.open) } : nil)
        c.accessibilityLabel = "\(head.text)，\(head.line)"
        c.accessibilityHint = opens ? head.opens : nil
        c.accessibilityTraits = opens ? .button : .staticText
        return c
    }

    private func wordCard(_ w: WordCard) -> UIView {
        let top = UIStackView(arrangedSubviews: [label(w.text, accent, size: Self.wordSize)] + w.readings.map { label($0, look.text) })
        top.axis = .vertical
        top.alignment = .leading
        top.isAccessibilityElement = true
        top.accessibilityLabel = w.spoken
        let divider = UIView()
        divider.backgroundColor = faint.withAlphaComponent(0.3)
        divider.heightAnchor.constraint(equalToConstant: 0.5).isActive = true
        let all = UIStackView(arrangedSubviews: [top, divider])
        all.axis = .vertical
        all.spacing = 4
        for (i, r) in w.rows.enumerated() {
            let about = label(r.about, faint)
            about.setContentHuggingPriority(.defaultLow, for: .horizontal)
            let parts = UIStackView(arrangedSubviews: [label(r.text, accent), label(r.pinyin, look.text), label(r.zhuyin, look.text), about,
                                                       label("›", faint)])
            parts.spacing = Self.gap
            parts.alignment = .center
            let c = tappable(parts, id: "card-row-\(i)") { [weak self] in self?.tapped(.pick(UInt32(i))) }
            c.accessibilityLabel = r.spoken
            c.accessibilityHint = "看字卡"
            c.accessibilityTraits = .button
            all.addArrangedSubview(c)
        }
        return all
    }

    private func charCard(_ c: CharCard) -> UIView {
        let readings = UIStackView(arrangedSubviews: c.readings.map { r in
            let color = r.inWord ? accent : look.text
            let examples = label(r.examples, faint)
            examples.numberOfLines = 0
            let row = UIStackView(arrangedSubviews: [label(r.pinyin, color), label(r.zhuyin, color), examples])
            row.spacing = Self.gap
            row.alignment = .firstBaseline
            return row
        })
        readings.axis = .vertical
        readings.spacing = 2
        readings.alignment = .leading
        let big = label(c.text, accent, size: Self.charSize)
        big.setContentHuggingPriority(.required, for: .horizontal)
        let top = UIStackView(arrangedSubviews: [big, readings])
        top.spacing = Self.gap * 2
        top.alignment = .center
        let all = UIStackView(arrangedSubviews: [top] + c.lines.map { l in
            let line = label(l, look.text)
            line.numberOfLines = 0
            return line
        })
        all.axis = .vertical
        all.alignment = .leading
        all.isAccessibilityElement = true
        all.accessibilityLabel = c.spoken
        all.accessibilityIdentifier = "card-char"
        return all
    }
}
