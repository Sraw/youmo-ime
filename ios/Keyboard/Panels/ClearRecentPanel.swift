import UIKit

/// 清掉最近 over the keys, as Android's popup of spans and then its dialog: which span, then asked once more saying what
/// stays and what goes with it.
final class ClearRecentPanel: UIView {
    /// Android's LearningOp.Span, by the typist's names.
    static let spans = [("TenMinutes", "最近 10 分钟"), ("Hour", "最近 1 小时"), ("Today", "今天")]
    private static let message = "这段时间里学到的一切都忘掉，就像没打过字。你自己做的不撤：快速输入、固定、往后排、屏蔽、不再联想、删除、导入、加的词、英文里不再自动改的词；你导出的文件也不动。这段时间里存的自动备份一并作废，马上重存一份；清掉以后不能再「退回恢复前」。"

    private let look: PanelLook
    private let cleared: (String) -> Void
    private let closed: () -> Void
    private let all = UIStackView()

    init(look: PanelLook, cleared: @escaping (String) -> Void, closed: @escaping () -> Void) {
        (self.look, self.cleared, self.closed) = (look, cleared, closed)
        super.init(frame: .zero)
        backgroundColor = look.color("keyboard", .secondarySystemBackground)
        accessibilityIdentifier = "clear-recent-ask"
        accessibilityViewIsModal = true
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
        showSpans()
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func accessibilityPerformEscape() -> Bool {
        closed()
        return true
    }

    private func line(_ text: String, _ id: String, strong: Bool = false, _ act: @escaping () -> Void) -> UIButton {
        var c = UIButton.Configuration.plain()
        var title = AttributedString(text)
        title.font = .systemFont(ofSize: 16, weight: strong ? .medium : .regular)
        title.foregroundColor = strong ? look.accent : look.text
        c.attributedTitle = title
        c.contentInsets = NSDirectionalEdgeInsets(top: 10, leading: 8, bottom: 10, trailing: 8)
        let b = UIButton(configuration: c, primaryAction: UIAction { _ in act() })
        b.accessibilityIdentifier = id
        return b
    }

    private func showSpans() {
        all.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for (span, name) in Self.spans {
            all.addArrangedSubview(line(name, "clear-\(span)") { [weak self] in self?.ask(span, name) })
        }
        all.addArrangedSubview(line("取消", "clear-cancel", closed))
        UIAccessibility.post(notification: .layoutChanged, argument: all.arrangedSubviews.first)
    }

    private func ask(_ span: String, _ name: String) {
        all.arrangedSubviews.forEach { $0.removeFromSuperview() }
        let title = UILabel()
        title.text = "清掉\(name)学到的？"
        title.font = .boldSystemFont(ofSize: 18)
        title.textColor = look.text
        title.accessibilityTraits = .header
        let text = UILabel()
        text.text = Self.message
        text.font = .systemFont(ofSize: 14)
        text.textColor = look.text
        text.numberOfLines = 0
        text.accessibilityIdentifier = "clear-message"
        let buttons = UIStackView(arrangedSubviews: [UIView(), line("取消", "clear-cancel", closed),
                                                     line("清掉", "clear-confirm", strong: true) { [weak self] in self?.cleared(span) }])
        buttons.spacing = 8
        for v in [title, text, buttons] { all.addArrangedSubview(v) }
        buttons.widthAnchor.constraint(equalTo: all.widthAnchor).isActive = true
        text.widthAnchor.constraint(equalTo: all.widthAnchor).isActive = true
        UIAccessibility.post(notification: .layoutChanged, argument: title)
    }
}
