import XCTest

/// TypingUITests' tests of what the app does to its field under the keyboard (a tap moving the cursor, a selection, a
/// message sent, its return key), in the harness: Rust's field windows (SILENT_MS and the rest) go by the harness's clock as Swift's
/// timers do. Each still asserts what it did there.
final class EditingHarnessTests: HarnessCase {
    func wait(_ text: String, _ note: String = "") {
        let there = Expect(predicate: NSPredicate(format: "value == %@", text), object: field)
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "\(note): \(fieldText()), not \(text)")
    }

    private func waitBarEmpty(_ note: String) {
        let gone = Expect(predicate: NSPredicate(format: "exists == false"), object: app.buttons["cand-0"])
        XCTAssertEqual(waiter([gone], timeout: 5), .completed, note)
        XCTAssertEqual(preedit, "", note)
    }

    private func waitFirst(_ text: String) {
        let there = Expect(predicate: NSPredicate(format: "label == %@", text), object: app.buttons["cand-0"])
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "first: \(app.buttons["cand-0"].label), not \(text)")
    }

    /// The app's 清空 button (a message sent): its field set empty.
    private func clearField() {
        h.proxy.appSets("")
        h.settle()
        h.advance(0.3)
    }

    /// A tap in the field puts the cursor at [at] (UTF-16), as iOS puts it at a word's edge.
    private func tapField(at: Int) {
        h.proxy.tapCursor(at: at)
        h.settle()
        h.advance(0.3)
    }

    /// Enter follows the field's return key: its label (VoiceOver's, the scene's returnLabel). Its icon is
    /// TypingUITests.test8ReturnKey's screenshot.
    // @From("test8ReturnKey")
    func test8ReturnKey() throws {
        try launch(level: nil, ["-submitLabel", "search"])
        // the keyboard is drawn before it is told the field: the label comes with the next scene
        let search = Expect(predicate: NSPredicate(format: "label == '搜索'"), object: app.buttons["key-enter"])
        XCTAssertEqual(waiter([search], timeout: 5), .completed, app.buttons["key-enter"].label)
        step("17-return-search")
        try launch()
        XCTAssertEqual(app.buttons["key-enter"].label, "换行")
    }

    /// A tap in the field moves the cursor away from what is typed: the pinyin and candidates are dropped.
    // @From("test3Cursor")
    func test3Cursor() throws {
        try launch()
        type("nihao")
        app.buttons["key-space"].tap()
        type("ni")
        XCTAssertEqual(preedit, "ni")
        step("06-composing")
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.5)).tap()
        waitBarEmpty("the cursor moved")
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(fieldText(), "你好", "nothing of the dropped pinyin in the field")
        step("07-cursor-moved")
        // typing goes on at the new place
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
    }

    /// The cursor put among the text by a tap mid-word, the pinyin left behind; then typed and deleted there.
    // @From("testEditMidWord")
    func testEditMidWord() throws {
        try launch(["-text", "mmmmmmmm mmmmmmmm"])
        type("ni")
        // iOS puts a tap's cursor at a word's edge: before the second word
        tapField(at: 9)
        waitBarEmpty("the tap left the pinyin")
        XCTAssertEqual(fieldText(), "mmmmmmmm mmmmmmmm")
        type("nihao")
        app.buttons["key-space"].tap()
        let typed = fieldText()
        XCTAssertTrue(typed.contains("你好"), typed)
        XCTAssertFalse(typed.hasSuffix("你好"), "typed at the tap: \(typed)")
        // predictions follow its own commit: not taken for a move
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        // the first Backspace may only close the predictions
        for _ in 0..<3 where fieldText() == typed { app.buttons["key-backspace"].tap() }
        wait(typed.replacingOccurrences(of: "你好", with: "你"), "one character at the cursor")
        step("18-edit-mid-word")
    }

    /// A selected word typed over, then one deleted.
    // @From("testEditSelection")
    func testEditSelection() throws {
        try launch(["-text", "abcdefgh"])
        // a double tap on the word
        h.proxy.select(NSRange(location: 0, length: 8))
        h.settle()
        step("19-edit-selected")
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好", "typed over the selection")
        try launch(["-text", "abcdefgh"])
        h.proxy.select(NSRange(location: 0, length: 8))
        h.settle()
        app.buttons["key-backspace"].tap()
        // an empty field's value is its placeholder
        wait("在这里打字", "the selection deleted")
    }

    /// The app clears its field under the keyboard (a message sent): what was typed for it goes, the next text is whole.
    // @From("testEditCleared")
    func testEditCleared() throws {
        try launch(["-fieldTests", "YES"])
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好")
        type("ni")
        clearField()
        waitBarEmpty("cleared")
        wait("在这里打字", "nothing but the placeholder")
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好", "typed after the clearing")
    }

    /// 🌐 to English: its corrections at Space, ⌫ taking one back, capitals at a sentence's start; and back, what is
    /// typed going in.
    // @From("testEnglish")
    func testEnglish() throws {
        try launch()
        type("ni")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "英文")
        wait("ni", "the pinyin went in as letters")
        for _ in 0..<2 { app.buttons["key-backspace"].tap() }
        wait("在这里打字", "deleted")
        // the field's start: a capital by itself, the rest small
        type("teh")
        app.buttons["key-space"].tap()
        wait("The ")
        app.buttons["key-backspace"].tap()
        wait("Teh", "the correction taken back")
        step("30-english-undone")
        app.buttons["key-space"].tap()
        type("is")
        app.buttons["key-period"].tap()
        wait("Teh is. ")
        type("a")
        step("31-english-sentence")
        app.buttons["key-space"].tap()
        wait("Teh is. A ")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "拼音")
        type("nihao")
        waitFirst("你好")
        app.buttons["key-space"].tap()
        wait("Teh is. A 你好")
    }

    /// A web page's field that is full tells nothing of the letters it refuses: what the keyboard then takes back by itself
    /// (a correction, its undo, a glide's other word, a pair's space, 重输) was never there, and the user's text stays.
    // @Uat("EN-61")
    func testFullPage() throws {
        let old = "older words "
        try launch(methods: "keyboard-us,engine-pinyin", options: "double_space=FullStop,key_drawing=Glide")
        for (text, room) in [(old, old.count), (old, old.count + 1)] {
            let full = { (typed: String) in String((text + typed).prefix(room)) }
            for (typed, keys) in [("teh", ["space"]), ("teh", ["comma"]), ("teh", ["lang", "lang"]), ("", ["space", "space"])]
                where room == text.count || !typed.isEmpty {
                page(text, room: room)
                type(typed)
                h.settle()
                for k in keys { app.buttons["key-\(k)"].tap() }
                h.settle()
                XCTAssertEqual(fieldText(), full(typed + " "), "\(typed) \(keys)")
            }
            page(text, room: room)
            type("hel")
            XCTAssertTrue(candidate("help").waitForExistence(timeout: 5))
            candidate("help").tap()
            h.settle()
            XCTAssertEqual(fieldText(), full("h"), "a candidate")
        }
    }

    /// The same page with room: corrected and taken back as in any other field, the cursor where it was after each look.
    // @Uat("EN-61")
    func testPageWithRoom() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "double_space=FullStop")
        page("older words ", room: 99)
        type("teh")
        app.buttons["key-space"].tap()
        wait("older words the ")
        app.buttons["key-backspace"].tap()
        wait("older words teh")
        app.buttons["key-space"].tap()
        h.advance(1)
        app.buttons["key-comma"].tap()
        wait("older words teh, ")
        type("ok")
        for _ in 0..<2 { app.buttons["key-space"].tap() }
        wait("older words teh, ok. ")
    }

    /// A page's cursor goes over an emoji in one step: back where it was after each look, and ⌫ takes the emoji.
    // @Uat("EN-61")
    func testPageEndingInAnEmoji() throws {
        try launch(methods: "keyboard-us,engine-pinyin")
        for last in ["😀", "👨‍👩‍👧", "🇨🇳"] {
            let text = "older " + last
            page(text, room: text.utf16.count)
            type("teh")
            app.buttons["key-space"].tap()
            h.settle()
            XCTAssertEqual(fieldText(), text)
            app.buttons["key-backspace"].tap()
            h.settle()
            XCTAssertEqual(fieldText(), "older ", last)
        }
    }

    /// An app that lets the cursor nowhere: nothing is deleted there, and after two looks in vain no key waits for a third.
    // @Uat("EN-61")
    func testAnAppThatHoldsTheCursor() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "double_space=FullStop,english_auto_caps=false")
        h.otherField { $0.holdsCursor = true }
        h.advance(1)
        for word in ["teh ", "teh teh "] {
            type("teh")
            app.buttons["key-space"].tap()
            h.settle()
            XCTAssertEqual(fieldText(), String(word.dropLast()), "the space waits for the look")
            h.advance(0.5)
            XCTAssertEqual(fieldText(), word)
        }
        h.advance(1)
        let moves = h.proxy.calls.filter { $0.hasPrefix("move") }.count
        type("teh")
        for _ in 0..<2 { app.buttons["key-space"].tap() }
        h.settle()
        XCTAssertEqual(fieldText(), "teh teh teh  ")
        XCTAssertEqual(h.proxy.calls.filter { $0.hasPrefix("move") }.count, moves)
        type("teh")
        XCTAssertTrue(candidate("the").waitForExistence(timeout: 5))
        candidate("the").tap()
        h.settle()
        XCTAssertEqual(fieldText(), "teh teh teh  teh")
        XCTAssertFalse(candidate("the").exists, "nothing to tap in vain")
    }

    /// The keyboard goes in the middle of a look: the cursor back where it was, but not while UIKit is at the proxy.
    func testGoneDuringALook() throws {
        for telling in [false, true] {
            try launch(methods: "keyboard-us,engine-pinyin", options: "english_auto_caps=false")
            h.advance(1)
            type("teh")
            let c = try XCTUnwrap(h.controller), before = h.proxy.calls.count
            let moves = { Array(self.h.proxy.calls.dropFirst(before)) }
            // the look begun, nothing told yet
            c.gesture(.method("engine-pinyin"))
            XCTAssertEqual(moves(), ["move -1"])
            if telling { c.textWillChange(nil) }
            c.viewWillDisappear(false)
            c.viewDidDisappear(false)
            if telling {
                XCTAssertEqual(moves(), ["move -1"], "between textWillChange and textDidChange")
                c.textDidChange(nil)
            }
            XCTAssertEqual(moves(), ["move -1", "move 1"], "\(telling)")
        }
    }

    /// Control Centre or an alert comes over the keyboard in the middle of a look: the space goes in once, the cursor after
    /// it. The app gone to the background: not at all, the cursor back.
    // @Uat("LC-42")
    func testCoveredDuringALook() throws {
        for background in [false, true] {
            try launch(methods: "keyboard-us,engine-pinyin", options: "english_auto_caps=false")
            h.advance(1)
            type("teh")
            let before = h.proxy.calls.count
            h.controller.press(KeyPress(name: "space", plain: "space"))
            XCTAssertEqual(Array(h.proxy.calls.dropFirst(before)), ["move -1"])
            NotificationCenter.default.post(name: .NSExtensionHostWillResignActive, object: nil)
            if background { NotificationCenter.default.post(name: .NSExtensionHostDidEnterBackground, object: nil) }
            h.settle()
            h.uncovered()
            h.advance(1)
            XCTAssertEqual(fieldText(), background ? "teh" : "the ")
            XCTAssertEqual(h.proxy.documentContextAfterInput ?? "", "")
        }
    }

    /// The cursor goes to another field in the middle of a look, the keyboard not told yet as it leaves or as the wait is
    /// over: nothing of the look is done there.
    func testAnotherFieldDuringALook() throws {
        for leaves in [true, false] {
            try launch(methods: "keyboard-us,engine-pinyin", options: "english_auto_caps=false")
            h.advance(1)
            type("teh")
            h.proxy.holdsCursor = true
            h.controller.press(KeyPress(name: "space", plain: "space"))
            h.proxy.another(text: "别的")
            let before = h.proxy.calls.count
            if leaves { h.controller.viewWillDisappear(false) } else { h.advance(0.5) }
            XCTAssertEqual(Array(h.proxy.calls.dropFirst(before)), [], "leaves \(leaves)")
            XCTAssertEqual(fieldText(), "别的")
        }
    }

    /// A lone i goes in as I, whichever way the input method is switched.
    func testALoneISwitchedAway() throws {
        let ways: [(String, () -> Void)] = [
            ("🌐", { self.app.buttons["key-lang"].tap() }),
            ("a gesture", { self.h.controller.gesture(.method("engine-pinyin")) }),
            ("the picker", {
                self.h.controller.gesture(.command("choose_input_method"))
                self.app.buttons["pick-engine-pinyin"].tap()
            }),
        ]
        for (name, act) in ways {
            try launch(methods: "keyboard-us,engine-pinyin", options: "english_auto_caps=false")
            h.advance(1)
            type("i")
            act()
            // what the app tells of the look, before the wait for it is over
            h.settle()
            XCTAssertEqual(fieldText(), "I", name)
        }
    }

    /// Another field, a web page's: it has [text] and holds [room].
    private func page(_ text: String, room: Int) {
        h.otherField(text: text) { $0.room = room }
        // the field's start over
        h.advance(1)
    }

    /// The word typed in English is in the field when another takes the cursor. There the app's page that hid the
    /// keyboard was opened; here the keyboard is put away and shown again, the tap on the field putting the cursor.
    // @From("testEnglishLeft")
    func testEnglishLeft() throws {
        try launch(methods: "keyboard-us,engine-pinyin")
        type("hello")
        wait("Hello", "shown in the field")
        // a digit held for goes after it
        app.buttons["key-t"].press(forDuration: 1)
        wait("Hello5")
        type("wor")
        wait("Hello5wor")
        h.hide()
        wait("Hello5wor", "the keyboard hidden half way")
        h.show()
        // the tap at the field's end: there the UI test's could land at either end, here it is the end
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.98, dy: 0.5)).tap()
        type("a")
        XCTAssertEqual(fieldText(), "Hello5wora")
    }

    /// The app clears its field half way through a word (a message sent): the next word is its own. A candidate and a
    /// prediction go in; a capital again after the symbols; pinyin left half typed after a commit goes in.
    // @From("testEnglishSent")
    func testEnglishSent() throws {
        try launch(["-fieldTests", "YES", "-sendAt", "no"], methods: "keyboard-us,engine-pinyin")
        type("no")
        type("thing")
        app.buttons["key-space"].tap()
        wait("Thing ", "not Nothing")
        type("hel")
        XCTAssertTrue(candidate("help").waitForExistence(timeout: 5), app.debugDescription)
        candidate("help").tap()
        wait("Thing help ")
        let next = app.buttons["cand-0"]
        XCTAssertTrue(next.waitForExistence(timeout: 5), "no predictions")
        let word = next.label
        next.tap()
        wait("Thing help \(word) ", "the prediction")
        clearField()
        wait("在这里打字")
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForNonExistence(timeout: 5))
        app.buttons["key-back"].tap()
        type("a")
        wait("A", "a sentence's start after the symbols")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "拼音")
        type("nihao")
        app.buttons["key-space"].tap()
        wait("A你好")
        // told of the cursor where it is already
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.97, dy: 0.5)).tap()
        type("ni")
        app.buttons["key-lang"].tap()
        wait("A你好ni", "the pinyin went in as letters")
    }
}
