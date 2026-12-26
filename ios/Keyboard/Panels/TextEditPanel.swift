import UIKit

/// 文本编辑 over the keys, as Android's TextEditingWindow for what a document proxy can do: ← ↑ ↓ → move the cursor (on
/// and on while held, as the space's slide does), ⇤ ⇥ go to the field's start and end, 剪切 复制 粘贴 take what the user
/// selected in the app, ⌫. No 选择 nor 全选: a keyboard here cannot select (xplat.md §8).
final class TextEditPanel: UIView {
    /// The keys' own: their gestures and their taps by key name.
    var gesture: (KeyGesture) -> Void = { _ in }
    var tapped: (String) -> Void = { _ in }
    /// The last is still on its way: a held arrow leaves out a turn, or it would go on once let go.
    var busy: () -> Bool = { false }
    /// The bar's row while it is open: 返回, the title and 剪贴板, as Android's bar shows over the window.
    let header = UIStackView()

    // TextEditingWindow's: a held arrow or ⌫ goes on as a held key does
    private static let repeatAfter = 0.4, repeatEvery = 0.05
    private static let labels: [String: String] = [
        "left": "←", "up": "↑", "down": "↓", "right": "→", "home": "⇤", "end": "⇥", "cut": "剪切", "copy": "复制", "paste": "粘贴", "backspace": "⌫",
    ]
    private static let said: [String: String] = [
        "left": "向左移动光标", "right": "向右移动光标", "up": "向上移动光标", "down": "向下移动光标", "home": "把光标移动到开头", "end": "把光标移动到结尾", "backspace": "删除",
    ]
    private var timer: KeyTimer?
    private var buttons: [UIButton] = []
    private let radius: [Double]?
    private var arrowHeld = false

    init(look: PanelLook, clipboard: @escaping () -> Void, closed: @escaping () -> Void) {
        radius = look.theme.shell?.editingRadius
        super.init(frame: .zero)
        backgroundColor = look.color("keyboard", .secondarySystemBackground)
        accessibilityIdentifier = "edit-panel"
        let back = UIButton(type: .system, primaryAction: UIAction { _ in closed() })
        back.setImage(UIImage(systemName: "chevron.left"), for: .normal)
        back.tintColor = look.quiet
        back.accessibilityIdentifier = "edit-back"
        back.accessibilityLabel = "返回"
        back.widthAnchor.constraint(equalToConstant: 44).isActive = true
        let title = UILabel()
        title.text = "文本编辑"
        title.font = .panel(16)
        title.textColor = look.text
        header.addArrangedSubview(back)
        header.addArrangedSubview(title)
        let clips = UIButton(type: .system, primaryAction: UIAction { _ in clipboard() })
        clips.setImage(look.theme.icon("clipboard", tint: look.quiet), for: .normal)
        clips.tintColor = look.quiet
        clips.accessibilityIdentifier = "edit-clipboard"
        clips.accessibilityLabel = "剪贴板"
        clips.widthAnchor.constraint(equalToConstant: 44).isActive = true
        title.setContentHuggingPriority(.defaultLow - 1, for: .horizontal)
        header.addArrangedSubview(clips)
        header.spacing = 4

        let lines = UIStackView(arrangedSubviews: ["up", "down"].map { button($0, look, alt: false) })
        lines.axis = .vertical
        lines.spacing = 4
        lines.distribution = .fillEqually
        let arrows = UIStackView(arrangedSubviews: [button("left", look, alt: false), lines, button("right", look, alt: false)])
        arrows.spacing = 4
        arrows.distribution = .fillEqually
        let edges = row(["home", "end"], look, alt: false)
        let left = UIStackView(arrangedSubviews: [arrows, edges])
        left.axis = .vertical
        left.spacing = 4
        arrows.heightAnchor.constraint(equalTo: edges.heightAnchor, multiplier: 3).isActive = true
        let right = UIStackView(arrangedSubviews: ["cut", "copy", "paste", "backspace"].map { button($0, look, alt: true) })
        right.axis = .vertical
        right.spacing = 4
        right.distribution = .fillEqually
        let all = UIStackView(arrangedSubviews: [left, right])
        all.spacing = 4
        left.widthAnchor.constraint(equalTo: right.widthAnchor, multiplier: 3).isActive = true
        all.translatesAutoresizingMaskIntoConstraints = false
        addSubview(all)
        NSLayoutConstraint.activate([
            all.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 4),
            all.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -4),
            all.topAnchor.constraint(equalTo: topAnchor, constant: 4),
            all.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -4),
        ])
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func layoutSubviews() {
        super.layoutSubviews()
        for b in buttons { Corners.set(b, radius, own: 6) }
    }

    override func removeFromSuperview() {
        stop()
        super.removeFromSuperview()
    }

    // a keyboard hidden while ⌫ is held may get no touch's end: the repeat would go on in the next field
    override func willMove(toWindow newWindow: UIWindow?) {
        if newWindow == nil { stop() }
        super.willMove(toWindow: newWindow)
    }

    deinit { timer?.invalidate() }

    private func row(_ keys: [String], _ look: PanelLook, alt: Bool) -> UIStackView {
        let r = UIStackView(arrangedSubviews: keys.map { button($0, look, alt: alt) })
        r.spacing = 4
        r.distribution = .fillEqually
        return r
    }

    private func button(_ key: String, _ look: PanelLook, alt: Bool) -> UIButton {
        let b = UIButton(type: .custom)
        b.setTitle(Self.labels[key], for: .normal)
        b.titleLabel?.font = ["cut", "copy", "paste"].contains(key) ? .panel(16) : .systemFont(ofSize: 22)
        b.setTitleColor(alt ? look.quiet : look.text, for: .normal)
        b.backgroundColor = look.theme.shell?.editingFill.map { UIColor(argb: $0) }
            ?? look.color(alt ? "altKey" : "key", alt ? .systemGray4 : .systemBackground)
        // the others are signs of direction and words, not a theme's to replace
        if key == "backspace", look.theme.replaces(key) {
            let tint = alt ? look.quiet : look.text
            b.setTitle(nil, for: .normal)
            b.setImage(look.theme.icon(key, tint: tint), for: .normal)
            b.tintColor = tint
        }
        buttons.append(b)
        b.accessibilityIdentifier = "edit-\(key)"
        b.accessibilityLabel = Self.said[key] ?? Self.labels[key]
        if ["left", "right", "up", "down", "backspace"].contains(key) {
            b.addAction(UIAction { [weak self] _ in self?.down(key) }, for: .touchDown)
            b.addAction(UIAction { [weak self] _ in self?.stop() }, for: [.touchUpInside, .touchUpOutside, .touchCancel])
        } else {
            b.addAction(UIAction { [weak self] _ in self?.act(key) }, for: .touchUpInside)
        }
        return b
    }

    // a held one goes on: the arrows as one slide of the space, ⌫ as taps
    private func down(_ key: String) {
        stop()
        if key != "backspace" {
            arrowHeld = true
            gesture(.held(true))
        }
        act(key)
        timer = KeyClock.after(Self.repeatAfter) { [weak self] in
            self?.timer = KeyClock.after(Self.repeatEvery, repeats: true) {
                guard let self, !self.busy() else { return }
                self.act(key)
            }
        }
    }

    private func stop() {
        timer?.invalidate()
        timer = nil
        if arrowHeld {
            arrowHeld = false
            gesture(.held(false))
        }
    }

    private func act(_ key: String) {
        switch key {
        case "left": gesture(.cursor(-1))
        case "right": gesture(.cursor(1))
        case "up": gesture(.command("cursor_up"))
        case "down": gesture(.command("cursor_down"))
        case "home": gesture(.command("field_start"))
        case "end": gesture(.command("field_end"))
        case "backspace": tapped("backspace")
        // the selection alone, as Android's window
        default: gesture(.command(key == "paste" ? key : key + "_selected"))
        }
    }
}
