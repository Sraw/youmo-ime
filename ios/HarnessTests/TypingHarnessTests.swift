import XCTest

/// TypingUITests' tests of the keyboard alone, in the harness: each still asserts what it did there.
final class TypingHarnessTests: HarnessCase {
    func wait(_ text: String, _ note: String = "") {
        let there = Expect(predicate: NSPredicate(format: "value == %@", text), object: field)
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "\(note): \(fieldText()), not \(text)")
    }

    private func waitFirst(_ text: String) {
        let there = Expect(predicate: NSPredicate(format: "label == %@", text), object: app.buttons["cand-0"])
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "first: \(app.buttons["cand-0"].label), not \(text)")
    }

    private func waitFor(_ e: HElement, _ format: String, _ note: String = "") {
        let there = Expect(predicate: NSPredicate(format: format), object: e)
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "\(note) \(format): \(e.exists ? e.label : "not there")")
    }

    private func waitPreedit(_ end: String) {
        let there = Expect(predicate: NSPredicate { _, _ in self.preedit.hasSuffix(end) }, object: nil)
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "\(preedit), not ending \(end)")
    }

    private func openToolbar() {
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
    }

    /// The engine's files [names] in the keyboard's bundle (build.sh's ENGINE_FILES), else the test skipped, or failed
    /// under sim-test.sh.
    private func need(_ names: String...) throws {
        for name in names where Bundle(for: KeyboardHarness.self).path(forResource: name, ofType: "data", inDirectory: "engine") == nil {
            throw KeyboardHarness.missing("built without engine/\(name).data (build.sh's ENGINE_FILES)")
        }
    }

    private func centre(_ key: String) -> HCoordinate {
        app.buttons["key-" + key].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
    }

    private func drag(_ key: String, _ dx: CGFloat, _ dy: CGFloat, hold: TimeInterval = 0.1) {
        let c = centre(key)
        c.press(forDuration: 0.05, thenDragTo: c.withOffset(CGVector(dx: dx, dy: dy)), withVelocity: .default,
                thenHoldForDuration: hold)
    }

    // @From("test2Nihao")
    // @Uat("SET-25")
    func test2Nihao() throws {
        try launch()
        XCTAssertEqual(preedit, "", "with 完全访问 no notice")
        step("01-keyboard")
        type("nihao")
        let first = app.buttons["cand-0"]
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        XCTAssertEqual(first.label, "你好")
        XCTAssertEqual(preedit, "ni hao")
        step("02-nihao")
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好")
        app.buttons["key-period"].tap()
        XCTAssertEqual(fieldText(), "你好。")
        step("03-committed")
        // a sentence: the models at work, the first candidate tapped
        type("woxiangchifan")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        step("04-sentence")
        app.buttons["cand-0"].tap()
        XCTAssertTrue(fieldText().hasPrefix("你好。"))
        XCTAssertGreaterThan(fieldText().count, 3)
        step("05-picked")
    }

    /// Backspace takes an emoji whole, and one of a run of the same.
    // @From("testEditEmoji")
    // @Uat("KB-10")
    func testEditEmoji() throws {
        try launch(["-text", "哈哈👨‍👩‍👧👍🏽🇨🇳😀"])
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.5)).tap()
        for left in ["哈哈👨‍👩‍👧👍🏽🇨🇳", "哈哈👨‍👩‍👧👍🏽", "哈哈👨‍👩‍👧", "哈哈", "哈"] {
            app.buttons["key-backspace"].tap()
            wait(left)
        }
        type("nihao")
        app.buttons["key-space"].tap()
        wait("哈你好")
    }

    /// The engine's data from the keyboard's bundle: emoji among the candidates, a character by its parts (拆字).
    // @From("testEngineData")
    func testEngineData() throws {
        try need("emoji", "chaizi")
        try launch()
        type("kaixin")
        XCTAssertTrue(candidate("😄").waitForExistence(timeout: 5))
        step("21-emoji")
        candidate("😄").tap()
        wait("😄")
        type("uniuniuniu")
        XCTAssertTrue(candidate("犇").waitForExistence(timeout: 5))
        step("22-chaizi")
        candidate("犇").tap()
        wait("😄犇")
    }

    /// The last of the pinyin picked in the whole list brings the keys back, though 联想 follows.
    // @From("testExpandedPredicting")
    // @Uat("PY-200")
    func testExpandedPredicting() throws {
        try launch()
        type("shi")
        XCTAssertTrue(app.buttons["expand"].waitForExistence(timeout: 5))
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        let common = NSPredicate(format: "label IN {'事', '市', '使', '师', '世', '式', '实', '十', '始', '室'}")
        let cell = app.collectionViews["expanded"].cells.matching(common).firstMatch
        XCTAssertTrue(cell.exists, app.debugDescription)
        let word = cell.label
        cell.tap()
        wait(word)
        XCTAssertTrue(app.buttons["drop-predictions"].waitForExistence(timeout: 5), "联想 after it, the list no longer open")
        XCTAssertTrue(app.buttons["key-n"].exists, "the keys back")
    }

    /// A tap on the code row's 你 goes back to it, the row grown; ⌫ takes the pick back, no letter gone; a finger held on
    /// the row moves the cursor under a magnifier, gone as it lifts.
    // @Uat("PY-42", "PY-355")
    func testCodeRowTapAndHold() throws {
        try launch()
        type("nihao")
        candidate("你").tap()
        waitFor(app.staticTexts["preedit"], "label BEGINSWITH '你'")
        func bar(in v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(bar).first }
        let b = try XCTUnwrap(bar(in: h.controller.view))
        let normal = b.codeHeight
        b.tapCode(atX: 9)
        waitFor(app.staticTexts["preedit"], "label BEGINSWITH '你|'")
        XCTAssertGreaterThan(b.codeHeight, normal)
        XCTAssertEqual(app.buttons["cand-0"].label, "你")
        app.buttons["key-backspace"].tap()
        waitFor(app.staticTexts["preedit"], "label == 'ni| hao'")
        b.holdCode(.began, atX: 0)
        waitFor(app.staticTexts["preedit"], "label == '|ni hao'")
        let magnifier = try XCTUnwrap(h.controller.view.subviews.first { $0.accessibilityIdentifier == "code-magnifier" })
        b.holdCode(.changed, atX: 1000)
        waitFor(app.staticTexts["preedit"], "label == 'ni hao'")
        XCTAssertEqual((magnifier as? UILabel)?.text, " hao|")
        b.holdCode(.ended, atX: 1000)
        XCTAssertNil(magnifier.superview)
        type("a")
        XCTAssertEqual(b.codeHeight, normal, "back as the cursor is at the end again")
    }

    /// A tap on a syllable not yet picked lists its characters alone, one picked changes only it, ⌫ takes that back; past
    /// the end the whole is listed again.
    // @Uat("PY-420")
    func testCodeRowTapOnASyllable() throws {
        try launch()
        type("nihaoma")
        func bar(in v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(bar).first }
        let b = try XCTUnwrap(bar(in: h.controller.view))
        waitFor(app.staticTexts["preedit"], "label == 'ni hao ma'")
        let whole = app.buttons["cand-0"].label
        let x = "ni ha".size(withAttributes: [.font: UIFont.systemFont(ofSize: 13)]).width
        b.tapCode(atX: x)
        waitFor(app.staticTexts["preedit"], "label == 'ni ha|o ma'")
        XCTAssertEqual(app.buttons["cand-0"].label.count, 1)
        b.tapCode(atX: 1000)
        waitFor(app.staticTexts["preedit"], "label == 'ni hao ma'")
        XCTAssertEqual(app.buttons["cand-0"].label, whole)
        b.tapCode(atX: x)
        waitFor(app.staticTexts["preedit"], "label CONTAINS '|'")
        let hao = app.buttons["cand-1"].label
        app.buttons["cand-1"].tap()
        waitFor(app.staticTexts["preedit"], "label CONTAINS '\(hao)'")
        app.buttons["key-backspace"].tap()
        waitFor(app.staticTexts["preedit"], "label == 'ni hao ma'")
    }

    /// A code longer than the row is cut at its start: a tap at the row's end is at the code's end. A screen reader's
    /// activation of the row moves nothing.
    // @Uat("PY-354")
    func testLongCodeRow() throws {
        try launch()
        type("womenmingtianzaijianbayihoujiubujianlewomenmingtianzaijianbayihouzaishuo")
        func bar(in v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(bar).first }
        func row(in v: UIView) -> UILabel? { v.accessibilityIdentifier == "preedit" ? v as? UILabel : v.subviews.lazy.compactMap(row).first }
        let b = try XCTUnwrap(bar(in: h.controller.view))
        let code = try XCTUnwrap(row(in: h.controller.view))
        let shown = app.staticTexts["preedit"].label
        XCTAssertTrue(code.accessibilityActivate())
        XCTAssertEqual(app.staticTexts["preedit"].label, shown)
        b.tapCode(atX: code.bounds.width - 30)
        waitFor(app.staticTexts["preedit"], "label CONTAINS '|'")
        let label = app.staticTexts["preedit"].label
        XCTAssertTrue(label.hasSuffix("shuo") && label.suffix(12).contains("|"), label)
    }

    /// The expanded page's bar: a tone keeps the candidates by it, ✕ brings them back, 单 lists lone characters; a tap picks.
    // @From("testFilterBar")
    // @Uat("PY-145")
    func testFilterBar() throws {
        try launch()
        UserDefaults.standard.set("Tone", forKey: "expanded_filter_kind")
        defer { UserDefaults.standard.removeObject(forKey: "expanded_filter_kind") }
        type("shi")
        XCTAssertTrue(app.buttons["expand"].waitForExistence(timeout: 5))
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-6"].waitForExistence(timeout: 5), app.debugDescription)
        let first = app.cells["expanded-0"].label, typed = preedit
        step("filter-bar")
        app.buttons["key-tone-4"].tap()
        let others = Expect(predicate: NSPredicate { _, _ in
            self.app.cells["expanded-0"].exists && self.app.cells["expanded-0"].label != first
        }, object: nil)
        XCTAssertEqual(waiter([others], timeout: 5), .completed, "the list kept by 四声")
        XCTAssertTrue(preedit.hasPrefix(typed), preedit)
        XCTAssertEqual(fieldText(), "在这里打字", "nothing picked by the tone")
        app.buttons["key-clear"].tap()
        app.buttons["key-singles"].tap()
        // 单 as the engine answers
        waitFor(app.buttons["key-singles"], "label == '只列单字：开'", "单 once the engine lists lone characters")
        step("filter-bar-singles")
        let pick = app.cells["expanded-0"].label
        XCTAssertEqual(pick.count, 1, pick)
        app.cells["expanded-0"].tap()
        waitFor(field, "value == '\(pick)'", "a tap still picks")
    }

    /// An emoji used in a field nothing of which is kept is not among the recently used.
    // @From("testEmojiNotKept")
    // @Uat("PAN-60")
    func testEmojiNotKept() throws {
        try need("emoji")
        try launch(["-codeField", "YES"])
        // the app's code field tapped: another field, nothing of which is kept
        let code = field
        XCTAssertTrue(code.waitForExistence(timeout: 5))
        h.otherField { $0.textContentType = .oneTimeCode }
        openToolbar()
        XCTAssertTrue(app.buttons["bar-emoji"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["bar-emoji"].tap()
        let cell = app.cells["emoji-1-6"]
        XCTAssertTrue(cell.waitForExistence(timeout: 5), app.debugDescription)
        let used = cell.label
        cell.tap()
        waitFor(code, "value == '\(used)'")
        app.buttons["emoji-tab-recent"].tap()
        let kept = app.cells.matching(NSPredicate(format: "identifier BEGINSWITH 'emoji-0-' AND label == %@", used)).firstMatch
        XCTAssertFalse(kept.waitForExistence(timeout: 2))
    }

    /// The bar's buttons where they were after typing, in VoiceOver's words; ⋯'s panel changes the keyboard; 联想's ×
    /// brings them back.
    // @From("testToolbar")
    // @Uat("TB-110", "AX-14")
    func testToolbar() throws {
        try launch()
        openToolbar()
        let emoji = app.buttons["bar-emoji"], hide = app.buttons["bar-hide"], more = app.buttons["bar-more"]
        XCTAssertTrue(emoji.exists, app.debugDescription)
        let at = [emoji.frame, hide.frame]
        XCTAssertEqual([emoji.label, hide.label], ["表情", "收起键盘"])
        XCTAssertEqual(app.buttons["bar-clipboard"].label, "剪贴板", "the toolbar opened by ›")
        XCTAssertEqual(app.buttons["key-shift"].label, "大小写")
        XCTAssertEqual(app.buttons["key-backspace"].label, "退格")
        type("nihao")
        waitFor(emoji, "exists == false", "typing")
        XCTAssertEqual(app.buttons["expand"].frame, at[1], "⌄ in the hide key's place")
        app.buttons["key-space"].tap()
        waitFor(app.buttons["drop-predictions"], "exists == true")
        step("44-predictions")
        app.buttons["drop-predictions"].tap()
        waitFor(emoji, "exists == true", "idle again")
        XCTAssertEqual([emoji.frame, hide.frame], at)
        XCTAssertEqual(fieldText(), "你好")
        openToolbar()
        more.tap()
        XCTAssertTrue(app.buttons["more-keyboard"].waitForExistence(timeout: 5))
        step("44-more")
        app.buttons["more-close"].tap()
        waitFor(app.buttons["more-keyboard"], "exists == false", "closed")
        openToolbar()
        more.tap()
        app.buttons["more-keyboard"].tap()
        app.buttons["keyboard-NineKeys"].tap()
        XCTAssertTrue(app.buttons["key-6"].waitForExistence(timeout: 5))
        openToolbar()
        more.tap()
        app.buttons["more-keyboard"].tap()
        app.buttons["keyboard-Full"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
        hide.tap()
        waitFor(app.buttons["key-n"], "exists == false", "hidden")
    }

    /// ⌄ is in 收起键盘's place at every phone's width, not only the simulator's: what stays does not move by a point.
    // @Uat("TB-110")
    func testExpandKeyStaysAtEveryWidth() throws {
        try harness()
        let whole = h.window.frame
        let window = h.window
        // not a defer: a failure leaves the test without running it
        addTeardownBlock { window.frame = whole }
        for width: CGFloat in [320, 375, 390, 393, 402, 430, 440, 844] {
            h.window.frame = CGRect(x: 0, y: 0, width: width, height: whole.height)
            try launch()
            let hide = app.buttons["bar-hide"].frame
            XCTAssertEqual(hide.maxX, width - 4, "the keyboard is \(width) wide")
            type("ni")
            XCTAssertEqual(app.buttons["expand"].frame, hide, "\(width) wide")
        }
    }

    /// The room changed with words up, when the toolbar is not laid out (turned, or iOS's 下一个键盘 key come): ⌄ is already
    /// where 收起键盘 is once they are gone.
    func testExpandKeyFollowsTheRoomWhileTyping() throws {
        try launch()
        let window = h.window, whole = window.frame
        addTeardownBlock { window.frame = whole }
        for (width, switchKey) in [(375, false), (375, true), (320, true), (440, false), (440, true)] as [(CGFloat, Bool)] {
            type("ni")
            window.frame = CGRect(x: 0, y: 0, width: width, height: whole.height)
            h.needsSwitchKey = switchKey
            h.controller.view.setNeedsLayout()
            window.layoutIfNeeded()
            let expand = app.buttons["expand"].frame
            XCTAssertEqual(expand.maxX, width - (switchKey ? 44 : 4), "\(width) wide")
            for _ in 0..<2 { app.buttons["key-backspace"].tap() }
            XCTAssertEqual(app.buttons["bar-hide"].frame, expand, "\(width) wide, 下一个键盘 \(switchKey)")
        }
    }

    /// 符 opens the symbol panel: a category's symbols, one typed goes back to the letters and is among the recently
    /// used; 123 the number board, its keypad and side column typed as they are.
    // @From("test9Panels")
    func test9Panels() throws {
        try launch()
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5))
        app.buttons["category-ascii"].tap()
        step("18-symbols")
        app.buttons["symbol-@"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-recent"].waitForExistence(timeout: 5))
        app.buttons["category-recent"].tap()
        app.buttons["symbol-@"].tap()
        app.buttons["key-numbers"].tap()
        XCTAssertTrue(app.buttons["key-1"].waitForExistence(timeout: 5))
        for k in ["key-1", "key-2", "scroll-+", "key-3", "key-."] { app.buttons[k].tap() }
        step("19-numbers")
        XCTAssertEqual(field.value as? String, "@@12+3.")
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
    }

    /// The symbol panel locked: a symbol of the recently used tapped twice is typed twice, though the first tap makes
    /// it the most recent; 图形 scrolled down stays there as the lock is tapped.
    // @From("testPanelLocked")
    // @Uat("PAN-05")
    func testPanelLocked() throws {
        try launch()
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5))
        app.buttons["key-lock"].tap()
        app.buttons["category-ascii"].tap()
        for s in ["@", "#", "$"] { app.buttons["symbol-\(s)"].tap() }
        app.buttons["category-recent"].tap()
        for _ in 0..<2 { app.buttons["symbol-@"].tap() }
        XCTAssertEqual(fieldText(), "@#$@@")
        app.buttons["category-shapes"].tap()
        for _ in 0..<4 { app.scrollViews["symbols"].swipeUp(velocity: .fast) }
        XCTAssertTrue(app.buttons["symbol-❧"].isHittable)
        app.buttons["key-lock"].tap()
        XCTAssertTrue(app.buttons["symbol-❧"].exists && app.buttons["symbol-❧"].isHittable, "the lock scrolled the grid")
        app.buttons["symbol-❧"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), "unlocked, a pick goes back")
        XCTAssertEqual(fieldText(), "@#$@@❧")
    }

    /// The nine keys: 64 offers ni among the side's syllables, 64426 你好 first, Space commits it; idle, 1 types its
    /// first mark; 重输 drops what is typed.
    // @From("testNine")
    // @Uat("T9-01", "T9-02", "T9-03", "T9-11")
    func testNine() throws {
        try launch(nine: true)
        XCTAssertEqual(app.buttons["nine-side-0"].label, "，", "the side column's marks as typed")
        step("22-nine")
        type("64")
        let ni = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'nine-side-' AND label == 'ni'")).firstMatch
        XCTAssertTrue(ni.waitForExistence(timeout: 5), app.debugDescription)
        // the key's letters after its syllables, said apart from a syllable spelt alike
        let m = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'nine-side-' AND label == '字母 M'")).firstMatch
        XCTAssertTrue(m.exists, app.debugDescription)
        ni.tap()
        XCTAssertTrue(preedit.hasPrefix("ni"), preedit)
        type("426")
        let first = app.buttons["cand-0"]
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        XCTAssertEqual(first.label, "你好")
        step("23-nine-nihao")
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好")
        app.buttons["key-1"].tap()
        XCTAssertEqual(fieldText(), "你好：")
        app.buttons["nine-side-0"].tap()
        XCTAssertEqual(fieldText(), "你好：，")
        type("64")
        app.buttons["key-reset"].tap()
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(fieldText(), "你好：，")
        // while typing 1 parts syllables, and 0 commits the first before itself
        let xian = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'nine-side-' AND label == 'xian'")).firstMatch
        type("9426")
        XCTAssertTrue(xian.waitForExistence(timeout: 5))
        app.buttons["key-reset"].tap()
        type("94126")
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        XCTAssertFalse(xian.exists, "1 did not part 94 from 26")
        XCTAssertEqual(fieldText(), "你好：，")
        app.buttons["key-reset"].tap()
        type("64426")
        XCTAssertEqual(first.label, "你好")
        app.buttons["key-0"].tap()
        XCTAssertEqual(fieldText(), "你好：，你好0")
    }

    /// A nine key's digit, swiped to or under the finger when held, is the digit: idle typed, while typing after
    /// the first candidate. A letter held for commits the list's first whatever page is shown, the rest dropped.
    // @From("testNineHeld")
    // @Uat("T9-10", "T9-22")
    func testNineHeld() throws {
        try launch(nine: true)
        func swipeUp(_ key: String) {
            let c = app.buttons[key].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
            c.press(forDuration: 0.05, thenDragTo: c.withOffset(CGVector(dx: 0, dy: -50)), withVelocity: .fast,
                    thenHoldForDuration: 0.1)
        }
        swipeUp("key-8")
        XCTAssertEqual(fieldText(), "8")
        app.buttons["key-8"].press(forDuration: 1)
        XCTAssertEqual(fieldText(), "88")
        XCTAssertEqual(preedit, "")
        type("64426")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let first = app.buttons["cand-0"].label
        swipeUp("key-2")
        XCTAssertEqual(fieldText(), "88" + first + "2")
        app.buttons["key-reset"].tap()
        let before = fieldText()
        type("64426")
        XCTAssertEqual(app.buttons["cand-0"].label, "你好")
        app.buttons["page-down"].tap()
        XCTAssertNotEqual(app.buttons["cand-0"].label, "你好")
        // 5 held opens on 5, its first letter a key right
        let five = app.buttons["key-5"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        stepWhile("27-nine-held") {
            five.press(forDuration: 0.8, thenDragTo: five.withOffset(CGVector(dx: 36, dy: 0)), withVelocity: .default,
                       thenHoldForDuration: 1.5)
        }
        XCTAssertEqual(preedit, "")
        let typed = String(fieldText().dropFirst(before.count))
        XCTAssertTrue(typed.hasPrefix("你好") && typed.count == 3 && "jklJKL".contains(typed.last!), typed)
    }

    /// Backspace held over something typed stops once that is deleted: the field's text stays.
    // @From("testBackspaceHeld")
    // @Uat("KB-112")
    func testBackspaceHeld() throws {
        try launch(["-text", "xxxxxxxx"])
        type("ni")
        app.buttons["key-backspace"].press(forDuration: 2)
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(fieldText(), "xxxxxxxx")
        app.buttons["key-backspace"].press(forDuration: 2)
        XCTAssertNotEqual(fieldText(), "xxxxxxxx")
    }


    // @From("testShuangpin")
    func testShuangpin() throws {
        let schemes = [("Xiaohe", "nihc"), ("Ziranma", "nihk"), ("MS", "nihk")]
        for (scheme, keys) in schemes {
            try launch(methods: "engine-shuangpin", options: "ShuangpinProfile=\(scheme)")
            XCTAssertEqual(app.buttons["key-;"].exists, scheme == "MS", scheme)
            type(keys)
            waitFirst("你好")
            if scheme == "MS" { step("35-shuangpin-ms") }
            app.buttons["key-space"].tap()
            wait("你好", scheme)
        }
        try launch(methods: "engine-shuangpin", options: "ShuangpinProfile=Luan17", key: "key-lang")
        step("36-luan17")
        app.buttons["key-n"].tap()
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), "typed on 乱序17's keys")
    }

    /// 乱序17's aux code: the keys to press written above a candidate, and two of them find it.
    // @Uat("SP-95")
    func testAuxCodeOnLuan17() throws {
        try launch(methods: "engine-shuangpin", options: "ShuangpinProfile=Luan17,AuxCode=Ziranma", key: "key-lang")
        type("zs")
        XCTAssertTrue(app.buttons["aux-code"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["aux-code"].tap()
        waitAbove("镇", ["JKZh"])
        type("j")
        waitFor(app.staticTexts["preedit"], "label == 'zhen ·JK'")
        type("z")
        waitFirst("镇")
        XCTAssertEqual(preedit, "zhen ·JKZh")
    }

    /// What is drawn over a candidate, not an element of its own.
    private func waitAbove(_ word: String, _ wanted: [String]) {
        func above() -> [String]? {
            func bar(_ v: UIView) -> CandidateBar? { (v as? CandidateBar) ?? v.subviews.lazy.compactMap(bar).first }
            guard let s = bar(h.controller.view).map(\.shown), let i = s.candidates.firstIndex(of: word), i < s.readings.count
            else { return nil }
            return s.readings[i]
        }
        let there = Expect(predicate: NSPredicate { _, _ in above() == wanted }, object: nil)
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "above \(word): \(String(describing: above()))")
    }

    /// The nine keys' aux code: letters above a candidate, any of a key's counting.
    // @Uat("PY-384")
    func testAuxCodeOnTheNineKeys() throws {
        try launch(options: "pinyin_keyboard=NineKeys,AuxCode=Ziranma", key: "key-6")
        type("9436")
        XCTAssertTrue(app.buttons["aux-code"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["aux-code"].tap()
        waitAbove("镇", ["jv"])
        type("58")
        waitFor(app.staticTexts["preedit"], "label == 'zhen ·jv'")
    }

    /// 逐字: a letter for each character.
    // @Uat("PY-385")
    func testAuxCodeALetterACharacter() throws {
        try launch(options: "AuxCode=Ziranma,AuxCodeMode=PerChar", key: "key-n")
        type("zhending")
        XCTAssertTrue(app.buttons["aux-code"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["aux-code"].tap()
        type("jb")
        waitFirst("镇定")
        XCTAssertEqual(preedit, "zhen ding ·jb")
    }

    /// 辅助码直接接着打 with 形 taken off the bar.
    // @Uat("ST-681")
    func testAuxCodeTypedStraightOn() throws {
        try launch(methods: "engine-shuangpin", options: "ShuangpinProfile=Xiaohe,AuxCode=Hexing,AuxCodeButton=False,AuxCodeDirect=True",
                   key: "key-lang")
        type("ulpbf")
        waitFirst("双拼")
        XCTAssertEqual(preedit, "shuang pin ·f")
        XCTAssertFalse(app.buttons["aux-code"].exists)
    }

    /// 乱序17's syllables beside the code, each wide enough for a finger and the row as tall: one tapped is taken, ⌫
    /// gives it back; the nine keys' stay in their column.
    // @Uat("SP-108")
    func testLuan17sSyllablesBesideTheCode() throws {
        func bar(_ v: UIView) -> CandidateBar? { (v as? CandidateBar) ?? v.subviews.lazy.compactMap(bar).first }
        try launch(methods: "engine-shuangpin", options: "ShuangpinProfile=Luan17", key: "key-lang")
        let b = try XCTUnwrap(bar(h.controller.view))
        XCTAssertEqual(b.codeHeight, 32)
        XCTAssertTrue(b.syllables.isHidden)
        type("hh")
        let pa = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'code-syllable-' AND label == 'pa'")).firstMatch
        XCTAssertTrue(pa.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(preedit, "hua")
        XCTAssertEqual(app.buttons["code-syllable-0"].label, "hua")
        let letter = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'code-syllable-' AND label == '字母 P'")).firstMatch
        XCTAssertTrue(letter.exists, "the key's letter said apart")
        XCTAssertGreaterThanOrEqual(pa.frame.width, 40)
        XCTAssertGreaterThanOrEqual(pa.frame.height, 31)
        XCTAssertGreaterThanOrEqual(app.buttons["code-syllable-0"].frame.minX, app.staticTexts["preedit"].frame.maxX)
        let hua = ("hua" as NSString).size(withAttributes: [.font: UIFont.systemFont(ofSize: 16)]).width
        XCTAssertGreaterThanOrEqual(app.buttons["code-syllable-0"].frame.width, hua + 16, "on one line: the strip scrolls")
        step("50-luan17-syllables")
        // a screen reader's way back to the whole, over the last letter's right half
        func end() -> UIAccessibilityElement? {
            b.syllablesRead(b.shown)?.compactMap { $0 as? UIAccessibilityElement }.first { $0.accessibilityLabel == "整句" }
        }
        XCTAssertNil(end())
        b.tapCode(atX: 4)
        waitFor(app.staticTexts["preedit"], "label CONTAINS '|'")
        XCTAssertFalse(b.syllables.isHidden)
        let whole = try XCTUnwrap(end())
        XCTAssertGreaterThan(whole.accessibilityFrameInContainerSpace.width, 1)
        XCTAssertTrue(whole.accessibilityActivate())
        waitFor(app.staticTexts["preedit"], "label == 'hua'")
        pa.tap()
        waitFor(app.staticTexts["preedit"], "label == 'pa'")
        XCTAssertTrue(b.syllables.isHidden, "nothing left to take")
        XCTAssertFalse(b.shown.candidates.contains("花"))
        app.buttons["key-backspace"].tap()
        waitFor(app.staticTexts["preedit"], "label == 'hua'")
        XCTAssertFalse(b.syllables.isHidden)
        // turned, where a taller row would cost the keys their height
        let rowTop = b.syllables.convert(b.syllables.bounds, to: b).minY
        b.syllablesInWords = true
        b.layoutIfNeeded()
        let words = b.syllables.convert(b.syllables.bounds, to: b)
        XCTAssertGreaterThan(words.minY, rowTop)
        XCTAssertGreaterThanOrEqual(words.height, 28)
        XCTAssertTrue(b.wordsFrame.contains(words), "\(words) in \(b.wordsFrame)")
        b.syllablesInWords = false
        b.layoutIfNeeded()
        XCTAssertEqual(b.syllables.convert(b.syllables.bounds, to: b).minY, rowTop)
        // the engine gone mid-word: nothing of the word stays up
        Typing.shared.close()
        Typing.shared.dropped?()
        XCTAssertTrue(b.syllables.isHidden, "the syllables go with the code")
        XCTAssertTrue(b.shown.candidates.isEmpty)
        try launch(nine: true)
        type("64")
        XCTAssertTrue(try XCTUnwrap(bar(h.controller.view)).syllables.isHidden, "the nine keys' are in their column")
    }

    /// 五笔 with its roots on the keys, a word typed a character at a time learned with no tap; 拼 looks a character up; 仓颉.
    // @From("testTables")
    func testTables() throws {
        try launch(methods: "engine-wubi", options: "Wubi/KeyLabels=Roots")
        step("37-wubi-roots")
        stepWhile("38-wubi-roots-held") { app.buttons["key-q"].press(forDuration: 2) }
        wait("在这里打字", "a key held for its roots types nothing")
        // 李 sb, 明 je: not the table's word; the comma ends the run, learned then
        for (code, text) in [("sb", "李"), ("je", "李明")] {
            type(code)
            app.buttons["key-space"].tap()
            wait(text)
        }
        app.buttons["key-comma"].tap()
        wait("李明，")
        XCTAssertFalse(app.staticTexts["notice"].exists, "nothing asked:\n\(app.debugDescription)")
        type("sbje")
        XCTAssertTrue(candidate("李明").waitForExistence(timeout: 5) || fieldText() == "李明，李明", "not learned: \(fieldText())")
        try launch(methods: "engine-cangjie")
        type("a")
        waitFirst("日")
    }

    // @From("testStroke")
    func testStroke() throws {
        try launch(methods: "engine-stroke", key: "key-reset")
        step("39-stroke")
        for k in ["h", "s", "p", "n", "z"] { app.buttons["key-\(k)"].tap() }
        XCTAssertTrue(candidate("李").waitForExistence(timeout: 5), app.debugDescription)
        step("40-stroke-typed")
        candidate("李").tap()
        wait("李")
    }

    /// Split strokes: the cursor goes among them, a word picked of them is gone back to and taken back.
    // @Uat("TBL-126")
    func testStrokeCodeRow() throws {
        try launch(methods: "engine-stroke", key: "key-reset")
        // the words are read off the main thread: strokes typed before them list characters alone, not listed again
        let listed = h.until {
            app.buttons["key-reset"].tap()
            // six characters' strokes: with fewer a longer word is before 晚上
            for k in ["s", "z", "split", "s", "h", "split", "s", "z", "split", "n", "n", "split", "s", "z", "split", "p", "z"] { app.buttons["key-\(k)"].tap() }
            return candidate("晚上").exists
        }
        XCTAssertTrue(listed, app.debugDescription)
        func bar(in v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(bar).first }
        let b = try XCTUnwrap(bar(in: h.controller.view))
        b.tapCode(atX: 0)
        waitFor(app.staticTexts["preedit"], "label == \"|丨乛'丨一'丨乛'丶丶'丨乛'丿乛\"")
        step("strokes-cursor")
        b.tapCode(atX: 1000)
        candidate("晚上").tap()
        waitFor(app.staticTexts["preedit"], "label == \"晚上丨乛'丶丶'丨乛'丿乛\"")
        wait("在这里打字", "the pick is not in the field yet")
        b.tapCode(atX: 9)
        waitFor(app.staticTexts["preedit"], "label == \"晚上|丨乛'丶丶'丨乛'丿乛\"")
        XCTAssertEqual(app.buttons["cand-0"].label, "晚上")
        step("strokes-picked-again")
        app.buttons["key-backspace"].tap()
        waitFor(app.staticTexts["preedit"], "label == \"丨乛'丨一|'丨乛'丶丶'丨乛'丿乛\"")
    }

    /// The space slid left moves the cursor by whole characters, then in the pinyin.
    // @From("testSpaceSlides")
    // @Uat("KB-17")
    func testSpaceSlides() throws {
        try launch(["-text", "好👨‍👩‍👧👍a"])
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.5)).tap()
        drag("space", -35, 0)
        app.buttons["key-q"].press(forDuration: 0.8)
        let text = fieldText()
        XCTAssertTrue(["好👨‍👩‍👧1👍a", "好1👨‍👩‍👧👍a"].contains(text), text)
        type("nihao")
        drag("space", -15, 0)
        XCTAssertTrue(preedit.contains("|") && !preedit.hasSuffix("|"), preedit)
        XCTAssertEqual(fieldText(), text)
        app.buttons["key-space"].tap()
        // a part picked leads what is left of the pinyin: picked too
        if !preedit.isEmpty { app.buttons["key-space"].tap() }
        XCTAssertEqual(fieldText(), text.replacingOccurrences(of: "1", with: "1你好"), "nothing lost of what was typed")
    }

    /// ⌫ swiped left deletes at the lift what the strip says, also held past the strip's 3 s, back again nothing; up
    /// clears, down puts back, also all the field had and pinyin typed.
    // @From("testBackspaceSwipes")
    // @Uat("KB-13")
    func testBackspaceSwipes() throws {
        try launch(["-text", "今天天气很好"])
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.5)).tap()
        stepWhile("30-backspace-swipe") { drag("backspace", -25, 0, hold: 4) }
        XCTAssertEqual(fieldText(), "今天天气")
        drag("backspace", 0, -60)
        XCTAssertNotEqual(fieldText(), "今天天气")
        drag("backspace", 0, 60)
        XCTAssertEqual(fieldText(), "今天天气")
        drag("backspace", -250, 0)
        // empty, the placeholder shows
        XCTAssertEqual(fieldText(), "在这里打字")
        drag("backspace", 0, 60)
        XCTAssertEqual(fieldText(), "今天天气", "all a swipe took")
        type("nihao")
        drag("backspace", 0, -60)
        // the notice takes the bar's place
        XCTAssertFalse(app.staticTexts["preedit"].exists && preedit != "")
        drag("backspace", 0, 60)
        XCTAssertEqual(preedit.filter(\.isLetter), "nihao", "typed again")
        XCTAssertEqual(fieldText(), "今天天气")
        drag("backspace", -60, 0)
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(fieldText(), "今天天气")
    }

    /// The user's swipes: a's up is 选输入法, the next one under the finger; s's is 切输入法. With 笔画筛选 a line drawn
    /// across the letters while typing is a stroke, not a letter.
    // @From("testKeySwipes")
    func testKeySwipes() throws {
        try launch(options: "key_swipes=full/a.up\tchoose_input_method\\nfull/s.up\tswitch_input_method")
        stepWhile("32-method-menu") { drag("a", 0, -50, hold: 2.5) }
        // a sentence's start
        type("hello")
        wait("Hello")
        drag("s", 0, -50)
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        wait("Hello")
    }

    // @From("testStrokeFilter")
    // @Uat("KB-42")
    func testStrokeFilter() throws {
        try launch(options: "key_drawing=StrokeFilter")
        type("shi")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let first = app.buttons["cand-0"].label, typed = preedit
        // 丿 first
        drag("t", -60, 70)
        let others = Expect(predicate: NSPredicate { _, _ in self.app.buttons["cand-0"].label != first }, object: nil)
        XCTAssertEqual(waiter([others], timeout: 5), .completed)
        XCTAssertTrue(preedit.hasPrefix(typed), preedit)
    }

    /// 五笔: a line on its keys is a stroke or a tone of what is composed, and types nothing.
    // @Uat("TBL-141")
    func testATableFiltersByStrokeAndTone() throws {
        try launch(methods: "engine-wubi", options: "key_drawing=StrokeFilter", key: "key-q")
        UserDefaults.standard.set("Stroke", forKey: "expanded_filter_kind")
        defer { UserDefaults.standard.removeObject(forKey: "expanded_filter_kind") }
        type("w")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        drag("f", 110, 0)
        waitPreedit("一")
        app.buttons["key-backspace"].tap()
        UserDefaults.standard.set("Tone", forKey: "expanded_filter_kind")
        drag("x", 80, -60)
        waitPreedit("ˊ")
        XCTAssertEqual(fieldText(), "在这里打字", "nothing typed by a line")
    }

    /// 筛选方式 tones: lines drawn are ˉ ˊ ˋ, straight down nothing; strokes again once flipped back. @Uat KB-450
    // @Uat("KB-450")
    func testToneFilterOnTheKeys() throws {
        try launch(options: "key_drawing=StrokeFilter")
        UserDefaults.standard.set("Tone", forKey: "expanded_filter_kind")
        defer { UserDefaults.standard.removeObject(forKey: "expanded_filter_kind") }
        type("zhong")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        drag("w", 110, 0)
        drag("x", 80, -60)
        // ˋ from its lower end
        drag("n", -60, -70)
        drag("t", 0, 80)
        waitPreedit("ˉˊˋ")
        XCTAssertFalse(app.staticTexts["调"].exists)
        UserDefaults.standard.set("Stroke", forKey: "expanded_filter_kind")
        drag("t", 0, 80)
        // the engine shows strokes before tones
        waitPreedit("丨ˉˊˋ")
    }

    // two fingers on s and k, the second 30 ms after, swiped together by dx, dy points
    private func twoFingers(_ dx: CGFloat, _ dy: CGFloat) {
        let a = at("s"), b = at("k")
        func path(_ p: CGPoint, _ t0: TimeInterval) -> KeyboardHarness.TimedFinger {
            var points: KeyboardHarness.TimedFinger = [(p.x, p.y, t0)]
            for i in 1...10 {
                let f = CGFloat(i) / 10
                points.append((p.x + dx * f, p.y + dy * f, 0.03 + 0.016 * Double(i)))
            }
            points.append((p.x + dx, p.y + dy, 0.25))
            return points
        }
        h.touches([path(a, 0), path(b, 0.03)])
    }

    /// 两指手势 (KB-451, KB-452): left flips 筛选方式 to tones, a line drawn then is ˊ; down opens ⋯'s panel; up does
    /// nothing till set to 收起键盘; nothing typed by any.
    // @Uat("KB-451", "KB-452")
    func testTwoFingerSwipes() throws {
        try launch(options: "key_drawing=StrokeFilter")
        UserDefaults.standard.set("Stroke", forKey: "expanded_filter_kind")
        defer { UserDefaults.standard.removeObject(forKey: "expanded_filter_kind") }
        type("zhong")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let width = app.buttons["key-s"].frame.width
        twoFingers(-2.5 * width, 0)
        XCTAssertEqual(UserDefaults.standard.string(forKey: "expanded_filter_kind"), "Tone")
        // the notice takes the bar's place, the preedit's too
        XCTAssertTrue(app.staticTexts["notice"].waitForExistence(timeout: 3))
        XCTAssertEqual(app.staticTexts["notice"].label, "声调筛选")
        drag("x", 80, -60)
        waitPreedit("ˊ")
        let height = app.buttons["key-s"].frame.height
        app.buttons["key-space"].tap()
        twoFingers(0, 0.9 * height)
        XCTAssertTrue(app.buttons["more-close"].waitForExistence(timeout: 3), "⋯'s panel pulled down")
        app.buttons["more-close"].tap()
        XCTAssertFalse(app.buttons["more-close"].exists)
        let dismissed = h.system.dismissed
        twoFingers(0, -0.9 * height)
        XCTAssertEqual(h.system.dismissed, dismissed, "up: nothing by default")
        try launch(options: "two_finger_gestures=on;up=hide_keyboard")
        twoFingers(0, -0.9 * height)
        XCTAssertEqual(h.system.dismissed, dismissed + 1)
        XCTAssertFalse(app.buttons["cand-0"].exists)
    }

    /// 打开 ⋯ 面板 over pinyin typed: nothing committed, the panel there till closed, what is typed typed on.
    // @Uat("KB-474")
    func testPanelCommand() throws {
        try launch(options: "key_swipes=@1\tfirst-up\nfull/q.up\tpanel")
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let height = app.buttons["key-s"].frame.height
        twoFingers(0, 0.9 * height)
        XCTAssertTrue(app.buttons["more-close"].waitForExistence(timeout: 3), "two fingers down")
        app.buttons["more-close"].tap()
        drag("q", 0, -60)
        XCTAssertTrue(app.buttons["more-close"].waitForExistence(timeout: 3), "the swipe's command")
        XCTAssertEqual(preedit.filter(\.isLetter), "ni")
        app.buttons["more-close"].tap()
        XCTAssertFalse(app.buttons["more-close"].exists)
        type("hao")
        XCTAssertEqual(preedit.filter(\.isLetter), "nihao")
    }

    /// ⋯'s buttons over pinyin typed: 简繁 and its like and 用我的输入习惯 leave it typed and the panel open; another keyboard
    /// picked there ends it.
    // @Uat("KB-474")
    func testPanelButtonsOverTypedText() throws {
        try launch(options: "key_swipes=@1\tfirst-up\nfull/q.up\tpanel")
        var written = ""
        // each and back, a word typed on after either: what is drawn may have nothing behind it
        for key in ["trad_simp", "full_width", "punctuation", "habits"].flatMap({ [$0, $0] }) {
            type("ni")
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
            press(key)
            XCTAssertEqual(preedit.filter(\.isLetter), "ni", key)
            XCTAssertTrue(app.buttons["more-close"].exists, key)
            app.buttons["more-close"].tap()
            type("ha")
            app.buttons["key-backspace"].tap()
            type("ao")
            waitFor(app.buttons["cand-0"], "label == '你好'", key)
            app.buttons["key-space"].tap()
            written += "你好"
            XCTAssertEqual(fieldText(), written, key)
        }
        // the last letter's Backspace, and none of the field's text
        type("n")
        press("habits")
        app.buttons["more-close"].tap()
        app.buttons["key-backspace"].tap()
        XCTAssertEqual(preedit.filter(\.isLetter), "")
        XCTAssertEqual(fieldText(), written)
        type("ni")
        openPanel()
        app.buttons["more-keyboard"].tap()
        XCTAssertTrue(app.buttons["keyboard-Keys18"].waitForExistence(timeout: 3))
        app.buttons["keyboard-Keys18"].tap()
        XCTAssertTrue(app.buttons["key-r1c1"].waitForExistence(timeout: 5))
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(fieldText(), written, "another keyboard ends the word")
    }

    private func openPanel() {
        drag("q", 0, -60)
        XCTAssertTrue(app.buttons["more-close"].waitForExistence(timeout: 3))
    }

    private func press(_ key: String) {
        openPanel()
        // a switch says itself on or off, 用我的输入习惯 changes its name
        let button = app.buttons["more-\(key)"], said = { "\(button.label) \(button.value ?? "")" }
        let was = said()
        button.tap()
        let changed = Expect(predicate: NSPredicate { _, _ in said() != was }, object: nil)
        XCTAssertEqual(waiter([changed], timeout: 5), .completed, "\(key): \(was)")
        // what is said takes the preedit's place
        if app.staticTexts["notice"].exists { h.advance(8.5) }
    }

    /// 清掉最近 over pinyin: put in, the bar emptied, and typing goes on; English's 单词提示 leaves the panel and the word.
    // @Uat("KB-474")
    func testClearAndWordHintOverTypedText() throws {
        try launch(options: "key_swipes=@1\tfirst-up\nfull/q.up\tpanel")
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        openPanel()
        app.buttons["more-clear_recent"].tap()
        app.buttons["clear-Hour"].tap()
        XCTAssertTrue(app.buttons["clear-confirm"].waitForExistence(timeout: 3))
        app.buttons["clear-confirm"].tap()
        h.advance(8.5)
        XCTAssertEqual(fieldText(), "你")
        XCTAssertEqual(preedit, "")
        XCTAssertFalse(app.buttons["cand-0"].exists)
        type("hao")
        waitFor(app.buttons["cand-0"], "label == '好'", "typed on")
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好")
        app.buttons["key-lang"].tap()
        type("hel")
        press("word_hint")
        XCTAssertTrue(app.buttons["more-close"].exists)
        app.buttons["more-close"].tap()
        type("lo")
        XCTAssertEqual(fieldText(), "你好hello")
    }

    /// The panels' 最近 go with it, those used before the span stay.
    // @Uat("TB-131")
    func testClearRecentClearsThePanelsRecents() throws {
        try launch(options: "key_swipes=@1\tfirst-up\nfull/q.up\tpanel")
        let old = KeyClock.date().addingTimeInterval(-7200)
        RecentStore.use("🐱", .emoji, at: old, in: h.settings)
        RecentSymbols.use("@", at: old, in: h.settings, habits: true)
        RecentStore.use("🐶", .emoji, in: h.settings)
        RecentStore.use("^_^", .emoticon, in: h.settings)
        RecentSymbols.use("#", in: h.settings, habits: true)
        openPanel()
        app.buttons["more-clear_recent"].tap()
        app.buttons["clear-Hour"].tap()
        XCTAssertTrue(app.buttons["clear-confirm"].waitForExistence(timeout: 3))
        app.buttons["clear-confirm"].tap()
        XCTAssertEqual(RecentStore.shown(.emoji, in: h.settings), ["🐱"])
        XCTAssertEqual(RecentStore.shown(.emoticon, in: h.settings), [])
        XCTAssertEqual(RecentSymbols.list(in: h.settings, habits: true), ["@"])
    }

    /// 快速输入's keyword from English too: its first entry goes in before 清掉最近 clears.
    // @Uat("KB-474")
    func testClearOverQuickInputFromEnglish() throws {
        try launch(options: "key_swipes=@1\tfirst-up\nfull/q.up\tpanel")
        let book = QuickPhrases(host: try XCTUnwrap(ClipStore.host))
        XCTAssertTrue(try book.put(old: nil, phrase: QuickPhrase(key: "gh", content: "https://github.com/", note: "", folder: "", variables: false),
                                   now: ClipStore.now))
        app.buttons["key-lang"].tap()
        h.controller.gesture(.command("quick_input"))
        type("gh")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
        openPanel()
        app.buttons["more-clear_recent"].tap()
        app.buttons["clear-Hour"].tap()
        XCTAssertTrue(app.buttons["clear-confirm"].waitForExistence(timeout: 3))
        app.buttons["clear-confirm"].tap()
        XCTAssertEqual(fieldText(), "https://github.com/")
        XCTAssertFalse(app.buttons["cand-0"].exists)
    }

    /// And Unicode's code: its first character.
    // @Uat("KB-474", "QU-06")
    func testClearOverUnicodeFromEnglish() throws {
        try launch(options: "key_swipes=@1\tfirst-up\nfull/q.up\tpanel")
        app.buttons["key-lang"].tap()
        h.controller.gesture(.command("unicode"))
        type("smile")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
        let first = app.buttons["cand-0"].label
        XCTAssertEqual(fieldText(), h.proxy.placeholder, "the code is not typed into the field")
        openPanel()
        app.buttons["more-clear_recent"].tap()
        app.buttons["clear-Hour"].tap()
        XCTAssertTrue(app.buttons["clear-confirm"].waitForExistence(timeout: 3))
        app.buttons["clear-confirm"].tap()
        XCTAssertNotEqual(fieldText(), h.proxy.placeholder)
        XCTAssertTrue(first.contains(fieldText()), "\(fieldText()) of \(first)")
        XCTAssertFalse(app.buttons["cand-0"].exists)
    }

    /// 切键盘 swiped over pinyin typed: its first candidate goes in, then the list opens, cancelled or not.
    // @Uat("KB-518")
    func testChooseKeyboardSwipeOverTypedText() throws {
        for (row, there) in [("keyboard-Keys18", "key-r1c1"), ("keyboard-NineKeys", "key-4"), ("keyboard-cancel", "key-n")] {
            try launch(options: "key_swipes=@1\tfirst-up\nfull/w.up\tchoose_keyboard")
            type("ni")
            let first = app.buttons["cand-0"]
            XCTAssertTrue(first.waitForExistence(timeout: 5))
            let word = first.label
            drag("w", 0, -60)
            XCTAssertTrue(app.buttons[row].waitForExistence(timeout: 3))
            XCTAssertEqual(fieldText(), word, "in before the list opens")
            app.buttons[row].tap()
            XCTAssertTrue(app.buttons[there].waitForExistence(timeout: 5), row)
            XCTAssertEqual(preedit, "", row)
            XCTAssertEqual(fieldText(), word, row)
        }
    }

    /// 收起键盘, by a key's swipe or two fingers: the first candidate goes in before the keyboard does; with nothing typed
    /// nothing does.
    // @Uat("KB-518")
    func testHideKeyboardOverTypedText() throws {
        try launch(options: "key_swipes=@1\tfirst-up\nfull/w.up\thide_keyboard\ntwo_finger_gestures=on;up=hide_keyboard")
        let away = h.system.dismissed
        type("ni")
        let first = app.buttons["cand-0"]
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        let word = first.label
        drag("w", 0, -60)
        h.settle()
        XCTAssertEqual(h.system.dismissed, away + 1)
        XCTAssertEqual(h.proxy.text, word)
        h.show()
        XCTAssertEqual(preedit, "")
        drag("w", 0, -60)
        h.settle()
        XCTAssertEqual(h.system.dismissed, away + 2)
        XCTAssertEqual(h.proxy.text, word, "nothing typed")
    }

    /// Another keyboard picked in ⋯ over a word half typed: the word is gone, none of it in the field, as Android's; the one
    /// ticked leaves it. So for 快速输入's keyword.
    // @Uat("LC-68")
    func testAnotherKeyboardPickedOverTypedText() throws {
        try launch()
        func choose(_ keyboard: String, _ there: String) {
            h.controller.panels.act("keyboard")
            XCTAssertTrue(app.buttons["keyboard-\(keyboard)"].waitForExistence(timeout: 3), keyboard)
            app.buttons["keyboard-\(keyboard)"].tap()
            XCTAssertTrue(app.buttons[there].waitForExistence(timeout: 5), keyboard)
        }
        func nothingLeft(_ note: String) {
            XCTAssertEqual(preedit, "", note)
            XCTAssertFalse(app.buttons["cand-0"].exists, note)
            XCTAssertEqual(h.proxy.text, "", note)
        }
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        choose("Full", "key-n")
        XCTAssertEqual(preedit.filter(\.isLetter), "ni", "the one there is")
        choose("NineKeys", "key-4")
        nothingLeft("26 to nine")
        for key in ["6", "4"] { app.buttons["key-\(key)"].tap() }
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        choose("Full", "key-n")
        nothingLeft("nine to 26")
        type("ni")
        choose("Keys18", "key-r1c1")
        nothingLeft("26 to 18")
        choose("Full", "key-n")
        h.controller.panels.act("quick_input")
        h.advance(0.3)
        type("zq")
        choose("NineKeys", "key-4")
        nothingLeft("快速输入's keyword")
        choose("Full", "key-n")
        type("nihao")
        app.buttons["key-space"].tap()
        XCTAssertEqual(h.proxy.text, "你好", "typed on")
    }

    /// The command 全/单 is 展开候选's key: the folded bar lists lone characters, the page's key shows it, either turns it off.
    // @Uat("KB-486")
    func testSinglesCommand() throws {
        try launch(options: "key_swipes=@1\tfirst-up\nfull/q.up\tsingles")
        drag("q", 0, -60)
        XCTAssertEqual(fieldText(), "在这里打字", "nothing typed")
        type("changcheng")
        let first = app.buttons["cand-0"]
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        let word = first.label
        drag("q", 0, -60)
        waitFor(first, "label != '\(word)'", "lone characters")
        XCTAssertEqual(first.label.count, 1, first.label)
        XCTAssertFalse(app.buttons["key-singles"].exists, "not opened")
        app.buttons["expand"].tap()
        waitFor(app.buttons["key-singles"], "label == '只列单字：开'", "the page's key")
        app.buttons["key-singles"].tap()
        waitFor(app.buttons["key-singles"], "label == '只列单字：关'", "off by the key")
        XCTAssertEqual(preedit.filter(\.isLetter), "changcheng")
        app.buttons["expand"].tap()
        waitFor(first, "label == '\(word)'", "all again")
        XCTAssertEqual(h.controller.panels.flipSingles(), true)
        XCTAssertEqual(h.controller.panels.flipSingles(), false)
        h.controller.gesture(.command("quick_input"))
        type("rq")
        XCTAssertNil(h.controller.panels.flipSingles(), "快速输入 has none to flip: nothing is said")
    }

    /// Two thumbs down at once: both keys typed, in the order they lift. Down one after the other is for youmo-board's
    /// tests: XCTest takes one finger for the other there.
    // @From("testOverlappingTaps")
    // @Uat("KB-453")
    func testOverlappingTaps() throws {
        try launch()
        for word in ["ni", "in"] {
            let first = at(String(word.prefix(1))), last = at(String(word.suffix(1)))
            // the one that stays goes first, or it is taken for the one that lifted
            h.touches([[(last.x, last.y, 0), (last.x, last.y, 0.2)], [(first.x, first.y, 0), (first.x, first.y, 0.1)]])
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), word)
            XCTAssertEqual(preedit.filter(\.isLetter), word)
            app.buttons["key-space"].tap()
        }
    }

    // Space tapped [n] times 0.1 s apart on the keyboard's own clock
    private func spaces(_ n: Int) {
        let space = at("space")
        h.touches((0..<n).map { i -> KeyboardHarness.TimedFinger in
            let t = 0.1 * Double(i)
            return [(space.x, space.y, t), (space.x, space.y, t + 0.05)]
        })
    }

    /// 连按两下空格打出: a second space within 0.3 s takes the first's place; a third is a space, the pair used up.
    // @Uat("KB-371")
    func testDoubleSpace() throws {
        try launch(options: "double_space=FullStop")
        spaces(3)
        wait("。 ", "a quick pair, then a space")
    }

    /// The pair after a candidate the first put in: the mark follows it.
    // @Uat("KB-371")
    func testDoubleSpaceAfterACandidate() throws {
        try launch(options: "double_space=FullStop")
        type("nihao")
        waitFirst("你好")
        spaces(2)
        wait("你好。")
    }

    /// A mark of the nine keys' column, or a candidate, between two spaces makes them no pair.
    // @Uat("KB-371")
    func testDoubleSpaceWithAMarkOrACandidateBetween() throws {
        try launch(options: "double_space=FullStop")
        app.buttons["key-space"].tap()
        h.controller.typeText("，")
        app.buttons["key-space"].tap()
        wait(" ， ")
        app.buttons["key-backspace"].tap()
        wait(" ，")
        type("nihao")
        waitFirst("你好")
        app.buttons["key-space"].tap()
        XCTAssertTrue(h.until { app.buttons["cand-0"].exists && app.buttons["cand-0"].label != "你好" }, "what may follow")
        let next = app.buttons["cand-0"].label
        app.buttons["cand-0"].tap()
        app.buttons["key-space"].tap()
        XCTAssertTrue(h.until { fieldText().hasPrefix(" ，你好\(next)") }, fieldText())
        XCTAssertFalse(fieldText().contains("。"), fieldText())
    }

    /// Too far apart: two spaces.
    // @Uat("KB-371")
    func testDoubleSpaceSlow() throws {
        try launch(options: "double_space=FullStop")
        app.buttons["key-space"].tap()
        h.advance(0.5)
        app.buttons["key-space"].tap()
        wait("  ")
    }

    /// The first picked a part, the rest still typed: the second goes to the engine, and uses the pair up all the same.
    func testDoubleSpaceStillTypingAfterTheFirst() throws {
        try launch(options: "double_space=FullStop")
        type("nihao")
        waitFirst("你好")
        // a page that starts with a single character: Space picks it, hao left typed
        for _ in 0..<30 where app.buttons["cand-0"].label.count != 1 { app.buttons["page-down"].tap() }
        let part = app.buttons["cand-0"].label
        XCTAssertEqual(part.count, 1, part)
        spaces(3)
        XCTAssertTrue(h.until { fieldText().hasSuffix(" ") }, fieldText())
        XCTAssertTrue(fieldText().hasPrefix(part), fieldText())
        XCTAssertFalse(fieldText().contains("。"), fieldText())
    }

    /// A password's two quick spaces stay two, Chinese chosen there or not.
    // kept as a guard: iOS gives a secure field its own keyboard, but a host may not mark one secure
    // @Uat("KB-371")
    func testDoubleSpaceInAPassword() throws {
        try launch(options: "double_space=FullStop")
        h.otherField { $0.isSecureTextEntry = true }
        // a password starts in English, whose own pair is no mark: the first 🌐 back to pinyin
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "拼音")
        spaces(2)
        wait("  ")
    }

    /// 滑行输入: a line over the letters of nihao is read as it.
    // @From("testGlide")
    // @Uat("PY-50")
    func testGlide() throws {
        try launch(options: "key_drawing=Glide")
        h.touches([glideLine("nihao")])
        waitFirst("你好")
        app.buttons["key-space"].tap()
        wait("你好")
    }
}
