import UIKit

/// Full pinyin on the Rust engine: each key one call, the reply applied to the field (delete, commit) and the bar
/// (pinyin, candidates). No typing logic here; what a key does is the shared typist's.
final class KeyboardViewController: UIInputViewController {
    private let bar = CandidateBar()
    private let keys = SceneView()
    // made the first time it is wanted: most showings never need it
    private var gate: GateView?
    private var rows: UIView?
    private var learning = true
    // the field as last seen: another is told apart by these, though the keyboard stayed up
    private struct Field: Equatable {
        var type: UITextContentType?
        var keyboard: UIKeyboardType?
        var document: UUID?
    }
    private var field: Field?
    // the context around the cursor after the keyboard's own edits: anything else moved the cursor
    private var expected: (before: String?, after: String?)
    // the bar's height and the margin over it, which a long press's keys reach over
    private static let barHeight: CGFloat = 44, barTop: CGFloat = 4

    override func viewDidLoad() {
        super.viewDidLoad()
        let rows = UIStackView()
        rows.axis = .vertical
        rows.spacing = 0
        rows.translatesAutoresizingMaskIntoConstraints = false
        bar.picked = { [weak self] i in self?.pick(i) }
        bar.paged = { [weak self] down in self?.press(KeyPress(name: down ? "pageDown" : "pageUp")) }
        rows.addArrangedSubview(bar)
        keys.tapped = { [weak self] name in self?.keyTapped(name) }
        keys.typed = { [weak self] text in self?.typeText(text) }
        keys.nineTapped = { [weak self] key, asIs in self?.typeNine(key, asIs: asIs) }
        keys.syllablePicked = { [weak self] i, id in
            if let k = syllableKey(index: Int32(i), id: id) { self?.press(KeyPress(name: k)) }
        }
        rows.addArrangedSubview(keys)
        keys.roomAbove = Self.barHeight + Self.barTop
        keys.barLook = { [weak self] colors, ground in self?.bar.look(colors: colors, ground: ground) }
        view.addSubview(rows)
        self.rows = rows
        NSLayoutConstraint.activate([
            rows.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            rows.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            rows.topAnchor.constraint(equalTo: view.topAnchor, constant: Self.barTop),
            rows.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            bar.heightAnchor.constraint(equalToConstant: Self.barHeight),
        ])
        let height = view.heightAnchor.constraint(equalToConstant: 280)
        height.priority = .defaultHigh
        height.isActive = true
        // a host app suspended soon after: the learning store let go before (viewDidDisappear may not come first)
        for name in [Notification.Name.NSExtensionHostWillResignActive, .NSExtensionHostDidEnterBackground] {
            NotificationCenter.default.addObserver(self, selector: #selector(hostLeaves), name: name, object: nil)
        }
        NotificationCenter.default.addObserver(self, selector: #selector(packChanged), name: Shared.packChangedNote,
                                               object: nil)
    }

    /// The app imported or deleted the pack with the keyboard up (its own field): the new one, or the gate, now.
    @objc private func packChanged() {
        guard view.window != nil else { return }
        Typing.shared.close()
        startField()
    }

    @objc private func switchKeyboard() {
        advanceToNextInputMode()
    }

    /// The gate over the bar and keys, or the keys; the gate view made the first time.
    private func show(_ g: KeyboardGate?) {
        rows?.isHidden = g != nil
        if g == nil && gate == nil { return }
        let v = gate ?? GateView()
        if gate == nil {
            gate = v
            v.translatesAutoresizingMaskIntoConstraints = false
            v.switchButton.addTarget(self, action: #selector(switchKeyboard), for: .touchUpInside)
            view.addSubview(v)
            NSLayoutConstraint.activate([
                v.leadingAnchor.constraint(equalTo: view.leadingAnchor),
                v.trailingAnchor.constraint(equalTo: view.trailingAnchor),
                v.topAnchor.constraint(equalTo: view.topAnchor),
                v.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            ])
        }
        v.gate = g
    }

    @objc private func hostLeaves() {
        // a held Backspace would go on past the closed engine, deleting as a keyboard without one
        keys.letGo()
        Typing.shared.close()
        bar.show(Typing.Shown.empty)
        keys.composing = false
    }

    override func didReceiveMemoryWarning() {
        super.didReceiveMemoryWarning()
        Typing.shared.ease()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        startField()
    }

    override func viewWillTransition(to size: CGSize, with coordinator: UIViewControllerTransitionCoordinator) {
        super.viewWillTransition(to: size, with: coordinator)
        // a floating keyboard (iPad) keeps its size as the screen turns: nothing else lays it out
        coordinator.animate(alongsideTransition: nil) { [weak self] _ in self?.keys.setNeedsLayout() }
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        keys.letGo()
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        Typing.shared.endField(owner: self)
    }

    override func textDidChange(_ textInput: UITextInput?) {
        super.textDidChange(textInput)
        let proxy = textDocumentProxy
        keys.returnKey = proxy.returnKeyType ?? .default
        if let field, field != shownField {
            // another field with the keyboard still up: its own learning, nothing carried over
            startField()
            return
        }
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

    private var shownField: Field {
        let proxy = textDocumentProxy
        // asked by selector: with no field it is nil, which the property's UUID cannot be (a crash)
        let id = #selector(getter: UITextDocumentProxy.documentIdentifier)
        let document = proxy.responds(to: id) ? proxy.perform(id)?.takeUnretainedValue() as? UUID : nil
        return Field(type: proxy.textContentType, keyboard: proxy.keyboardType, document: document)
    }

    private func startField() {
        // a key held in the last field is not acted on in this one
        keys.letGo()
        let proxy = textDocumentProxy
        // secure fields never get a keyboard of an app's own; these are kept out of learning as Android keeps them
        let unlearned: [UITextContentType] = [.username, .password, .newPassword, .oneTimeCode, .creditCardNumber]
        learning = !(proxy.textContentType.map { unlearned.contains($0) } ?? false)
        field = shownField
        keys.returnKey = proxy.returnKeyType ?? .default
        // NumberPad.of: a number's field opens on the number board, any other on the letters
        let numbers: [UIKeyboardType] = [.numberPad, .decimalPad, .phonePad, .asciiCapableNumberPad]
        keys.board = numbers.contains(proxy.keyboardType ?? .default) ? "Number" : "Text"
        keys.nine = Shared.nineKeys
        Typing.shared.dropped = { [weak self] in
            self?.bar.show(Typing.Shown.empty)
            self?.keys.composing = false
        }
        Typing.shared.own(self)
        let g = KeyboardGate.of(fullAccess: hasFullAccess, packThere: {
            Shared.pack.map { FileManager.default.fileExists(atPath: $0.path) } ?? false
        }, packRefused: { Typing.shared.opened() })
        show(g)
        #if DEBUG
        bar.opened = "\(getpid()) \(Typing.shared.opens)"
        gate?.opened = bar.opened
        #endif
        // behind the gate no call that would open the engine
        guard g == nil else { return }
        _ = Typing.shared.setNine(keys.nine)
        apply(Typing.shared.reset(), key: nil)
    }

    /// Why there is no engine, else that what is learned this time is not kept.
    private var status: String? {
        if let problem = Typing.shared.problem { return problem }
        return Typing.shared.keeps ? nil : "这次学的词不保存：词库暂时打不开"
    }

    private func keyTapped(_ name: String) {
        switch name {
        case "lang": advanceToNextInputMode()
        // 重输: what is typed dropped
        case "retype": apply(Typing.shared.reset(), key: nil)
        case _ where name.hasPrefix("keypad:"): press(KeyPress(name: name, plain: String(name.dropFirst("keypad:".count))))
        case _ where name.count > 1 && name.contains(":"): NSLog("youmo scene: the key %@ does nothing yet", name)
        default: press(KeyPress(name: name, plain: name))
        }
    }

    private func press(_ key: KeyPress) {
        guard let reply = Typing.shared.key(key.name, learning: learning) else {
            plain(key.plain)
            return
        }
        apply(reply, key: key.name)
    }

    /// A nine key's digit; [asIs]: a long press's letter, after the first candidate (Android's commitAndReset).
    private func typeNine(_ key: String, asIs: Bool) {
        guard asIs else {
            press(KeyPress.nine(key, composing: keys.composing) { nineKey(digit: $0) })
            return
        }
        if keys.composing {
            if let reply = Typing.shared.commitFirst(learning: learning) { apply(reply, key: nil) } else { plain(nil) }
        }
        typeText(key)
    }

    /// Text as it is, past the engine (a symbol, the keypad): what is being typed stays.
    private func typeText(_ text: String) {
        let proxy = textDocumentProxy
        proxy.insertText(text)
        expected = (proxy.documentContextBeforeInput, proxy.documentContextAfterInput)
    }

    private func pick(_ index: Int) {
        if let reply = Typing.shared.pick(index, learning: learning) { apply(reply, key: nil) }
    }

    /// No engine (no pack, or it failed): keys type themselves ([KeyPress.plain]), and nothing is being typed.
    private func plain(_ name: String?) {
        let proxy = textDocumentProxy
        switch name {
        case "backspace": proxy.deleteBackward()
        case "enter": proxy.insertText("\n")
        case "space": proxy.insertText(" ")
        case nil: break
        // what the key face shows: the engine's mark once it has opened, else the key itself
        case let name?: proxy.insertText(keys.punctuation[name] ?? name)
        }
        bar.show(Typing.Shown.empty)
        keys.composing = false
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
        keys.composing = !r.preedit.isEmpty
        keys.syllables = (r.syllables, r.syllablesId)
        // the engine may open at a key, after the field's first build
        keys.punctuation = Typing.shared.punctuation()
    }
}
