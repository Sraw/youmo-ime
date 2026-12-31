import UIKit

/// The keys' gestures on the field shown ([FieldGestures]), by the engine, the editing session and the document proxy.
extension KeyboardViewController: GestureField {
    func gesture(_ g: KeyGesture) {
        if case let .command(name) = g, panels.command(name) { return }
        switch g {
        case let .held(down): gestures.held(down)
        case .cancelled: gestures.cancel()
        case let .cursor(steps): gestures.moveCursor(steps)
        case let .lines(lines): gestures.moveLines(lines, edge: false)
        case .deleteBegin: gestures.deleteBegin()
        case let .deleteMove(steps): gestures.deleteMove(steps)
        case let .deleteLines(lines): gestures.deleteLines(lines)
        case .deleteEnd: gestures.deleteEnd()
        case .reset: withWord { [weak self] in self?.reset() }
        case .command("switch_input_method"):
            keyTapped("lang", nil)
        case .command("choose_input_method"):
            lettersForSwitch()
            showPicker()
        case let .command(name) where ["clipboard", "quick_input", "emoji"].contains(name): panels.act(name)
        case .command("unicode"): unicodeInput()
        case .command("newline"): newline()
        case .command("choose_keyboard"):
            typedIn()
            lettersForSwitch()
            panels.chooseKeyboard()
        case .command("trad_simp"): panels.act("trad_simp")
        case let .command(name) where ["full_width", "punctuation"].contains(name):
            typedIn()
            panels.act(name)
        case .command("candidate_reading"):
            typedIn()
            panels.flipCandidateReading()
        case .command("symbols"): show("Symbol")
        case .command("number_pad"): show("Number")
        case .command("chaizi"): chaizi()
        case .command("toolbar"): panels.toggleToolbar()
        case .command("panel"): panels.togglePanel()
        case .command("hide_keyboard"):
            typedIn()
            hideKeyboard()
        case .command("repeat_commit"): repeatCommit()
        case let .command(name) where name.hasPrefix("candidate_"): pickPlace(name)
        case .command("new_line"):
            if FieldTraits(proxy).breaksLines { lineBreak() } else { notices.say("这个框不能换行") }
        case .command("delete_word"): deleteWord()
        case .command("kaomoji"): panels.openKaomoji()
        case .command("clipboard_favorites"): panels.act("clipboard_favorites")
        case .command("switch_language"):
            withWord { [weak self] in
                self?.switchLanguage()
                self?.lettersForSwitch()
            }
        case let .command(name) where name.hasPrefix("im_"):
            withWord { [weak self] in
                self?.switchNamed(name)
                self?.lettersForSwitch()
            }
        case .command("one_handed"):
            typedIn()
            panels.act("one_handed")
        case .command("key_sound"): panels.act("key_sound")
        case .command("vibration"): panels.act("vibration")
        case let .command(name) where ["cursor_left", "cursor_right"].contains(name):
            typedIn()
            gestures.moveCursor(name == "cursor_left" ? -1 : 1)
        case let .command(name) where ["cursor_up", "cursor_down"].contains(name):
            typedIn()
            gestures.moveLines(name == "cursor_up" ? -1 : 1, edge: true)
        case .command("field_start"): gestures.edge(start: true)
        case .command("field_end"): gestures.edge(start: false)
        case let .command(name) where name.hasPrefix("stroke_"): stroke(String(name.dropFirst("stroke_".count)))
        case let .command(name) where name.hasPrefix("tone_"):
            if typing, Typing.shared.tones { press(KeyPress(name: "filter:tone:\(name.dropFirst("tone_".count))")) }
        case .command("singles"):
            if typing, filterBar(im: Typing.shared.engineIm) != 0, let on = panels.flipSingles() {
                UIAccessibility.post(notification: .announcement, argument: on ? "只列单字" : "列全部")
            }
        case .command("filter_kind"):
            panels.flipFilterKind()
            notices.say(panels.tonesShown ? "声调筛选" : "笔画筛选")
        case .command("clear"): withWord { [weak self] in self?.gestures.command("clear") }
        case let .command(name): gestures.command(name)
        case let .method(im):
            choose(im) { [weak self] in self?.lettersForSwitch() }
        // a number pad opened by hand stays, as Android's
        case .spaceHeld("Enumerate"):
            withWord { [weak self] in
                if let self, !self.switchMethod(goesOn: true, Typing.shared.nextMethod) { self.showPicker() }
            }
        case .spaceHeld("ToggleActivate"): withWord { [weak self] in _ = self?.switchMethod { Typing.shared.switchFirst() } }
        case .spaceHeld("ShowPicker"): showPicker()
        case .spaceHeld: break
        case let .stroke(s): stroke(s)
        case let .tone(t): if typing, Typing.shared.tones { press(KeyPress(name: "filter:tone:\(t)")) }
        case let .glide(path, centres, shift, capsLock):
            // ends English's word before it, which is corrected only where the field is sure to have it
            let ends = Typing.shared.english && typing
            if reground(key: ends ? "space" : "a") == .look { return look { [weak self] in self?.gesture(g) } }
            for _ in 0..<2 {
                // failed, the engine dropped what was typed: the bar too, as a key's failure has it
                guard let reply = Typing.shared.glide(path, centres, shift: shift, capsLock: capsLock, learning: learning)
                else {
                    Typing.shared.dropped?()
                    return
                }
                // a deletion the field did not allow: the engine, reset, is asked again and has nothing to delete
                if apply(reply, key: nil) {
                    if Typing.shared.english { fieldGlided() }
                    keys.shiftUsed()
                    return
                }
            }
        }
    }

    // 123's long press: characters by code or name; what is typed goes in first, as for 快速输入
    private func unicodeInput() {
        panels.close()
        if typing { commitTyped() }
        guard let reply = Typing.shared.unicode(learning: learning) else { return }
        keys.board = "Text"
        apply(reply, key: nil)
    }

    /// 删除前一个词, as ⌫'s swipe over it, for 恢复 to put back; what is typed goes alone, a selection and a password as ⌫.
    private func deleteWord() {
        if typing, !english || inTempMode { return reset() }
        guard !keys.touches.password, selected?.isEmpty ?? true, let before else {
            return press(KeyPress(name: "backspace"))
        }
        let count = Typing.shared.wordLength(before: before)
        guard count > 0 else { return }
        if case .look = fieldSure(units: UInt32(before.suffix(count).utf16.count), seen: around) {
            return look { [weak self] in self?.deleteWord() }
        }
        gestures.deleteBegin()
        gestures.deleteMove(-count)
        gestures.deleteEnd()
    }

    private func typedIn() { if typing { commitTyped() } }

    /// KeyboardWindow.lettersForSwitch: 切键盘, 切输入法 or 选输入法 (a key's, 🌐 on the toolbar or a layout's pad) run over the number board opened by
    /// hand show the letters they are for, which could not be seen under the numbers. A number field keeps its own, a locked
    /// board its lock.
    func lettersForSwitch() {
        if keys.board == "Number", !keys.ownPad, !SceneView.numberPad.locked() { keys.board = "Text" }
    }

    private func show(_ board: String) {
        typedIn()
        panels.close()
        keys.board = board
    }

    // as a long press's U, what is typed put in first; the letters back over a panel or the number pad
    private func chaizi() {
        let password = keys.touches.password
        let on = EngineOptions.set(["Chaizi"], in: Shared.settings)["Chaizi"] != "False"
        let im = Typing.shared.im
        guard !password, let letter = chaiziPick(im: im, kind: UserLayouts.shared.letters(im: im, password: password), on: on) else {
            notices.say("这里不能拆字：只有拼音和双拼能拆，设置里的「拆字」也要开着", undo: nil)
            return
        }
        show("Text")
        keys.touches.type(letter, commit: "key", picked: false)
    }

    // 笔画筛选's, for what is on the bar alone
    private func stroke(_ s: String) {
        if typing, Typing.shared.filters { press(KeyPress(name: "stroke:" + s)) }
    }

    /// 重复上屏: as a key's text goes in, so a pair has the cursor inside. English's word is the field's: it ends there.
    private func repeatCommit() {
        guard let text = Self.lastCommit.repeat(password: keys.touches.password || seenSecret, typing: typing && (inTempMode || !english)) else { return }
        if text.isEmpty { notices.say("还没有可以重复的内容") } else { typeText(text) }
    }

    /// The keys' settings and what the field started lets them do.
    func startKeys(_ t: FieldTraits) {
        // a swipe's lift late from the last field deletes nothing here
        gestures.cancel()
        gestures.stop()
        clearsStart()
        if let settings = Shared.settings, let home = Shared.container { SettingsMigration.moveLayoutGestures(settings, home: home) }
        keys.touches.settings = KeySettings(Shared.settings)
        keys.touches.feedback.fx = FxSettings(Shared.settings)
        keys.touches.password = t.password
        keys.touches.multiLine = t.breaksLines
    }

    var before: String? { FieldGestures.sure(proxy.documentContextBeforeInput) }
    var selected: String? { proxy.selectedText }
    var after: String? { proxy.documentContextAfterInput }
    var typing: Bool { keys.composing }
    var english: Bool { Typing.shared.english }

    var hasText: Bool { proxy.hasText || before != nil || after != nil }
    var password: Bool {
        // it may have turned one since the app last told of it
        seeSecret()
        return keys.touches.password || seenSecret
    }
    var copies: Bool { !Shared.readOnly }

    var clipboard: String? {
        get { Shared.readOnly ? nil : UIPasteboard.general.string }
        set { if !Shared.readOnly { UIPasteboard.general.string = newValue } }
    }

    func step(right: Bool) { press(KeyPress(name: right ? "right" : "left")) }

    func move(by units: Int) {
        writing = true
        proxy.adjustTextPosition(byCharacterOffset: units)
        writing = false
        clearsMoved()
        // whatever the app tells of it, also late, is no move of the user's
        fieldStart(seen: around)
    }

    func tell(before: String?) {
        guard let before else { return tell(started: false, moved: true) }
        tell(before, started: false, moved: true)
    }

    func reset() { apply(Typing.shared.reset(), key: nil) }

    func clearTyped() -> Bool {
        let was = english && !inTempMode ? before : nil
        guard let cleared = Typing.shared.clearTyped(learning: learning) else {
            reset()
            clearsEdited()
            return false
        }
        // a word not surely there is left in the field: typed again, it would be there twice
        guard apply(cleared.0, key: nil), was == nil || before != was else {
            clearsEdited()
            return false
        }
        return clearsTyped(seen: around, again: cleared.1 && !password)
    }

    func retype() -> Bool {
        guard let reply = Typing.shared.retype(learning: learning) else { return false }
        apply(reply, key: nil)
        return true
    }

    func commitTyped() {
        if !english { commitPending() }
        drop()
    }

    func insert(_ text: String) { typeText(text, paste: true, hidden: ClipTake.isSecret(SystemPasteboard().types)) }

    func backspace(_ times: Int, clearing: Bool) {
        for _ in 0..<times { backspaceField(kept: !clearing) }
        fieldRan(presses: UInt32(times))
    }

    func next(_ f: @escaping () -> Void) { turn.next(within: Self.answer, f) }

    func forget() {
        clearsEdited()
        offersNothing()
    }

    /// 撤销 goes from the notice once there is nothing to put back.
    func offersNothing() {
        if !clearsKept() { notices.drop(offering: "restore") }
    }

    // how long a Backspace of a few waits for the app's answer
    private static let answer: TimeInterval = 0.06

    var numbers: Bool { FieldTraits(proxy).number }

    /// The user's Backspace in the field, not one of the engine's; [kept]: for 恢复, but never a password's.
    func backspaceField(kept: Bool = true) {
        if kept, !password { clearsDeleting(seen: around) }
        deleting = true
        let open = fieldQuoteOpen()
        write(fieldBackspace(seen: around))
        deleting = false
        quoteFell(open && !fieldQuoteOpen())
    }

    func cleared() -> (presses: Int, kept: Bool) {
        let c = clearsClear(seen: around, password: password)
        return (Int(c.presses), c.kept)
    }

    func swiped(_ count: Int) -> Bool { clearsSwiped(seen: around, count: UInt32(count), password: password) }

    func clearedAfter(_ text: String) -> Bool { clearsAfter(text: text, password: password) }

    func took(_ count: Int, of before: String) -> Bool {
        clearsSwiped(seen: Around(before: before, selected: "", after: after ?? ""), count: UInt32(count), password: password)
    }

    func restored() -> ClearsBack { clearsRestore(seen: around, typing: typing) }

    func putBack(_ text: String) {
        deleting = true
        putIn(text, paste: true)
        deleting = false
    }

    func say(_ text: String?, restore: Bool) {
        notices.say(text, undo: restore ? ("撤销", "restore", { [weak self] in self?.gestures.restore() }) : nil)
    }

    func hold(_ text: String) { notices.say(text, undo: nil, holds: true) }
}

extension FieldTraits {
    /// 换行 breaks a line here rather than doing as Return.
    var breaksLines: Bool { takesNewLine(plainReturn: returnKey == .default, sends: returnKey == .send, plainText: !code && !number) }
}
