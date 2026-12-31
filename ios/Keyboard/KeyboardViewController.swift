import UIKit

/// The input methods of the Rust engine: each key one call, the reply applied to the field (delete, commit) and the bar
/// (pinyin, candidates). No typing logic here; what a key does is the shared typist's, what it writes in the field and
/// whether the cursor moved the shared editing session's (ffi-ios editing.rs).
final class KeyboardViewController: UIInputViewController {
    private let bar = CandidateBar()
    let keys = SceneView()
    // made the first time it is wanted: most showings never need it
    private var gate: GateView?
    private var picker: MethodPicker?
    let turn = ProxyTurn()
    let addresses = KeyboardAddresses()
    private let newsProbe = FieldNewsProbe()
    private(set) lazy var gestures = FieldGestures(self)
    private(set) lazy var notices = Notices(bar, turn: turn)
    private(set) lazy var panels = KeyboardPanels(bar, keys, turn: turn, host: .init(
        type: { [weak self] text in self?.typeText(text) }, reply: { [weak self] r in
            self?.lastSpace = nil
            self?.apply(r, key: nil)
        },
        mark: { [weak self] i in self?.pickMark(i) == true }, endMarks: { [weak self] in self?.endMarks() == true },
        stays: { [weak self] in self?.reground(key: nil, wanted: true) == .go },
        take: { [weak self] text, ask in self?.take(text, ask) }, learning: { [weak self] in self?.learning == true },
        acts: { [weak self] in self?.mayLearn == true },
        hide: { [weak self] in self?.hideKeyboard() }, restart: { [weak self] in self?.turn.run { self?.startField() } },
        habits: { [weak self] in self?.habitsFlipped() }, picked: { [weak self] in self?.turn.run { self?.keyboardPicked() } },
        hinted: { [weak self] in self?.hintsFlipped() }, clears: { [weak self] in self?.typedInUnlearned() },
        reread: { [weak self] in self?.turn.run { self?.reread() } },
        say: { [weak self] text, undo in self?.notices.say(text, undo: undo.map { ("撤销", "undo-act", $0) }) },
        sayOnce: { [weak self] in self?.notices.say($0, lasts: Notices.once) },
        hush: { [weak self] in self?.notices.hush() }, finish: { [weak self] in self?.finish() },
        quickInput: { [weak self] in self?.quickInput() },
        clipboard: { [weak self] in ClipboardPanel(colors: self?.keys.colors ?? [:], look: self?.bar.theme.shell,
                                                       tabs: self?.bar.theme.ownTabs, host: Self.clipboardHost(self)) },
        pasting: { [weak self] in Self.clipboardHost(self) },
        field: { [weak self] in self?.proxy }))
    private var rows: UIView?
    private var mayLearn = true
    // the field was secret as it started or since, or another of its document before it
    private(set) var seenSecret = false
    // the field is a password's as far as iOS tells: 数字行 is offered; the page's next field, of another kind, is none
    private var inPassword = false
    /// 重复上屏's, one for the controllers the system makes anew from field to field.
    static let lastCommit = LastCommit()
    static let barMarks = BarMarks()
    /// Nothing is learned without 允许完全访问, nor in a field that asks for none.
    var learning: Bool {
        // each read asks the field five things
        let t = mayLearn && !turn.changing ? traits : nil
        seeSecret(t)
        return mayLearn && !Shared.readOnly && t?.learned ?? true
    }

    /// A field may turn secret while it is typed in, and is one till it is left; as last seen while the proxy is not to be
    /// asked ([ProxyTurn]).
    func seeSecret() { seeSecret(!seenSecret && !turn.changing ? traits : nil) }

    private func seeSecret(_ t: FieldTraits?) {
        guard !seenSecret, let t, t.secret == true, Typing.shared.owned(by: self) else { return }
        mayLearn = false
        seenSecret = true
        inPassword = true
        // the next field's, not told of yet: the address of the one before stays
        if field == shownField { addresses.unlearn() }
        panels.passwordSeen()
    }

    // the field as last seen: another is told apart by these, though the keyboard stayed up
    private struct Field: Equatable {
        var type: UITextContentType?
        var keyboard: UIKeyboardType?
        var document: UUID?

        var kind: String { "\(keyboard?.rawValue ?? 0)\t\(type?.rawValue ?? "")" }
    }
    private var field: Field?
    // when a change that may be an edit's told late is to be looked at again
    private var askingAt: Int64?
    /// How often the app told of the field: FieldGestures' walks tell its answers by it.
    private(set) var news: UInt32 = 0
    // a change told during a write is the proxy's own guess at it
    var writing = false
    // the writes are the user's deletions, or 恢复's, which 恢复 goes on from
    var deleting = false
    private var sizing: KeyboardSizing?
    var pet: PetView?

    #if DEBUG
    private let lifeNumber = DebugLife.number()
    private lazy var debugProxy = DebugProxy(self, news: { [weak self] in self?.newsProbe.counts ?? [] })
    #endif

    private func life(_ call: String) {
        #if DEBUG
        DebugLife.note(lifeNumber, call)
        #endif
    }

    #if DEBUG
    /// The harness's field and system in place of UIKit's (a controller made outside an extension has neither).
    var testProxy: UITextDocumentProxy?
    var testSystem: SystemCalls?
    var testContext: NSExtensionContext?

    struct SystemCalls {
        var fullAccess: () -> Bool
        var needsSwitchKey: () -> Bool
        var advance: () -> Void
        var dismiss: () -> Void
    }
    #endif

    /// The field: every read and write of it goes through here.
    var proxy: UITextDocumentProxy {
        #if DEBUG
        if let testProxy { return testProxy }
        #endif
        return textDocumentProxy
    }

    private var context: NSExtensionContext? {
        #if DEBUG
        if let testContext { return testContext }
        #endif
        return extensionContext
    }

    private var fullAccess: Bool {
        #if DEBUG
        if let testSystem { return testSystem.fullAccess() }
        #endif
        return hasFullAccess
    }

    private var needsSwitchKey: Bool {
        #if DEBUG
        if let testSystem { return testSystem.needsSwitchKey() }
        #endif
        return needsInputModeSwitchKey
    }

    func nextKeyboard() {
        #if DEBUG
        if let testSystem { return testSystem.advance() }
        #endif
        advanceToNextInputMode()
    }

    func hideKeyboard() {
        #if DEBUG
        if let testSystem { return testSystem.dismiss() }
        #endif
        dismissKeyboard()
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        _ = RustClock.given
        life("viewDidLoad")
        let rows = UIStackView()
        rows.axis = .vertical
        rows.spacing = 0
        rows.translatesAutoresizingMaskIntoConstraints = false
        bar.picked = { [weak self] i, text in self?.turn.run(.key) { self?.pick(i, text) } }
        bar.paged = { [weak self] down in self?.turn.run(.key) { self?.press(KeyPress(name: down ? "pageDown" : "pageUp")) } }
        rows.addArrangedSubview(bar)
        keys.tapped = { [weak self] name, touch in
            // now, not in its turn: the search may have been left by then
            guard let self, !self.panels.key(name) else { return }
            self.pet?.key(name)
            self.turn.run(name == "backspace" ? .backspace : .key) { [weak self] in self?.keyTapped(name, touch) }
        }
        keys.typed = { [weak self] text in
            self?.pet?.key("text:" + text)
            self?.turn.run(.key) { self?.typeLetter(text) }
        }
        keys.otherKey = { [weak self] in self?.endMarks() }
        keys.oneSent = { [weak self] sent in
            self?.pet?.key("text:")
            self?.turn.run(.key) { self?.typeOne(sent) }
        }
        keys.boardSent = { [weak self] sent, touch in
            self?.pet?.key("text:" + sent.plain)
            self?.turn.run(.key) { self?.typeSent(sent, touch) }
        }
        keys.gesture = { [weak self] g in self?.turn.run(.key) { self?.gesture(g) } }
        keys.langHeld = { [weak self] in
            self?.lettersForSwitch()
            self?.showPicker()
        }
        keys.lettersBack = { [weak self] in self?.turn.run { self?.startSentence() } }
        keys.touching = { [weak self] down in
            if down { self?.panels.fingerDown() }
            self?.pet?.keysDown = down
        }
        bar.switchKey.addTarget(self, action: #selector(handleInputModeList(from:with:)), for: .allTouchEvents)
        let syllablePicked = { [weak self] (i: Int, id: Int32) in
            guard let k = syllableKey(index: Int32(i), id: id) else { return }
            self?.turn.run(.key) { self?.press(KeyPress(name: k)) }
        }
        keys.syllablePicked = syllablePicked
        bar.syllables.picked = syllablePicked
        let split = SplitKeyboard(keys)
        split.over = { [weak self] in self?.panels.over ?? (false, false) }
        rows.addArrangedSubview(split)
        keys.roomAbove = 44 + KeyboardSizing.barTop
        keys.barLook = { [weak self] colors, ground in
            self?.bar.look(colors: colors, ground: ground)
            self?.sizing?.shown(colors: colors)
            self?.showPet()
        }
        view.addGestureRecognizer(tapFeel)
        tapFeel.finger = { [weak self] on, down, there in
            guard let pet = self?.pet, on?.isDescendant(of: pet) != true else { return }
            pet.otherFinger(down, others: there.filter { $0?.isDescendant(of: pet) != true }.count)
        }
        turn.lateChange = { [weak self] in _ = self?.anotherField() }
        self.rows = rows
        panels.covering = { [weak self] in
            self?.keys.split?.arrange()
            self?.coverPet()
        }
        for name in [Notification.Name.NSExtensionHostWillResignActive, .NSExtensionHostDidEnterBackground] {
            NotificationCenter.default.addObserver(self, selector: #selector(hostLeaves), name: name, object: nil)
        }
        NotificationCenter.default.addObserver(self, selector: #selector(hostBack), name: .NSExtensionHostDidBecomeActive,
                                               object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(packChanged), name: Shared.packChangedNote,
                                               object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(themeChanged), name: Shared.themeChangedNote,
                                               object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(settingNotKept), name: ReadOnlySettings.changedNote,
                                               object: nil)
    }

    /// The views go in as the keyboard first appears, not as it loads: as its process starts iOS may make a controller,
    /// drop it unshown and make another, and one with auto layout in its root by then is never freed (iOS 27.2's
    /// simulator, a bare UIInputViewController with one button too), nor its bar, its keys and what it observes.
    private func fill() {
        guard sizing == nil, let rows else { return }
        view.addSubview(rows)
        addPet(bar)
        newsProbe.attach(to: view)
        sizing = KeyboardSizing(view: view, rows: rows, bar: bar, keys: keys)
    }

    override func loadView() { view = KeyboardRoot() }

    // a root the system holds on to (it was never let go while it was a UIInputView: KeyboardRoot) keeps none of the
    // keyboard's views and bitmaps
    deinit {
        let root = rows?.superview
        rows?.removeFromSuperview()
        picker?.removeFromSuperview()
        gate?.removeFromSuperview()
        pet?.removeFromSuperview()
        // made with the rows; made here it would take a weak reference to what is going
        if rows != nil { panels.remove() }
        // the kept view has a layout engine of its own: emptied, it is about half the size
        if let root { NSLayoutConstraint.deactivate(root.constraints) }
    }

    @objc private func themeChanged() { keys.themeChanged() }

    @objc private func settingNotKept() {
        if view.window != nil { notices.changedUnkept() }
    }

    /// The app imported or deleted the pack with the keyboard up (its own field): the new one, or the gate, now.
    @objc private func packChanged() {
        guard view.window != nil else { return }
        Typing.shared.close()
        turn.run { [weak self] in self?.startField() }
    }

    @objc private func switchKeyboard() {
        nextKeyboard()
    }

    /// The pet is over the keys alone, a panel's search among them.
    func coverPet() { pet?.covered = rows?.isHidden == true || panels.coversKeys }

    /// The gate over the bar and keys, or the keys; the gate view made the first time.
    private func show(_ g: KeyboardGate?) {
        rows?.isHidden = g != nil
        coverPet()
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

    /// Whether [note] is of this controller's own host, nil where it does not say: one put away hears of the next one's.
    private func ownHost(_ note: Notification) -> Bool? {
        guard let host = note.object as? NSExtensionContext, let context else { return nil }
        return host === context
    }

    @objc private func hostLeaves(_ note: Notification) {
        let background = note.name == .NSExtensionHostDidEnterBackground
        life(background ? "hostDidEnterBackground" : "hostWillResignActive")
        guard ownHost(note) != false else { return }
        hostAway = true
        // put away before: no viewWillDisappear comes to tell it
        if view.window == nil, leaving == nil { leaving = (SceneView.numberPad.hostLeft(), false) }
        panels.hostLeaves(background: background)
        if background { keys.live.seen(false) }
        // a Backspace held as something comes over the keys is let go of over it, untold
        keys.leaves()
        turn.drop([.backspace])
        // the proxy may be asked nothing now ([ProxyTurn])
        turn.run { [weak self] in
            guard let self else { return }
            self.endLook()
            self.gestures.stop(moved: !self.fieldLeft)
        }
        if Typing.shared.owned(by: self) {
            seeSecret()
            // no other call need come before the process is gone
            addresses.pause()
            // a password's letters are not to be seen in the app switcher
            if keys.composing, keys.touches.password || seenSecret || !turn.changing && traits.password {
                let wasQuick = bar.shown.quick
                _ = Typing.shared.reset()
                bar.show(Typing.Shown.empty)
                keys.composing = false
                turn.run { [weak self] in
                    guard let self, !self.fieldLeft else { return }
                    self.drop()
                    self.quickTurned(from: wasQuick)
                }
            }
        }
        // 控制中心 or an alert over the app, which may be back at once: what is typed stays. Suspended without another word,
        // the process lets go of the store by [Held]
        guard background else { return }
        // a key would open the store again; a field's start still waiting is the one that comes back
        turn.drop([.key, .backspace])
        if Typing.shared.owned(by: self) {
            fieldEnd()
            clearsStart()
            fieldLeft = true
        }
        Typing.shared.close()
        bar.show(Typing.Shown.empty)
        keys.composing = false
    }

    // back from 控制中心 or an alert with the keyboard still up: viewWillAppear need not come to start the field again
    @objc private func hostBack(_ note: Notification) {
        life("hostDidBecomeActive")
        // left with the keyboard up, the app is back with another controller: untold whose, this is another app's word
        guard ownHost(note) ?? (leaving?.up != true) else { return }
        hostAway = false
        if let leaving { SceneView.numberPad.hostBack(leaving: leaving.which) }
        leaving = nil
        if Typing.shared.owned(by: self) { addresses.resume() }
        keys.live.seen(keys.window != nil)
        guard view.window != nil else { return }
        turn.run { [weak self] in
            guard let self, !self.anotherField(), self.fieldLeft else { return }
            self.startField(again: true)
        }
    }

    override func didReceiveMemoryWarning() {
        super.didReceiveMemoryWarning()
        panels.warned()
        Typing.shared.warned()
        keys.memoryShort()
        petMemoryLow()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        fill()
        Shared.keyboardShown()
        #if DEBUG
        life("viewWillAppear")
        debugProxy.start()
        #endif
        // here and not as it is put away: the last controller may hear of that after this one's field started
        SceneView.numberPad.hidden()
        keys.live.seen(keys.window != nil)
        Self.lastCommit.forget()
        leaving = nil
        turn.run { [weak self] in self?.startField() }
        pet?.shown(true)
    }

    #if DEBUG
    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        life("viewDidAppear")
    }
    #endif

    override func viewWillLayoutSubviews() {
        super.viewWillLayoutSubviews()
        turn.run { [weak self] in self?.showSwitchKey() }
        sizing?.place()
    }

    private func showSwitchKey() {
        var needs = needsSwitchKey
        #if DEBUG
        needs = needs || Shared.settings?.bool(forKey: Shared.testSwitchKey) == true
        #endif
        // asked each time: UIKit may know it only once the keyboard is up
        keys.needsLangKey = needs
        if bar.switchKey.isHidden == needs {
            bar.switchKey.isHidden = !needs
            bar.setNeedsLayout()
        }
    }

    override func viewWillTransition(to size: CGSize, with coordinator: UIViewControllerTransitionCoordinator) {
        super.viewWillTransition(to: size, with: coordinator)
        // a floating keyboard (iPad) keeps its size as the screen turns: nothing else lays it out
        coordinator.animate(alongsideTransition: nil) { [weak self] _ in
            self?.keys.setNeedsLayout()
            // 单手模式 is the turn's own
            self?.keys.hands.show()
        }
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        #if DEBUG
        life("viewWillDisappear")
        debugProxy.stop()
        #endif
        // UIKit at the proxy now ([ProxyTurn]): as it is done
        if turn.telling { lookLeft = true } else { endLook() }
        if hostAway, leaving == nil { leaving = (SceneView.numberPad.hostLeft(), true) }
        hostAway = false
        keys.leaves()
        pet?.shown(false)
        Typing.shared.logPanics()
        panels.close(leaving: true)
        panels.closeQuickList()
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        life("viewDidDisappear")
        // a start would take the field from the controller showing now
        turn.drop([.upkeep, .key, .backspace])
        if !lookLeft { looking = nil }
        askingAt = nil
        fieldLeft = false
        if Typing.shared.owned(by: self) {
            fieldEnd()
            addresses.pause()
            clearsStart()
        }
        Typing.shared.endField(owner: self)
    }

    override func textWillChange(_ textInput: UITextInput?) {
        super.textWillChange(textInput)
        life("textWillChange")
        newsProbe.count(.will)
        turn.willChange()
    }

    override func textDidChange(_ textInput: UITextInput?) {
        super.textDidChange(textInput)
        life("textDidChange")
        newsProbe.count(.did)
        turn.didChange()
        if lookLeft { endLook() }
        // told as the keyboard writes it is its own guess, no answer
        if !writing { news &+= 1 }
        textChanged()
        turn.goOn()
    }

    private func textChanged() {
        keys.returnKey = traits.returnKey
        if !anotherField() { told(.text) }
    }

    /// Another field with the keyboard still up: started with its own learning, nothing carried over, none of its text
    /// deleted.
    private func anotherField() -> Bool {
        // not for a controller put away, which would take the field from the one showing
        guard view.window != nil, let field, field != shownField else { return false }
        turn.drop([.backspace])
        startField()
        return true
    }

    override func selectionDidChange(_ textInput: UITextInput?) {
        super.selectionDidChange(textInput)
        life("selectionDidChange")
        newsProbe.count(.selection)
        turn.run { [weak self] in self?.told(.selection) }
    }

    /// The cursor moved, or the text around it changed, not by this keyboard (a tap in the field, another field, the
    /// app's own edit): what is typed belongs where the cursor was, so it is dropped. iOS calls textDidChange for a
    /// tap that moves the cursor; selectionDidChange where it does call that.
    private func told(_ news: FieldNews) {
        // the session is the showing controller's
        guard !writing, Typing.shared.owned(by: self) else { return }
        if looking != nil {
            if news == .text { lookNews = around }
            return
        }
        seeSecret()
        panels.fieldMoved(in: proxy)
        // a password not told of yet is not the address before it
        if !seenSecret { addresses.seen(around) }
        let told = fieldTold(seen: around, news: news)
        offersNothing()
        switch told {
        case .own:
            quoteFell(fieldQuoteLeftOpen())
            startSentence()
        case .later(let ms):
            let at = KeyClock.now() + Int64(ms)
            if let askingAt, askingAt <= at { return }
            askingAt = at
            _ = KeyClock.after(Double(ms) / 1000, common: true) { [weak self] in
                self?.turn.run {
                    // one sooner asked in its place
                    guard self?.askingAt == at else { return }
                    self?.askingAt = nil
                    self?.told(.again)
                }
            }
        case .moved:
            gestures.stop(moved: true)
            endShare()
            drop()
        }
    }

    /// The engine still counts a “ the field no longer has (taken with its pair, or stepped over) and would make the next
    /// quote a lone ”: its count starts anew.
    func quoteFell(_ fell: Bool) {
        guard fell, !keys.composing else { return }
        apply(Typing.shared.reset(), key: nil)
        tell(started: false)
    }

    /// This field has shown text after its cursor. iOS says nil both at a text's end and where a field does not show what
    /// follows: taken for the end after a move, that would have the words committed there taken for deleted.
    private var showsAfter = false
    /// The text before the cursor where it last stood, nothing selected.
    private var stood: String?
    /// The selection ends there: nothing committed follows it, shown or not.
    private var selectsToEnd = false

    /// What is typed dropped with what the engine knows of the text before the cursor, and the text there told it;
    /// English's word stays in the field.
    func drop() {
        // a letter keyboard's own write may be judged unseen (the field not showing it yet): its run goes on over it
        if !boardTyping { keys.letterKeys?.reset() }
        endMarks()
        fieldDrop()
        apply(Typing.shared.moved(told: mayLearn && traits.learned && textBefore != nil), key: nil)
        tell(started: false, moved: true)
    }

    /// nil also at the field's very front, where what follows or is selected shows that it can be read.
    private var textBefore: String? {
        proxy.documentContextBeforeInput ??
            (proxy.documentContextAfterInput != nil || proxy.selectedText?.isEmpty == false ? "" : nil)
    }

    func tell(started: Bool, moved: Bool = false) {
        if started { (showsAfter, stood) = (false, nil) }
        guard let before = textBefore else { return }
        tell(before, started: started, moved: moved)
    }

    /// Told without 完全访问 too, where nothing is learned, so ranking and quotes follow the text. Not in a field that is
    /// itself kept out of learning (a password, a code, a card number, a username, one that does not say), as Android
    /// reads no sensitive field; the traits asked again, as a field may turn secret while it is typed in.
    /// [moved]: the cursor is not where the last write left it. [selected] nil: as the field says.
    func tell(_ before: String, started: Bool, moved: Bool = false, selected: Bool? = nil) {
        let after = proxy.documentContextAfterInput
        if after != nil { showsAfter = true }
        let chosen = selected == false ? "" : proxy.selectedText ?? ""
        selectsToEnd = !chosen.isEmpty && stood == before + chosen
        if chosen.isEmpty { stood = before }
        guard mayLearn, traits.learned else { return }
        // the field may not show a gesture's own move yet: what follows is then of elsewhere
        let here = (proxy.documentContextBeforeInput ?? "") == before
        Typing.shared.tell(before: before, after: here ? after ?? (moved && !showsAfter ? nil : "") : nil,
                           selected: !chosen.isEmpty, started: started, learning: learning)
    }

    /// English's Shift as the text before the cursor wants it.
    private func startSentence() {
        guard Typing.shared.english else { return }
        var wants = false
        // a field that shows no text may be at a sentence's start or not
        if !keys.composing, !bar.shown.quick, Shared.englishAutoCaps, !fieldBlind() {
            let asked: Capitals
            switch traits.capitals {
            case .none: asked = .never
            case .words: asked = .words
            case .allCharacters: asked = .all
            default: asked = .sentences
            }
            let mode = fieldCapitals(code: traits.code, corrects: traits.corrects, asked: asked)
            wants = capsWanted(mode: mode, before: proxy.documentContextBeforeInput ?? "")
        }
        keys.startSentence(wants)
    }

    // MARK: the input methods

    /// The keys of the input method typed with.
    private func showMethod() {
        let typing = Typing.shared
        // the engine may open at a key, after the field's first build
        keys.punctuation = typing.punctuation()
        // not in an address's field, as Android's
        keys.touches.glides = typing.glides && traits.kind == "text" && !traits.password
        keys.touches.filters = typing.filters
        keys.touches.tones = { [weak self] in self.map { $0.panels.tonesShown && Typing.shared.tones } ?? false }
        let t = traits
        // the 26 keys 快速输入 is typed on send letters themselves
        let own = letters(password: t.password) == UserLayouts.shared.letters(im: typing.im, password: t.password)
        keys.letterKeys = own ? UserLayouts.shared.letterBoard(im: typing.im, password: t.password) : nil
        // no key of another keyboard sends their codes: left as told there
        if let own = keys.letterKeys?.ownGroups(), !own.isEmpty { typing.ownKeys = own }
        let options = EngineOptions.set(["EnglishSuggest"], in: Shared.settings)
        keys.spells = nineSpells(englishTyping: Shared.settings?.string(forKey: "t9_english_typing") ?? "",
                                 suggests: options["EnglishSuggest"] != "False", password: t.password,
                                 address: t.kind != "text")
        keys.method = SceneView.Method(im: typing.im, scheme: typing.scheme,
                                       hints: typing.im == InputMethod.shuangpin && !t.password ? typing.schemeHints : [:],
                                       letters: letters(password: t.password),
                                       field: t.kind, table: keys.tableShown(letters: letters(password: t.password)))
        keys.letterKeys?.setTableKeys(keys: keys.method.table?.keys ?? "")
        panels.methodShown()
        startSentence()
    }

    /// The letters' keyboard now: 快速输入's keywords are letters, which not every one types.
    private func letters(password: Bool) -> String {
        let own = UserLayouts.shared.letters(im: Typing.shared.im, password: password)
        return bar.shown.quick ? quickInputLetters(letters: own) : own
    }

    /// 快速输入 opened or closed: its letters, or the input method's own keyboard again.
    private func quickTurned(from was: Bool) {
        guard was != bar.shown.quick, letters(password: traits.password) != keys.method.letters else { return }
        showMethod()
    }

    /// To the input method [change] chooses, false where it chooses none: what was typed in the last goes in, unless the
    /// cursor left it. [goesOn]: past those that do not open.
    @discardableResult
    func switchMethod(goesOn: Bool = false, _ change: () -> Bool) -> Bool {
        keys.letGo()
        // before the change: it is the one left that typed
        _ = reground(key: nil, wanted: true)
        let left = Typing.shared.engineIm
        guard change() else { return false }
        // before the reply, which may say that what is learned is not kept
        notices.forget()
        keys.atOnce {
            if let reply = Typing.shared.useMethod(learning: learning, goesOn: goesOn) {
                apply(reply, key: nil)
            } else if Typing.shared.engineIm != left {
                drop()
            }
            keys.board = keys.beneath
            showMethod()
        }
        tell(started: false)
        UIAccessibility.post(notification: .announcement, argument: InputMethod.name(Typing.shared.im))
        if !sayOrderChanged() { sayZhuyin() }
        return true
    }

    func choose(_ im: String, then: @escaping () -> Void = {}) {
        guard im != Typing.shared.im else { return then() }
        // a lone i goes in as I
        withWord { [weak self] in
            self?.switchMethod {
                Typing.shared.choose(im)
                return true
            }
            then()
        }
    }

    /// The second or third of what is typed, as it is on the bar.
    func pickPlace(_ name: String) {
        guard let at = commandPicks(name: name, typing: typing, english: english && !inTempMode).map(Int.init),
              at < bar.shown.candidates.count else { return }
        pick(at, bar.shown.candidates[at])
    }

    /// 中英切换; with nothing to go to, that is said.
    func switchLanguage() {
        let wasEnglish = Typing.shared.english
        if !switchMethod({ Typing.shared.switchLanguage() }) {
            notices.say(wasEnglish ? "没有添加中文输入法，不能切换" : "没有添加英文，不能切换")
        }
    }

    /// A command's switch to the input method it names (`im_wubi`); one not in the user's list is said.
    func switchNamed(_ command: String) {
        var added: Bool? = true
        switchMethod {
            let was = Typing.shared.im
            added = Typing.shared.switchNamed(command)
            return added == true && Typing.shared.im != was
        }
        if added == false {
            let name = (CommandNames.all[command] ?? command).replacingOccurrences(of: "切到", with: "")
            notices.say("还没添加\(name)，在设置的「输入法」里添加")
        }
    }

    /// What is typed goes in as its first candidate, English's word as it is, and the bar is emptied.
    private func finish() {
        hidePicker()
        keys.letGo()
        if !bar.shown.quick { commitPending() }
        drop()
    }

    /// The bar and the panels feel as keys do; without 允许完全访问 the system lets a keyboard make no sound.
    private(set) lazy var tapFeel = TapFeel { [weak self] sound in
        if !Shared.readOnly { self?.keys.touches.feedback.press(sound) }
    }

    static func clipboardHost(_ c: KeyboardViewController?) -> ClipboardPanel.Host {
        ClipboardPanel.Host(
            type: { [weak c] text, hidden in
                c?.turn.run(in: c?.field, now: { c?.shownField }, gone: { c?.notices.say("输入框变了，没有粘贴") }) { c?.typeText(text, paste: true, hidden: hidden) }
            },
            say: { [weak c] text, undo in c?.notices.say(text, undo: undo.map { ("撤销", "undo", $0) }) },
            sayOnce: { [weak c] in c?.notices.say($0, lasts: Notices.once) },
            close: { [weak c] in c?.panels.close() },
            share: { [weak c] in c?.share($0, sensitive: $1) },
            changed: { [weak c] in c?.panels.reload() },
            phrases: { [weak c] in c?.panels.phrasesChanged() },
            turn: { [weak c] f in c?.turn.run(.upkeep, f) },
            password: { [weak c] in c?.traits.password ?? true },
            learned: { [weak c] in c?.learning ?? false },
            // in the keys' turn, as long-press Return's: not while the app still tells of the paste before it
            newline: { [weak c] in c?.turn.run(.key) { c?.newline() } },
            forgets: { [weak c] in c?.panels.copiedGone() },
            buzzes: { [weak c] in c?.keys.touches.feedback.buzz(longPress: true) },
            engine: { [weak c] in
                Typing.shared.engineNow { c?.turn.run { c?.tell(started: false) } }
            })
    }

    /// In the keyboard's own frame: iOS gives it no other.
    private func share(_ text: String, sensitive: Bool) {
        present(MarkedCopy.sheet(text, sensitive: sensitive), animated: true)
    }

    /// The share sheet is over the keys till closed.
    private func endShare() {
        if presentedViewController is UIActivityViewController { dismiss(animated: false) }
    }

    private func quickInput() {
        guard let host = ClipStore.host, let reply = Typing.shared.quickPhrase(host: host, learning: learning) else { return }
        keys.board = "Text"
        apply(reply, key: nil)
        if Typing.shared.phrasesUnread { notices.say("自己的快速输入这次没读出，过一会儿再打开") }
    }

    /// ＋添加: Android's editor is a page of its app, which a keyboard may not open; the text selected goes in, else what
    /// was last copied.
    private func addPhrase(folder: String) {
        guard !Shared.readOnly else { return notices.say(FullAccess.adding) }
        // a web page's password shown by its eye is no secure field any more
        guard !password else { return notices.say(PhraseActs.refused["sensitive"] ?? "") }
        guard let text = proxy.selectedText, !text.isEmpty else { return panels.addCopied(folder: folder) }
        // the middle of a long selection is not told
        guard selectionKnown(selected: text), !text.contains("\u{FFFC}") else { return notices.say(PhraseActs.cut) }
        PhraseActs.save(text, sensitive: false, folder: folder, shows: true, Self.clipboardHost(self))
    }

    func showPicker() {
        panels.close()
        picker?.removeFromSuperview()
        let p = MethodPicker(Typing.shared.enabled, current: Typing.shared.im, colors: keys.colors) { [weak self] im in
            self?.hidePicker()
            self?.turn.run {
                if let im { self?.choose(im) }
            }
        }
        p.system.addTarget(self, action: #selector(handleInputModeList(from:with:)), for: .allTouchEvents)
        p.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(p)
        NSLayoutConstraint.activate([
            p.leadingAnchor.constraint(equalTo: keys.leadingAnchor),
            p.trailingAnchor.constraint(equalTo: keys.trailingAnchor),
            p.topAnchor.constraint(equalTo: keys.topAnchor),
            p.bottomAnchor.constraint(equalTo: keys.bottomAnchor),
        ])
        picker = p
        UIAccessibility.post(notification: .screenChanged, argument: p)
    }

    private func hidePicker() {
        guard let p = picker else { return }
        p.removeFromSuperview()
        picker = nil
        UIAccessibility.post(notification: .screenChanged, argument: nil)
    }

    /// The field around its cursor, as far as it shows it.
    var around: Around {
        let proxy = self.proxy
        return Around(before: before ?? "", selected: proxy.selectedText ?? "",
                      after: proxy.documentContextAfterInput ?? "")
    }

    /// Before the engine is asked for [key] or the candidate [picked]: whether it may be, what it knows of the text before
    /// the cursor dropped first where that is not there or not surely ([.reset]). [wanted]: the key is for the bar.
    func reground(key: String?, picked: String? = nil, wanted: Bool = false) -> FieldReady {
        // in 快速输入 and Unicode input no key deletes or changes the field's text, as in pinyin
        let quick = inTempMode
        let ready = fieldReady(seen: around, im: quick ? InputMethod.pinyin : Typing.shared.engineIm, key: key, picked: picked,
                               composing: keys.composing || quick, wanted: wanted)
        if ready == .reset { drop() }
        if case .unseen(let before) = ready {
            Typing.shared.unseenField(before: before, learning: learning)
            return .go
        }
        return ready
    }

    /// The moves of a look under way that are to be taken back, and the field it is in.
    private var looking: (moved: Int, in: Field)?
    /// What the app told since it began, not looked at yet.
    private var lookNews: Around?

    /// [act] once the app has told, for a move of the cursor and back, what text it really has: the proxy shows also what
    /// the app refused. Asked before a deletion the user did not ask for ([FieldReady.look]); the keys wait meanwhile.
    func look(_ act: @escaping () -> Void) {
        let edits = fieldLook(seen: around)
        looking = (edits.reduce(0) { if case .move(let n) = $1 { $0 + Int(n) } else { $0 } }, shownField)
        lookNews = nil
        make(edits)
        lookOn(board: boardTyping, act)
    }

    private func lookOn(board: Bool, _ act: @escaping () -> Void) {
        // a key: another app over this one does not drop what it is for
        turn.next(within: Double(max(fieldLookMs(), 1)) / 1000, as: .key) { [weak self] in
            guard let self, let looking = self.looking else { return }
            // the keyboard on another field, not told of it yet
            guard looking.in == self.shownField else {
                self.looking = nil
                _ = self.anotherField()
                return
            }
            let told = self.lookNews
            self.lookNews = nil
            guard let edits = fieldLooked(told: told) else { return self.lookOn(board: board, act) }
            self.looking = nil
            // in one turn with what follows: the app shows nothing between
            self.make(edits)
            self.boardTyping = board
            act()
            self.boardTyping = false
        }
    }

    /// The keyboard went with a look under way, while the app told its text: [endLook] is still to come.
    private var lookLeft = false

    /// The keyboard goes with a look under way: the cursor back where it was, but another field's stays.
    private func endLook() {
        lookLeft = false
        guard let was = looking else { return }
        looking = nil
        if was.in == shownField { make([.move(units: Int32(-was.moved))]) }
    }

    /// [act], which takes out English's word being typed, after a look where the app has not told of it.
    func withWord(_ act: @escaping () -> Void) {
        if Typing.shared.english, keys.composing, case .look = fieldSure(units: nil, seen: around) { look(act) } else { act() }
    }

    private func make(_ edits: [FieldEdit]) {
        writing = true
        defer { writing = false }
        for e in edits {
            switch e {
            case .insert("\n") where breaking:
                proxy.setMarkedText("\n", selectedRange: NSRange(location: 1, length: 0))
                proxy.unmarkText()
            case .insert(let text): proxy.insertText(text)
            case .delete: proxy.deleteBackward()
            case .move(let units): proxy.adjustTextPosition(byCharacterOffset: Int(units))
            }
        }
    }

    func write(_ edits: [FieldEdit]) {
        if !deleting, !edits.isEmpty { forget() }
        // a run on one nine key goes on only over its own last letter
        if !boardTyping { keys.letterKeys?.reset() }
        if !edits.isEmpty { endMarks() }
        make(edits)
        panels.wrote(edits, in: proxy, password: keys.touches.password || seenSecret)
        if !seenSecret { addresses.seen(around) }
    }

    private var shownField: Field {
        let proxy = self.proxy
        // asked by selector: with no field it is nil, which the property's UUID cannot be (a crash)
        let id = #selector(getter: UITextDocumentProxy.documentIdentifier)
        let document = proxy.responds(to: id) ? proxy.perform(id)?.takeUnretainedValue() as? UUID : nil
        let t = traits
        return Field(type: t.content, keyboard: t.keyboard, document: document)
    }

    private var traits: FieldTraits { FieldTraits(proxy) }
    /// The field ended as the host left, the keyboard staying.
    private var fieldLeft = false
    /// The host told that it leaves, not yet that it is back.
    private var hostAway = false
    /// Which leaving of the host's 数字键盘's lock was told of, and whether the keyboard was up.
    private var leaving: (which: UInt32, up: Bool)?

    private func startAddresses(again: Bool = false) {
        let t = traits
        addresses.start(name: "\(field?.document?.uuidString ?? "")\t\(field?.kind ?? "")", kind: t.password ? "text" : t.kind,
                        around: around, learns: learning && Shared.useHabits, again: again)
    }

    /// [again]: the same field after the host came back; the clipboard (kept while the system asked to paste) and the
    /// emoji or symbols stay open.
    private func startField(again: Bool = false) { keys.atOnce { fieldStarts(again) } }

    private func fieldStarts(_ again: Bool) {
        fieldLeft = false
        lastSpace = nil
        endMarks()
        endLook()
        if Shared.tellAccess(full: fullAccess) { Typing.shared.accessChanged() }
        // a key held in the last field is not acted on in this one
        keys.letGo()
        if !again { keys.resetTyping() }
        hidePicker()
        if !again {
            panels.close()
            ClipboardPanel.unlock()
            endShare()
        }
        notices.forget()
        unkeptSaid = false
        let t = traits
        Journal.open(keyboard: true)
        // not whether it is a password's
        Journal.detail("field", ["keyboard": t.keyboard.rawValue, "return": t.returnKey.rawValue, "caps": t.capitals.rawValue,
                                 "again": again ? 1 : 0])
        if t.secret == nil { Shared.log.notice("the field does not say whether it is secret: nothing learned") }
        let now = shownField
        // a password shown by its eye is one still: iOS does not tell it from the page's next field
        seenSecret = t.password || seenSecret && field != nil && now.document == field?.document
        inPassword = t.password || seenSecret && inPassword && now.kind == field?.kind
        mayLearn = t.learned && !seenSecret
        field = now
        keys.returnKey = t.returnKey
        Typing.shared.readScheme()
        UserLayouts.shared.choose()
        // NumberPad.of: a number's field opens on the number board, any other on the letters
        if !again {
            keys.fieldStarted(plain: t.kind == "text" && !t.password, own: t.numbersFirst, document: field?.document?.uuidString, kind: now.kind)
        }
        keys.letterCase = Shared.letterCase
        sizing?.read()
        keys.hands.show()
        // a password shown as it is typed is seldom Chinese, and never a word to correct
        Typing.shared.startField(password: t.password, wordHints: !t.code, corrects: t.corrects)
        Typing.shared.reopened = { [weak self] in self?.tell(started: false) }
        Typing.shared.dropped = { [weak self] in
            let wasQuick = self?.bar.shown.quick ?? false
            self?.bar.show(Typing.Shown.empty)
            self?.keys.composing = false
            self?.quickTurned(from: wasQuick)
            self?.notices.forget()
        }
        Typing.shared.own(self)
        startKeys(t)
        fieldStart(seen: around)
        // FieldPolicy.pairs
        fieldPairs(on: (Shared.settings?.object(forKey: "auto_pairs") as? Bool ?? true) && !t.password && t.keyboard != .phonePad)
        addresses.row = panels.addresses
        panels.addresses.tapped = { [weak self] o in self?.turn.run { self?.takeAddress(o) } }
        startAddresses(again: again)
        let g = KeyboardGate.of(packThere: {
            Shared.pack.map { FileManager.default.fileExists(atPath: $0.path) } ?? false
        }, packRefused: { Typing.shared.opened() })
        panels.remove()
        show(g)
        #if DEBUG
        bar.opened = "\(getpid()) \(Typing.shared.opens)"
        gate?.opened = bar.opened
        #endif
        // behind the gate no call that would open the engine
        guard g == nil else { return }
        _ = Typing.shared.useMethod(learning: false)
        // said once each: the reset would take the store's notice and the pack's cover it, so it waits for another field
        let brokenPack = Typing.shared.takeBrokenPack()
        if brokenPack { unkeptSaid = true }
        apply(Typing.shared.reset(), key: nil)
        showMethod()
        keys.layoutsChanged()
        panels.fieldStarted(password: inPassword)
        tell(started: true)
        if brokenPack {
            notices.say("导入的文字包打不开，先用 App 自带的：请在 App 里重新导入或删掉它", lasts: Notices.once)
        } else if !unkeptSaid, let unread = Typing.shared.takeSchemeUnread() {
            unkeptSaid = true
            notices.say(unread, steady: true)
        } else if !accessSaid, FullAccess.says(readOnly: Shared.readOnly) {
            accessSaid = true
            notices.say(FullAccess.learning(settings: Shared.groupReads), lasts: Notices.once)
        } else if !unkeptSaid {
            // else the reset above said what was not kept: this waits for another field
            if !sayOrderChanged() { sayZhuyin() }
        }
    }

    // 用我的输入习惯 flipped: the field goes on, what is typed left as it is
    private func habitsFlipped() {
        Typing.shared.settingsChanged()
        startAddresses(again: true)
    }

    // 单词提示 flipped: the word being typed is done with
    private func hintsFlipped() {
        drop()
        Typing.shared.settingsChanged()
        showMethod()
    }

    // ahead of 清掉最近, whose sessions made anew would leave the bar what they no longer hold
    private func typedInUnlearned() {
        if keys.composing, !Typing.shared.english || inTempMode, reground(key: nil, wanted: true) != .reset {
            apply(Typing.shared.commitFirst(learning: false, asLetters: traits.kind != "text"), key: nil)
        }
        drop()
    }

    /// Another keyboard picked: what is typed ends as at leaving the field (board's `ViewRebuild::Setting`), none of it put
    /// in, so no code of the last one's is read by the next's; the field goes on.
    private func keyboardPicked() {
        keys.letGo()
        drop()
        UserLayouts.shared.choose()
        Typing.shared.keyboardPicked()
        if let shown = Typing.shared.useMethod(learning: learning) {
            apply(shown, key: nil)
            tell(started: false)
        }
        // the numbers stay, locked or not, as Android's
        keys.board = keys.beneath
        sizing?.read()
        showMethod()
        keys.layoutsChanged()
        sayZhuyin()
    }

    /// Once ever, as 注音 is first typed with in 简体: it usually goes with 繁体. Left for another field over the code of what
    /// is typed, or another notice.
    private func sayZhuyin() {
        let told = "zhuyin_traditional_told"
        guard keys.shownBoard.hasPrefix("Zhuyin"), !keys.composing, bar.notice == nil, !UserDefaults.standard.bool(forKey: told),
              Typing.shared.toggles.contains(where: { $0.key == "trad_simp" && !$0.on }) else { return }
        UserDefaults.standard.set(true, forKey: told)
        notices.say("注音一般配繁体字：要繁体，在 ⋯ 里点「繁体」。", lasts: Notices.once)
    }

    // once a showing: a setting flipped starts the field anew
    private var accessSaid = false

    /// Once after the upgrade from 0.7.3, whom a table's or 笔画's order changed for (the engine knows); whether it was said.
    private func sayOrderChanged() -> Bool {
        guard !Shared.readOnly, !keys.composing, bar.notice == nil, Typing.shared.takeOrderNotice(learning: learning) else { return false }
        notices.say("候选现在会按前文和你的选择排。要某个字一直第一，长按它选固定首位。", lasts: Notices.once)
        return true
    }

    private func reread() {
        Typing.shared.settingsChanged()
        sizing?.read()
        // predictions of before it go
        drop()
    }

    private var unkeptSaid = false

    /// What is learned this time is not kept: said once a field, and not over the code of what is typed.
    private func sayUnkept() {
        guard !unkeptSaid, !Shared.readOnly, !keys.composing, Typing.shared.problem == nil else { return }
        if let text = Typing.shared.takeStoreNotice() {
            unkeptSaid = true
            return notices.say(text, lasts: Notices.once)
        }
        guard learning, !Typing.shared.keeps else { return }
        unkeptSaid = true
        notices.say("这次学的词不保存：词库暂时打不开", steady: true)
    }

    // a table's 拼, its characters looked up by pinyin: the 26 keys', then each board's of several letters a key
    // (keyboard.rs LOOKUP, TABLE_LOOKUP)
    private static let lookUp: Set = ["\u{F0104}", "\u{F5400}", "\u{F5401}", "\u{F5402}", "\u{F5403}"]
    private static let stroke = "action:stroke-"

    func keyTapped(_ name: String, _ touch: KeyTouch?) {
        // any other key between two spaces makes them no pair
        let spaceBefore = lastSpace
        lastSpace = name == "space" ? KeyClock.now() : nil
        switch name {
        case "space" where secondSpace(spaceBefore): return
        case "lang":
            // a lone i goes in as I
            withWord { [weak self] in
                guard let self else { return }
                if !self.switchMethod(goesOn: true, Typing.shared.nextMethod) { self.showPicker() }
                self.lettersForSwitch()
            }
        // a held ⌫'s repeat for pinyin all deleted while it waited: none into the field's text
        case "backspace-bar": if keys.composing { keyTapped("backspace", touch) }
        // 重输: what is typed dropped
        case "retype", "sym:Clear", "sym:Escape": withWord { [weak self] in self?.reset() }
        case _ where name == "lookup" || name.hasPrefix("code:"):
            guard case let .code(key, plain)? = layoutTap(action: name) else { return }
            press(KeyPress(name: key, plain: plain))
            if Self.lookUp.contains(key) { showMethod() }
        case _ where name.hasPrefix(KeyPopups.picked):
            let k = String(name.dropFirst(KeyPopups.picked.count))
            press(KeyPress(name: k, plain: k.hasPrefix("keypad:") ? String(k.dropFirst("keypad:".count)) : k, picked: true))
        case _ where name.hasPrefix("keypad:"): press(KeyPress(name: name, plain: String(name.dropFirst("keypad:".count))))
        case _ where name.hasPrefix(Self.stroke):
            if let k = strokeKey(name: String(name.dropFirst(Self.stroke.count))) { press(KeyPress(name: k, plain: "")) }
        case _ where name.count > 1 && name.contains(":"): NSLog("youmo scene: the key %@ does nothing yet", name)
        default: press(KeyPress(name: name, plain: name), touch)
        }
    }

    /// The last space's time; nil once anything else came after it: a key, a candidate, or text past the engine, which
    /// make no [keyTapped].
    private var lastSpace: Int64?

    /// 连按两下空格打出: a pair's second space types the chosen text, the first's space taken back where it typed one.
    private func secondSpace(_ first: Int64?) -> Bool {
        let marks = !keys.punctuation.isEmpty
        guard let text = doubleSpaceText(choice: keys.touches.settings.doubleSpace, chineseMarks: marks) else { return false }
        let since = first.map { KeyClock.now() - $0 } ?? -1
        let address = traits.kind != "text"
        guard !traits.typedAsIs, doubleSpaceTwice(sinceLastMs: since, english: Typing.shared.english, address: address) else { return false }
        // the pair is used up whatever the second does: a third space is a space
        lastSpace = nil
        let before = proxy.documentContextBeforeInput?.utf16.last.map(Int32.init) ?? -1
        switch doubleSpaceSecond(composing: keys.composing, before: before) {
        case .space: return false
        case .replace:
            let act = { [weak self] in
                guard let self else { return }
                // not there, so far as the app tells: the second is a space too
                if fieldFound() { self.replaceText(text, replacing: " ") } else { self.press(KeyPress(name: "space", plain: "space")) }
            }
            if case .look = fieldSure(units: 1, seen: around) { look(act) } else { act() }
        case .type: typeText(text)
        }
        return true
    }

    /// [text] past the engine in place of the keyboard's own [replacing] just before the cursor.
    private func replaceText(_ text: String, replacing: String, then: @escaping () -> Void = {}) {
        guard let edits = fieldReplace(text: text, replacing: replacing, seen: around) else {
            return look { [weak self] in self?.replaceText(text, replacing: replacing, then: then) }
        }
        write(edits)
        wentIn(text)
        if reground(key: text) == .go, !keys.composing { tell(started: false) }
        then()
    }

    func press(_ key: KeyPress, _ touch: KeyTouch? = nil) {
        endMarks()
        if let text = asIs(key) { return typeText(text) }
        // asked first: with the bar dropped no key would be for it
        let forBar = isForBar(key)
        let ready = reground(key: key.name, wanted: key.plain == nil)
        if ready == .look { return look { [weak self] in self?.press(key, touch) } }
        if ready == .reset, forBar { return }
        send(key, touch)
    }

    /// The text of a key an address's field takes as it is (zhang1, zhang_), not the engine.
    private func asIs(_ key: KeyPress) -> String? {
        guard let text = key.plain, !Typing.shared.english, !traits.password, traits.kind != "text" else { return nil }
        let keypad = key.name.hasPrefix("keypad:")
        guard keypad || key.name == text else { return nil }
        let table = keys.composing ? keys.tableShown(letters: keys.method.letters) : nil
        // a table's 拼 shows a name there too
        guard !inTempMode || table?.lookingUp == true else { return nil }
        // none of a swipe's or a long press's is a key of the input method's, but the U that begins 拆字
        if key.picked { return pickedAsIs(key: text) ? text : nil }
        // the keypad's are no keys of the input method's
        return typesAsIs(key: text, im: keypad ? "" : Typing.shared.engineIm, scheme: Typing.shared.scheme, composing: keys.composing,
                         tableKeys: table?.keys ?? "") ? text : nil
    }

    // 快速输入 or Unicode input, over English too
    var inTempMode: Bool { bar.shown.quick || !bar.shown.aux.isEmpty }

    private func isForBar(_ key: KeyPress) -> Bool {
        // meant for what is on the bar (a page, a syllable, the pinyin's Backspace, Space or Return): once that is
        // dropped the key is done, not let loose on the field's own text; English's word is in the field, and it acts there
        key.plain == nil || ((bar.shown.quick || keys.composing && !Typing.shared.english) && ["backspace", "space", "enter"].contains(key.name))
    }

    /// The key to the engine, the field looked at.
    private func send(_ key: KeyPress, _ touch: KeyTouch?) {
        let forBar = isForBar(key)
        // a deletion the field did not allow: the engine, reset, is asked again and has nothing to delete
        for _ in 0..<2 {
            guard let reply = Typing.shared.key((key.picked ? KeyPopups.picked : "") + key.name, touch: touch, learning: learning) else { break }
            // 九键英文's guess, another word at this key; a digit held takes another of its words
            if Typing.shared.english, !reply.quick, reply.aux.isEmpty,
               fieldRewrites(typed: reply.commit.isEmpty ? reply.preedit : reply.commit, seen: around) {
                return look { [weak self] in
                    if let self, !self.apply(reply, key: key.name) { self.send(key, touch) }
                }
            }
            if apply(reply, key: key.name) || forBar { return }
        }
        plain(key.plain)
    }

    // a letter keyboard's press is being written
    private var boardTyping = false

    /// A press of a letter keyboard past the full one: its code through the engine, or text past it in place of the run's
    /// last letter. [then]: once a text is in, which may be after a look.
    private func typeSent(_ sent: BoardSent, _ touch: KeyTouch?, then: @escaping () -> Void = {}) {
        lastSpace = nil
        boardTyping = true
        defer { boardTyping = false }
        guard sent.key.isEmpty else {
            press(KeyPress(name: sent.key, plain: sent.plain), touch)
            if Self.lookUp.contains(sent.key) { showMethod() }
            return
        }
        commitPending()
        guard !sent.replacing.isEmpty else {
            typeText(sent.text)
            return then()
        }
        replaceText(sent.text, replacing: sent.replacing, then: then)
    }

    /// The nine keys' 1: its mark, the rest of its list then offered.
    private func typeOne(_ sent: BoardSent) {
        typeSent(sent, nil) { [weak self] in
            guard let self else { return }
            self.offerMarks(sent.text, punctuation: self.keys.punctuation)
        }
    }

    private func offerMarks(_ mark: String, punctuation: [String: String]) {
        // in a password no bar offers anything; a sum's result stays on it
        guard !traits.password, !seenSecret, !panels.offersSum else { return }
        Self.barMarks.typed(mark, lists: keys.touches.settings.keyLists, punctuation: punctuation)
        bar.show(Self.barMarks.over(Typing.Shown.empty))
    }

    /// False: none were offered.
    @discardableResult
    func endMarks() -> Bool {
        guard Self.barMarks.end() else { return false }
        bar.show(Typing.Shown.empty)
        return true
    }

    /// One of the bar's marks in the place of the one typed; false where the bar's are the engine's.
    private func pickMark(_ index: Int) -> Bool {
        let marks = Self.barMarks
        guard let picked = marks.pick(index) else { return false }
        typeSent(BoardSent(key: "", plain: "", text: picked.text, replacing: picked.replacing, started: false), nil) { [weak self] in
            self?.keys.letterKeys?.reset()
            self?.offerMarks(picked.text, punctuation: marks.punctuation)
        }
        return true
    }

    /// What is typed goes in before text put in after it (board's `pending_input`): its first candidate, in an address's
    /// field its letters (baidu@, not 百度@); dropped where the cursor left it. English's word is in the field already.
    func commitPending() {
        guard keys.composing, inTempMode || !Typing.shared.english, reground(key: nil, wanted: true) != .reset else { return }
        guard let reply = Typing.shared.commitFirst(learning: learning, asLetters: traits.kind != "text") else { return plain(nil) }
        apply(reply, key: nil)
    }

    /// A key's text, a long press's or a side column's.
    private func typeLetter(_ text: String) {
        // the keyword's, or a digit's pick, as Android's number board there
        if bar.shown.quick, text.utf8.count == 1, let c = text.first, c.isASCII {
            press(KeyPress(name: c.isNumber ? "keypad:\(text)" : text))
            return
        }
        typeText(text)
    }

    /// Long-press Return's 换行 and the clipboard's: a line break, never a chat's send; as a tap on Return where the field
    /// takes none (search, done).
    func newline() {
        if traits.breaksLines { lineBreak() } else { press(KeyPress(name: "enter")) }
    }

    /// 换行 as text. Marked text let stand: a "\n" typed is Return to a one-line field and to a page (its Enter key),
    /// however plain the Return they show, and either may send on it, as a chat does when asked whether to let it in; marked
    /// text it is not asked of.
    func lineBreak() {
        breaking = true
        defer { breaking = false }
        typeText("\n")
    }

    private var breaking = false

    /// Text put in past the engine (a symbol, an emoji, a clip): after what is typed, as Android's commitOverEngine.
    /// [paste]: no bracket paired (照原样上屏); [hidden]: a password manager's copy.
    func typeText(_ text: String, paste: Bool = false, hidden: Bool = false) {
        commitPending()
        putIn(text, paste: paste)
        wentIn(text, hidden: hidden)
    }

    /// Told to 重复上屏; [hidden]: a password manager's copy.
    func wentIn(_ text: String, hidden: Bool = false) { Self.lastCommit.told(text: text, hidden: hidden || !mayLearn) }

    /// Text in at the cursor, what is typed left on the bar.
    func putIn(_ text: String, paste: Bool) {
        lastSpace = nil
        write(paste ? fieldPaste(text: text, seen: around) : fieldType(text: text, seen: around))
        // the engine is not to take it for its own last word
        if reground(key: text) == .go, !keys.composing { tell(started: false) }
    }

    private func pick(_ index: Int, _ text: String) {
        lastSpace = nil
        if pickMark(index) { return }
        take(text) { [weak self] in Typing.shared.pick(index, text, learning: self?.learning == true) }
    }

    /// The candidate [text] picked, wherever it is shown: [ask] has the engine's reply, once the field may be written to.
    private func take(_ text: String, _ ask: @escaping () -> Typing.Shown?) {
        lastSpace = nil
        let ready = reground(key: nil, picked: text, wanted: true)
        if ready == .look { return look { [weak self] in self?.take(text, ask) } }
        guard ready == .go else { return }
        if let reply = ask() { apply(reply, key: nil) }
    }

    /// No engine (no pack, or it failed): keys type themselves ([KeyPress.plain]), and nothing is being typed.
    private func plain(_ name: String?) {
        switch name {
        case "backspace": backspaceField()
        case "enter": write(fieldType(text: "\n", seen: around))
        case "space": write(fieldType(text: " ", seen: around))
        case nil: break
        // what the key face shows: the engine's mark once it has opened, else the key itself
        case let name?:
            let text = keys.punctuation[name] ?? name
            write(fieldType(text: text, seen: around))
            wentIn(text)
        }
        let wasQuick = bar.shown.quick
        bar.show(Typing.Shown.empty)
        keys.composing = false
        quickTurned(from: wasQuick)
        bar.status = Typing.shared.problem
        startSentence()
    }

    /// False, and nothing written, where the field does not allow the reply's deletion: the engine is reset.
    @discardableResult
    func apply(_ r: Typing.Shown?, key: String?) -> Bool {
        guard let r else { return true }
        // English's word is typed into the field: sent or left half typed, it is there. Not as marked text: a web page that
        // clears its field then (a chat's send) takes nothing typed after it, and the keyboard is not told.
        // Unicode input's code is not one
        let english = Typing.shared.english && !r.quick && r.aux.isEmpty
        let wasQuick = bar.shown.quick
        if r.deleteBefore > 0 || !r.commit.isEmpty || english {
            guard let edits = fieldWrite(commit: r.commit, typed: english ? r.preedit : "", delete: Int32(r.deleteBefore),
                                         offered: r.candidates, seen: around, key: key, cursorBack: r.cursorBack) else {
                drop()
                return false
            }
            write(edits)
            if !r.commit.isEmpty {
                wentIn(r.commit)
                stood = proxy.documentContextBeforeInput
            }
            // between a pair typed together
            if r.cursorBack > 0 {
                let back = fieldBack(count: r.cursorBack)
                writing = true
                proxy.adjustTextPosition(byCharacterOffset: -Int(back))
                writing = false
            }
        }
        if r.handedBack {
            if key == "backspace" {
                // read before, as the field may show its own deletion late: the sides stay
                let left = proxy.selectedText?.isEmpty == false ? textBefore : nil, toEnd = selectsToEnd
                backspaceField()
                if let left, !keys.composing {
                    tell(left, started: false, moved: !toEnd, selected: false)
                } else {
                    stood = stood.map { String($0.dropLast()) }
                }
            }
            if key == "enter" { write(fieldEnter(text: "\n", seen: around)) }
        }
        bar.holdsSyllables = keys.rowSyllables
        bar.show(Self.barMarks.over(r))
        let folder = panels.quickFolder
        panels.quickReplied(r, wasQuick: wasQuick)
        bar.status = Typing.shared.problem
        keys.atOnce {
            keys.composing = !r.preedit.isEmpty
            quickTurned(from: wasQuick)
            // the engine may open at a key, after the field's first build
            keys.punctuation = Typing.shared.punctuation()
            notices.told()
            sayUnkept()
            startSentence()
        }
        // into the column just built, which starts at its top
        keys.syllables = (r.syllables, r.syllablesId, r.syllablesSaid)
        if wasQuick { Typing.shared.keepPhrases() }
        if r.addPhrase { addPhrase(folder: folder) }
        return true
    }
}
