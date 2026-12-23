import UIKit
import XCTest

/// Android's P1 cases of typing, the panels and the fields, on the iPhone's own keyboard.
final class FlowsUatHarnessTests: UatHarnessCase {
    private func category(_ name: String) {
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'category-' AND label == %@", name)).firstMatch.tap()
    }

    private func symbol(_ s: String, in c: String) {
        app.buttons["key-symbols"].tap()
        category(c)
        for _ in 0..<20 where !app.buttons["symbol-\(s)"].exists { app.scrollViews["symbols"].swipeUp(velocity: .default) }
        app.buttons["symbol-\(s)"].tap()
    }

    // MARK: letters

    /// A letter held: let go where it is, its corner; slid onto another of the list, that one.
    // @Uat("KB-04", "KB-05")
    func testALetterHeld() throws {
        try launch()
        hold("e")
        wait("3")
        h.otherField()
        pick("Q", on: "q")
        wait("Q")
        XCTAssertTrue(idle)
    }

    /// The corners' marks are Chinese's in pinyin and half width in English.
    // @Uat("KB-06")
    func testTheCornersMarks() throws {
        try launch()
        XCTAssertTrue(drawn("m").contains("、") && drawn("v").contains("？"), "\(drawn("m")) \(drawn("v"))")
        app.buttons["key-lang"].tap()
        XCTAssertTrue(drawn("m").contains("\\") && drawn("v").contains("?"), "\(drawn("m")) \(drawn("v"))")
    }

    /// ⇧ once: capitals on all three rows, till a letter; twice: till tapped again.
    // @Uat("KB-08", "KB-39")
    func testShift() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_auto_caps=false")
        let letters = "qwertyuiopasdfghjklzxcvbnm".map(String.init)
        func faces() -> [String] { letters.map { face($0)?.label ?? "" } }
        XCTAssertEqual(faces(), letters)
        app.buttons["key-shift"].tap()
        XCTAssertEqual(faces(), letters.map { $0.uppercased() })
        h.advance(1)
        app.buttons["key-shift"].tap()
        XCTAssertEqual(faces(), letters)
        h.advance(1)
        let c = at("shift")
        h.touches([[(c.x, c.y, 0), (c.x, c.y, 0.05)], [(c.x, c.y, 0.15), (c.x, c.y, 0.2)]])
        taps(["o", "k"])
        wait("OK")
        XCTAssertEqual(app.buttons["cand-0"].label, "OK")
        app.buttons["key-shift"].tap()
        type("a")
        wait("OKa")
    }

    /// A tap that slides off its key by less than a key types the key; further than one, nothing.
    // @Uat("KB-140")
    func testATapThatSlidesOffItsKey() throws {
        try launch()
        type("ag")
        let ag = preedit
        let wide = app.buttons["key-h"].frame.midX - app.buttons["key-g"].frame.midX
        for (part, typed) in [(0.9, ag), (1.2, "a")] {
            h.otherField()
            type("a")
            swipe("g", wide * part)
            XCTAssertEqual(preedit, typed, "\(part) keys")
        }
        swipe("enter", -wide)
        XCTAssertEqual(preedit, "a")
        XCTAssertEqual(fieldText(), empty)
    }

    /// A correction taken back by ⌫ at once: the word is never corrected again, another still is. (Given back on a page: there
    /// is no page of English's words on an iPhone.)
    // @Uat("EN-04")
    func testACorrectionTakenBack() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_auto_caps=false")
        // in a field's first half second nothing before the cursor is surely the keyboard's to correct
        h.advance(1)
        type("teh")
        app.buttons["key-space"].tap()
        wait("the ")
        app.buttons["key-backspace"].tap()
        wait("teh")
        app.buttons["key-space"].tap()
        wait("teh ")
        type("teh")
        app.buttons["key-space"].tap()
        wait("teh teh ")
        type("adn")
        app.buttons["key-space"].tap()
        wait("teh teh and ")
    }

    /// The 14 keys tapped each on its letter's half, one with the finger moving a little: 你好, ni first beside the code.
    // @Uat("PY-100")
    func testTheHalfTappedIsTheLetter() throws {
        try launch(options: "pinyin_keyboard=Keys14", key: "key-r1c1")
        for (key, right) in [("r3c3", true), ("r1c4", true), ("r2c3", true), ("r2c1", false), ("r1c5", false)] {
            let f = app.buttons["key-\(key)"].frame, x = f.minX + f.width * (right ? 0.75 : 0.25)
            h.touches([[(x, f.midY, 0)] + (key == "r2c3" ? [(x + 2, f.midY + 1, 0.03)] : []) + [(x + (key == "r2c3" ? 2 : 0), f.midY, 0.06)]])
            XCTAssertNil(h.controller.keys.touches.shownPopup)
            h.advance(0.2)
        }
        XCTAssertEqual(app.buttons["cand-0"].label, "你好")
        XCTAssertEqual(app.buttons["code-syllable-0"].label, "ni")
    }

    /// 五笔's words typed a character at a time, learned with nothing asked: one of the dictionary's at once, two single
    /// characters once seen twice with others around them; the words are the user's in pinyin too.
    // @Uat("TBL-11")
    func testWordsTypedApartAreLearned() throws {
        try launch(methods: "engine-wubi,engine-pinyin")
        func apart(_ codes: [String], _ text: String) {
            h.otherField()
            for c in codes {
                type(c)
                // four keys may have gone in by themselves
                if !preedit.isEmpty { app.buttons["key-space"].tap() }
            }
            wait(text)
            h.advance(2)
            XCTAssertFalse(app.staticTexts["notice"].exists, app.debugDescription)
            app.buttons["key-comma"].tap()
            wait(text + "，")
            h.otherField()
        }
        func offered(_ code: String, _ word: String) -> Bool {
            type(code)
            h.settle()
            let there = candidate(word).exists
            for _ in code { app.buttons["key-backspace"].tap() }
            return there
        }
        apart(["sb", "je"], "李明")
        XCTAssertTrue(offered("sbj", "李明"))
        apart(["wynb", "gd", "twt", "geq"], "今天徐静")
        XCTAssertFalse(offered("twge", "徐静"), "seen once")
        apart(["twt", "geq", "je", "gd"], "徐静明天")
        XCTAssertTrue(offered("twge", "徐静"), "seen twice")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "拼音")
        type("liming")
        XCTAssertTrue(candidate("李明").waitForExistence(timeout: 5), app.debugDescription)
        // a candidate's hold is a gesture recognizer's: what it calls
        let at = try XCTUnwrap((0..<20).first { app.buttons["cand-\($0)"].exists && app.buttons["cand-\($0)"].label == "李明" })
        var bar = h.find("cand-\(at)") as? UIView
        while bar != nil, !(bar is CandidateBar) { bar = bar?.superview }
        try XCTUnwrap(bar as? CandidateBar).held?(at, "李明")
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'menu-删除'")).firstMatch.waitForExistence(timeout: 3), app.debugDescription)
    }

    /// 王红 typed a character at a time is second once learned, and the third time first.
    // @Uat("TBL-99")
    func testAWordTypedApartComesFirstTheThirdTime() throws {
        try launch(methods: "engine-wubi")
        func offered() -> [String] {
            type("ggxa")
            h.settle()
            let all = (0..<9).map { app.buttons["cand-\($0)"] }.filter(\.exists).map(\.label)
            for _ in 0..<4 { app.buttons["key-backspace"].tap() }
            return all
        }
        XCTAssertFalse(offered().contains("王红"))
        for (i, place) in [1, 1, 0].enumerated() {
            h.otherField()
            for c in ["gggg", "xa"] {
                type(c)
                if !preedit.isEmpty { app.buttons["key-space"].tap() }
            }
            wait("王红")
            app.buttons["key-comma"].tap()
            XCTAssertFalse(app.staticTexts["notice"].exists)
            h.otherField()
            let all = offered()
            XCTAssertEqual(all.firstIndex(of: "王红"), place, "\(i + 1): \(all)")
        }
    }

    /// ⇧'s place is 分词 while pinyin is typed, in 双拼 too; ⇧ as it was after it; English and 五笔 keep ⇧.
    // @Uat("KB-106", "KB-107")
    func testTheDividerInShiftsPlace() throws {
        try launch(methods: "engine-pinyin,keyboard-us,engine-wubi,engine-shuangpin", options: "ShuangpinProfile=Ziranma")
        let place = app.buttons["key-shift"].frame
        func divider() throws -> KeyNode { try XCTUnwrap(h.controller.keys.scene?.keys.first { $0.label == "分词" }) }
        XCTAssertNil(h.controller.keys.scene?.keys.first { $0.label == "分词" })
        type("xi")
        let key = try divider()
        XCTAssertEqual(key.id, "apostrophe")
        XCTAssertEqual(app.buttons["key-'"].frame, place)
        app.buttons["key-'"].tap()
        type("an")
        XCTAssertTrue(["xi'an", "xi an"].contains(preedit), preedit)
        XCTAssertTrue(candidate("西安").exists, app.debugDescription)
        candidate("西安").tap()
        wait("西安")
        XCTAssertNil(h.controller.keys.scene?.keys.first { $0.label == "分词" })
        XCTAssertTrue(app.buttons["key-shift"].exists)
        XCTAssertEqual(face("q")?.label, "q")
        h.otherField()
        app.buttons["key-shift"].tap()
        XCTAssertEqual(face("q")?.label, "Q")
        // the capital goes in, and takes ⇧ with it: 分词 is no capital's "
        type("xi")
        app.buttons["key-'"].tap()
        XCTAssertEqual(preedit, "i'")
        type("an")
        let word = app.buttons["cand-0"].label
        app.buttons["key-space"].tap()
        wait("X" + word)
        XCTAssertEqual(face("q")?.label, "q")
        // ⇧ lifted once another finger's letter made it 分词: that, and no capital after
        h.otherField()
        let shift = at("shift"), x = at("x")
        h.touches([[(shift.x, shift.y, 0), (shift.x, shift.y, 0.25)], [(x.x, x.y, 0.05), (x.x, x.y, 0.12)]])
        type("i")
        XCTAssertEqual(preedit.replacingOccurrences(of: " ", with: "'"), "x'i", fieldText())
        app.buttons["key-space"].tap()
        XCTAssertTrue(h.until { idle }, preedit)
        XCTAssertEqual(face("q")?.label, "q")
        app.buttons["key-lang"].tap()
        type("he")
        XCTAssertNil(h.controller.keys.scene?.keys.first { $0.label == "分词" })
        XCTAssertTrue(app.buttons["key-shift"].exists)
        app.buttons["key-space"].tap()
        for _ in 0..<3 where method != "五笔" { app.buttons["key-lang"].tap(); h.advance(0.1) }
        XCTAssertEqual(method, "五笔")
        type("gg")
        XCTAssertNil(h.controller.keys.scene?.keys.first { $0.label == "分词" })
        XCTAssertTrue(app.buttons["key-shift"].exists)
        h.otherField()
        for _ in 0..<4 where method != "双拼" { app.buttons["key-lang"].tap(); h.advance(0.1) }
        XCTAssertEqual(method, "双拼")
        // 自然码's xi and an
        type("xi")
        XCTAssertEqual(try divider().id, "apostrophe")
        app.buttons["key-'"].tap()
        type("aj")
        XCTAssertTrue(preedit.contains("'"), preedit)
        first("西安")
        app.buttons["key-space"].tap()
        wait("西安")
        XCTAssertTrue(app.buttons["key-shift"].exists)
    }

    /// While pinyin is typed a swipe up puts the first in and then its mark, right after Space too; English's is as idle.
    // @Uat("KB-352")
    func testUsualSwipesWhileTyping() throws {
        try launch(options: "key_swipes=@1\\nfull/e.down\tswitch_input_method")
        let mark = try XCTUnwrap(drawn("l").first { $0 != "l" && $0 != "L" })
        type("hao")
        swipe("l", 0, -50)
        wait("好" + mark)
        h.otherField()
        type("hao")
        app.buttons["key-space"].tap()
        swipe("l", 0, -50)
        wait("好" + mark)
        type("hao")
        swipe("e", 0, 50)
        XCTAssertEqual(method, "英文")
    }

    /// A swipe's and a list's pair of marks goes in with the cursor between; not with 括号成对 off.
    // @Uat("KB-348", "KB-349")
    func testAPairOnAKey() throws {
        let swipes = "key_swipes=@1\\nfull/q.down\ttext:“”\\nfull/w.down\ttext:《"
        try launch(options: swipes + ",key_lists=@2\\nfull/k\tset\t:（）\tk\t（）\\nfull/l\tset\t:l\tl\t【】")
        func inside(_ text: String, _ at: Int, _ note: String) {
            wait(text, note)
            XCTAssertEqual(h.proxy.selection.location, at, note)
        }
        swipe("q", 0, 50)
        inside("“”", 1, "q")
        app.buttons["key-backspace"].tap()
        wait(empty)
        swipe("w", 0, 50)
        inside("《》", 1, "w")
        h.otherField()
        swipe("k", 0, -50)
        inside("（）", 1, "k")
        pick("【】", on: "l")
        inside("（【】）", 2, "l")
        try launch(options: swipes + ",auto_pairs=false")
        swipe("q", 0, 50)
        inside("“”", 2, "off")
    }

    /// A typed host's half ending is made whole, not another added.
    // @Uat("KB-54")
    func testAHalfTypedEnding() throws {
        try launch(["-fieldCaps", "never"], methods: "keyboard-us,engine-pinyin")
        func url(_ s: String) {
            h.otherField { $0.keyboardType = .URL; $0.autocapitalizationType = .none }
            for c in s { app.buttons[c == "." ? "key-period" : "key-\(c)"].tap() }
            h.settle()
        }
        var offered: [String] { (0..<9).map { app.buttons["address-\($0)"] }.filter(\.exists).map(\.label) }
        url("baidu.c")
        XCTAssertEqual(offered, [".com", ".cn", ".com.cn"])
        app.buttons["address-0"].tap()
        wait("baidu.com")
        XCTAssertEqual(offered, [])
        url("sina.com.c")
        XCTAssertEqual(offered, [".com.cn"])
        app.buttons["address-0"].tap()
        wait("sina.com.cn")
        url("sina.cn.c")
        XCTAssertEqual(offered, [])
    }

    /// A remembered address takes the place of the typed letters only where the app has them: not on a page that was full,
    /// and where no look is answered the rest goes after them, nothing deleted.
    // @Uat("EN-61")
    func testARememberedAddressOverLettersNotSurelyThere() throws {
        try launch(["-fieldCaps", "never"], methods: "keyboard-us,engine-pinyin")
        func email(_ s: String, _ set: (FakeProxy) -> Void = { _ in }) {
            h.otherField { $0.keyboardType = .emailAddress; $0.autocapitalizationType = .none; set($0) }
            h.advance(1)
            for c in s { app.buttons[c == "@" ? "key-@" : c == "." ? "key-period" : "key-\(c)"].tap() }
            h.advance(1)
        }
        let whole = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'address-' AND label == 'li@x.cn'")).firstMatch
        func take() {
            whole.tap()
            h.advance(0.5)
        }
        email("li@x.cn")
        email("li")
        take()
        XCTAssertEqual(fieldText(), "li@x.cn")
        email("li") { $0.room = 1 }
        take()
        XCTAssertEqual(fieldText(), "l")
        email("li") { $0.holdsCursor = true }
        take()
        XCTAssertEqual(fieldText(), "li")
        take()
        XCTAssertEqual(fieldText(), "li@x.cn")
    }

    // MARK: the panels

    /// The number pad keeps the nine keys' digits, ⌫, Return and 符 where they are.
    // @Uat("KB-90")
    func testTheNumberPadsKeysWhereTheNineKeysAre() throws {
        try launch(nine: true)
        let ids = (1...9).map(String.init) + ["backspace", "enter", "symbols"]
        let nine = ids.map { app.buttons["key-\($0)"].frame }
        app.buttons["key-numbers"].tap()
        for (id, was) in zip(ids, nine) {
            let now = app.buttons["key-\(id)"].frame
            for (a, b) in [(now.minX, was.minX), (now.minY, was.minY), (now.width, was.width), (now.height, was.height)] {
                XCTAssertEqual(a, b, accuracy: 1, "\(id): \(now), was \(was)")
            }
        }
        XCTAssertEqual(app.buttons["key-0"].frame.width, app.buttons["key-."].frame.width, accuracy: 1)
        app.buttons["key-back"].tap()
        for (id, was) in zip(ids, nine) { XCTAssertEqual(app.buttons["key-\(id)"].frame, was, id) }
    }

    /// The symbols' bottom row, its 123, and 返回 to the board it was opened from.
    // @Uat("KB-91", "PAN-03", "PAN-08")
    func testTheSymbolsBottomRow() throws {
        try launch()
        let there = app.buttons["key-symbols"].frame
        app.buttons["key-symbols"].tap()
        let back = app.buttons["key-back"].frame
        XCTAssertTrue(back.minX <= there.midX && there.midX <= back.maxX && abs(back.midY - there.midY) < 4, "\(back) \(there)")
        let row = ["back", "numbers", "lock", "space", "backspace", "enter"].map { app.buttons["key-\($0)"] }
        XCTAssertTrue(row.allSatisfy(\.exists), app.debugDescription)
        XCTAssertTrue(zip(row, row.dropFirst()).allSatisfy { $0.frame.minX < $1.frame.minX })
        app.buttons["key-numbers"].tap()
        XCTAssertTrue(app.buttons["key-="].exists)
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.scrollViews["symbols"].exists)
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-="].exists, "back at the numbers")
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-q"].exists)
        app.buttons["key-symbols"].tap()
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-q"].exists)
    }

    /// Another field with the symbols up: its letters. Put away and shown again: the input method as it was.
    // @Uat("LC-06", "LC-07")
    func testAnotherFieldAndTheKeyboardPutAway() throws {
        try launch()
        app.buttons["key-symbols"].tap()
        h.otherField()
        XCTAssertTrue(app.buttons["key-q"].exists && !app.scrollViews["symbols"].exists)
        app.buttons["key-lang"].tap()
        app.buttons["bar-hide"].tap()
        h.show()
        XCTAssertEqual(method, "英文")
    }

    /// The category the symbols open on: 常用 at first, 最近 once one is used, the one last looked at after.
    // @Uat("AX-40", "PAN-29")
    func testTheCategoryTheSymbolsOpenOn() throws {
        UserDefaults.standard.dictionaryRepresentation().keys.filter { $0.contains("symbol") }.forEach { UserDefaults.standard.removeObject(forKey: $0) }
        try launch()
        func open() -> String {
            app.buttons["key-symbols"].tap()
            return h.elements().filter { $0.id.hasPrefix("category-") }.map { app.buttons[$0.id] }.first(where: \.isSelected)?.label ?? ""
        }
        XCTAssertEqual(open(), "常用")
        app.buttons["symbol-？"].tap()
        XCTAssertEqual(open(), "最近")
        category("箭头")
        app.buttons["symbol-→"].tap()
        XCTAssertEqual(open(), "箭头")
        app.buttons["key-back"].tap()
        try h.killed()
        h.show()
        XCTAssertEqual(open(), "箭头")
        category("英文")
        XCTAssertFalse(app.buttons["symbol-1"].exists)
    }

    /// 括号成对 off: the panel's opening bracket alone. On: its closer over the one put there.
    // @Uat("PAN-31", "PAN-33")
    func testThePanelsBrackets() throws {
        try launch()
        symbol("（", in: "中文")
        wait("（）")
        symbol("）", in: "中文")
        wait("（）")
        XCTAssertEqual(h.proxy.selection.location, 2)
        try launch(options: "auto_pairs=false")
        symbol("《", in: "中文")
        wait("《")
    }

    /// Digits and the column from two hands, each finger down before the one before it lifts: none lost. (The + after the
    /// first candidate: PendingInputHarnessTests.testTheNumberPadWithAWordHalfTyped.)
    // @Uat("PAN-37")
    func testDigitsAndTheColumnFromTwoHands() throws {
        try launch()
        app.buttons["key-numbers"].tap()
        let plus = try XCTUnwrap(h.find("scroll-+", .button) as? UIControl)
        // a button of UIKit's, told of its finger apart from the keys
        _ = KeyClock.after(0.14) { plus.sendActions(for: .touchDown) }
        _ = KeyClock.after(0.2) { plus.sendActions(for: plus.allControlEvents.contains(.primaryActionTriggered) ? .primaryActionTriggered : .touchUpInside) }
        h.touches(zip(["1", "2", "3", "4"], [(0, 0.1), (0.06, 0.18), (0.17, 0.26), (0.23, 0.32)]).map { key, t in
            let c = at(key)
            return [(c.x, c.y, t.0), (c.x, c.y, t.1)]
        })
        wait("12+34")
    }

    /// Each kind of number field (an iPhone's phone fields have the system's own) opens on the whole pad, its column's
    /// - / : with it, whatever the kind says it takes.
    // @Uat("PAN-02", "PAN-16", "PAN-19", "PAN-35")
    func testEveryKindOfNumberField() throws {
        try launch()
        let keys = ((0...9).map(String.init) + [".", "=", "backspace", "space", "enter", "symbols", "back"]).map { "key-\($0)" }
        let column = ["+", "-", "*", "/", "%", ",", ":", "(", ")", "#"].map { "scroll-\($0)" }
        let kinds: [(String, UIKeyboardType)] = [("whole numbers", .numberPad), ("decimals", .decimalPad),
                                                 ("numbers and marks", .numbersAndPunctuation), ("ASCII digits", .asciiCapableNumberPad)]
        try eachRow(kinds, { $0.0 }) { name, kind in
            h.otherField { $0.keyboardType = kind }
            XCTAssertEqual((keys + column).filter { !app.buttons[$0].exists }, [], "\(name): not there")
            app.buttons["scroll--"].tap()
            app.buttons["key-5"].tap()
            wait("-5", name)
        }
    }

    /// The emoji panel's 返回 goes back to the letters.
    // @Uat("PAN-11")
    func testBackFromTheEmoji() throws {
        try launch()
        if !app.buttons["bar-emoji"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-emoji"].tap()
        XCTAssertTrue(app.buttons["emoji-tab-nature"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["key-q"].exists)
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-q"].exists)
    }

    // MARK: the bar

    /// English's ⋯ has none of Chinese's three toggles.
    // @Uat("TB-19")
    func testEnglishsMorePanel() throws {
        try launch()
        more()
        for k in ["trad_simp", "punctuation", "full_width"] { XCTAssertTrue(app.buttons["more-\(k)"].exists, k) }
        app.buttons["more-close"].tap()
        app.buttons["key-lang"].tap()
        more()
        for k in ["trad_simp", "punctuation", "full_width"] { XCTAssertFalse(app.buttons["more-\(k)"].exists, k) }
    }

    /// ⌄ where it was while typing with what comes next on the bar, × beside it; × puts the next words away for now.
    // @Uat("TB-86", "PY-134")
    func testTheNextWordsAndTheirCross() throws {
        try launch(options: "Prediction=True")
        type("nihao")
        XCTAssertFalse(app.buttons["drop-predictions"].exists)
        XCTAssertTrue(app.buttons["expand"].waitForExistence(timeout: 5))
        let there = app.buttons["expand"].frame
        candidate("你好").tap()
        XCTAssertTrue(app.buttons["drop-predictions"].waitForExistence(timeout: 5), app.debugDescription)
        // ⌄ itself is there only where there is more than the bar holds; its place is kept
        if app.buttons["expand"].exists { XCTAssertEqual(app.buttons["expand"].frame, there) }
        XCTAssertEqual(app.buttons["drop-predictions"].frame.maxX, there.minX, accuracy: 8)
        app.buttons["drop-predictions"].tap()
        XCTAssertFalse(app.buttons["cand-0"].exists)
        XCTAssertTrue(app.buttons["bar-menu"].exists)
        wait("你好")
        type("mingtian")
        app.buttons["key-space"].tap()
        wait("你好明天")
        XCTAssertTrue(app.buttons["drop-predictions"].waitForExistence(timeout: 5), "the next words again")
    }

    /// 空格上屏联想词: Space takes the first of the next words with no space after; off, it is a space.
    // @Uat("PY-160")
    func testSpaceTakesTheNextWord() throws {
        for on in [true, false] {
            try launch(options: "Prediction=True,SpacePicksPrediction=\(on)")
            type("jintian")
            app.buttons["key-space"].tap()
            wait("今天")
            // the engine's 0.3 s are the phone's own, not the harness's
            Thread.sleep(forTimeInterval: 0.35)
            let next = app.buttons["cand-0"].label
            app.buttons["key-space"].tap()
            wait("今天" + (on ? next : " "))
            guard on else { continue }
            app.buttons["key-space"].tap()
            wait("今天" + next + " ", "the next is a space")
            h.otherField()
            type("jintian")
            taps(["space", "space"])
            wait("今天 ", "a space at once is a space")
        }
    }

    /// A date, a phone's number or a code is no sum till = is typed; a sum after Chinese marks is one.
    // @Uat("TB-97", "TB-98")
    func testWhatIsASum() throws {
        try launch(methods: "keyboard-us,engine-pinyin")
        var offers: [String] {
            h.settle()
            return h.elements().filter { $0.id.hasPrefix("calculation") }.map { String(app.buttons[$0.id].label.split(separator: "，")[0]) }
        }
        func field(_ text: String) {
            h.otherField(text: String(text.dropLast()))
            if app.buttons["bar-menu"].exists, app.buttons["bar-menu"].label == "隐藏工具栏" { app.buttons["bar-menu"].tap() }
            if !app.buttons["key-="].exists { app.buttons["key-numbers"].tap() }
            app.buttons["key-\(text.last!)"].tap()
        }
        let rows: [(String, String, [String])] = [
            ("2024-12-18", "a date", []), ("12/18", "a day of a month, or a part", []), ("3-5", "a range", []), ("1.5-2", "a range with a point", []),
            ("12.18-12.25", "days from one to another", []), ("138-0013-8000", "a phone's number", []), ("007+1", "a code begins with 0", []),
            ("10:30+5", "a time of day", []), ("1920x1080", "a picture's size", []), ("1920*1080", "a picture's size with a star", []),
            ("12.18-12.25=", "= asks for it, of days too", ["-0.07", "12.18-12.25=-0.07"]), ("2024-12-18=", "= asks for it, of a date too", ["1994", "2024-12-18=1994"]),
            ("好的，3+3", "a sum begins after a Chinese mark", ["6", "3+3=6"]),
        ]
        try eachRow(rows, { "\($0.0): \($0.1)" }) { text, why, sums in
            field(text)
            XCTAssertEqual(offers, sums, "\(text): \(why)")
        }
    }

    // MARK: the nine keys

    /// While typing, a digit held is the candidate of that number; 0 is typed after the first, and again is another 0; a mark of the list goes in after the first.
    // @Uat("T9-23", "T9-27", "T9-59")
    func testADigitWhileTypingOnTheNineKeys() throws {
        try launch(nine: true)
        taps(["6", "4"])
        let word = app.buttons["cand-0"].label, second = app.buttons["cand-1"].label
        pick("2", on: "2")
        wait(second, "2 is the second candidate's number")
        XCTAssertTrue(idle || preedit.isEmpty)
        h.otherField()
        taps(["9", "4"])
        let xi = app.buttons["cand-0"].label
        swipe("1", 0, -50)
        wait(xi, "1 is the first's")
        h.otherField()
        taps(["6", "4"])
        app.buttons["key-0"].tap()
        wait(word + "0")
        app.buttons["key-0"].tap()
        wait(word + "00")
        // a mark of the list: the candidate, then Chinese's
        h.otherField()
        taps(["6", "4"])
        pick("！", on: "2")
        wait(word + "！")
    }

    /// 重输 with nothing typed puts nothing in the field, also over the next words.
    // @Uat("T9-103")
    func testResetWithNothingTyped() throws {
        try launch(nine: true)
        app.buttons["key-reset"].tap()
        XCTAssertEqual(h.proxy.text, "")
        taps(["6", "4", "4", "2", "6"])
        let word = app.buttons["cand-0"].label
        app.buttons["cand-0"].tap()
        for _ in 0..<2 {
            app.buttons["key-reset"].tap()
            XCTAssertEqual(h.proxy.text, word)
        }
    }

    /// The column's letters one by one: 2 2 3 as A, B, D is abd.
    // @Uat("T9-112")
    func testLettersPickedFromTheColumn() throws {
        try launch(nine: true)
        taps(["2", "2", "3"])
        for l in ["A", "B", "D"] {
            let item = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'nine-side-' AND label == %@", "字母 \(l)")).firstMatch
            XCTAssertTrue(item.exists, "\(l): \(app.debugDescription)")
            item.tap()
        }
        XCTAssertEqual(app.buttons["cand-0"].label, "abd")
        app.buttons["key-space"].tap()
        wait("abd")
    }

    /// English's nine keys: 1 is the apostrophe in a word and goes round the marks idle; what is typed goes in before 0,
    /// a digit held picks.
    // @Uat("T9-32", "T9-36")
    func testEnglishsNineKeys() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_keyboard=NineKeys,english_auto_caps=false", key: "key-6")
        // in a field's first half second nothing before the cursor is surely the keyboard's to correct
        h.advance(1)
        taps(["3", "6", "6", "1", "8", "space"])
        wait("don't ")
        h.otherField()
        taps(["1", "1"])
        wait(".")
        /// What ends the word, the candidate it takes and what goes in after it.
        let ends: [(String, Int, String, () -> Void)] = [
            ("Return", 0, "\n", { self.app.buttons["key-enter"].tap() }),
            ("the column's comma, the word's space after it", 0, ", ", {
                self.app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'nine-side-' AND label == ','")).firstMatch.tap()
            }),
            ("0", 0, "0", { self.app.buttons["key-0"].tap() }),
            ("a digit held, that word of the list's", 3, " ", { self.pick("4", on: "4") }),
        ]
        try eachRow(ends, { $0.0 }) { name, at, after, end in
            h.otherField()
            h.advance(1)
            taps(["4", "6", "6", "3"])
            let word = app.buttons["cand-\(at)"].label
            end()
            wait(word + after, name)
            XCTAssertTrue(preedit.isEmpty, "\(name): \(preedit)")
        }
    }

    /// 连按 types straight into the field.
    // @Uat("T9-33")
    func testEnglishsNineKeysByRepeats() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_keyboard=NineKeys,t9_english_typing=MultiTap,english_auto_caps=false",
                   key: "key-6")
        for (key, times) in [("4", 2), ("3", 2), ("5", 3), ("5", 3), ("6", 3)] {
            for _ in 0..<times { app.buttons["key-\(key)"].tap() }
            h.advance(1.5)
        }
        wait("hello")
        XCTAssertFalse(app.buttons["cand-0"].exists)
    }

    /// An address on the nine keys: the column has its own marks, the row below as ever; pinyin's syllables while typing.
    // @Uat("T9-34", "T9-38")
    func testTheNineKeysInAnAddress() throws {
        try launch(["-fieldCaps", "never"], nine: true, options: "english_keyboard=NineKeys")
        h.otherField { $0.keyboardType = .URL; $0.autocapitalizationType = .none }
        XCTAssertEqual(Array(column.prefix(4)), ["/", ".", ".com", ":"])
        XCTAssertTrue(app.buttons["key-lang"].exists && app.buttons["key-space"].exists)
        app.buttons["nine-side-0"].tap()
        app.buttons["nine-side-2"].tap()
        wait("/.com")
        taps(["6", "4"])
        XCTAssertTrue(column.contains("ni"), "\(column)")
        app.buttons["key-space"].tap()
        XCTAssertEqual(Array(column.prefix(4)), ["/", ".", ".com", ":"])
        h.otherField { $0.keyboardType = .emailAddress; $0.autocapitalizationType = .none }
        XCTAssertEqual(Array(column.prefix(4)), ["@", ".", ".com", "-"])
        app.buttons["key-lang"].tap()
        XCTAssertEqual(Array(column.prefix(4)), ["@", ".", ".com", "-"])
        taps(["4", "4"])
        h.advance(1.5)
        app.buttons["nine-side-0"].tap()
        app.buttons["nine-side-2"].tap()
        wait("h@.com")
        XCTAssertFalse(app.buttons["cand-0"].exists)
    }
}
