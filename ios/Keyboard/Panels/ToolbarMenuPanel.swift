import UIKit

/// A bar button's long press over the keys, as Android's popup: where it goes (the board crate's places), 工具栏设置, or cancel.
final class ToolbarMenuPanel: UIView {
    private let closed: () -> Void

    init(name: String, places: [BarPlace], look: PanelLook, chosen: @escaping (String) -> Void, settings: @escaping () -> Void,
         closed: @escaping () -> Void) {
        self.closed = closed
        super.init(frame: .zero)
        backgroundColor = look.color("keyboard", .secondarySystemBackground)
        accessibilityIdentifier = "toolbar-menu"
        accessibilityViewIsModal = true
        let all = UIStackView()
        all.axis = .vertical
        all.alignment = .leading
        let title = UILabel()
        title.text = name
        title.font = .panel(16, .bold)
        title.textColor = look.text
        title.accessibilityTraits = .header
        all.addArrangedSubview(title)
        func line(_ text: String, _ id: String, _ act: @escaping () -> Void) -> UIButton {
            var c = UIButton.Configuration.plain()
            var t = AttributedString(text)
            let font = UIFont.panel(16)
            t.font = font
            t.foregroundColor = look.text
            c.attributedTitle = t
            // the most a line has for all of them to show over an iPhone's keys, in larger words too
            let gap = max(4, (37 - font.lineHeight) / 2)
            c.contentInsets = NSDirectionalEdgeInsets(top: gap, leading: 8, bottom: gap, trailing: 8)
            let b = UIButton(configuration: c, primaryAction: UIAction { _ in act() })
            b.accessibilityIdentifier = id
            return b
        }
        for p in places {
            let b = line(ToolbarWorks.choice(p.place, fits: p.fits, twoFree: p.twoFree), "toolbar-\(p.place)") { chosen(p.place) }
            b.isEnabled = p.fits
            b.alpha = p.fits ? 1 : 0.4
            all.addArrangedSubview(b)
        }
        all.addArrangedSubview(line("工具栏设置…", "toolbar-settings", settings))
        let cancel = line("取消", "toolbar-menu-cancel", closed)
        cancel.contentHorizontalAlignment = .leading
        lay(all, over: cancel, insets: UIEdgeInsets(top: 8, left: 8, bottom: 0, right: 8), spacing: 4)
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func accessibilityPerformEscape() -> Bool {
        closed()
        return true
    }
}
