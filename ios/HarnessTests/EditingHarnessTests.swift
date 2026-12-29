import XCTest

/// TypingUITests' tests of what the app does to its field under the keyboard (a tap moving the cursor, a selection, a
/// message sent, its return key), in the harness: Rust's field windows (SILENT_MS and the rest) go by the harness's clock as Swift's
/// timers do. Each still asserts what it did there.
final class EditingHarnessTests: HarnessCase {
    func wait(_ text: String, _ note: String = "") {
        let there = Expect(predicate: NSPredicate(format: "value == %@", text), object: field)
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "\(note): \(fieldText()), not \(text)")
    }

    private var notice: String { app.staticTexts["notice"].exists ? app.staticTexts["notice"].label : "" }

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
    // @Uat("EN-63")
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
    // @Uat("EN-63")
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
    // @Uat("EN-63")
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
    // @Uat("EN-63")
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
            ("中英切换", { self.h.controller.gesture(.command("switch_language")) }),
            ("切到拼音", { self.h.controller.gesture(.command("im_pinyin")) }),
            ("the space bar held, the next", { self.h.controller.gesture(.spaceHeld("Enumerate")) }),
            ("the space bar held, the first", { self.h.controller.gesture(.spaceHeld("ToggleActivate")) }),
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

    /// 删除前一个词 and 清除 on a full page count what it has, not the letters it refused.
    // @Uat("EN-63")
    func testCommandsOnAFullPage() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_auto_caps=false")
        let old = "older words "
        page(old, room: old.count)
        h.controller.gesture(.command("delete_word"))
        h.advance(1)
        XCTAssertEqual(fieldText(), "older ")
        for (command, left) in [("delete_word", "older "), ("clear", old)] {
            page(old, room: old.count)
            type("teh")
            h.settle()
            h.controller.gesture(.command(command))
            // what the app tells of the look, before the wait for it is over
            h.settle()
            XCTAssertEqual(fieldText(), left, command)
        }
        // an app that answers no look: the word stays, and is not typed again
        h.otherField { $0.holdsCursor = true }
        h.advance(1)
        type("teh")
        for command in ["clear", "restore"] {
            h.controller.gesture(.command(command))
            h.advance(1)
            XCTAssertEqual(fieldText(), "teh", command)
        }
    }

    /// A word picked from the whole list takes the typed one's place as from the bar: after a look, where the app has it.
    // @Uat("EN-63")
    func testAWordPickedFromTheWholeList() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_auto_caps=false")
        let old = "older words "
        for room in [nil, 99, old.count] {
            if let room { page(old, room: room) } else { h.otherField() }
            h.advance(1)
            type("teh")
            app.buttons["expand"].tap()
            let first = app.cells["expanded-0"]
            XCTAssertTrue(first.waitForExistence(timeout: 5), app.debugDescription)
            let word = first.label
            XCTAssertFalse(word.hasPrefix("teh"), word)
            first.tap()
            h.settle()
            let there = room == nil ? word + " " : room == old.count ? old : old + word + " "
            XCTAssertEqual(fieldText(), there, "\(word) \(room ?? 0)")
        }
    }

    /// What replaces text in the field has no 上屏 in its menu when held: only the bar and the whole list pick it.
    func testWhatReplacesTextIsNotPickedFromAMenu() throws {
        try launch(methods: "keyboard-us,engine-wubi", options: "english_auto_caps=false")
        type("teh")
        candidate("the").press(forDuration: 1)
        XCTAssertFalse(app.buttons["card-commit"].exists || app.buttons["card-open"].exists, app.debugDescription)
        h.otherField()
        app.buttons["key-lang"].tap()
        for held in [true, false] {
            h.otherField()
            h.advance(1)
            // alone at its code, 基督 goes in by itself
            type("adhi")
            XCTAssertTrue(candidate("⛪").waitForExistence(timeout: 5), app.debugDescription)
            XCTAssertEqual(fieldText(), "基督")
            if held {
                candidate("⛪").press(forDuration: 1)
                XCTAssertFalse(app.buttons["card-commit"].exists || app.buttons["card-open"].exists, app.debugDescription)
            } else {
                candidate("⛪").tap()
                h.settle()
                XCTAssertEqual(fieldText(), "⛪")
            }
        }
    }

    /// The nine keys' 1 on a page: another mark picked takes its place only where the page took it, and the rest is offered
    /// after the look.
    // @Uat("EN-63")
    func testAMarkPickedOnAPage() throws {
        try launch(nine: true)
        for (room, texts) in [(99, ["older words ：", "older words ～"]), (12, ["older words ", "older words "])] {
            page("older words ", room: room)
            app.buttons["key-1"].tap()
            h.settle()
            XCTAssertEqual(fieldText(), texts[0])
            candidate("～").tap()
            h.advance(0.5)
            XCTAssertEqual(fieldText(), texts[1])
            XCTAssertEqual(Array(KeyboardViewController.barMarks.words.prefix(2)), ["：", "；"])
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

    /// 复制 and 剪切 of the whole field, no more of it shown than a real one shows; the cursor after a copy where it was.
    // @Uat("KB-520")
    func testTheWholeFieldIsTaken() throws {
        let text = "第一句。第二句？第三句！第四句。\n第二段\n\n😀第四段。末句"
        try launch(["-text", text])
        h.proxy.cut = true
        h.proxy.tapCursor(at: 9)
        h.settle()
        UIPasteboard.general.string = "旧"
        h.controller.gesture(.command("copy"))
        XCTAssertTrue(h.until { notice == "已复制" }, notice)
        XCTAssertEqual(UIPasteboard.general.string, text)
        XCTAssertEqual(h.proxy.selection, NSRange(location: 9, length: 0))
        XCTAssertEqual(h.proxy.text, text)
        // pinyin on the bar goes in first; keys pressed at once come after
        type("nihao")
        h.controller.gesture(.command("cut"))
        type("ni")
        XCTAssertTrue(h.until { h.proxy.text.isEmpty }, h.proxy.text)
        XCTAssertEqual(UIPasteboard.general.string, (text as NSString).replacingCharacters(in: NSRange(location: 9, length: 0), with: "你好"))
        XCTAssertTrue(h.until { preedit == "ni" }, preedit)
        app.buttons["key-space"].tap()
        XCTAssertEqual(h.proxy.text, "你")
        for said in ["已剪切", "没有内容可以剪切"] {
            h.advance(1)
            h.controller.gesture(.command("cut"))
            XCTAssertTrue(h.until { notice == said }, notice)
        }
    }

    /// Any order of taps, slides, keys and a 剪切, the app answering soon or late: the field or the pasteboard has it all.
    // @Uat("KB-520")
    func testNoTextIsLostInAnyOrder() throws {
        try launch()
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "英文")
        var dice = Seeded(state: 81)
        var cuts = 0
        for round in 0..<120 {
            let count = Int.random(in: 1...30, using: &dice)
            var text = ""
            for i in 0..<count {
                text += Int.random(in: 0..<6, using: &dice) == 0 ? ["。", "\n"].randomElement(using: &dice)! : ""
                text.unicodeScalars.append(Unicode.Scalar(0x4E00 + i)!)
            }
            h.proxy.cut = true
            h.proxy.late = [0.003, 0.012, 0.05, 0.3].randomElement(using: &dice)!
            h.proxy.appSets(text)
            h.settle()
            h.proxy.tapCursor(at: Int.random(in: 0...text.utf16.count, using: &dice))
            h.advance(1)
            UIPasteboard.general.string = ""
            var letters = Array("bcdfghjk"), typed = "", did: [String] = []
            let at = Int.random(in: 0..<6, using: &dice)
            for i in 0..<6 {
                let act = i == at ? 9 : Int.random(in: 0..<6, using: &dice)
                did.append("\(act)")
                switch act {
                case 9: h.controller.keys.gesture(.command("cut"))
                case 0, 1:
                    let c = letters.removeFirst()
                    typed.append(c)
                    app.buttons["key-\(c)"].tap()
                case 2: h.proxy.tapCursor(at: Int.random(in: 0...h.proxy.text.utf16.count, using: &dice))
                case 3: h.controller.keys.gesture(.cursor(Int.random(in: -3...3, using: &dice)))
                case 4: h.controller.keys.gesture(.lines(Bool.random(using: &dice) ? 1 : -1))
                default: h.advance(Double.random(in: 0...0.2, using: &dice))
                }
            }
            h.advance(4)
            h.settle()
            let board = UIPasteboard.general.string ?? ""
            let all = (h.proxy.text + board).lowercased()
            let lost = (text + typed).filter { !$0.isNewline && $0 != "。" && !all.contains($0) }
            XCTAssertEqual(lost, "", "round \(round) \(did) of \(text): \(h.proxy.text) and \(board)")
            if !board.isEmpty { cuts += 1 }
        }
        XCTAssertGreaterThan(cuts, 40, "too few were cut at all")
    }

    /// ⌫ up with the cursor at the start takes what follows, 撤销 puts it back after the cursor.
    // @Uat("TB-07")
    func testClearAtTheStart() throws {
        let text = "一句。两句\n三"
        try launch(["-text", text])
        h.proxy.cut = true
        h.proxy.tapCursor(at: 0)
        h.settle()
        h.advance(1)
        app.buttons["key-backspace"].swipeUp()
        XCTAssertTrue(h.until { notice == "已清除" }, notice)
        XCTAssertEqual(h.proxy.text, "")
        XCTAssertEqual(app.buttons["restore"].label, "已清除，撤销")
        app.buttons["restore"].tap()
        XCTAssertTrue(h.until { h.proxy.text == text }, h.proxy.text)
        XCTAssertEqual(h.proxy.selection.location, 0)
    }

    /// What was cleared goes back into its own field alone: the page's next has the same document and is as empty.
    // @Uat("TB-07")
    func testAClearIsNotPutBackInTheNextField() throws {
        for start in [0, 3] {
            try launch(["-text", "甲框里"])
            h.proxy.cut = true
            h.proxy.tapCursor(at: start)
            h.settle()
            h.advance(1)
            h.controller.keys.gesture(.command("clear"))
            XCTAssertTrue(h.until { h.proxy.text.isEmpty }, h.proxy.text)
            h.advance(1)
            h.proxy.nextOnPage()
            h.settle()
            h.controller.keys.gesture(.command("restore"))
            h.settle()
            XCTAssertEqual(h.proxy.text, "", "\(start)")
            XCTAssertEqual(notice, "没有可恢复的内容")
        }
    }

    /// An app takes many Backspaces one at a time and tells of them late: 撤销 waits for that, and its button goes once a
    /// later news has let go of the text.
    // @Uat("TB-07")
    func test撤销StaysAsLongAsItHolds() throws {
        // no two sentences alike, or the walk could not tell where it is
        let long = (10..<50).map { "第\($0)句话有八字。" }.joined()
        for (text, stays) in [(long, true), ("一句。二", false)] {
            try launch(["-text", text])
            h.proxy.cut = true
            h.proxy.tapCursor(at: 0)
            h.settle()
            h.advance(1)
            h.controller.keys.gesture(.command("clear"))
            XCTAssertTrue(h.until { app.buttons["restore"].exists }, notice)
            h.advance(0.9)
            XCTAssertTrue(app.buttons["restore"].exists)
            h.proxy.tell(.tapCursor)
            h.settle()
            XCTAssertEqual(app.buttons["restore"].exists, stays)
            guard stays else { continue }
            app.buttons["restore"].tap()
            XCTAssertTrue(h.until { h.proxy.text == text }, h.proxy.text)
        }
    }

    /// 撤销 is the memory's alone: without 完全访问 and in a field nothing is learned from too, but for a password's, whose
    /// text after the cursor stays.
    // @Uat("TB-07")
    func testAClearIsPutBackWhereNothingIsLearned() throws {
        for how in 0..<4 {
            try launch(["-text", "一句。二"])
            if how > 0 { h.proxy.textContentType = [.username, .oneTimeCode, .password][how - 1] }
            h.fullAccess = how > 0
            h.hide()
            h.show()
            h.proxy.cut = true
            h.proxy.tapCursor(at: 0)
            h.settle()
            h.advance(1)
            h.controller.keys.gesture(.command("clear"))
            if how == 3 {
                h.advance(3)
                XCTAssertEqual(h.proxy.text, "一句。二")
                continue
            }
            XCTAssertTrue(h.until { h.proxy.text.isEmpty }, "\(how) \(h.proxy.text)")
            h.controller.keys.gesture(.command("restore"))
            XCTAssertTrue(h.until { h.proxy.text == "一句。二" }, "\(how) \(h.proxy.text)")
        }
        h.fullAccess = true
    }

    /// A password's letters deleted, one or a word's worth of them, are not kept: 恢复 would show them.
    // @Uat("KB-511")
    func testAPasswordsDeletionsAreNotPutBack() throws {
        for command in ["backspace", "delete_word"] {
            for secret in [false, true] {
                try launch(["-text", "mima ok"])
                h.otherField { if secret { $0.isSecureTextEntry = true } }
                h.settle()
                h.proxy.appSets("mima ok")
                h.settle()
                h.advance(1)
                if command == "backspace" { h.controller.press(KeyPress(name: command)) } else { h.controller.keys.gesture(.command(command)) }
                h.settle()
                let left = h.proxy.text
                XCTAssertLessThan(left.count, 7, "\(command) \(secret)")
                h.controller.keys.gesture(.command("restore"))
                h.settle()
                XCTAssertEqual(h.proxy.text, secret ? left : "mima ok", "\(command) \(secret)")
            }
        }
    }

    /// The proxy's guess told as the keyboard moves the cursor is not the app's answer.
    // @Uat("KB-520")
    func testAGuessIsNoAnswer() throws {
        let text = "第一句。第二句？第三句！第四句。\n第二段\n\n😀第四段。末句"
        try launch(["-text", text])
        h.proxy.cut = true
        h.proxy.echoes = true
        h.proxy.late = 0.15
        for at in [0, 9, 20] {
            h.proxy.appSets(text)
            h.proxy.tapCursor(at: at)
            h.settle()
            h.advance(1)
            UIPasteboard.general.string = ""
            h.controller.keys.gesture(.command("copy"))
            h.advance(4)
            h.settle()
            XCTAssertTrue(["", text].contains(UIPasteboard.general.string ?? ""), "\(at): \(UIPasteboard.general.string ?? "")")
            XCTAssertEqual(h.proxy.text, text)
        }
    }

    /// The edit panel's ↑ ↓ ⇤ ⇥ over lines not shown at once.
    // @Uat("TB-28")
    func testEditPanelsLines() throws {
        let text = "第一行。长\n二\n第三行。长"
        try launch(["-text", text])
        h.proxy.cut = true
        h.proxy.tapCursor(at: 11)
        h.settle()
        h.advance(8.5)
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-cursor_move"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-cursor_move"].tap()
        XCTAssertTrue(app.buttons["edit-up"].waitForExistence(timeout: 5))
        XCTAssertEqual(app.buttons["edit-up"].label, "向上移动光标")
        for (key, at) in [("up", 7), ("up", 1), ("up", 0), ("down", 6), ("end", 13), ("home", 0), ("end", 13), ("up", 7), ("down", 9)] {
            app.buttons["edit-\(key)"].tap()
            h.settle()
            XCTAssertTrue(h.until { h.proxy.selection.location == at }, "\(key): \(h.proxy.selection.location), not \(at)")
            h.advance(0.5)
        }
        app.buttons["edit-cut"].tap()
        XCTAssertEqual(notice, "没有内容可以剪切")
        XCTAssertEqual(h.proxy.text, text)
    }
}

/// Numbers from a seed, the same each run.
private struct Seeded: RandomNumberGenerator {
    var state: UInt64
    mutating func next() -> UInt64 {
        state = state &* 6364136223846793005 &+ 1442695040888963407
        return state ^ (state >> 31)
    }
}
