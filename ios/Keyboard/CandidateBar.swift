import UIKit

/// The pinyin typed above, this page's candidates below with ‹ › to page; the first in blue unless predicting.
final class CandidateBar: UIView {
    var picked: ((Int) -> Void)?
    var paged: ((Bool) -> Void)?
    var status: String? {
        didSet { if isEmpty { preedit.text = status } }
    }
    private(set) var isEmpty = true

    private let preedit = UILabel()
    private let list = UIStackView()
    private let scroll = UIScrollView()
    private let previousPage = UIButton(type: .system)
    private let nextPage = UIButton(type: .system)

    override init(frame: CGRect) {
        super.init(frame: frame)
        preedit.font = .systemFont(ofSize: 13)
        preedit.textColor = .secondaryLabel
        preedit.accessibilityIdentifier = "preedit"
        list.axis = .horizontal
        list.spacing = 14
        scroll.showsHorizontalScrollIndicator = false
        if #available(iOS 26, *) {
            // the edge blur of iOS 26 covers a bar this low whole
            for e in [scroll.topEdgeEffect, scroll.bottomEdgeEffect, scroll.leftEdgeEffect, scroll.rightEdgeEffect] {
                e.isHidden = true
            }
        }
        scroll.addSubview(list)
        previousPage.setTitle("‹", for: .normal)
        nextPage.setTitle("›", for: .normal)
        previousPage.accessibilityIdentifier = "page-up"
        nextPage.accessibilityIdentifier = "page-down"
        for b in [previousPage, nextPage] {
            b.titleLabel?.font = .systemFont(ofSize: 24)
            b.widthAnchor.constraint(equalToConstant: 30).isActive = true
        }
        previousPage.addAction(UIAction { [weak self] _ in self?.paged?(false) }, for: .touchUpInside)
        nextPage.addAction(UIAction { [weak self] _ in self?.paged?(true) }, for: .touchUpInside)
        let line = UIStackView(arrangedSubviews: [previousPage, scroll, nextPage])
        line.spacing = 4
        let all = UIStackView(arrangedSubviews: [preedit, line])
        all.axis = .vertical
        all.spacing = 0
        for v in [all, list] { v.translatesAutoresizingMaskIntoConstraints = false }
        addSubview(all)
        NSLayoutConstraint.activate([
            all.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 4),
            all.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -4),
            all.topAnchor.constraint(equalTo: topAnchor),
            all.bottomAnchor.constraint(equalTo: bottomAnchor),
            preedit.heightAnchor.constraint(equalToConstant: 15),
            list.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            list.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
            list.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            list.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            list.heightAnchor.constraint(equalTo: scroll.frameLayoutGuide.heightAnchor),
        ])
        show(.empty)
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    func show(_ s: Typing.Shown) {
        isEmpty = s.preedit.isEmpty && s.candidates.isEmpty
        preedit.text = isEmpty ? status : s.preedit
        list.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for (i, c) in s.candidates.enumerated() {
            let b = UIButton(type: .system)
            b.setTitle(c, for: .normal)
            b.titleLabel?.font = .systemFont(ofSize: 20)
            b.setTitleColor(i == 0 && !s.predicting ? .systemBlue : .label, for: .normal)
            b.accessibilityIdentifier = "cand-\(i)"
            b.addAction(UIAction { [weak self] _ in self?.picked?(i) }, for: .touchUpInside)
            list.addArrangedSubview(b)
        }
        scroll.contentOffset = .zero
        previousPage.isHidden = !s.hasPreviousPage
        nextPage.isHidden = !s.hasNextPage
    }
}
