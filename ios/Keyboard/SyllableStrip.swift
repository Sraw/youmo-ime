import UIKit

/// What the first keys not yet taken may be read as, beside the code over the 14, 18 and 乱序17 keys (Android's
/// SyllableStrip). A tap sends the list's id: one drawn before a key typed since is dropped by the engine.
final class SyllableStrip: UIScrollView {
    /// Of the row: the code keeps the rest.
    static let mostShare: CGFloat = 0.6
    /// Of the words' line, where the code's row is too low for them.
    static let mostShareOfWords: CGFloat = 0.4
    private static let least: CGFloat = 40

    var picked: (_ index: Int, _ id: Int32) -> Void = { _, _ in }
    var color: UIColor = .label {
        didSet { if color != oldValue { list.arrangedSubviews.forEach { ($0 as? UIButton)?.setNeedsUpdateConfiguration() } } }
    }
    /// Under a finger.
    var pressed: UIColor = .systemGray4

    private let list = UIStackView()
    private var shown: (items: [String], id: Int32, said: [String]) = ([], 0, [])

    override init(frame: CGRect) {
        super.init(frame: frame)
        accessibilityIdentifier = "code-syllables"
        showsHorizontalScrollIndicator = false
        isHidden = true
        if #available(iOS 26, *) {
            // the edge blur of iOS 26 covers a row this low whole
            for e in [topEdgeEffect, bottomEdgeEffect, leftEdgeEffect, rightEdgeEffect] { e.isHidden = true }
        }
        list.translatesAutoresizingMaskIntoConstraints = false
        addSubview(list)
        // as wide as its syllables up to the share the bar holds it to
        let own = widthAnchor.constraint(equalTo: list.widthAnchor)
        // gives way before the syllables' own widths: a narrower strip scrolls
        own.priority = .defaultLow + 100
        NSLayoutConstraint.activate([
            list.leadingAnchor.constraint(equalTo: contentLayoutGuide.leadingAnchor),
            list.trailingAnchor.constraint(equalTo: contentLayoutGuide.trailingAnchor),
            list.topAnchor.constraint(equalTo: contentLayoutGuide.topAnchor),
            list.bottomAnchor.constraint(equalTo: contentLayoutGuide.bottomAnchor),
            list.heightAnchor.constraint(equalTo: frameLayoutGuide.heightAnchor),
            own,
        ])
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    /// [said]: as VoiceOver says them, where not as shown.
    func show(_ items: [String], id: Int32, said: [String]) {
        guard shown != (items, id, said) else { return }
        shown = (items, id, said)
        list.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for (i, text) in items.enumerated() {
            let b = UIButton(type: .custom)
            var plain = UIButton.Configuration.plain()
            plain.contentInsets = NSDirectionalEdgeInsets(top: 0, leading: 8, bottom: 0, trailing: 8)
            plain.background.cornerRadius = 6
            plain.titleLineBreakMode = .byClipping
            plain.attributedTitle = AttributedString(text, attributes: AttributeContainer([.font: UIFont.systemFont(ofSize: 16)]))
            b.configuration = plain
            b.configurationUpdateHandler = { [weak self] b in
                b.configuration?.baseForegroundColor = self?.color
                b.configuration?.background.backgroundColor = b.isHighlighted ? self?.pressed : .clear
            }
            b.widthAnchor.constraint(greaterThanOrEqualToConstant: Self.least).isActive = true
            b.setContentCompressionResistancePriority(.required, for: .horizontal)
            b.accessibilityIdentifier = "code-syllable-\(i)"
            b.accessibilityLabel = said.indices.contains(i) ? said[i] : text
            b.addAction(UIAction { [weak self] _ in self?.picked(i, id) }, for: .touchUpInside)
            list.addArrangedSubview(b)
        }
        isHidden = items.isEmpty
        contentOffset = .zero
    }
}
