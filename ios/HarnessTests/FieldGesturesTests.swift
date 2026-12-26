import XCTest

/// The space's slide, ⌫'s swipes and the commands on a field of one string (FieldGestures.swift), and their settings.
final class FieldGesturesTests: XCTestCase {
    private final class Field: GestureField {
        var units: [UInt16]
        var cursor: Int
        var selected: String? = ""
        var typing = false, english = false
        var access = true
        /// The pasteboard takes nothing, 完全访问 or not.
        var refuses = false
        private var copied: String?
        var clipboard: String? {
            get { copied }
            set { if access, !refuses { copied = newValue } }
        }
        var did: [String] = []
        var kept: String?
        var retypes = false
        /// A field whose text is not kept (a username's).
        var unkept = false
        /// The proxy still shows the text as it was before the moves.
        var late: (String, String)?
        /// What the proxy shows of the text before the cursor; nil: all.
        var shows: ((String) -> String)?
        /// The proxy shows so many characters each side at most.
        var window: Int?

        init(_ before: String, _ after: String = "") {
            units = Array((before + after).utf16)
            cursor = before.utf16.count
        }

        /// An empty text before the cursor is shown as nil, as the proxy does.
        var nilWhenEmpty = false

        var before: String? { nilWhenEmpty && shown.isEmpty ? nil : shown }
        private var shown: String { late?.0 ?? window.map { String(real.suffix($0)) } ?? shows?(real) ?? real }
        /// Before the cursor, whatever the proxy shows.
        var real: String { String(decoding: units[..<cursor], as: UTF16.self) }
        var after: String? {
            let a = String(decoding: units[cursor...], as: UTF16.self)
            return late?.1 ?? window.map { String(a.prefix($0)) } ?? a
        }
        var around: Around { Around(before: before ?? "", selected: selected ?? "", after: after ?? "") }
        var hasText: Bool { !units.isEmpty }
        var password = false
        var copies: Bool { access }
        private(set) var news: UInt32 = 0
        private var moved = false
        func step(right: Bool) { did.append(right ? "right" : "left") }
        func move(by n: Int) {
            cursor = min(max(cursor + n, 0), units.count)
            moved = true
        }
        func drop() { did.append("drop") }
        func tell(before: String?) { did.append("tell" + (before.map { " " + $0 } ?? "")) }
        func reset() { did.append("reset") }
        func clearTyped() -> Bool {
            did.append("clearTyped")
            typing = false
            kept = nil
            retypes = !unkept
            return retypes
        }
        func retype() -> Bool {
            did.append("retype")
            typing = true
            return true
        }
        func commitTyped() {
            did.append("commit")
            typing = false
        }
        func insert(_ text: String) {
            units.insert(contentsOf: text.utf16, at: cursor)
            cursor += text.utf16.count
        }
        var numbers = false
        /// The app's text before the cursor after one Backspace; nil: a character less.
        var app: ((String) -> String)?
        /// The proxy shows the app's answer only at [answer], not at [tick].
        var answersLate = false
        var presses: [Int] = []
        private var waiting: [() -> Void] = []
        func backspace(_ times: Int, clearing: Bool) {
            presses.append(times)
            if answersLate, late == nil { late = (before ?? "", after!) }
            for _ in 0..<times {
                let b = real
                let left = app?(b) ?? String(b.dropLast())
                units = Array((left + String(decoding: units[cursor...], as: UTF16.self)).utf16)
                cursor = left.utf16.count
            }
        }
        func next(_ f: @escaping () -> Void) { waiting.append(f) }
        func forget() {
            did.append("forget")
            kept = nil
        }
        /// The app's answer to the edits, then what waited for it.
        func answer() {
            late = nil
            tick()
        }
        /// What waited for the app's answer, its time over.
        func tick() {
            if moved, late == nil {
                news += 1
                moved = false
            }
            let w = waiting
            waiting = []
            w.forEach { $0() }
        }
        var waits: Bool { !waiting.isEmpty }
        /// Answered until nothing waits.
        func answerAll() {
            for _ in 0..<500 where !waiting.isEmpty { answer() }
        }
        /// Each answer after a wait in vain: the keyboard's own Backspace not told of, a slow proxy.
        func answerSlowly() {
            for _ in 0..<1000 where !waiting.isEmpty {
                tick()
                answer()
            }
        }
        func cleared() -> (presses: Int, kept: Bool) {
            let own = String((before ?? "").suffix(Int(clearsReach(before: before ?? ""))))
            kept = unkept ? nil : own
            retypes = false
            return (own.count, !unkept)
        }
        func swiped(_ count: Int) -> Bool {
            kept = unkept ? nil : String(before!.suffix(count))
            retypes = false
            return !unkept
        }
        func took(_ count: Int, of before: String) -> Bool {
            kept = String(before.suffix(count))
            return true
        }
        private var back = 0
        func clearedAfter(_ text: String) -> Bool {
            (kept, back) = (text, -text.utf16.count)
            return true
        }
        func restored() -> ClearsBack {
            defer { (kept, retypes, back) = (nil, false, 0) }
            return ClearsBack(text: kept, retype: retypes, back: Int32(back))
        }
        func putBack(_ text: String) { insert(text) }
        func say(_ text: String?, restore: Bool) { did.append("say " + (text ?? "-") + (restore ? " 撤销" : "")) }
        func hold(_ text: String) { did.append("hold " + text) }
        func took() -> String {
            defer { did = [] }
            return did.joined(separator: "; ")
        }
    }

    func testTheSlideGoesByWholeCharacters() {
        let f = Field("好👨‍👩‍👧a", "👍b")
        let g = FieldGestures(f)
        // the app answers none of the moves in time
        f.late = (f.before!, f.after!)
        g.held(true)
        g.moveCursor(-1)
        g.moveCursor(-1)
        f.late = nil
        XCTAssertEqual(f.before, "好")
        g.moveCursor(3)
        XCTAssertEqual(f.before, "好👨‍👩‍👧a👍")
        g.held(false)
        XCTAssertEqual(f.took(), "drop; tell 好👨‍👩‍👧a👍")
    }

    func testASlidePastWhatTheProxyShowsWaitsForIt() {
        // the paragraph before is not shown, and the app answers no move in time
        let f = Field("好👍\nb")
        let g = FieldGestures(f)
        f.late = ("b", "")
        g.held(true)
        g.moveCursor(-4)
        XCTAssertEqual(f.real, "好👍\n", "no further than shown")
        g.moveCursor(-1)
        XCTAssertEqual(f.real, "好👍\n", "not by the text the proxy shows no more")
        f.late = ("好👍\n", "b")
        g.moveCursor(-2)
        XCTAssertEqual(f.real, "好")
        // the proxy shows nothing before: one blind, through the emoji once it shows half of it
        let h = Field("a👍", "b")
        let gh = FieldGestures(h)
        h.late = ("", "b")
        gh.held(true)
        gh.moveCursor(-3)
        XCTAssertEqual(h.cursor, 2)
        h.late = ("a\u{FFFD}", "\u{FFFD}b")
        gh.moveCursor(-1)
        XCTAssertEqual(h.real, "a")
        gh.moveCursor(-1)
        XCTAssertEqual(h.real, "a", "the proxy still shows the move before")
        h.late = ("a", "👍b")
        gh.moveCursor(-1)
        XCTAssertEqual(h.real, "")
        gh.held(false)
        XCTAssertEqual(h.took(), "drop; tell ")
    }

    func testASlideWaitsForAProxyShowingSomeOfAlikeCharacters() {
        // the proxy shows this paragraph only
        let f = Field("好👍\n👍👍👍")
        let g = FieldGestures(f)
        f.late = ("👍👍👍", "")
        g.held(true)
        g.moveCursor(-3)
        XCTAssertEqual(f.real, "好👍\n")
        // it shows two of the three moves
        f.late = ("👍", "👍👍")
        g.moveCursor(-1)
        XCTAssertEqual(f.real, "好👍\n")
        f.late = ("", "👍👍👍")
        g.moveCursor(-1)
        XCTAssertEqual(f.real, "好👍")
        // let go waiting for the proxy at what it showed of the start: the engine reads the proxy's
        f.late = ("👍", "\n👍👍👍")
        g.moveCursor(-2)
        g.held(false)
        XCTAssertTrue(f.took().hasSuffix("tell"))
    }

    func testASlideWhereTheProxyShowsNothingStepsBlind() {
        let f = Field("abc")
        let g = FieldGestures(f)
        f.late = ("", "")
        g.held(true)
        g.moveCursor(-1)
        g.moveCursor(-1)
        g.moveCursor(-1)
        XCTAssertEqual(f.cursor, 0)
    }

    func testTheSlideMovesInWhatIsTyped() {
        let f = Field("ab", "c")
        let g = FieldGestures(f)
        f.typing = true
        g.held(true)
        g.moveCursor(-2)
        g.held(false)
        XCTAssertEqual(f.took(), "left; left")
        XCTAssertEqual(f.before, "ab")
        // English's word is in the field: left there, the cursor moved in it
        f.english = true
        g.held(true)
        g.moveCursor(-1)
        XCTAssertEqual(f.before, "a")
        XCTAssertEqual(f.took(), "drop")
    }

    // what waits for the app's answer holds the gestures weakly, as the keyboard does
    private var alive: [FieldGestures] = []

    private func gestures(_ f: Field) -> FieldGestures {
        alive.append(FieldGestures(f))
        return alive.last!
    }

    private func swiped(_ f: Field, _ steps: Int..., then: () -> Void = {}) -> String {
        let g = gestures(f)
        g.held(true)
        g.deleteBegin()
        steps.forEach(g.deleteMove)
        then()
        g.held(false)
        g.deleteEnd()
        return f.before!
    }

    func testBackspaceSwipedDeletesAtTheLift() {
        let f = Field("你好我👍", "后")
        XCTAssertEqual(swiped(f, -1, -1), "你好")
        XCTAssertEqual(f.took(), "hold 松手删除：👍; hold 松手删除：我👍; say -; drop; tell 你好")
        XCTAssertEqual(f.after, "后")
        XCTAssertEqual(swiped(f, -9), "")
        XCTAssertEqual(f.kept, "你好", "what it took, for 恢复")
    }

    func testASwipeTakenBackOrOnlyRightDeletesNothing() {
        XCTAssertEqual(swiped(Field("你好我们"), -2, 2), "你好我们")
        XCTAssertEqual(swiped(Field("你好我们"), 1), "你好我们")
        XCTAssertEqual(swiped(Field("你好我们"), 3, -1), "你好我")
    }

    func testAFieldChangedUnderTheSwipeKeepsItsText() {
        let f = Field("你好我们")
        XCTAssertEqual(swiped(f, -2) { f.move(by: -1) }, "你好我")
        XCTAssertEqual(f.after, "们")
        // the cursor between the two: what is before it still ends so
        let twice = Field("你好你好")
        XCTAssertEqual(swiped(twice, -2) { twice.move(by: -2) }, "你好")
        XCTAssertEqual(twice.after, "你好")
    }

    func testASwipeLetGoOfDeletesNothingAtItsLateLift() {
        let f = Field("你好我们")
        let g = FieldGestures(f)
        g.held(true)
        g.deleteBegin()
        g.deleteMove(-2)
        // another field starts before the lift is acted on
        g.cancel()
        g.held(false)
        g.deleteEnd()
        XCTAssertEqual(f.before, "你好我们")
    }

    // a chat's: ⌫ right after a name, or after the space that ends it, takes the @ and the name too
    private static func chat(_ b: String) -> String {
        guard let at = b.lastIndex(of: "@") else { return String(b.dropLast()) }
        let rest = b[b.index(after: at)...]
        let name = rest.last == " " ? rest.dropLast() : rest
        return name.contains(" ") ? String(b.dropLast()) : String(b[..<at])
    }

    // money as such a field spaces it: digits shift right, ¥0.00 when empty
    private static func money(_ b: String) -> String {
        let cents = Int(String(b.filter(\.isNumber).dropLast())) ?? 0
        return String(format: "¥%d.%02d", cents / 100, cents % 100)
    }

    // a chat whose names may hold spaces: ⌫ after a name, or after the space that ends it, takes the @ and the name
    private static func named(_ names: String...) -> (String) -> String {
        { b in
            for n in names {
                if b.hasSuffix("@" + n + " ") { return String(b.dropLast(n.count + 2)) }
                if b.hasSuffix("@" + n) { return String(b.dropLast(n.count + 1)) }
            }
            return String(b.dropLast())
        }
    }

    // the paragraph before the cursor, or the one before where this one is empty
    private static func paragraph(_ b: String) -> String {
        b.hasSuffix("\n") ? b : String(b.split(separator: "\n", omittingEmptySubsequences: false).last!)
    }

    func testANumberClearedLeavesNoLeadingZero() {
        for text in ["010 1234 5678", "0.5", "0"] {
            let f = Field(text)
            f.numbers = true
            gestures(f).command("clear")
            f.answerAll()
            XCTAssertEqual(f.before, "", text)
            XCTAssertEqual(f.took(), "drop; tell ; say 已清除 撤销", text)
        }
    }

    func testAClearOfAParagraphEndingInANameIsAllGone() {
        // the proxy shows the paragraph before once this one is gone
        for app in [Self.chat, { String($0.dropLast()) }] {
            let f = Field("上一段\n@张三 你好")
            f.shows = Self.paragraph
            f.app = app
            gestures(f).command("clear")
            f.answerAll()
            XCTAssertEqual(f.real, "上一段\n")
            XCTAssertEqual(f.took(), "drop; tell ; say 已清除 撤销")
        }
    }

    func testANameWithSpacesGoesOneAtATime() {
        let f = Field("前@张 三 你好")
        f.app = Self.named("张 三")
        _ = swiped(f, -4)
        f.answerAll()
        XCTAssertEqual(f.real, "前", "not what was before the name")
        // cleared across a paragraph the proxy did not show: none of it goes
        let g = Field("上一段\n@John Smith hi")
        g.shows = Self.paragraph
        g.app = Self.named("John Smith")
        gestures(g).command("clear")
        g.answerAll()
        XCTAssertEqual(g.real, "上一段\n")
        XCTAssertEqual(g.took(), "drop; tell ; say 已清除 撤销")
        // far from the @: together, up to the names' length from it
        let far = Field("@张三 " + String(repeating: "好", count: 40))
        far.app = Self.chat
        gestures(far).command("clear")
        far.answerAll()
        XCTAssertEqual(far.before, "")
        XCTAssertEqual(far.presses.first, 44 - BackspaceRun.name - 1)
    }

    func testLongRunsClearWithASlowProxy() {
        let card = Field("6222 0212 3456 7890 123")
        card.numbers = true
        card.answersLate = true
        gestures(card).command("clear")
        card.answerSlowly()
        XCTAssertEqual(card.before, "")
        XCTAssertTrue(card.took().hasSuffix("say 已清除 撤销"))
        let names = (1...8).map { "@友\($0) 明天见 " }.joined()
        let chat = Field(names)
        chat.app = Self.chat
        chat.answersLate = true
        gestures(chat).command("clear")
        chat.answerSlowly()
        XCTAssertEqual(chat.before, "")
        XCTAssertTrue(chat.took().hasSuffix("say 已清除 撤销"))
    }

    func testAClearStoppedByAMoveSaysSo() {
        let f = Field("a@b.com")
        let g = gestures(f)
        g.command("clear")
        f.answer()
        g.stop(moved: true)
        f.answerAll()
        XCTAssertEqual(f.took(), "drop; forget; tell; say 没能全部清除")
    }

    func testASlideGoesOnWhereTheProxyCutsBothSides() {
        let f = Field("abcdefgh", "ijklmn")
        f.window = 3
        let g = FieldGestures(f)
        g.held(true)
        g.moveCursor(-3)
        XCTAssertEqual(f.real, "abcde")
        g.moveCursor(-1)
        XCTAssertEqual(f.real, "abcd", "the proxy's window moved with the cursor")
        g.moveCursor(-2)
        XCTAssertEqual(f.real, "ab")
        // the text changed under the slide: on blind, never stuck
        let h = Field("abcdefgh", "ijklmn")
        h.late = ("fgh", "ijk")
        let gh = FieldGestures(h)
        gh.held(true)
        gh.moveCursor(-3)
        h.late = ("xyz", "uvw")
        gh.moveCursor(-1)
        XCTAssertEqual(h.real, "abcd")
        gh.moveCursor(-1)
        XCTAssertEqual(h.real, "abc")
    }

    func testASlideWaitsWhereTheProxyCuttingBothSidesShowsSomeOfTheMoves() {
        let f = Field("abcdefgh", "ijklmn")
        f.window = 3
        let g = FieldGestures(f)
        g.held(true)
        g.moveCursor(-3)
        // the proxy shows two of the three moves
        f.late = ("def", "ghi")
        g.moveCursor(-1)
        XCTAssertEqual(f.real, "abcde", "not a blind step after the old text")
        f.late = nil
        g.moveCursor(-1)
        XCTAssertEqual(f.real, "abcd")
    }

    func testANumberSwipedOverNoDigitTakesIt() {
        for (text, steps, left) in [("12.", -1, "12"), ("12.3", -2, "12")] {
            let f = Field(text)
            f.numbers = true
            _ = swiped(f, steps)
            f.answerAll()
            XCTAssertEqual(f.before, left, text)
            XCTAssertEqual(f.kept, String(text.dropFirst(left.count)), "what 恢复 puts back is what went")
        }
        // a space the field puts between digits stays (its app may take a digit with it)
        let card = Field("1234 5")
        card.numbers = true
        _ = swiped(card, -2)
        card.answerAll()
        XCTAssertEqual(card.before, "1234 ")
    }

    func testOnlyZerosLeftWaitForASlowProxy() {
        for text in ["00852 1234 5678", "0.05"] {
            let f = Field(text)
            f.numbers = true
            f.answersLate = true
            gestures(f).command("clear")
            // the proxy shows the keyboard's own Backspace after two waits in vain
            for _ in 0..<1000 where f.waits {
                f.tick()
                f.tick()
                f.answer()
            }
            XCTAssertEqual(f.before, "", text)
            XCTAssertTrue(f.took().hasSuffix("say 已清除 撤销"), text)
        }
    }

    func testWhatAnAppMayDeleteMoreOfGoesOneAtATime() {
        let at = Field("明天开会@张三 ")
        at.app = Self.chat
        _ = swiped(at, -4)
        at.answerAll()
        XCTAssertEqual(at.before, "明天开会")
        XCTAssertEqual(at.presses, [1], "the name with its @ at the space after it")
        let card = Field("1234 5")
        card.numbers = true
        XCTAssertEqual(swiped(card, -2), "1234 ")
        card.answerAll()
        XCTAssertEqual(card.before, "1234 ", "the digits it was to take")
        let plain = Field("你好吗")
        XCTAssertEqual(swiped(plain, -2), "你")
        XCTAssertEqual(plain.presses, [2])
        // the space after a name, also where the name is not taken
        let after = Field("前@张三 你好")
        after.app = Self.chat
        _ = swiped(after, -3)
        after.answerAll()
        XCTAssertEqual(after.before, "前", "not what was before the name")
        XCTAssertEqual(after.presses, [1, 1, 1], "within a name's length of the @")
    }

    func testAClearOneAtATimeSays恢复OnlyOnceAllIsGone() {
        // the field spaces the number anew at each press
        let f = Field("¥12.34")
        f.numbers = true
        f.app = Self.money
        let g = FieldGestures(f)
        g.command("clear")
        XCTAssertFalse(f.took().contains("say"), "said once the run is over")
        f.answerAll()
        XCTAssertEqual(f.before, "¥0.00")
        XCTAssertEqual(f.took(), "tell ; say 已清除 撤销")
        // an app that takes no Backspace: given up, nothing to put back twice
        let stuck = Field("a@b.com")
        stuck.app = { $0 }
        gestures(stuck).command("clear")
        stuck.answerAll()
        XCTAssertEqual(stuck.presses, [1])
        XCTAssertEqual(stuck.took(), "drop; forget; tell; say 没能全部清除")
        // the app rewrites what is before: stopped there
        let rewritten = Field("x@y")
        rewritten.app = { _ in "z" }
        gestures(rewritten).command("clear")
        rewritten.answerAll()
        XCTAssertEqual(rewritten.took(), "drop; forget; tell; say 没能全部清除")
    }

    // @Uat("TB-07")
    func testNothingGoesThat撤销CannotGiveBack() {
        let f = Field("前\u{FFFC}二三")
        let g = FieldGestures(f)
        g.command("clear")
        XCTAssertEqual(f.before, "前\u{FFFC}", "up to the picture")
        XCTAssertTrue(f.took().hasSuffix("say 已清除 撤销"))
        g.command("restore")
        XCTAssertEqual(f.before, "前\u{FFFC}二三")
        g.deleteBegin()
        g.deleteMove(-4)
        g.deleteLines(-1)
        g.deleteEnd()
        XCTAssertEqual(f.before, "前\u{FFFC}")
        XCTAssertEqual(f.kept, "二三")
        _ = f.took()
        g.command("clear")
        XCTAssertEqual(f.took(), "drop; say 没有清除，光标前是图片或特殊内容")
        g.deleteBegin()
        g.deleteMove(-1)
        g.deleteEnd()
        XCTAssertTrue(f.took().hasSuffix("say 没有删除，光标前是图片或特殊内容"))
        g.deleteBegin()
        g.deleteMove(-1)
        g.deleteMove(2)
        g.deleteEnd()
        XCTAssertTrue(f.took().hasSuffix("say -"), "taken back")
        XCTAssertEqual(f.before, "前\u{FFFC}")
        // a selection the proxy shows in part
        let long = Field("前")
        long.selected = String(repeating: "字", count: 400)
        let h = FieldGestures(long)
        h.deleteBegin()
        h.deleteMove(-1)
        h.deleteEnd()
        XCTAssertTrue(long.took().hasSuffix("say 没有删除，字都还在"))
        XCTAssertEqual(long.presses, [])
    }

    // @Uat("TB-07")
    func testWhatARunGivenUpTookIsKept() {
        for shows in [nil, { (all: String) in String(all.suffix(7)) }] {
            var left = 2
            let f = Field("一二a@b.com")
            f.shows = shows
            f.app = { before in
                left -= 1
                return left >= 0 ? String(before.dropLast()) : before
            }
            let g = FieldGestures(f)
            g.command("clear")
            f.answerAll()
            XCTAssertNotEqual(f.real, "一二a@b.com")
            XCTAssertTrue(f.took().hasSuffix("say 没能全部清除 撤销"))
            XCTAssertEqual(f.real + (f.kept ?? ""), "一二a@b.com")
        }
    }

    func testANameAloneInTheFieldTakenWholeIsKept() {
        for asNil in [false, true] {
            let f = Field("@张三 ")
            f.nilWhenEmpty = asNil
            f.app = { _ in "" }
            let g = FieldGestures(f)
            g.deleteBegin()
            g.deleteMove(-1)
            g.deleteEnd()
            f.answerAll()
            XCTAssertEqual(f.real, "")
            XCTAssertEqual(f.kept, "@张三 ", "shown as nil: \(asNil)")
        }
    }

    func testOnlyTheTextNearAnAtWaitsForTheApp() {
        let f = Field("@张三 " + String(repeating: "好", count: 300))
        f.app = Self.chat
        f.answersLate = true
        let g = FieldGestures(f)
        g.command("clear")
        let together = 304 - BackspaceRun.name - 1
        XCTAssertEqual(f.presses, [together])
        // its time over before the app answers: nothing more goes
        f.tick()
        XCTAssertEqual(f.presses, [together])
        f.answerAll()
        XCTAssertEqual(f.before, "")
        // the name's length one at a time, the space after the name taking it
        XCTAssertEqual(f.presses, [together] + Array(repeating: 1, count: BackspaceRun.name - 2))
        XCTAssertTrue(f.took().hasSuffix("say 已清除 撤销"))
    }

    func testARunStopsWithItsField() {
        let f = Field("a@b.com")
        let g = FieldGestures(f)
        g.command("clear")
        f.answer()
        XCTAssertEqual(f.before, "a@b.c")
        // another field with the same text
        g.stop()
        f.units = Array("a@b.com".utf16)
        f.cursor = f.units.count
        f.answerAll()
        XCTAssertEqual(f.before, "a@b.com")
        XCTAssertFalse(f.took().contains("say"))
    }

    func testTheNextGoesBeforeWhatWaitedOnceTheAppAnswers() {
        let t = ProxyTurn()
        var did: [String] = []
        t.next(within: 10) { did.append("next") }
        t.run { did.append("key") }
        XCTAssertEqual(did, [])
        t.willChange()
        t.didChange()
        t.goOn()
        XCTAssertEqual(did, ["next", "key"])
        let untold = expectation(description: "the app tells nothing")
        t.next(within: 0.05) { untold.fulfill() }
        wait(for: [untold], timeout: 2)
    }

    // @Uat("KB-520")
    func testTheWholeFieldIsTakenOnceThePasteboardHasIt() {
        let f = Field("第一段。\n第二", "段\n😀")
        f.window = 3
        let g = FieldGestures(f)
        g.command("copy")
        XCTAssertNil(f.clipboard, "nothing before the app told")
        f.answerSlowly()
        XCTAssertEqual(f.clipboard, "第一段。\n第二段\n😀")
        XCTAssertEqual(f.real, "第一段。\n第二", "the cursor where it was")
        XCTAssertTrue(f.took().hasSuffix("say 已复制"))
        f.clipboard = nil
        g.command("cut")
        f.answerSlowly()
        XCTAssertEqual(f.clipboard, "第一段。\n第二段\n😀")
        XCTAssertEqual(f.units, [])
        XCTAssertTrue(f.took().hasSuffix("tell ; say 已剪切"))
        g.command("cut")
        XCTAssertEqual(f.took(), "drop; say 没有内容可以剪切")
        g.command("copy")
        XCTAssertEqual(f.took(), "drop; say 没有内容可以复制")
    }

    // @Uat("KB-520")
    func testWhatIsNotKnownWholeIsLeftAlone() {
        // the pasteboard goes away, the user taps, the app has a picture there, or shows no answer
        for how in 0..<4 {
            let f = Field(how == 2 ? "字\u{FFFC}" : "字字", "后")
            let g = FieldGestures(f)
            f.late = how == 3 ? ("字字", "后") : nil
            g.command("cut")
            if how == 1 {
                f.tick()
                g.stop(moved: true)
            }
            if how == 0 { f.access = false }
            for _ in 0..<200 where f.waits { f.tick() }
            XCTAssertEqual(f.units.count, 3, "\(how)")
            XCTAssertNil(f.clipboard)
            XCTAssertTrue(f.took().hasSuffix(how == 0 ? "tell" : "say 没有剪切，字都还在"), "\(how)")
            XCTAssertEqual(f.presses, [])
        }
        let secret = Field("密码")
        secret.password = true
        secret.selected = "密码"
        for c in ["copy", "cut", "copy_selected"] { FieldGestures(secret).command(c) }
        XCTAssertNil(secret.clipboard)
        XCTAssertFalse(secret.waits)
        XCTAssertEqual(secret.took(), "")
        let closed = Field("字")
        closed.access = false
        FieldGestures(closed).command("cut")
        XCTAssertEqual(closed.took(), "say 要在系统设置里给键盘「允许完全访问」才能复制")
        let refused = Field("字")
        refused.selected = "字"
        refused.refuses = true
        FieldGestures(refused).command("cut")
        XCTAssertEqual(refused.took(), "say 没有剪切，字都还在")
        // a long selection's middle is not shown
        let page = Field("")
        page.selected = String(repeating: "字", count: 400)
        FieldGestures(page).command("cut")
        XCTAssertEqual(page.took(), "say 没有剪切，字都还在")
        XCTAssertEqual(page.presses, [])
    }

    func testAPagesOwnSpaceIsNoText() {
        for (shown, sure) in [("\n 第二段", "第二段"), ("\n 第", "第"), ("\n ", "\n"), ("\n第二段", "\n第二段"), (" 第", " 第"), ("", "")] {
            XCTAssertEqual(FieldGestures.sure(shown), sure)
        }
        XCTAssertNil(FieldGestures.sure(nil))
    }

    // @Uat("TB-07")
    func testAClearAtTheStartTakesWhatFollows() {
        let f = Field("", "一句。\n两句")
        let g = FieldGestures(f)
        g.command("clear")
        f.answerSlowly()
        XCTAssertEqual(f.units, [])
        XCTAssertEqual(f.took(), "drop; tell ; say 已清除 撤销")
        g.command("restore")
        XCTAssertEqual(f.before, "", "the cursor before it again")
        XCTAssertEqual(f.after, "一句。\n两句")
        for how in 0..<2 {
            let f = Field("", how == 0 ? "一\u{FFFC}二" : String(repeating: "字", count: 30_000))
            let g = FieldGestures(f)
            g.command("clear")
            f.answerSlowly()
            let took = f.took()
            XCTAssertTrue(took.hasSuffix("say 没有清除，字都还在"), "\(how) \(took)")
            XCTAssertEqual(f.presses, [])
        }
        let empty = Field("")
        FieldGestures(empty).command("clear")
        XCTAssertEqual(empty.took(), "drop")
    }

    // @Uat("TB-28")
    func testLines() {
        let f = Field("第一行字\n二\n第三", "行")
        let g = FieldGestures(f)
        g.held(true)
        for (lines, at) in [(-1, "第一行字\n二"), (-1, "第一"), (-1, "第一"), (2, "第一行字\n二\n第三"), (1, "第一行字\n二\n第三")] {
            g.moveLines(lines, edge: false)
            f.answerSlowly()
            XCTAssertEqual(f.real, at)
        }
        // on from there by characters
        g.moveCursor(-1)
        XCTAssertEqual(f.real, "第一行字\n二\n第")
        g.held(false)
        g.moveLines(1, edge: true)
        f.answerSlowly()
        XCTAssertEqual(f.after, "")
        // ⌫'s swipe, over the lines shown
        _ = f.took()
        g.deleteBegin()
        g.deleteMove(-1)
        g.deleteLines(-1)
        XCTAssertTrue(f.took().hasSuffix("hold 松手删除：⏎第三行"), "two characters in line three, one in line two")
        g.deleteLines(1)
        g.deleteEnd()
        XCTAssertEqual(f.real, "第一行字\n二\n第")
    }

    func testCommands() {
        let f = Field("前文")
        let g = FieldGestures(f)
        g.command("copy_selected")
        XCTAssertEqual(f.took(), "say 没有内容可以复制")
        XCTAssertNil(f.clipboard)
        f.selected = "文"
        f.access = false
        _ = f.took()
        g.command("cut")
        XCTAssertEqual(f.took(), "say 要在系统设置里给键盘「允许完全访问」才能复制", "nothing deleted that was not copied")
        f.access = true
        g.command("cut")
        XCTAssertEqual(f.clipboard, "文")
        f.selected = "前"
        _ = f.took()
        g.command("copy")
        XCTAssertEqual(f.took(), "say 已复制")
        // pinyin on the bar stays as the selection is cut
        f.typing = true
        g.command("cut")
        XCTAssertEqual(f.took(), "say 已剪切")
        XCTAssertTrue(f.typing)
        f.selected = ""
        let empty = Field("")
        empty.typing = true
        FieldGestures(empty).command("paste")
        XCTAssertEqual(empty.took(), "say 没有可粘贴的文字，或没开「允许完全访问」", "what is typed stays where nothing goes in")
        g.command("paste")
        XCTAssertEqual(f.took(), "commit", "what is typed goes in first")
        XCTAssertEqual(f.before, "前")
        g.command("clear")
        XCTAssertEqual(f.before, "")
        XCTAssertEqual(f.took(), "drop; tell ; say 已清除 撤销")
        g.command("restore")
        XCTAssertEqual(f.before, "前")
        _ = f.took()
        g.command("restore")
        XCTAssertEqual(f.took(), "say 没有可恢复的内容")
        f.typing = true
        g.command("clear")
        XCTAssertEqual(f.took(), "clearTyped; say 已清除 撤销")
        g.command("restore")
        XCTAssertEqual(f.took(), "retype; say -")
        XCTAssertEqual(f.before, "前")
        // nothing kept: no 撤销 offered
        f.unkept = true
        f.typing = false
        g.command("clear")
        XCTAssertEqual(f.took(), "drop; tell ; say 已清除")
    }

    func testSettings() throws {
        let name = "key-settings-test"
        let store = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { store.removePersistentDomain(forName: name) }
        XCTAssertEqual(KeySettings(store), KeySettings())
        store.set(450, forKey: "keyboard_long_press_delay")
        store.set(false, forKey: "swipe_down")
        store.set("Glide", forKey: "key_drawing")
        store.set("Enabled", forKey: "haptic_on_keypress")
        let s = KeySettings(store)
        XCTAssertEqual(s.longPressMs, 450)
        XCTAssertTrue(s.up && !s.down && s.glide)
        XCTAssertNil(s.strokeLift)
        store.set("StrokeFilter", forKey: "key_drawing")
        XCTAssertEqual(KeySettings(store).strokeLift, "Medium")
        store.set("High", forKey: "stroke_lift")
        XCTAssertEqual(KeySettings(store).strokeLift, "High")
        XCTAssertTrue(s.guardTyping && !s.plainKeys)
        store.set(false, forKey: "swipe_guard_typing")
        store.set(true, forKey: "stroke_plain_keys")
        XCTAssertTrue(!KeySettings(store).guardTyping && KeySettings(store).plainKeys)
        XCTAssertEqual(clockNow(Date(timeIntervalSince1970: 0), TimeZone(secondsFromGMT: 3600)!), 19_700_101_010_000)
        XCTAssertEqual(s.haptic, .enabled)
        store.set(5, forKey: "keyboard_long_press_delay")
        XCTAssertEqual(KeySettings(store).longPressMs, 300)
        XCTAssertEqual(s.doubleSpace, "Off")
        store.set("Comma", forKey: "double_space")
        XCTAssertEqual(KeySettings(store).doubleSpace, "Comma")
    }
}
