import UIKit

/// 选择输入法 over the keys: the user's input methods, and the system's other keyboards. A way to add one is told, not
/// opened: a keyboard may not open its app.
final class MethodPicker: UIView {
    /// The system's next keyboard, its list where held: the controller's handleInputModeList.
    let system = UIButton(type: .system)

    init(_ methods: [String], current: String, colors: [String: UInt32], picked: @escaping (String?) -> Void) {
        super.init(frame: .zero)
        let color = { (name: String, system: UIColor) in colors[name].map { UIColor(argb: $0) } ?? system }
        backgroundColor = color("background", .secondarySystemBackground)
        accessibilityIdentifier = "method-picker"
        accessibilityViewIsModal = true
        let title = UILabel()
        title.text = methods.count > 1 ? "选择输入法" : "没有输入法可供切换"
        title.font = .boldSystemFont(ofSize: 16)
        title.textColor = color("keyText", .label)
        func style(_ b: UIButton, _ text: String, _ id: String, accent: Bool = false) {
            b.setTitle(text, for: .normal)
            b.titleLabel?.font = .systemFont(ofSize: 18)
            b.setTitleColor(accent ? color("accentKey", .tintColor) : color("keyText", .label), for: .normal)
            b.accessibilityIdentifier = id
            b.heightAnchor.constraint(greaterThanOrEqualToConstant: 44).isActive = true
        }
        let list = UIStackView()
        list.axis = .vertical
        if methods.count > 1 {
            for im in methods {
                let b = UIButton(type: .system, primaryAction: UIAction { _ in picked(im) })
                style(b, InputMethod.name(im), "pick-\(im)", accent: im == current)
                b.contentHorizontalAlignment = .leading
                if im == current { b.accessibilityTraits.insert(.selected) }
                list.addArrangedSubview(b)
            }
        } else {
            let hint = UILabel()
            hint.text = "在幽默输入法 App 的「输入法」里添加。"
            hint.font = .systemFont(ofSize: 15)
            hint.textColor = color("keyText", .label)
            list.addArrangedSubview(hint)
        }
        let scroll = UIScrollView()
        scroll.plainInKeyboard()
        scroll.addSubview(list)
        let cancel = UIButton(type: .system, primaryAction: UIAction { _ in picked(nil) })
        style(cancel, "取消", "pick-cancel")
        style(system, "系统的其他键盘", "pick-system")
        let foot = UIStackView(arrangedSubviews: [cancel, UIView(), system])
        let all = UIStackView(arrangedSubviews: [title, scroll, foot])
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
}
