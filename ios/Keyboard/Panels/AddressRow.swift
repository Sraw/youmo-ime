import UIKit

/// 网址/邮箱后缀 in the folded toolbar's empty room (Android's AddressStrip in emptyBar), scrolled sideways.
final class AddressRow: UIScrollView {
    var tapped: (AddressOffer) -> Void = { _ in }
    private let row = UIStackView()
    private(set) var offers: [AddressOffer] = []
    /// Only while the toolbar is folded, as Android's.
    var folded = true {
        didSet { isHidden = !folded || offers.isEmpty }
    }
    var look = PanelLook() {
        didSet { if look != oldValue { show(offers) } }
    }

    init() {
        super.init(frame: .zero)
        plainInKeyboard()
        accessibilityIdentifier = "address-row"
        row.axis = .horizontal
        row.alignment = .fill
        row.translatesAutoresizingMaskIntoConstraints = false
        addSubview(row)
        NSLayoutConstraint.activate([
            row.leadingAnchor.constraint(equalTo: contentLayoutGuide.leadingAnchor),
            row.trailingAnchor.constraint(equalTo: contentLayoutGuide.trailingAnchor),
            row.topAnchor.constraint(equalTo: contentLayoutGuide.topAnchor),
            row.bottomAnchor.constraint(equalTo: contentLayoutGuide.bottomAnchor),
            row.heightAnchor.constraint(equalTo: frameLayoutGuide.heightAnchor),
        ])
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    /// Others than before, or none.
    var offered: (Bool) -> Void = { _ in }

    /// [anew]: a field starts, so the bar is told of the same ones too.
    func offer(_ now: [AddressOffer], anew: Bool = false) {
        guard anew || now != offers else { return }
        show(now)
        offered(!now.isEmpty)
    }

    private func show(_ offers: [AddressOffer]) {
        self.offers = offers
        row.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for (i, o) in offers.enumerated() {
            let b = UIButton(type: .custom, primaryAction: UIAction { [weak self] _ in self?.tapped(o) })
            b.setTitle(o.shown, for: .normal)
            b.titleLabel?.font = .systemFont(ofSize: 18)
            b.titleLabel?.lineBreakMode = .byTruncatingMiddle
            b.setTitleColor(look.color("candidateText", .label), for: .normal)
            b.contentEdgeInsets = UIEdgeInsets(top: 0, left: 12, bottom: 0, right: 12)
            b.accessibilityIdentifier = "address-\(i)"
            row.addArrangedSubview(b)
        }
        contentOffset = .zero
        isHidden = !folded || offers.isEmpty
    }
}
