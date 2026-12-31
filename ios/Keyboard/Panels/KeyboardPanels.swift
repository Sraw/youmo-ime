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
        /// 1's mark on the bar picked; false where the bar's are the engine's.
        let mark: (Int) -> Bool
        let endMarks: () -> Bool
        /// The candidates shown are still for where the cursor is; else they are dropped.
        let stays: () -> Bool
        /// The candidate of this text picked: the engine asked for it where the field may be written to, maybe after a look.
        let take: (String, @escaping () -> Typing.Shown?) -> Void
        let learning: () -> Bool
        /// A held candidate's menu has its acts (固定首位, 屏蔽): also where they hold for now alone.
        let acts: () -> Bool
        let hide: () -> Void
        /// A setting changed: the field started anew with it.
        let restart: () -> Void
        /// 用我的输入习惯 flipped, and another keyboard picked: what is typed stays.
        let habits: () -> Void
        let picked: () -> Void
        /// 单词提示 flipped, the field going on.
        let hinted: () -> Void
        /// What is typed goes in, not learned, before 清掉最近.
        let clears: () -> Void
        /// A setting changed with nothing typed: read again, the field and its board left as they are.
        let reread: () -> Void
        let say: (_ text: String, _ undo: (() -> Void)?) -> Void
        /// A long sentence said once, some seconds more.
        let sayOnce: (String) -> Void
        let hush: () -> Void
        /// What is typed goes in before a panel of its own opens.
        let finish: () -> Void
        let quickInput: () -> Void
        let clipboard: () -> ClipboardPanel
        let pasting: () -> ClipboardPanel.Host
        let field: () -> UITextInputTraits?
    }

    private let bar: CandidateBar
    private let keys: SceneView
    private let turn: ProxyTurn
    private let host: Host
    private let emoji = EmojiPanel()
    private let expanded = ExpandedCandidates()
    // open or shut as the user left it, past this showing
    private static var fold = BarFold()
    // the keyboard the bar is of: what one put away asked the pasteboard may be answered only now
    private static weak var showing: KeyboardPanels?

    #if DEBUG
    static func resetForTests() {
        fold = BarFold()
        SceneView.numberPad = StickyPad()
    }
    #endif
    private let toolbar = Toolbar(fold: KeyboardPanels.fold)
    private let offers = BarOffers()
    private let copied = ClipOffer(SystemPasteboard())
    private var copyTake: ClipTake?
    private var copyTimer: KeyTimer?
    private var copyWatch: NSObjectProtocol?
    private var wasIdle = false
    private lazy var copyButton = ClipOffer.button { [weak self] in self?.pasteCopied() }
    private var menu: CandidateMenu?
    private weak var shade: UIView?
    private var more: MorePanel? {
        didSet { covering() }
    }
    // the candidates ⋯'s command opened it over: others shown, it gives way to them
    private var moreOver: [UInt64]?
    private var keyboardPicker: KeyboardPicker?
    private var editing: TextEditPanel?
    private var clearing: ClearRecentPanel?
    private var fieldInfo: FieldInfoPanel?
    private var barMenuPanel: ToolbarMenuPanel?
    private var clipboard: ClipboardPanel?
    private var quickList: QuickListPanel?
    // the board ⌄ was tapped on
    private var under = "Text"
    var look: PanelLook { PanelLook(colors: keys.colors, theme: bar.theme) }

    init(_ bar: CandidateBar, _ keys: SceneView, turn: ProxyTurn, host: Host) {
        (self.bar, self.keys, self.turn, self.host) = (bar, keys, turn, host)
        bar.changed = { [weak self] in self?.update() }
        bar.held = { [weak self] i, text in self?.hold(i, text, paged: true) }
        bar.live = (keys.live, { Typing.shared.candidateNow($0, all: false) })
        expanded.live = (keys.live, { Typing.shared.candidateNow($0, all: true) })
        bar.expand = { [weak self] in self?.toggleExpanded() }
        bar.expandHeld = host.hide
        bar.inEnglish = { Typing.shared.english }
        bar.dropPredictions = { turn.run { if !host.endMarks() { host.reply(Typing.shared.dropPredictions()) } } }
        bar.codeTapped = { at in turn.run { host.reply(Typing.shared.moveCursor(at)) } }
        bar.syllableTapped = { at in turn.run { host.reply(Typing.shared.tapCode(at)) } }
        bar.codeStepped = { [weak keys] in keys?.touches.feedback.buzz(longPress: false) }
        bar.auxCode = { [weak self] in self?.filter("aux") }
        bar.tonesDrawn = { [weak self, weak keys] in
            guard let self, let keys else { return false }
            return keys.touches.settings.strokeLift != nil && tonesShown && Typing.shared.filters
        }
        bar.iconsChanged = { [weak self] in self?.toolbar.setNeedsLayout() }
        toolbar.celled = { [weak bar] in bar?.endSlot = $0 }
        bar.endSlotIn = { [weak toolbar] in toolbar?.cell(in: $0) ?? Toolbar.button }
        toolbar.tapped = { [weak self] key in self?.act(key) }
        toolbar.pressed = { [weak self] key in self?.pressed(key) }
        toolbar.oneHanded = { [weak self] in self?.keys.hands.dock != "full" }
        toolbar.digits = { [weak self] in self?.numberRow() }
        toolbar.held = { [weak self] on in self?.keys.gesture(.held(on)) }
        toolbar.backed = { [weak self] in
            guard let self else { return }
            if self.offers.isEmpty {
                self.copied.done()
                self.dropCopied()
            } else {
                self.offers.drop()
                // not seen yet, its time anew
                if self.copied.kind != nil { self.showCopied(ago: 0) }
            }
            self.update()
        }
        copyWatch = NotificationCenter.default.addObserver(forName: UIPasteboard.changedNotification, object: nil, queue: .main) { [weak self] _ in
            // one put away is told too
            if let self, self.keys.window != nil { self.lookAtCopied() }
        }
        offers.picked = { text, replacing in
            turn.run {
                if replacing.isEmpty { host.type(text) } else {
                    keys.boardSent(BoardSent(key: "", plain: "", text: text, replacing: replacing, started: false), nil)
                }
            }
        }
        emoji.picked = { text in turn.run { host.type(text) } }
        emoji.keeps = host.learning
        emoji.buzzes = { [weak keys] in keys?.touches.feedback.buzz(longPress: true) }
        keys.keepsRecent = host.learning
        emoji.open = { board in keys.board = board }
        expanded.fetch = { from, count in
            let marks = KeyboardViewController.barMarks.words
            guard marks.isEmpty else { return marks.dropFirst(from).prefix(count).map { CandidateRead(text: $0, readings: [], hint: "", live: nil) } }
            return Typing.shared.candidates(from: from, count: count)
        }
        expanded.held = { [weak self] i, text in self?.hold(i, text, paged: false) }
        expanded.moved = { keys.statesChanged() }
        expanded.picked = { i, text in
            turn.run { if !host.mark(i) { host.take(text) { Typing.shared.pickAt(i, text, learning: host.learning()) } } }
        }
        keys.panels = self
        update()
    }

    deinit {
        copyTimer?.invalidate()
        copyWatch.map(NotificationCenter.default.removeObserver)
    }

    /// The controller goes, maybe told nothing before (its host app ended): every panel out of the root view.
    /// [leaving]: the host app going; another field or board keeps the keyboard, and what was pasted is moved first.
    func remove(leaving: Bool = true) {
        close(leaving: leaving)
        copyTake?.drop()
        copyTake = nil
        closeQuickList()
        closeBarMenu()
        closeMenu()
        closeMore()
        closeKeyboardPicker()
        closeEditing()
        closeClearing()
        closeFieldInfo()
    }

    /// The toolbar's `clipboard` or `quick_input`.
    func open(_ name: String) {
        close()
        host.finish()
        switch name {
        case "quick_input": host.quickInput()
        case "clipboard": showClipboard()
        case "clipboard_favorites":
            showClipboard()
            clipboard?.showFavorites()
        default: break
        }
    }

    /// The 颜文字 command: as 表情, on its own page.
    func openKaomoji() {
        closeMore()
        keys.board = "Emoticon"
    }

    private func showClipboard() {
        #if DEBUG
        let t0 = Date()
        #endif
        if keys.board != keys.beneath { keys.board = keys.beneath }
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

    /// 快速输入's list, by what the engine replied: opened as it is entered with nothing typed, the list chosen; gone as
    /// it ends or letters come.
    func quickReplied(_ r: Typing.Shown, wasQuick: Bool) {
        let typedEmpty = r.preedit.isEmpty
        if let p = quickList {
            if quickListCloses(quick: r.quick, typedEmpty: typedEmpty) { closeQuickList() } else {
                p.show(expanded.fetch, engine: Typing.shared.quickFolders)
            }
        } else if clipboard == nil, r.quick, !wasQuick,
                  // only on the way in: the setting read and Rust asked once, not on every key
                  quickListOpens(list: Shared.settings?.bool(forKey: Self.quickListKey) == true, entered: true, typedEmpty: typedEmpty) {
            let p = QuickListPanel(colors: keys.colors)
            p.picked = expanded.picked
            p.held = { [weak self] i, text in self?.hold(i, text, paged: false) }
            p.back = { [weak self] in self?.closeQuickList() }
            quickList = p
            lay(p)
            bar.header = p.header
            p.live = expanded.live
            p.show(expanded.fetch, engine: Typing.shared.quickFolders)
            update()
        }
    }

    /// The folder 快速输入's open list shows: its ＋添加 adds there, as Android's.
    var quickFolder: String { quickList?.folder ?? "" }

    /// ＋添加 with nothing selected: what was last copied, read as 粘贴 reads it.
    func addCopied(folder: String) {
        copyTake?.drop()
        let from = host.pasting()
        let take = ClipboardPanel.take(from, empty: PhraseActs.nothing, quiet: true, type: {
            // passing: on the pasteboard for a moment, never kept
            PhraseActs.save($0.cleaned, sensitive: $0.sensitive || $0.passing, folder: folder, shows: true, from)
        }, done: {}, kept: {})
        copyTake = take
        take.tapped()
    }

    static let quickListKey = "quick_phrase_list"

    func closeQuickList() {
        guard let p = quickList else { return }
        quickList = nil
        bar.header = nil
        p.removeFromSuperview()
        keys.live.none("quick")
        update()
    }

    /// The clips changed under an open panel.
    func reload() { clipboard?.reload() }

    /// The host app is left, in the [background] or only inactive.
    func hostLeaves(background: Bool) {
        if clipboard?.closes(background: background) == true { close(leaving: true) }
        if background { copyTake?.drop() }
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

    /// 网址/邮箱后缀's row in the folded toolbar.
    var addresses: AddressRow { toolbar.addresses }

    /// [edits] written to the field of [proxy].
    func wrote(_ edits: [FieldEdit], in proxy: UITextDocumentProxy, password: Bool) {
        offers.before = { [weak proxy] in proxy?.documentContextBeforeInput }
        offers.wrote(edits, before: proxy.documentContextBeforeInput, after: proxy.documentContextAfterInput, password: password)
        update()
    }

    var offersSum: Bool { !offers.isEmpty }

    /// The field of [proxy] told of a change.
    func fieldMoved(in proxy: UITextDocumentProxy) {
        offers.moved(before: proxy.documentContextBeforeInput)
        if barIdle { askAfterCopied() }
        update()
    }

    func fieldStarted(password: Bool) {
        Self.showing = self
        offers.drop()
        remove(leaving: false)
        Self.fold.layoutSwitched(number: keys.board == "Number")
        Self.fold.fieldStarted(password: password)
        toolbar.setNeedsLayout()
        copied.forget()
        dropCopied()
        lookAtCopied()
        update()
    }

    /// The field turned a password's under the keys.
    func passwordSeen() {
        Self.fold.fieldStarted(password: true)
        toolbar.setNeedsLayout()
        lookAtCopied()
    }

    // 数字行: the scene's own keys on the bar, its digits typed as the number board's
    private func numberRow() -> SceneView {
        let row = SceneView()
        row.touches.feedback = keys.touches.feedback
        row.touches.settings = keys.touches.settings
        row.touches.password = true
        row.compact = keys.compact
        row.keyStyleJson = keys.keyStyleJson
        row.board = SceneView.numberRow
        row.touching = keys.touching
        row.tapped = keys.tapped
        row.typed = keys.typed
        row.gesture = keys.gesture
        row.langHeld = keys.langHeld
        row.acts = { [weak keys] k, send, _ in
            guard let keys else { return }
            let digits = (0...9).map { "sym:\($0)" }
            guard let digit = digits.firstIndex(of: send) else { return keys.act(k, send, nil) }
            keys.otherKey()
            keys.digit(String(digit))
        }
        row.touches.putAway = (bar.lineHeight, { [weak self] in
            Self.fold.askNumberRow(asked: false)
            self?.toolbar.setNeedsLayout()
        })
        return row
    }

    // MARK: what was just copied

    /// As the field starts and as something is copied under the keyboard.
    func lookAtCopied() {
        let settings = ClipSettings()
        copied.look(allowed: !Shared.readOnly && settings.offers && !keys.touches.password && host.learning(), masks: settings.masks) { [weak self] ago in
            guard let self, Self.showing === self else { return }
            if let ago { self.showCopied(ago: ago) } else { self.dropCopied() }
            self.update()
        }
    }

    private func askAfterCopied() {
        copied.ask { [weak self] in self?.lookAtCopied() }
    }

    private func showCopied(ago: Int64) {
        copyTimer?.invalidate()
        guard Self.fold.copied(now: KeyClock.now(), ago: ago), let at = Self.fold.clipWakeAt() else {
            copied.forget()
            return
        }
        copyTimer = KeyClock.after(Double(at - KeyClock.now()) / 1000) { [weak self] in
            guard let self, Self.showing === self else { return }
            self.copied.forget()
            self.dropCopied()
            self.update()
        }
    }

    private func dropCopied() {
        copyTimer?.invalidate()
        copyTimer = nil
        Self.fold.dropClip()
    }

    /// Read only now, the system maybe asking first. As Android's: typed as 最近 keeps it, its link without the trackers.
    private func pasteCopied() {
        guard let count = copied.count else { return }
        copied.done()
        dropCopied()
        let host = host.pasting()
        let take = ClipboardPanel.take(host, type: { host.type($0.cleaned, $0.sensitive) }, done: {}, kept: {})
        copyTake = take
        turn.run { take.tapped(only: count) }
        update()
    }

    /// The newest clip deleted.
    func copiedGone() {
        copied.done()
        dropCopied()
    }

    /// Another input method, or its keyboard: the bar's buttons it has.
    func methodShown() { toolbar.setNeedsLayout() }

    /// Memory is short: the emoji let go of.
    func warned() {
        if emoji.board != nil { keys.board = keys.beneath }
        toolbar.row?.memoryShort()
    }

    func fingerDown() { emoji.fingerDown() }

    /// A key of a panel's board done here, not by the engine: the search's letters, the page keys; a mark goes in as the
    /// key shows it.
    func key(_ name: String) -> Bool {
        if emoji.key(name) { return true }
        switch name {
        case "action:page-up": expanded.page(down: false)
        case "action:page-down": expanded.page(down: true)
        case "action:filter-singles": _ = flipSingles()
        case "action:filter-kind": flipFilterKind()
        case "action:filter-clear": filter("clear")
        // the bar's own while the page is open; the stroke keyboard's strokes are typed
        case _ where expanded.open && name.hasPrefix(Self.tone): filter("tone:" + name.dropFirst(Self.tone.count))
        case _ where expanded.open && name.hasPrefix(Self.stroke): filter("stroke:" + name.dropFirst(Self.stroke.count))
        case ",", ".":
            guard emoji.board != nil else { return false }
            let mark = keys.punctuation[name] ?? name
            turn.run { [host] in host.type(mark) }
        default: return false
        }
        return true
    }

    /// A key's or the pet's command in a search: what takes away or puts back does it to the query, not the field.
    func command(_ name: String) -> Bool { emoji.command(name) || clipboard?.command(name) == true }

    // MARK: the scene's

    /// The panel's board a key's send opens.
    func board(_ send: String) -> String? { EmojiPanel.board(send) }

    func boardChanged(_ board: String) {
        remove(leaving: false)
        Self.fold.layoutSwitched(number: board == "Number")
        toolbar.setNeedsLayout()
        emoji.show(board)
        if emoji.board != nil { host.hush() }
        if !board.hasPrefix(Self.expandedBoard) { expanded.close() }
        bar.expanded = expanded.open
        update()
        UIAccessibility.post(notification: .layoutChanged, argument: nil)
    }

    var states: [String: [String]] { expanded.states }

    /// 筛选方式 the other way: the page's bar, a line drawn on the keys and the bar's 调 all follow.
    func flipFilterKind() {
        UserDefaults.standard.set(tonesShown ? Self.strokeKind : Self.toneKind, forKey: Self.filterKind)
        keys.statesChanged()
        bar.showTonesSaid()
    }

    // MARK: the expanded page's bar

    private static let tone = "action:tone-", stroke = "action:stroke-"
    // in the extension's own defaults: a local setting on every platform, never backed up (youmo-settings' LOCAL)
    private static let filterKind = "expanded_filter_kind", toneKind = "Tone", strokeKind = "Stroke"

    private var bars: Int32 { filterBar(im: Typing.shared.engineIm) }
    var tonesShown: Bool { UserDefaults.standard.string(forKey: Self.filterKind) == Self.toneKind }

    /// The bar's flags for the scene: which keys it shows and how; none while nothing is typed (联想).
    var input: [String: Any] {
        guard expanded.open else { return [:] }
        let s = bar.shown
        let kinds = bars == 2
        return [
            "composing": !s.preedit.isEmpty && !s.predicting, "filterKinds": kinds, "filterStrokes": true,
            "filterTones": !kinds || tonesShown, "filterSingles": s.singlesOnly,
        ]
    }

    /// 展开候选's 全/单, drawn as the engine answers: a tap it does not take changes nothing.
    /// Whether lone characters only are listed now, nil if nothing changed.
    func flipSingles() -> Bool? {
        let was = bar.shown.singlesOnly
        filter("singles:\(was ? "off" : "on")")
        return bar.shown.singlesOnly == was ? nil : !was
    }

    private func filter(_ act: String) {
        keys.statesChanged()
        turn.run { [host] in host.reply(Typing.shared.key("filter:" + act, touch: nil, learning: host.learning())) }
    }

    /// The panel's view in the [frame] its [board] leaves it.
    func view(_ board: String, _ frame: CGRect, colors: [String: UInt32], landscape: Bool) -> UIView? {
        let look = PanelLook(colors: colors, theme: bar.theme)
        expanded.looks(like: bar)
        if expanded.open { return expanded.place(frame, look, landscape: landscape) }
        return emoji.board == nil ? nil : emoji.place(frame, look)
    }

    // MARK: the bar

    // the candidates last shown: which list, and whether something was typed for it
    private var list: [UInt64] = []
    private var typed = false
    // what the expanded page's bar was drawn for: typing, lone characters only
    private var barShown: [Bool] = []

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
        let shownBar = [!s.preedit.isEmpty && !s.predicting, s.singlesOnly]
        if shownBar != barShown {
            barShown = shownBar
            keys.statesChanged()
        }
        expanded.nothingLeft(s.candidates.isEmpty && !s.preedit.isEmpty && bars != 0)
        // filtered all away, pinyin typed still: the page stays, its bar or ⌫ takes the filter back
        if done || s.candidates.isEmpty && (s.preedit.isEmpty || bars == 0) { keys.board = under } else if anew { showExpanded() }
    }

    /// Something may be over the keys that was not, or no more.
    var covering: () -> Void = {}
    /// A panel is in the keys' place: a board of its own, or over them.
    var coversKeys: Bool {
        clipboard != nil || editing != nil || quickList != nil || more != nil || !["Text", "Number", "EmojiSearch"].contains(keys.board)
    }

    /// What is laid over the keys: a page that takes the whole width, the clipboard.
    var over: (page: Bool, clipboard: Bool) { (more != nil || editing != nil || quickList != nil, clipboard != nil) }

    // a notice is said over the toolbar, in the code row
    private var barIdle: Bool { bar.isEmpty && (bar.status ?? "").isEmpty }

    private func update() {
        toolbar.look = look
        offers.look = look
        // not the panel's accessibilityViewIsModal: its 返回 and tabs are in the bar
        keys.accessibilityElementsHidden = clipboard != nil || editing != nil || quickList != nil
        keys.covered = keys.accessibilityElementsHidden
        listTold()
        covering()
        if clipboard != nil || editing != nil || quickList != nil {
            bar.cover(nil)
        } else if emoji.board != nil {
            bar.cover(emoji.tabs, alone: true)
        } else {
            let idle = barIdle
            // what was typed is done with: something may have been copied since
            if idle, !wasIdle { askAfterCopied() }
            wasIdle = idle
            if !idle, moreOver == nil || moreOver != bar.shown.list { closeMore() }
            if let kind = copied.kind { ClipOffer.dress(copyButton, kind, look) }
            toolbar.over = !offers.isEmpty ? offers : copied.kind == nil ? nil : copyButton
            bar.cover(idle ? toolbar : nil)
        }
    }

    /// A bar button's [key], or a swipe's command of the same.
    func act(_ key: String) {
        switch key {
        case "emoji":
            closeMore()
            keys.board = EmojiPanel.last
        case "hide": host.hide()
        case "one_handed": keys.hands.toggle()
        case "keyboard": chooseKeyboard()
        case "trad_simp", "full_width", "punctuation":
            turn.run { [weak self] in
                guard let self else { return }
                self.keepingMore {
                    let flipped = Typing.shared.flip(key)
                    self.host.reply(flipped)
                    if flipped != nil { ReadOnlySettings.alsoChanged() }
                }
            }
        case "clipboard", "clipboard_favorites", "quick_input":
            closeMore()
            turn.run { [weak self] in self?.open(key) }
        case Toolbar.more: if more == nil { showMore() } else { closeMore() }
        case "number_row":
            closeMore()
            Self.fold.askNumberRow(asked: true)
            toolbar.setNeedsLayout()
        case "word_hint": flipWordHint()
        case "key_sound", "vibration": flipFeedback(key)
        case "habits": flipHabits()
        case "clear_recent": askClear()
        case "cursor_move": showEditing()
        case "cursor_left", "cursor_right":
            closeMore()
            keys.gesture(.cursor(key == "cursor_left" ? -1 : 1))
        // as the 🌐 key: the user's next input method
        case "globe": keys.gesture(.command("switch_input_method"))
        default: break
        }
    }

    // MARK: the toolbar's long press, the 工具栏 command

    /// The menu key's tap, there or taken off.
    func toggleToolbar() {
        // the toolbar has ⋯ alone: its panel, over what is typed too
        if toolbar.moreOnly {
            if more == nil { togglePanel() }
            return
        }
        closeMore()
        toolbar.menuTapped()
    }

    /// ⋯'s tap whatever the bar shows, what is typed left as it is.
    func togglePanel() {
        guard more == nil else { return closeMore() }
        remove(leaving: false)
        if expanded.open { keys.board = under } else if emoji.board != nil { keys.board = keys.beneath }
        moreOver = barIdle ? nil : bar.shown.list
        showMore()
    }

    private func pressed(_ key: String) {
        guard barPressMenu(stored: Self.storedBar, key: key) else {
            if key == "globe" { keys.gesture(.command("choose_input_method")) }
            return
        }
        keys.touches.feedback.buzz(longPress: true)
        closeMore()
        showBarMenu(key)
    }

    private static var storedBar: String { Shared.settings?.string(forKey: ToolbarWorks.key) ?? "" }

    /// Where [key]'s button goes; held in ⋯'s panel, the panel stays open under the menu.
    private func showBarMenu(_ key: String) {
        closeBarMenu()
        let room = toolbar.room
        guard let menu = barMenu(stored: Self.storedBar, works: room.works, key: key, row: room.row, preferred: Int32(Toolbar.button),
                                 menu: room.menu, reserved: 0, digits: Self.fold.offersNumberRow()) else { return }
        let p = ToolbarMenuPanel(name: ToolbarWorks.name(key), places: menu.places.filter { $0.place != menu.here }, look: look, chosen: { [weak self] place in
            self?.closeBarMenu()
            // read again: the last move may have been undone under the menu
            self?.choose(key, place, Self.storedBar)
        }, settings: { [weak self] in
            self?.closeBarMenu()
            // a keyboard may not open its app: the page is told
            self?.host.say("在幽默输入法 App 的「工具栏按钮」里设置", nil)
        }, closed: { [weak self] in self?.closeBarMenu() })
        barMenuPanel = p
        lay(p)
    }

    // saved at once and said with its undo
    private func choose(_ key: String, _ place: String, _ before: String) {
        // an open ⋯ is shown anew: its cells as the bar now is
        let open = more != nil
        defer { if open { showMore() } }
        let room = toolbar.room
        guard let moved = barMoved(stored: before, works: room.works, key: key, place: place, at: nil, row: room.row,
                                   preferred: Int32(Toolbar.button), menu: room.menu, reserved: 0, digits: Self.fold.offersNumberRow())
        else { return host.say("两边满了，先拿一个下来", nil) }
        let after = moved.stored
        Shared.settings?.set(after, forKey: ToolbarWorks.key)
        toolbar.setNeedsLayout()
        toolbar.layoutIfNeeded()
        host.say(ToolbarWorks.said(key, place, moved.displaced)) { [weak self] in
            // the bar changed since (the app's page) is left as it is
            guard Shared.settings?.string(forKey: ToolbarWorks.key) == after else { return }
            Shared.settings?.set(before, forKey: ToolbarWorks.key)
            guard let self else { return }
            self.toolbar.setNeedsLayout()
            self.toolbar.layoutIfNeeded()
            if self.more != nil { self.showMore() }
        }
    }

    private func closeBarMenu() {
        barMenuPanel?.removeFromSuperview()
        barMenuPanel = nil
    }

    // MARK: 单词提示, 用我的输入习惯, 清掉最近 (Android's PanelActions)

    private var wordHintOn: Bool { EngineOptions.set([Self.wordHintKey], in: Shared.settings)[Self.wordHintKey] != "False" }
    private static let wordHintKey = "EnglishSuggest"

    private func flipWordHint() {
        let on = !wordHintOn
        Shared.settings?.set(on, forKey: Self.wordHintKey)
        turn.run { [weak self] in
            self?.keepingMore {
                self?.host.hinted()
                self?.host.say(on ? "单词提示：开" : "单词提示：关（逐个字母上屏）", nil)
            }
        }
    }

    /// The 候选词注音 command's: off, the style kept, or back on in it.
    func flipCandidateReading() {
        let key = "CandidateReading", lastKey = "candidate_reading_last"
        let now = EngineOptions.set([key], in: Shared.settings)[key] ?? "Off"
        let to = readingFlipped(now: now, last: Shared.settings?.string(forKey: lastKey) ?? "")
        if to == "Off" { Shared.settings?.set(now, forKey: lastKey) }
        Shared.settings?.set(to, forKey: key)
        // a swipe's, on any board: the keys stay
        host.reread()
        turn.run { [host] in host.say("候选词注音：" + (["Pinyin": "拼音", "Zhuyin": "注音符号"][to] ?? "关"), nil) }
    }

    /// 按键音 or 振动 as the keys have it (the settings page's switch, Android's names), lit on the bar.
    static func feedbackLit(_ key: String) -> Bool {
        feedbackOn(mode: feedbackMode(key), system: system(key))
    }

    private static func feedbackKey(_ key: String) -> String { key == "key_sound" ? "sound_on_keypress" : "haptic_on_keypress" }

    private static func feedbackMode(_ key: String) -> String { Shared.settings?.string(forKey: feedbackKey(key)) ?? "FollowingSystem" }

    // KeyFeedback's 跟随系统: the click by the system's own switch, which cannot be read; no buzz at all
    private static func system(_ key: String) -> Bool? { key == "key_sound" ? nil : false }

    private func flipFeedback(_ key: String) {
        guard !Shared.readOnly else { return host.say(FullAccess.feedback, nil) }
        let stored = Self.feedbackMode(key)
        Shared.settings?.set(feedbackFlipped(mode: stored, system: Self.system(key)), forKey: Self.feedbackKey(key))
        // the keys read their feedback as a field starts
        keys.touches.settings = KeySettings(Shared.settings)
        let on = Self.feedbackLit(key)
        host.say(Toolbar.feedbackSaid(key, on: on), nil)
        toolbar.setNeedsLayout()
        if more != nil { showMore() }
    }

    // nothing on the bar shows which: said
    private func flipHabits() {
        let on = !Shared.useHabits
        Shared.settings?.set(on, forKey: Shared.useHabitsKey)
        turn.run { [weak self] in
            self?.keepingMore {
                self?.host.habits()
                self?.host.say(on ? "已恢复用我的输入习惯" : "已不用我的输入习惯，在 ⋯ 里恢复", nil)
            }
        }
    }

    private func askClear() {
        closeMore()
        // nothing to ask what cannot be done
        guard !Shared.readOnly else { return host.sayOnce(FullAccess.clearing) }
        closeClearing()
        let p = ClearRecentPanel(look: look, cleared: { [weak self] span in
            self?.closeClearing()
            self?.turn.run { self?.clearRecent(span) }
        }, closed: { [weak self] in self?.closeClearing() })
        clearing = p
        lay(p)
    }

    private func showFieldInfo() {
        closeMore()
        closeFieldInfo()
        guard let field = host.field() else { return }
        let p = FieldInfoPanel(field, look: look) { [weak self] in self?.closeFieldInfo() }
        fieldInfo = p
        lay(p)
    }

    private func closeFieldInfo() {
        fieldInfo?.removeFromSuperview()
        fieldInfo = nil
    }

    private func closeClearing() {
        clearing?.removeFromSuperview()
        clearing = nil
    }

    private func clearRecent(_ span: String) {
        guard !Shared.readOnly else { return host.sayOnce(FullAccess.clearing) }
        guard let engine = Typing.shared.engineNow(opened: host.restart) else {
            host.say(Typing.shared.problem ?? "现在还做不了：先解锁手机", nil)
            return
        }
        host.clears()
        do {
            guard let cleared = try engine.clearRecent(span: span) else {
                // a keyboard on memory alone has no record: the app has the store
                host.say(Typing.shared.keeps ? "现在还做不了：先解锁手机" : "现在还做不了：App 正在用词库", nil)
                return
            }
            let from = max(0, Int64(cleared.fromMinute) * 60_000)
            RecentStore.clear(from: from)
            RecentSymbols.clear(from: from, in: Shared.settings)
            host.say(cleared.said, nil)
        } catch {
            host.say("没清掉，再试一次", nil)
            return
        }
        // a restore's undo would bring back what was cleared; the lock may be the app's a while
        guard let dir = Shared.container else { return }
        let say = host.sayOnce
        OffMain.run(.utility) {
            do {
                let backups = try Backups(roots: .inGroup(dir), launch: nil)
                // the backups' lock is in the App Group: suspended holding it, the keyboard is killed
                try ClipStore.change { try backups.dropUndo() }
                guard !backups.keptAside().isEmpty else { return }
                DispatchQueue.main.async { say("上次恢复留下的旧文件里可能还有清掉的内容，可以在「备份与恢复」里删除") }
            } catch {
                Shared.log.error("a restore's undo not dropped: \(String(describing: error), privacy: .private)")
                DispatchQueue.main.async { say("「备份与恢复」里的「撤销上次恢复」可能带回清掉的内容，先别用它") }
            }
        }
    }

    // MARK: 文本编辑

    private func showEditing() {
        closeMore()
        closeEditing()
        let p = TextEditPanel(look: look, clipboard: { [weak self] in
            self?.closeEditing()
            self?.act("clipboard")
        }, closed: { [weak self] in self?.closeEditing() })
        p.gesture = { [weak self] g in self?.keys.gesture(g) }
        p.tapped = { [weak self] name in self?.keys.tapped(name, nil) }
        p.busy = { [weak self] in self?.turn.changing ?? false }
        editing = p
        lay(p)
        bar.header = p.header
        update()
    }

    private func closeEditing() {
        guard let p = editing else { return }
        editing = nil
        if bar.header === p.header { bar.header = nil }
        p.removeFromSuperview()
        update()
    }

    // MARK: ⋯

    // 开发者's, no button of the bar's
    private static let inspector = "field_info"

    private func showMore() {
        var cells = toolbar.panel.map(cell)
        if Shared.settings?.bool(forKey: Journal.inspectorKey) == true {
            cells.append(.init(key: Self.inspector, name: "编辑器信息检查器", icon: "") { [weak self] in self?.showFieldInfo() })
        }
        let panel = MorePanel(cells, look: look, saved: Typing.shared.learningSaved,
                              held: { [weak self] in
                                  guard let self, $0 != Self.inspector else { return }
                                  self.keys.touches.feedback.buzz(longPress: true)
                                  self.showBarMenu($0)
                              },
                              closed: { [weak self] in self?.closeMore() })
        let over = moreOver
        closeMore()
        moreOver = over
        more = panel
        lay(panel)
    }

    // ⋯'s panel stays over its own cell's work, as Android's status area, over the candidates that gave too
    private func keepingMore(_ work: () -> Void) {
        let open = more != nil, over = moreOver != nil
        work()
        toolbar.setNeedsLayout()
        guard open else { return }
        moreOver = over ? bar.shown.list : nil
        showMore()
    }

    /// A button in ⋯'s panel, in its state.
    private func cell(_ b: BarButton) -> MorePanel.Cell {
        var c = MorePanel.Cell(key: b.key, name: ToolbarWorks.name(b.key), icon: b.icon) { [weak self] in self?.act(b.key) }
        switch b.key {
        case "one_handed":
            c.on = keys.hands.dock != "full"
            c.toggles = true
            c.act = { [weak self] in
                self?.closeMore()
                self?.act("one_handed")
            }
        case "habits":
            c.name = Shared.useHabits ? "不用我的输入习惯" : "恢复我的输入习惯"
            c.on = !Shared.useHabits
        case "word_hint":
            c.on = wordHintOn
            c.name = c.on ? "单词提示：开" : "单词提示：关"
            c.icon = barIcon(key: b.key, on: c.on)
        case "key_sound", "vibration":
            c.on = Self.feedbackLit(b.key)
            c.name = Toolbar.feedbackSaid(b.key, on: c.on)
            c.icon = barIcon(key: b.key, on: c.on)
        default:
            guard let t = Typing.shared.toggles.first(where: { $0.key == b.key }) else { break }
            c.name = Toolbar.toggles[b.key] ?? c.name
            c.icon = t.icon
            c.on = t.on
            c.toggles = true
        }
        return c
    }

    private func closeMore() {
        more?.removeFromSuperview()
        more = nil
        moreOver = nil
    }

    // MARK: 选键盘

    func chooseKeyboard() {
        closeMore()
        closeKeyboardPicker()
        let im = Typing.shared.im
        guard let (page, choices) = KeyboardPicker.choices(im) else {
            host.say("这个输入法没有别的键盘可选", nil)
            return
        }
        let p = KeyboardPicker(choices, colors: keys.colors) { [weak self] value in
            self?.closeKeyboardPicker()
            guard let value else { return }
            for put in page.choose(im: im, value: value) { SettingValues.put(put.key, .text(text: put.value)) }
            // the one ticked: what is typed goes on
            if value != choices.now { self?.host.picked() }
        }
        keyboardPicker = p
        lay(p)
    }

    private func closeKeyboardPicker() {
        keyboardPicker?.removeFromSuperview()
        keyboardPicker = nil
    }

    /// Said above the keys, [undo] beside it.
    func say(_ text: String, _ undo: (() -> Void)?) { host.say(text, undo) }

    /// Over the keys, or [on], the board beside them; [overBar]: the bar too, so that a tap there is [v]'s.
    func lay(_ v: UIView, overBar: Bool = false, on: SceneView? = nil) {
        guard let root = keys.split?.superview?.superview else { return }
        // a finger on a key under it is let go of
        keys.letGo()
        keys.closeColumnMenu()
        let on = on ?? keys
        v.translatesAutoresizingMaskIntoConstraints = false
        root.addSubview(v)
        NSLayoutConstraint.activate([
            v.leadingAnchor.constraint(equalTo: on.leadingAnchor),
            v.trailingAnchor.constraint(equalTo: on.trailingAnchor),
            v.topAnchor.constraint(equalTo: overBar ? root.topAnchor : on.topAnchor),
            v.bottomAnchor.constraint(equalTo: on.bottomAnchor),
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
        let top = keys.scene?.backspaceOnTop == true
        showExpanded()
        keys.board = (top ? Self.expandedBoard + "Top" : Self.expandedBoard) + (bars == 0 ? "Plain" : "")
    }

    private func showExpanded() {
        // a later page's list starts at the first candidate, which the bar no longer shows
        expanded.looks(like: bar)
        expanded.show(from: bar.shown.hasPreviousPage ? 0 : bar.firstOutOfView)
        expanded.zones = zones()
        if expanded.zones != nil { expanded.placed = { [weak self] in self?.showZonesHint() } }
    }

    // split while strokes or tones filter what is typed and 笔画筛选 draws on the keys; VoiceOver's finger explores
    private func zones() -> ExpandedCandidates.Zones? {
        let s = bar.shown, lift = keys.touches.settings.strokeLift
        let typing = !s.preedit.isEmpty && !s.predicting
        guard let lift, expandedSplit(bars: bars, typing: typing, strokesDrawn: true, screenReader: UIAccessibility.isVoiceOverRunning)
        else { return nil }
        return .init(lift: lift, tones: { [weak self] in self.map { $0.bars == 3 || $0.tonesShown } ?? false }) { [weak self] key in
            _ = self?.key("action:" + key)
        }
    }

    private static let hintSeen = "expanded_zones_hint_seen"

    // the group's, so the app's 「再显示一次」 reaches it; the extension's own where it cannot write there (no 完全访问)
    private static var hintStored: String {
        Shared.settings?.string(forKey: hintSeen) ?? UserDefaults.standard.string(forKey: hintSeen) ?? ""
    }

    private static func storeHint(_ value: String) {
        Shared.settings?.set(value, forKey: hintSeen)
        UserDefaults.standard.set(value, forKey: hintSeen)
    }

    // the first time the page opens split: its two parts named, once more where touched away at once
    private func showZonesHint() {
        let stored = Self.hintStored
        guard expanded.open, let zones = expanded.zones, zonesHintDue(stored: stored) else { return }
        Self.storeHint(zonesHintShown(stored: stored, goneMs: nil))
        let c = keys.colors
        let colors = zonesHintColors(accent: c["accentKey"] ?? 0xFF1A73E8, key: c["key"] ?? 0xFFFFFFFF, under: c["bar"] ?? 0xFFF1F3F4)
        expanded.showMask(tones: zones.tones(), colors: colors) { after in
            if let after { Self.storeHint(zonesHintShown(stored: stored, goneMs: after)) }
        }
    }

    private func hold(_ index: Int, _ text: String, paged: Bool) {
        turn.run { [weak self] in
            // 1's marks: nothing of the engine's to forget or pin
            guard let self, KeyboardViewController.barMarks.words.isEmpty else { return }
            // another's: the engine keeps the last one's alone
            self.closeMenu()
            guard self.host.stays() else { return }
            let phrase = self.bar.shown.quick ? Typing.shared.phraseMenu(index, text) : nil
            let lines = phrase.map(PhraseActs.lines) ?? Typing.shared.menu(index, text, paged: paged, learning: self.host.acts())
            let card = Typing.shared.card { try $0.card(index: Int32(index), text: text, paged: paged) }
            guard !lines.isEmpty || card != nil else { return }
            // as a held key buzzes: by 按键时振动, Android's long click by the system's touch feedback
            self.keys.touches.feedback.buzz(longPress: true)
            let m = CandidateMenu(text, lines, card: card, look: self.look, act: { [weak self] id in
                self?.turn.run {
                    if let phrase, id < 0 {
                        self?.phraseAct(phrase, id, index, text, paged: paged)
                    } else {
                        self?.menuAct(id, listed: lines.contains { $0.id == id && $0.listed })
                    }
                }
            }, carded: { [weak self] tap in self?.carded(tap, index, text, paged: paged) },
            closed: { [weak self] in self?.closeMenu() })
            self.menu = m
            self.lay(m)
            self.shadeBar()
        }
    }

    // the next head, or nil where the menu closed
    private func carded(_ tap: CandidateCard.Tap, _ index: Int, _ text: String, paged: Bool) -> CardHead? {
        switch tap {
        case .open: return Typing.shared.card { $0.cardOpen() }
        case let .pick(row): return Typing.shared.card { try $0.cardPick(row: row) }
        case .back: return Typing.shared.card { $0.cardBack() }
        case .commit:
            closeMenu()
            turn.run { [weak self] in self?.commit(index, text, paged: paged) }
        case let .copy(copied):
            closeMenu()
            copy(copied)
        }
        return nil
    }

    private func commit(_ index: Int, _ text: String, paged: Bool) {
        host.take(text) { [host] in
            paged ? Typing.shared.pick(index, text, learning: host.learning())
                : Typing.shared.pickAt(index, text, learning: host.learning())
        }
    }

    /// A line of 快速输入's entry (Android's quickPhraseLines).
    private func phraseAct(_ menu: PhraseMenu, _ id: Int32, _ index: Int, _ text: String, paged: Bool) {
        closeMenu()
        switch menu.acts[Int(-1 - id)] {
        case "commit": commit(index, text, paged: paged)
        case "copy": copy(Typing.shared.candidateNow(index, all: true) ?? menu.phrase.content)
        case "edit": host.say(PhraseActs.edit, nil)
        case "delete":
            guard !Shared.readOnly else { return host.say(FullAccess.deleting, nil) }
            var gone: RemovedPhrase?
            guard PhraseActs.change(host.say, { gone = try $0.remove(phrase: menu.phrase) }) else { return }
            phrasesChanged()
            host.say("已删除", gone.map { gone in
                { [weak self, host] in
                    if PhraseActs.change(host.say, { _ = try $0.restore(removed: gone) }) { self?.phrasesChanged() }
                }
            })
        default: break
        }
    }

    // the list still open as it is now
    func phrasesChanged() {
        if bar.shown.quick { host.reply(Typing.shared.phrasesChanged()) }
    }

    // [listed]: it changes a file of the app's lists
    private func menuAct(_ id: Int32, listed: Bool) {
        if listed, Shared.readOnly {
            closeMenu()
            return host.say(FullAccess.unlisting, nil)
        }
        let act = { Typing.shared.menuAct(id) }
        // the candidates were for where the cursor was
        guard host.stays(), let (shown, done) = listed ? (try? ClipStore.change(act)) ?? nil : act() else {
            closeMenu()
            host.say("候选已经变了，没做", nil)
            return
        }
        host.reply(shown)
        told(done)
    }

    private func copy(_ text: String) {
        if Shared.readOnly { host.say(FullAccess.copying, nil) } else { UIPasteboard.general.string = text }
    }

    private func told(_ done: HeldDone) {
        if let text = done.copy {
            copy(text)
            if Shared.readOnly { return }
        }
        // 固定首位 and the like: in the engine's memory alone
        if done.undo != 0 { ReadOnlySettings.alsoChanged() }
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
