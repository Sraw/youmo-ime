import UIKit

/// What the idle bar offers in place of its buttons (Android's IdleUi): the sum just written worked out, `= 42`, a tap
/// typing it after the `=` or, with 计算结果替换算式, in place of the sum.
final class BarOffers: UIStackView {
    /// Typed: [text] in place of [replacing] before the cursor (empty: nothing replaced).
    var picked: (_ text: String, _ replacing: String) -> Void = { _, _ in }
    private(set) var sum: WorkedSum?
    // the field told the cursor after the `=`: a report of the text without it is no longer a late one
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

    /// Something was written, the text before the cursor now [before]: a sum just ended with its `=` is offered.
    func wrote(_ edits: [FieldEdit], before: String?, password: Bool) {
        sum = nil
        reached = false
        if case let .insert(text)? = edits.last, text.hasSuffix("=") || text.hasSuffix("＝"), let before {
            sum = workedSum(before: before, password: password)
        }
        show()
    }

    /// The field told something: the offer stays while the sum is just before the cursor, or, till it was told so, a
    /// report of the keys before its `=` that came late (CalculationOffer.keeps).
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
        let replaces = Shared.settings?.bool(forKey: "calculation_replaces_sum") ?? false
        let b = UIButton(type: .custom, primaryAction: UIAction { [weak self] _ in
            guard let self else { return }
            self.drop()
            // the `=` deleted, or a move not told yet: the result would land wrongly
            guard self.before()?.hasSuffix(sum.sum) == true else { return }
            self.picked(sum.result, replaces ? sum.sum : "")
        })
        b.setTitle("= \(sum.result)", for: .normal)
        b.titleLabel?.font = .systemFont(ofSize: 18)
        b.titleLabel?.lineBreakMode = .byTruncatingMiddle
        b.setTitleColor(look.color("candidateText", .label), for: .normal)
        b.contentHorizontalAlignment = .leading
        b.contentEdgeInsets = UIEdgeInsets(top: 0, left: 12, bottom: 0, right: 12)
        b.accessibilityIdentifier = "calculation"
        b.accessibilityLabel = "等于 \(sum.result)"
        addArrangedSubview(b)
    }
}
