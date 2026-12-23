import UIKit

/// What the idle bar offers in place of its buttons (Android's IdleUi): the sum just written worked out, side by side
/// 「6」, typed in place of the sum, and 「3+3=6」, the result typed after it (its `=` too where none was typed).
final class BarOffers: UIStackView {
    /// Typed: [text] in place of [replacing] before the cursor (empty: nothing replaced).
    var picked: (_ text: String, _ replacing: String) -> Void = { _, _ in }
    private(set) var sum: WorkedSum?
    // the field told the cursor after the sum: a report of the text without its end is no longer a late one
    private var reached = false
    /// The text before the cursor now, read as the offer is tapped.
    var before: () -> String? = { nil }
    var look = PanelLook() {
        didSet { if look != oldValue { show() } }
    }

    init() {
        super.init(frame: .zero)
        alignment = .fill
        distribution = .fill
        accessibilityIdentifier = "bar-offers"
    }

    required init(coder: NSCoder) { fatalError("made in code") }

    var isEmpty: Bool { sum == nil }

    /// Something was written or deleted, the text around the cursor now [before] and [after]: a sum it ends, its `=`
    /// typed or not, is offered.
    func wrote(_ edits: [FieldEdit], before: String?, after: String?, password: Bool) {
        // English's session ends with a write of nothing after a digit's: the sum it ended is still there
        guard !edits.isEmpty else { return }
        sum = nil
        reached = false
        let ends: Bool
        switch edits.last {
        case let .insert(text)?: ends = Self.mayEnd(text)
        case .delete?: ends = true
        default: ends = false
        }
        if ends, let before {
            sum = workedSum(before: before, after: after, password: password)
        }
        show()
    }

    /// A write that may end a sum (a digit, `)`, `%` or `=`, as Android's Calculation.mayEnd): only then is it worked out.
    static func mayEnd(_ text: String) -> Bool {
        guard let last = text.last else { return false }
        return last.isNumber && last.isASCII || ("０"..."９").contains(last) || ")）%％=＝".contains(last)
    }

    /// The field told something: the offer stays while the sum is just before the cursor, or, till it was told so, a
    /// report of the keys before its end that came late (CalculationOffer.keeps).
    func moved(before: String?) {
        guard let sum, let before else { return }
        if before.hasSuffix(sum.sum) {
            reached = true
            return
        }
        let late = !reached && (1..<sum.sum.count).contains { before.hasSuffix(String(sum.sum.dropLast($0))) }
        if !late { drop() }
    }

    func drop() {
        guard sum != nil else { return }
        sum = nil
        show()
    }

    private func show() {
        arrangedSubviews.forEach { $0.removeFromSuperview() }
        guard let sum else { return }
        let result = button(sum.result, id: "calculation", said: "\(sum.result)，替换算式") { $0.picked(sum.result, sum.sum) }
        // as on Android: the sum is shortened first, down to 48 pt; the result only where it alone has no room
        result.setContentCompressionResistancePriority(.defaultHigh + 1, for: .horizontal)
        result.setContentHuggingPriority(.required, for: .horizontal)
        addArrangedSubview(result)
        let line = UIView()
        line.backgroundColor = look.color("divider", .separator)
        line.widthAnchor.constraint(equalToConstant: 1).isActive = true
        let gap = UIView()
        gap.addSubview(line)
        line.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            line.centerYAnchor.constraint(equalTo: gap.centerYAnchor), line.heightAnchor.constraint(equalToConstant: 20),
            line.leadingAnchor.constraint(equalTo: gap.leadingAnchor), line.trailingAnchor.constraint(equalTo: gap.trailingAnchor),
        ])
        gap.setContentHuggingPriority(.required, for: .horizontal)
        addArrangedSubview(gap)
        let written = sum.sum + sum.appended
        let after = button(written, id: "calculation-written", said: "\(written)，接在算式后面") { $0.picked(sum.appended, "") }
        after.widthAnchor.constraint(greaterThanOrEqualToConstant: 48).isActive = true
        addArrangedSubview(after)
    }

    private func button(_ title: String, id: String, said: String, typed: @escaping (BarOffers) -> Void) -> UIButton {
        let sum = self.sum
        let b = UIButton(type: .custom, primaryAction: UIAction { [weak self] _ in
            guard let self, let sum else { return }
            self.drop()
            // the sum's end deleted, or a move not told yet: the result would land wrongly
            guard self.before()?.hasSuffix(sum.sum) == true else { return }
            typed(self)
        })
        b.setTitle(title, for: .normal)
        b.titleLabel?.font = .systemFont(ofSize: 18)
        b.titleLabel?.lineBreakMode = .byTruncatingMiddle
        b.setTitleColor(look.color("candidateText", .label), for: .normal)
        b.contentHorizontalAlignment = .leading
        b.contentEdgeInsets = UIEdgeInsets(top: 0, left: 12, bottom: 0, right: 12)
        b.accessibilityIdentifier = id
        b.accessibilityLabel = said
        return b
    }
}
