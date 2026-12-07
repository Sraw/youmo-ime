import UIKit

/// Full pinyin on the Rust engine: each key one call, the reply applied to the field (delete, commit) and the bar
/// (pinyin, candidates). No typing logic here; what a key does is the shared typist's.
final class KeyboardViewController: UIInputViewController {
    private let bar = CandidateBar()
    private var keys: [KeyButton] = []
    private var enterKey: KeyButton?
    private var learning = true
    // the field's kind as last seen: another kind is another field, though the keyboard stayed up
    private var field: (type: UITextContentType?, keyboard: UIKeyboardType?)?
    // the context around the cursor after the keyboard's own edits: anything else moved the cursor
    private var expected: (before: String?, after: String?)

    override func viewDidLoad() {
        super.viewDidLoad()
        let rows = UIStackView()
        rows.axis = .vertical
        rows.spacing = 8
        rows.translatesAutoresizingMaskIntoConstraints = false
        bar.picked = { [weak self] i in self?.pick(i) }
        bar.paged = { [weak self] down in self?.press(down ? "pageDown" : "pageUp") }
        rows.addArrangedSubview(bar)
        for letters in ["qwertyuiop", "asdfghjkl", "zxcvbnm"] {
            let row = row(letters.map { KeyButton(name: String($0), label: String($0)) })
            if letters == "zxcvbnm" {
                row.addArrangedSubview(KeyButton(name: "backspace", label: "⌫", wide: 1.4))
            }
            rows.addArrangedSubview(row)
        }
        var bottom: [KeyButton] = []
        if needsInputModeSwitchKey {
            let globe = KeyButton(name: "globe", label: "🌐", wide: 1.2)
            globe.addTarget(self, action: #selector(handleInputModeList(from:with:)), for: .allTouchEvents)
            bottom.append(globe)
        }
        let enter = KeyButton(name: "enter", label: "换行", wide: 2)
        enterKey = enter
        bottom += [
            KeyButton(name: ",", label: "，", id: "comma"),
            KeyButton(name: "space", label: "空格", wide: 4.5),
            KeyButton(name: ".", label: "。", id: "period"),
            enter,
        ]
        rows.addArrangedSubview(row(bottom))
        view.addSubview(rows)
        NSLayoutConstraint.activate([
            rows.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 4),
            rows.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -4),
            rows.topAnchor.constraint(equalTo: view.topAnchor, constant: 4),
            rows.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: -6),
            bar.heightAnchor.constraint(equalToConstant: 44),
        ])
        let height = view.heightAnchor.constraint(equalToConstant: 280)
        height.priority = .defaultHigh
        height.isActive = true
        // a host app suspended soon after: the learning store let go before (viewDidDisappear may not come first)
        for name in [Notification.Name.NSExtensionHostWillResignActive, .NSExtensionHostDidEnterBackground] {
            NotificationCenter.default.addObserver(self, selector: #selector(hostLeaves), name: name, object: nil)
        }
    }

    @objc private func hostLeaves() {
        Typing.shared.close()
        bar.show(Typing.Shown.empty)
    }

    override func didReceiveMemoryWarning() {
        super.didReceiveMemoryWarning()
        Typing.shared.ease()
    }

    private func row(_ buttons: [KeyButton]) -> UIStackView {
        let r = UIStackView()
        r.axis = .horizontal
        r.spacing = 6
        r.distribution = .fill
        for b in buttons {
            if b.name != "globe" {
                b.addTarget(self, action: #selector(tapped(_:)), for: .touchUpInside)
            }
            keys.append(b)
            r.addArrangedSubview(b)
        }
        let unit = buttons[0]
        for b in buttons.dropFirst() {
            b.widthAnchor.constraint(equalTo: unit.widthAnchor, multiplier: b.wide / unit.wide).isActive = true
        }
        if buttons.count < 10 && buttons.allSatisfy({ $0.wide == 1 }) {
            // the middle row is inset by half a key, as a phone's
            r.isLayoutMarginsRelativeArrangement = true
            r.layoutMargins = UIEdgeInsets(top: 0, left: 18, bottom: 0, right: 18)
        }
        return r
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        startField()
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        Typing.shared.endField(owner: self)
    }

    override func textDidChange(_ textInput: UITextInput?) {
        super.textDidChange(textInput)
        let proxy = textDocumentProxy
        if let field, field.type != proxy.textContentType || field.keyboard != proxy.keyboardType {
            // another field with the keyboard still up: its own learning, nothing carried over
            startField()
            return
        }
        updateEnter()
        moved()
    }

    override func selectionDidChange(_ textInput: UITextInput?) {
        super.selectionDidChange(textInput)
        moved()
    }

    /// The cursor moved, or the text around it changed, not by this keyboard (a tap in the field, another field, the
    /// app's own edit): what is typed belongs where the cursor was, so it is dropped. iOS calls textDidChange for a
    /// tap that moves the cursor; selectionDidChange where it does call that.
    private func moved() {
        let proxy = textDocumentProxy
        if !bar.isEmpty, proxy.documentContextBeforeInput != expected.before
            || proxy.documentContextAfterInput != expected.after {
            apply(Typing.shared.reset(), key: nil)
        }
    }

    private func startField() {
        let proxy = textDocumentProxy
        // secure fields never get a keyboard of an app's own; these are kept out of learning as Android keeps them
        let unlearned: [UITextContentType] = [.username, .password, .newPassword, .oneTimeCode, .creditCardNumber]
        // without 完全访问 the App Group cannot be written on a device: typing goes on, nothing is learned
        learning = hasFullAccess && !(proxy.textContentType.map { unlearned.contains($0) } ?? false)
        field = (proxy.textContentType, proxy.keyboardType)
        Typing.shared.startField(owner: self)
        Typing.shared.dropped = { [weak self] in self?.bar.show(Typing.Shown.empty) }
        apply(Typing.shared.reset(), key: nil)
        updateEnter()
    }

    /// Why there is no engine, else that nothing is learned without 完全访问 (and where to turn it on), else that
    /// what is learned this time is not kept.
    private var status: String? {
        if let problem = Typing.shared.problem { return problem }
        if !hasFullAccess { return "不学新词：设置里给幽默输入法开「允许完全访问」" }
        return Typing.shared.keeps ? nil : "这次学的词不保存：词库暂时打不开"
    }

    private func updateEnter() {
        let label: String
        switch textDocumentProxy.returnKeyType {
        case .send: label = "发送"
        case .search, .google, .yahoo: label = "搜索"
        case .go: label = "前往"
        case .done: label = "完成"
        case .next: label = "下一项"
        default: label = "换行"
        }
        enterKey?.setTitle(label, for: .normal)
    }

    @objc private func tapped(_ b: KeyButton) {
        press(b.name)
    }

    private func press(_ name: String) {
        guard let reply = Typing.shared.key(name, learning: learning) else {
            plain(name)
            return
        }
        apply(reply, key: name)
    }

    private func pick(_ index: Int) {
        if let reply = Typing.shared.pick(index, learning: learning) { apply(reply, key: nil) }
    }

    /// No engine (no pack, or it failed): keys type themselves.
    private func plain(_ name: String) {
        let proxy = textDocumentProxy
        switch name {
        case "backspace": proxy.deleteBackward()
        case "enter": proxy.insertText("\n")
        case "space": proxy.insertText(" ")
        case ",": proxy.insertText("，")
        case ".": proxy.insertText("。")
        case "pageUp", "pageDown": break
        default: proxy.insertText(name)
        }
        bar.show(Typing.Shown.empty)
        bar.status = status
    }

    private func apply(_ r: Typing.Shown?, key: String?) {
        guard let r else { return }
        let proxy = textDocumentProxy
        for _ in 0..<r.deleteBefore { proxy.deleteBackward() }
        if !r.commit.isEmpty { proxy.insertText(r.commit) }
        if r.handedBack {
            if key == "backspace" { proxy.deleteBackward() }
            if key == "enter" { proxy.insertText("\n") }
        }
        expected = (proxy.documentContextBeforeInput, proxy.documentContextAfterInput)
        bar.show(r)
        bar.status = status
    }
}

final class KeyButton: UIButton {
    let name: String
    let wide: CGFloat

    init(name: String, label: String, wide: CGFloat = 1, id: String? = nil) {
        self.name = name
        self.wide = wide
        super.init(frame: .zero)
        setTitle(label, for: .normal)
        setTitleColor(.label, for: .normal)
        titleLabel?.font = .systemFont(ofSize: name.count == 1 ? 22 : 16)
        backgroundColor = name.count == 1 && name != "," && name != "." ? .systemBackground : .systemGray4
        layer.cornerRadius = 6
        accessibilityIdentifier = "key-\(id ?? name)"
        accessibilityLabel = label
    }

    required init?(coder: NSCoder) { fatalError("made in code") }
}
