import UIKit

/// 选键盘 over the keys (Android's KeyboardPicker): the input method's keyboards, the one in use marked. Which there are and
/// what a pick stores are the layout page's (`LayoutPage.keyboards`, `choose`), as the app's settings write them.
final class KeyboardPicker: UIView {
    /// The choices of [im] now; nil where it has none.
    static func choices(_ im: String) -> (page: LayoutPage, choices: LayoutChoices)? {
        guard let home = Shared.container,
              let page = try? LayoutPage(home: home.path, stored: SettingValues.stored()),
              let choices = page.keyboards(im: im) else { return nil }
        return (page, choices)
    }

    /// The input method has keyboards to choose from here (Android's keyboardsOffered).
    static func offered(_ im: String, scheme: String) -> Bool {
        // else the user's layouts alone, whose files are not to be read each time the toolbar is laid out
        !boardChoices(im: im, scheme: scheme).isEmpty || UserLayouts.shared.offered(im, scheme) {
            (choices(im)?.choices.choices.count ?? 0) > 1
        }
    }

    private let picked: (String?) -> Void

    init(_ choices: LayoutChoices, colors: [String: UInt32], picked: @escaping (String?) -> Void) {
        self.picked = picked
        super.init(frame: .zero)
        let color = { (name: String, system: UIColor) in colors[name].map { UIColor(argb: $0) } ?? system }
        backgroundColor = color("background", .secondarySystemBackground)
        accessibilityIdentifier = "keyboard-picker"
        accessibilityViewIsModal = true
        let title = UILabel()
        title.text = "键盘"
        title.font = .boldSystemFont(ofSize: 16)
        title.textColor = color("keyText", .label)
        func style(_ b: UIButton, _ text: String, _ id: String, accent: Bool = false) {
            b.setTitle(text, for: .normal)
            b.titleLabel?.font = .systemFont(ofSize: 18)
            b.titleLabel?.numberOfLines = 0
            b.setTitleColor(accent ? color("accentKey", .tintColor) : color("keyText", .label), for: .normal)
            b.accessibilityIdentifier = id
            b.heightAnchor.constraint(greaterThanOrEqualToConstant: 44).isActive = true
        }
        let list = UIStackView()
        list.axis = .vertical
        for c in choices.choices {
            let now = c.value == choices.now
            let b = UIButton(type: .system, primaryAction: UIAction { _ in picked(now ? nil : c.value) })
            style(b, c.name, "keyboard-\(c.value.replacingOccurrences(of: " ", with: "-"))", accent: now)
            b.contentHorizontalAlignment = .leading
            if now { b.accessibilityTraits.insert(.selected) }
            list.addArrangedSubview(b)
        }
        let scroll = UIScrollView()
        scroll.plainInKeyboard()
        scroll.addSubview(list)
        let cancel = UIButton(type: .system, primaryAction: UIAction { _ in picked(nil) })
        style(cancel, "取消", "keyboard-cancel")
        cancel.contentHorizontalAlignment = .leading
        let all = UIStackView(arrangedSubviews: [title, scroll, cancel])
        all.axis = .vertical
        all.spacing = 4
        for v in [all, list] { v.translatesAutoresizingMaskIntoConstraints = false }
        addSubview(all)
        NSLayoutConstraint.activate([
            all.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 20),
            all.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -20),
            all.topAnchor.constraint(equalTo: topAnchor, constant: 10),
            all.bottomAnchor.constraint(equalTo: bottomAnchor),
            list.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            list.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
            list.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            list.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            list.widthAnchor.constraint(equalTo: scroll.frameLayoutGuide.widthAnchor),
        ])
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func accessibilityPerformEscape() -> Bool {
        picked(nil)
        return true
    }
}
