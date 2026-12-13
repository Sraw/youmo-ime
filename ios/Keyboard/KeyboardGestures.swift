import UIKit

/// The keys' gestures on the field shown ([FieldGestures]), by the engine, the editing session and the document proxy.
extension KeyboardViewController: GestureField {
    func gesture(_ g: KeyGesture) {
        switch g {
        case let .held(down): gestures.held(down)
        case .cancelled: gestures.cancel()
        case let .cursor(steps): gestures.moveCursor(steps)
        case .deleteBegin: gestures.deleteBegin()
        case let .deleteMove(steps): gestures.deleteMove(steps)
        case .deleteEnd: gestures.deleteEnd()
        case .reset: reset()
        case .swallowed: swallowedSaid()
        case .command("switch_input_method"): keyTapped("lang", nil)
        case .command("choose_input_method"): showPicker()
        case let .command(name) where ["clipboard", "quick_input", "emoji"].contains(name): panels.act(name)
        case .command("unicode"): unicodeInput()
        case .command("newline"): newline()
        case .command("choose_keyboard"): panels.chooseKeyboard()
        case .command("trad_simp"): panels.act("trad_simp")
        case .command("hide_keyboard"): dismissKeyboard()
        case .command("field_start"): fieldEdge(start: true)
        case .command("field_end"): fieldEdge(start: false)
        case let .command(name) where name.hasPrefix("stroke_"): stroke(String(name.dropFirst("stroke_".count)))
        case let .command(name): gestures.command(name)
        case let .method(im): choose(im)
        case let .stroke(s): stroke(s)
        case let .glide(path, centres, shift, capsLock):
            // ends English's word before it, which is corrected only where the field is sure to have it
            _ = reground(key: Typing.shared.english ? "space" : "a")
            for _ in 0..<2 {
                // failed, the engine dropped what was typed: the bar too, as a key's failure has it
                guard let reply = Typing.shared.glide(path, centres, shift: shift, capsLock: capsLock, learning: learning)
                else {
                    Typing.shared.dropped?()
                    return
                }
                // a deletion the field did not allow: the engine, reset, is asked again and has nothing to delete
                if apply(reply, key: nil) {
                    keys.shiftUsed()
                    return
                }
            }
        }
    }

    // Home or End: as far as the field shows that way, then on while it shows more; what is typed goes in first
    private func fieldEdge(start: Bool, tries: Int = 8) {
        if typing { commitTyped() }
        let shown = (start ? before : after) ?? ""
        guard tries > 0, !shown.isEmpty else { return }
        let units = shown.utf16.count
        move(by: start ? -units : units)
        next { [weak self] in self?.fieldEdge(start: start, tries: tries - 1) }
    }

    // 123's long press: characters by code or name; what is typed goes in first, as for 快速输入
    private func unicodeInput() {
        guard !keys.touches.password else { return }
        panels.close()
        if typing { commitTyped() }
        guard let reply = Typing.shared.unicode(learning: learning) else { return }
        keys.board = "Text"
        apply(reply, key: nil)
    }

    // 笔画筛选's, for what is on the bar alone
    private func stroke(_ s: String) {
        if typing, Typing.shared.filters { press(KeyPress(name: "stroke:" + s)) }
    }

    /// The keys' settings and what the field started lets them do.
    func startKeys(_ t: FieldTraits) {
        // a swipe's lift late from the last field deletes nothing here
        gestures.cancel()
        gestures.stop()
        clearsStart()
        keys.touches.settings = KeySettings(Shared.settings)
        keys.touches.feedback.fx = FxSettings(Shared.settings)
        keys.touches.password = t.password
    }

    var before: String? { textDocumentProxy.documentContextBeforeInput }
    var selected: String? { textDocumentProxy.selectedText }
    var after: String? { textDocumentProxy.documentContextAfterInput }
    var typing: Bool { keys.composing }
    var english: Bool { Typing.shared.english }

    var clipboard: String? {
        get { UIPasteboard.general.string }
        set { UIPasteboard.general.string = newValue }
    }

    func step(right: Bool) { press(KeyPress(name: right ? "right" : "left")) }

    func move(by units: Int) {
        writing = true
        textDocumentProxy.adjustTextPosition(byCharacterOffset: units)
        writing = false
        clearsMoved()
        // whatever the app tells of it, also late, is no move of the user's
        fieldStart(seen: around)
    }

    func tell(before: String?) {
        guard let before else { return tell(started: false) }
        if learning { Typing.shared.tell(before: before, started: false) }
    }

    func reset() { apply(Typing.shared.reset(), key: nil) }

    func clearTyped() -> Bool {
        guard let cleared = Typing.shared.clearTyped(learning: learning) else {
            reset()
            clearsEdited()
            return false
        }
        apply(cleared.0, key: nil)
        return clearsTyped(seen: around, again: cleared.1 && learning)
    }

    func retype() -> Bool {
        guard let reply = Typing.shared.retype(learning: learning) else { return false }
        apply(reply, key: nil)
        return true
    }

    func commitTyped() {
        if !english, reground(key: nil, wanted: true) != .reset { apply(Typing.shared.commitFirst(learning: learning), key: nil) }
        drop()
    }

    func insert(_ text: String) { typeText(text, paste: true) }

    func backspace(_ times: Int, clearing: Bool) {
        for _ in 0..<times { backspaceField(kept: !clearing) }
    }

    func next(_ f: @escaping () -> Void) { turn.next(within: Self.answer, f) }

    func forget() { clearsEdited() }

    // how long a Backspace of a few waits for the app's answer
    private static let answer: TimeInterval = 0.06

    var numbers: Bool { FieldTraits(textDocumentProxy).number }

    /// The user's Backspace in the field, not one of the engine's; [kept]: for 恢复, but never a password's or a private
    /// field's.
    func backspaceField(kept: Bool = true) {
        if kept, learning { clearsDeleting(seen: around) }
        deleting = true
        let open = fieldQuoteOpen()
        write(fieldBackspace(seen: around))
        deleting = false
        quoteFell(open && !fieldQuoteOpen())
    }

    func cleared() -> (presses: Int, kept: Bool) {
        let c = clearsClear(seen: around, password: !learning)
        return (Int(c.presses), c.kept)
    }

    func swiped(_ count: Int) -> Bool { clearsSwiped(seen: around, count: UInt32(count), password: !learning) }

    func restored() -> (text: String?, retype: Bool) {
        let back = clearsRestore(seen: around, typing: typing)
        return (back.text, back.retype)
    }

    func putBack(_ text: String) {
        deleting = true
        typeText(text, paste: true)
        deleting = false
    }

    /// The first few times only: after that it is known. Kept in the extension's own defaults, not backed up.
    private func swallowedSaid() {
        let key = "swipe_guard_hint_shown", shown = UserDefaults.standard.integer(forKey: key)
        guard shown < 3 else { return }
        UserDefaults.standard.set(shown + 1, forKey: key)
        notices.say("打字时这个滑动不触发；先上屏或停一下再划（可在 按键 → 滑动 里关掉）")
    }

    func say(_ text: String?, restore: Bool) {
        notices.say(text, undo: restore ? ("恢复", "restore", { [weak self] in self?.gestures.restore() }) : nil)
    }

    func hold(_ text: String) { notices.say(text, undo: nil, holds: true) }
}
