import UIKit

/// What is laid over the bar and the keys: the idle bar's buttons and ⋯'s panel, the emoji panels with their tabs, the whole
/// list of candidates, a held candidate's menu, the clipboard; 快速输入 is the engine's, on the bar. The emoji panels and the list are boards of the scene's, with a place for
/// their view.
final class KeyboardPanels {
    /// What the keyboard does for them.
    struct Host {
        /// Text typed as it is.
        let type: (String) -> Void
        let reply: (Typing.Shown?) -> Void
        /// The candidates shown are still for where the cursor is; else they are dropped.
        let stays: () -> Bool
        let learning: () -> Bool
        let hide: () -> Void
        /// A setting changed: the field started anew with it.
        let restart: () -> Void
        let say: (_ text: String, _ undo: (() -> Void)?) -> Void
        let hush: () -> Void
        /// What is typed goes in before a panel of its own opens.
        let finish: () -> Void
        let quickInput: () -> Void
        let clipboard: () -> ClipboardPanel
    }

    private let bar: CandidateBar
    private let keys: SceneView
    private let turn: ProxyTurn
    private let host: Host
    private let emoji = EmojiPanel()
    private let expanded = ExpandedCandidates()
    // open or shut as the user left it, past this showing
    private static let fold = BarFold()
    private let toolbar = Toolbar(fold: KeyboardPanels.fold)
    private var menu: CandidateMenu?
    private weak var shade: UIView?
    private var more: MorePanel?
    private var clipboard: ClipboardPanel?
    // the board ⌄ was tapped on
    private var under = "Text"
    private var look: PanelLook { PanelLook(colors: keys.colors) }

    init(_ bar: CandidateBar, _ keys: SceneView, turn: ProxyTurn, host: Host) {
        (self.bar, self.keys, self.turn, self.host) = (bar, keys, turn, host)
        bar.changed = { [weak self] in self?.update() }
        bar.held = { [weak self] i, text in self?.hold(i, text, paged: true) }
        bar.expand = { [weak self] in self?.toggleExpanded() }
        bar.expandHeld = host.hide
        bar.dropPredictions = { turn.run { host.reply(Typing.shared.dropPredictions()) } }
        toolbar.tapped = { [weak self] key in self?.act(key) }
        emoji.picked = { text in turn.run { host.type(text) } }
        emoji.keeps = host.learning
        emoji.open = { board in keys.board = board }
        expanded.fetch = { Typing.shared.candidates(from: $0, count: $1) }
        expanded.held = { [weak self] i, text in self?.hold(i, text, paged: false) }
        expanded.moved = { keys.statesChanged() }
        expanded.picked = { i, text in
            turn.run { if host.stays() { host.reply(Typing.shared.pickAt(i, text, learning: host.learning())) } }
        }
        keys.panels = self
        update()
    }

    func remove() {
        closeMenu()
        closeMore()
    }

    /// The toolbar's `clipboard` or `quick_input`.
    func open(_ name: String) {
        close()
        host.finish()
        switch name {
        case "quick_input": host.quickInput()
        case "clipboard": showClipboard()
        default: break
        }
    }

    private func showClipboard() {
        #if DEBUG
        let t0 = Date()
        #endif
        if keys.board != "Text" { keys.board = "Text" }
        let p = host.clipboard()
        clipboard = p
        lay(p)
        bar.header = p.header
        update()
        #if DEBUG
        p.superview?.layoutIfNeeded()
        Shared.log.notice("clipboard opened in \(Int(Date().timeIntervalSince(t0) * 1000)) ms, \(Typing.shared.footprintLine(), privacy: .public)")
        #endif
    }

    /// The clips changed under an open panel.
    func reload() { clipboard?.reload() }

    /// The host app is left, in the [background] or only inactive.
    func hostLeaves(background: Bool) {
        if clipboard?.closes(background: background) == true { close(leaving: true) }
    }

    /// The clipboard closed; [leaving]: the keyboard may be suspended at any moment.
    func close(leaving: Bool = false) {
        guard let p = clipboard else { return }
        clipboard = nil
        bar.header = nil
        p.removeFromSuperview()
        p.closed(leaving: leaving)
        update()
    }

    func fieldStarted(password: Bool) {
        remove()
        Self.fold.fieldStarted(password: password)
        toolbar.setNeedsLayout()
        update()
    }

    /// Memory is short: the emoji let go of.
    func warned() {
        if emoji.board != nil { keys.board = "Text" }
    }

    func fingerDown() { emoji.fingerDown() }

    /// A key of a panel's board done here, not by the engine: the search's letters, the page keys; a mark goes in as the
    /// key shows it.
    func key(_ name: String) -> Bool {
        if emoji.key(name) { return true }
        switch name {
        case "action:page-up": expanded.page(down: false)
        case "action:page-down": expanded.page(down: true)
        case ",", ".":
            guard emoji.board != nil else { return false }
            let mark = keys.punctuation[name] ?? name
            turn.run { [host] in host.type(mark) }
        default: return false
        }
        return true
    }

    // MARK: the scene's

    /// The panel's board a key's send opens.
    func board(_ send: String) -> String? { EmojiPanel.board(send) }

    func boardChanged(_ board: String) {
        remove()
        emoji.show(board)
        if emoji.board != nil { host.hush() }
        if !board.hasPrefix(Self.expandedBoard) { expanded.close() }
        bar.expanded = expanded.open
        update()
        UIAccessibility.post(notification: .layoutChanged, argument: nil)
    }

    var states: [String: [String]] { expanded.states }

    /// The panel's view in the [frame] its [board] leaves it.
    func view(_ board: String, _ frame: CGRect, colors: [String: UInt32], landscape: Bool) -> UIView? {
        let look = PanelLook(colors: colors)
        if expanded.open { return expanded.place(frame, look, landscape: landscape) }
        return emoji.board == nil ? nil : emoji.place(frame, look)
    }

    // MARK: the bar

    // the candidates last shown: which list, and whether something was typed for it
    private var list: [UInt64] = []
    private var typed = false

    /// As Android's windows take its events: told anew, the list closes a held candidate's menu and is read again from its
    /// start by ⌄'s page, which goes with the last candidate and, what is typed done, gives way to the keys though 联想 follows.
    private func listTold() {
        let s = bar.shown
        let done = typed && s.preedit.isEmpty
        typed = !s.preedit.isEmpty
        let anew = s.list != list
        list = s.list
        if anew { closeMenu() }
        guard expanded.open else { return }
        if s.candidates.isEmpty || done { keys.board = under } else if anew { showExpanded() }
    }

    private func update() {
        toolbar.look = look
        listTold()
        if clipboard != nil {
            bar.cover(nil)
        } else if emoji.board != nil {
            bar.cover(emoji.tabs, alone: true)
        } else {
            let idle = bar.isEmpty && bar.notice == nil && (bar.status ?? "").isEmpty
            if !idle { closeMore() }
            bar.cover(idle ? toolbar : nil)
        }
    }

    private func act(_ key: String) {
        switch key {
        case "emoji":
            closeMore()
            keys.board = EmojiPanel.last
        case "hide": host.hide()
        case "clipboard", "quick_input":
            closeMore()
            turn.run { [weak self] in self?.open(key) }
        case Toolbar.more: if more == nil { showMore() } else { closeMore() }
        default: break
        }
    }

    // MARK: ⋯

    private func showMore() {
        var cells = toolbar.overflow.map { b in
            MorePanel.Cell(key: b.key, name: Toolbar.names[b.key] ?? "", icon: b.icon) { [weak self] in self?.act(b.key) }
        }
        // 快速输入 comes hidden, and a keyboard here has no key or swipe for it: ⋯ is its place till it is on the bar
        let quick = "quick_input"
        if !cells.contains(where: { $0.key == quick }), toolbar.placed(quick) != true {
            cells.insert(.init(key: quick, name: Toolbar.names[quick] ?? "", icon: "quick-input") { [weak self] in self?.act(quick) }, at: 0)
        }
        if Typing.shared.im == InputMethod.pinyin {
            for (name, value, id) in [("全键盘", "Full", "full"), ("九键", "NineKeys", "nine")] {
                cells.append(.init(key: "keyboard-\(id)", name: name, icon: id == "nine" ? "number-pad" : "choose-keyboard",
                                   on: Typing.shared.nine == (id == "nine")) { [weak self] in
                    Shared.settings?.set(value, forKey: Shared.pinyinKeyboardKey)
                    self?.host.restart()
                })
            }
        }
        if Typing.shared.english {
            let key = "EnglishSuggest"
            let on = EngineOptions.set([key], in: Shared.settings)[key] != "False"
            cells.append(.init(key: "word-hint", name: on ? "单词提示：开" : "单词提示：关", icon: on ? "word-hint" : "word-hint-off", on: on) { [weak self] in
                Shared.settings?.set(!on, forKey: key)
                self?.host.restart()
            })
        }
        let panel = MorePanel(cells, look: look) { [weak self] in self?.closeMore() }
        more = panel
        lay(panel)
    }

    private func closeMore() {
        more?.removeFromSuperview()
        more = nil
    }

    private func lay(_ v: UIView) {
        guard let root = keys.superview?.superview else { return }
        // a finger on a key under it is let go of
        keys.letGo()
        v.translatesAutoresizingMaskIntoConstraints = false
        root.addSubview(v)
        NSLayoutConstraint.activate([
            v.leadingAnchor.constraint(equalTo: keys.leadingAnchor),
            v.trailingAnchor.constraint(equalTo: keys.trailingAnchor),
            v.topAnchor.constraint(equalTo: keys.topAnchor),
            v.bottomAnchor.constraint(equalTo: keys.bottomAnchor),
        ])
        UIAccessibility.post(notification: .layoutChanged, argument: v)
    }

    // MARK: the candidates

    private static let expandedBoard = "Expanded"

    private func toggleExpanded() {
        if expanded.open {
            keys.board = under
            return
        }
        under = keys.board
        // ExpandedCandidateLayout: ⌫ first where the keyboard's is in its first row
        let top = keys.lettersAreCodes || under == "Number"
        showExpanded()
        keys.board = top ? Self.expandedBoard + "Top" : Self.expandedBoard
    }

    private func showExpanded() {
        // a later page's list starts at the first candidate, which the bar no longer shows
        expanded.show(from: bar.shown.hasPreviousPage ? 0 : bar.shown.candidates.count)
    }

    private func hold(_ index: Int, _ text: String, paged: Bool) {
        turn.run { [weak self] in
            guard let self else { return }
            // another's: the engine keeps the last one's alone
            self.closeMenu()
            guard self.host.stays() else { return }
            let lines = Typing.shared.menu(index, text, paged: paged, learning: self.host.learning())
            guard !lines.isEmpty else { return }
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
            let m = CandidateMenu(text, lines, look: self.look, act: { [weak self] id in
                self?.turn.run { self?.menuAct(id) }
            }, closed: { [weak self] in self?.closeMenu() })
            self.menu = m
            self.lay(m)
            self.shadeBar()
        }
    }

    private func menuAct(_ id: Int32) {
        // the candidates were for where the cursor was
        guard host.stays(), let (shown, done) = Typing.shared.menuAct(id) else {
            closeMenu()
            host.say("候选已经变了，没做", nil)
            return
        }
        host.reply(shown)
        told(done)
    }

    private func told(_ done: HeldDone) {
        if let copy = done.copy { UIPasteboard.general.string = copy }
        guard !done.said.isEmpty else { return }
        let engine = Typing.shared.opens
        host.say(done.said, done.undo == 0 ? nil : { [weak self] in
            // another engine's undos are numbered from the same one again
            guard engine == Typing.shared.opens, let (shown, undone) = Typing.shared.undoAct(done.undo) else {
                self?.host.say("已经撤销不了了", nil)
                return
            }
            self?.host.reply(shown)
            self?.told(undone)
        })
    }

    // a touch that closes the menu only closes it: no candidate picked by the way
    private func shadeBar() {
        guard let root = menu?.superview else { return }
        let s = UIControl()
        s.addAction(UIAction { [weak self] _ in self?.closeMenu() }, for: .touchDown)
        s.translatesAutoresizingMaskIntoConstraints = false
        root.addSubview(s)
        NSLayoutConstraint.activate([
            s.leadingAnchor.constraint(equalTo: bar.leadingAnchor), s.trailingAnchor.constraint(equalTo: bar.trailingAnchor),
            s.topAnchor.constraint(equalTo: bar.topAnchor), s.bottomAnchor.constraint(equalTo: bar.bottomAnchor),
        ])
        shade = s
    }

    private func closeMenu() {
        menu?.removeFromSuperview()
        shade?.removeFromSuperview()
        menu = nil
    }
}
