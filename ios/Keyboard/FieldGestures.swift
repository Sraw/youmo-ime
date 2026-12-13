import Foundation

/// The field and the engine as the keys' gestures change them.
protocol GestureField: AnyObject {
    /// The text around the cursor and the selected, nil where the proxy shows none.
    var before: String? { get }
    var selected: String? { get }
    var after: String? { get }
    /// What is typed is on the bar; English's word is in the field.
    var typing: Bool { get }
    var english: Bool { get }
    var clipboard: String? { get set }
    /// The cursor one step in what is typed.
    func step(right: Bool)
    /// The cursor by UTF-16 units, told to the editing session as the keyboard's own move.
    func move(by units: Int)
    /// What the engine knows of the field forgotten; English's word stays there.
    func drop()
    /// The text before the cursor told to the engine: [before] where the proxy's may be late, else the proxy's.
    func tell(before: String?)
    /// 清除 of what is typed, English's word out of the field too: whether 恢复 types it again ([retype]).
    func clearTyped() -> Bool
    /// What [clearTyped] took, typed again; false where it cannot be.
    func retype() -> Bool
    /// What is typed goes in: the first candidate.
    func commitTyped()
    /// A paste, as it is.
    func insert(_ text: String)
    /// So many of the user's Backspaces, a run for 恢复 to put back; [clearing]: kept by [cleared] or [swiped].
    func backspace(_ times: Int, clearing: Bool)
    /// [f] once the app has told of the keyboard's last edit, or a short while after where it tells nothing; the keys
    /// pressed meanwhile after it.
    func next(_ f: @escaping () -> Void)
    /// 恢复's text forgotten.
    func forget()
    /// A field of numbers, which an app may space as they are typed and deleted.
    var numbers: Bool { get }
    /// 清除's Backspaces, and whether its text is kept for [restored].
    func cleared() -> (presses: Int, kept: Bool)
    /// ⌫'s swipe is to take [count] characters before the cursor, or the selection: kept for [restored].
    func swiped(_ count: Int) -> Bool
    /// 恢复's text, or what was typed to be typed again ([retype]).
    func restored() -> (text: String?, retype: Bool)
    /// [restored]'s text in again.
    func putBack(_ text: String)
    /// On the notice strip; nil: gone.
    func say(_ text: String?, restore: Bool)
    /// On the notice strip until said otherwise, nothing else over it.
    func hold(_ text: String)
}

/// What the space's slide, ⌫'s swipes and the keys' commands do, through a proxy that only inserts, deletes before the
/// cursor and moves it.
final class FieldGestures {
    private unowned let field: GestureField
    // the text around the cursor as the slide has moved it, from the proxy's `read`: the proxy's own may come late
    private var walk: (before: String, after: String)?
    private var read: (before: String, after: String)?
    // the walk is off its read; a step taken past what the proxy showed (-1, 1), where to unknown until it shows more
    private var walked = false
    private var blind = 0
    // a read known to be from before the moves made
    private var stale: (before: String, after: String)?
    private var slid = false
    // units moved since [read], to know a proxy that shows only some of them (alike characters look the same)
    private var sent = 0
    // the walk came to the text's end the proxy shows, and waits for it to show more
    private var waiting = false
    // a run of Backspaces going one at a time, and its number: what is left of one stopped goes nowhere
    private var run: (steps: BackspaceRun, done: (Bool) -> Void)?
    private var runs = 0
    // ⌫ swiped: the field's text as the swipe began, and how many of its last characters go at the lift
    private var swipe: (before: String, selected: String, after: String, count: Int)?
    // the notice's, its middle left out where longer
    private static let said = 16
    private static let noAccess = "要在系统设置里给键盘「允许完全访问」才能复制"

    init(_ field: GestureField) {
        self.field = field
    }

    /// A finger on the space or ⌫, or off it: ⌫'s [deleteEnd] comes after that.
    func held(_ down: Bool) {
        // the proxy may not show the moves yet
        if !down, slid { field.tell(before: blind == 0 && stale == nil && !waiting ? walk?.before : nil) }
        walk = nil
        stale = nil
        slid = false
        if down { cancel() }
    }

    /// The finger let go of unacted.
    func cancel() {
        if swipe?.count ?? 0 > 0 { field.say(nil, restore: false) }
        swipe = nil
    }

    /// Another field, or the cursor moved not by the keyboard ([moved]: said there): a run of Backspaces still going
    /// deletes no more.
    func stop(moved: Bool = false) {
        let r = run
        runs += 1
        run = nil
        if moved { r?.done(false) }
    }

    /// [steps] characters right, left negative.
    func moveCursor(_ steps: Int) {
        if field.typing, !field.english {
            for _ in 0..<abs(steps) { field.step(right: steps > 0) }
            return
        }
        if !slid { field.drop() }
        slid = true
        var units = 0
        for _ in 0..<abs(steps) {
            guard let u = step(right: steps > 0) else { break }
            units += u
        }
        if units != 0 { field.move(by: units) }
    }

    private var shown: (before: String, after: String) { (field.before ?? "", field.after ?? "") }

    // a whole character, an emoji's every unit; past the text shown, one blind where nothing is shown that way, none
    // until the proxy shows the moves made (taken from text it no longer shows, they would split an emoji)
    private func step(right: Bool) -> Int? {
        if let s = stale {
            guard shown != s else { return nil }
            stale = nil
            walk = nil
        }
        if walk == nil {
            walk = shown
            read = walk
            walked = false
            blind = 0
            sent = 0
            waiting = false
        }
        if let u = along(right: right) {
            walked = true
            sent += u
            return u
        }
        let now = shown
        if let read, now == read {
            // a proxy that shows nothing either way never shows the moves: each step blind
            if walked || (blind != 0 && !(read.before.isEmpty && read.after.isEmpty)) {
                waiting = true
                return nil
            }
            blind = right ? 1 : -1
            return blind
        }
        // the proxy answered: only where it shows all the moves made, not some. Counted on the side the moves make
        // longer (the other may show another paragraph now), or the side they shorten where it is cut as before
        if blind == 0, walked, let read {
            let (b, a) = (now.before.utf16.count, now.after.utf16.count)
            let (rb, ra) = (read.before.utf16.count, read.after.utf16.count)
            let all = sent < 0
                ? a - ra == -sent || (rb - b == -sent && read.before.hasPrefix(now.before))
                : b - rb == sent || (ra - a == sent && read.after.hasSuffix(now.after))
            // both sides cut as long as before: the cut moved with the cursor, so its text tells; else on blind, a
            // proxy that never shows the moves so would hold the slide for the rest of the touch
            if b == rb, a == ra, !all {
                if !Self.slid(read, to: now, by: sent) {
                    // some of the moves shown: the rest is to come, not a step after the old text
                    let some = abs(sent) > 1
                        && (1..<abs(sent)).contains { Self.slid(read, to: now, by: sent < 0 ? -$0 : $0) }
                    if some {
                        waiting = true
                        return nil
                    }
                    blind = right ? 1 : -1
                    return blind
                }
            } else if sent == 0 || !all {
                waiting = true
                return nil
            }
        }
        // the blind step went into a character of two units: through it
        let half = blind != 0 && (right ? now.after.first : now.before.last) == "\u{FFFD}"
        walk = now
        read = now
        walked = false
        blind = 0
        sent = 0
        waiting = false
        if half {
            stale = now
            return right ? 1 : -1
        }
        return step(right: right)
    }

    // [read]'s text by [units] (left negative) as a proxy cutting both sides would show it: what the other side shows
    // of it matches
    private static func slid(_ read: (before: String, after: String), to now: (before: String, after: String),
                             by units: Int) -> Bool {
        let (rb, ra) = (Array(read.before.utf16), Array(read.after.utf16))
        let k = abs(units)
        guard units != 0, k <= (units < 0 ? rb.count : ra.count) else { return false }
        let before = units < 0 ? Array(rb.dropLast(k)) : rb + ra.prefix(k)
        let after = units < 0 ? Array(rb.suffix(k)) + ra : Array(ra.dropFirst(k))
        let (nb, na) = (Array(now.before.utf16), Array(now.after.utf16))
        let (m, n) = (min(nb.count, before.count), min(na.count, after.count))
        return nb.suffix(m).elementsEqual(before.suffix(m)) && na.prefix(n).elementsEqual(after.prefix(n))
    }

    private func along(right: Bool) -> Int? {
        guard var at = walk, let c = right ? at.after.first : at.before.last else { return nil }
        if right {
            at.after.removeFirst()
            at.before.append(c)
        } else {
            at.before.removeLast()
            at.after.insert(c, at: at.after.startIndex)
        }
        walk = at
        return right ? c.utf16.count : -c.utf16.count
    }

    func deleteBegin() {
        swipe = field.before.map { (before: $0, selected: field.selected ?? "", after: field.after ?? "", count: 0) }
    }

    /// A proxy selects nothing: what the lift would delete is said instead. [steps] left negative.
    func deleteMove(_ steps: Int) {
        guard var s = swipe else { return }
        s.count = min(max(s.count - steps, 0), s.selected.isEmpty ? s.before.count : 1)
        swipe = s
        let text = s.selected.isEmpty ? String(s.before.suffix(s.count)) : s.selected
        let shown = text.count > Self.said ? "\(text.prefix(Self.said / 2))…\(text.suffix(Self.said / 2))" : text
        if s.count == 0 {
            field.say(nil, restore: false)
        } else {
            field.hold("松手删除：" + shown.replacingOccurrences(of: "\n", with: "⏎"))
        }
    }

    func deleteEnd() {
        guard let s = swipe else { return }
        swipe = nil
        field.say(nil, restore: false)
        // not what was said any more: nothing goes; the proxy may show more or less of the same text
        guard s.count > 0, (field.selected ?? "") == s.selected, let now = field.before, (field.after ?? "") == s.after,
              now == s.before || (now.hasSuffix(s.before.suffix(s.count)) && (now.hasSuffix(s.before) || s.before.hasSuffix(now)))
        else { return }
        field.drop()
        _ = field.swiped(s.count)
        let left = s.selected.isEmpty ? String(now.dropLast(s.count)) : now
        erase(s.count, to: s.selected.isEmpty ? left : nil) { [weak self] reached in
            if !reached { self?.field.forget() }
            self?.field.tell(before: reached ? left : nil)
        }
    }

    /// A KeyCommand by its key.
    func command(_ name: String) {
        switch name {
        case "clear": clear()
        case "restore": restore()
        case "copy", "cut":
            guard let text = field.selected, !text.isEmpty else {
                field.say("先选中文字", restore: false)
                return
            }
            field.clipboard = text
            // without 完全访问 nothing is kept there: the text stays in the field
            guard field.clipboard == text else {
                field.say(Self.noAccess, restore: false)
                return
            }
            guard name == "cut" else {
                field.say("已复制", restore: false)
                return
            }
            // pinyin is on the bar, the selection in the field: both stay theirs
            if !field.typing || field.english { field.drop() }
            field.backspace(1, clearing: false)
        case "paste":
            guard let text = field.clipboard, !text.isEmpty else {
                field.say("没有可粘贴的文字，或没开「允许完全访问」", restore: false)
                return
            }
            // as Android's afterPendingInput: what is typed goes in, not away
            if field.typing { field.commitTyped() }
            field.insert(text)
        default: NSLog("youmo: the command %@ does nothing yet", name)
        }
    }

    private func clear() {
        if field.typing {
            field.say("已清除", restore: field.clearTyped())
            return
        }
        field.drop()
        let selected = field.selected ?? ""
        let shown = field.before ?? ""
        let left = selected.isEmpty ? "" : shown
        let cleared = field.cleared()
        guard cleared.presses > 0 else { return }
        // 恢复 only once all is gone: what is left would be there twice
        erase(cleared.presses, to: selected.isEmpty ? "" : nil) { [weak self] reached in
            guard let self else { return }
            if !reached { field.forget() }
            field.tell(before: reached ? left : nil)
            field.say(reached ? "已清除" : "没能全部清除", restore: reached && cleared.kept)
        }
    }

    // [times] Backspaces; with [to], a [BackspaceRun] down to it where an app may delete more at one than a character
    // (an @ of a chat, a number's spacing), or the presses counted would delete text before it, never shown. [done]:
    // whether the text before the cursor came to [to]; not called for a run stopped
    private func erase(_ times: Int, to: String?, done: @escaping (Bool) -> Void) {
        let risky: (Character) -> Bool = { ["@", "\u{FFFC}", "\u{2005}"].contains($0) }
        guard let to, let from = field.before, field.numbers || from.contains(where: risky) else {
            field.backspace(times, clearing: true)
            return done(true)
        }
        runs += 1
        run = (BackspaceRun(from: from, to: to, numbers: field.numbers, presses: times), done)
        goOn(runs)
    }

    private func goOn(_ id: Int) {
        guard id == runs, var r = run else { return }
        let next = r.steps.next(field.before ?? "")
        run = r
        switch next {
        case let .press(n):
            // first: an app that tells of the edit at once has its answer taken before the keys waiting
            field.next { [weak self] in self?.goOn(id) }
            field.backspace(n, clearing: true)
        case .wait:
            field.next { [weak self] in self?.goOn(id) }
        case let .done(reached):
            run = nil
            r.done(reached)
        }
    }

    func restore() {
        let back = field.restored()
        if back.retype, field.retype() {
            field.say(nil, restore: false)
            return
        }
        guard let text = back.text else {
            field.say("没有可恢复的内容", restore: false)
            return
        }
        field.say(nil, restore: false)
        field.putBack(text)
    }
}
