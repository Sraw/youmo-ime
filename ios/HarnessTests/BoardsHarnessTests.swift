import XCTest

/// BoardsUITests' in the harness: the letter keyboards past the full one, 选键盘, the engine's toggles on ⋯, and the
/// swipes that open panels or move to the field's edges.
final class BoardsHarnessTests: HarnessCase {
    private func until(_ e: HElement, _ format: String, _ note: String = "") {
        let there = Expect(predicate: NSPredicate(format: format), object: e)
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "\(note) \(format): \(e.exists ? e.label : "not there")")
    }

    private func taps(_ keys: [String]) {
        for k in keys { app.buttons["key-\(k)"].tap() }
    }

    /// ⋯ open, from the idle bar.
    private func more() {
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-more"].tap()
        XCTAssertTrue(app.buttons["more-close"].waitForExistence(timeout: 5), app.debugDescription)
    }

    private func swipe(_ key: String, up: Bool = true) {
        let f = app.buttons["key-\(key)"].frame
        let c = app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: f.midX, dy: f.midY))
        c.press(forDuration: 0.05, thenDragTo: c.withOffset(CGVector(dx: 0, dy: up ? -50 : 50)), withVelocity: .default,
                thenHoldForDuration: 0.1)
    }

    /// 14 keys: one tap a group, 你好 among what they spell; Space takes the first.
    // @From("testGrouped14")
    // @Uat("KB-176")
    func testGrouped14() throws {
        try launch(options: "pinyin_keyboard=Keys14", key: "key-r1c1")
        step("b1-14-keys")
        // n i h a o
        taps(["r3c3", "r1c4", "r2c3", "r2c1", "r1c5"])
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        candidate("你好").tap()
        until(field, "value == '你好'")
    }

    /// 注音: ㄋㄧˇ offers 你.
    // @From("testZhuyin")
    // @Uat("KB-176")
    func testZhuyin() throws {
        try launch(options: "pinyin_keyboard=ZhuyinFull", key: "key-u")
        XCTAssertEqual(app.buttons["key-s"].label, "ㄋ")
        step("b2-zhuyin")
        taps(["s", "u", "3"])
        XCTAssertTrue(candidate("你").waitForExistence(timeout: 5), app.debugDescription)
        candidate("你").tap()
        until(field, "value == '你'")
    }

    /// English's nine keys: 连按 a key cycles its letters in place; guessing, the digits go to the engine.
    // @From("testEnglishNine")
    // @Uat("KB-176")
    func testEnglishNine() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_keyboard=NineKeys,t9_english_typing=MultiTap,t9_multi_tap=Slow",
               key: "key-4")
        step("b3-english-nine")
        let f = app.buttons["key-4"].frame
        // twice within the 0.9 s: h, not gh
        // in one send: XCTest's own pause between two sends outlasts the 0.9 s
        h.touches([[(f.midX, f.midY, 0), (f.midX, f.midY, 0.05)], [(f.midX, f.midY, 0.3), (f.midX, f.midY, 0.35)]])
        let one = Expect(predicate: NSPredicate { _, _ in self.fieldText().lowercased() == "h" }, object: nil)
        XCTAssertEqual(waiter([one], timeout: 5), .completed, fieldText())
        // a while later the key starts a letter of its own
        sleep(1.2)
        app.buttons["key-4"].tap()
        let two = Expect(predicate: NSPredicate { _, _ in self.fieldText().lowercased() == "hg" }, object: nil)
        XCTAssertEqual(waiter([two], timeout: 5), .completed, fieldText())
    }

    /// 选键盘 from ⋯: the input method's keyboards, a pick drawn at once; back to the full one.
    // @From("testChooseKeyboard")
    // @Uat("TB-128")
    func testChooseKeyboard() throws {
        try launch()
        more()
        app.buttons["more-keyboard"].tap()
        XCTAssertTrue(app.buttons["keyboard-cancel"].waitForExistence(timeout: 5), app.debugDescription)
        step("b4-keyboard-picker")
        XCTAssertTrue(app.buttons["keyboard-Full"].isSelected)
        app.buttons["keyboard-Keys18"].tap()
        XCTAssertTrue(app.buttons["key-r1c1"].waitForExistence(timeout: 5), app.debugDescription)
        more()
        app.buttons["more-keyboard"].tap()
        app.buttons["keyboard-Full"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
    }

    // contract: a keyboard the picker offers and the keys do not draw is a choice that changes nothing
    func testEveryKeyboardOfferedForPinyinIsDrawn() throws {
        try launch()
        let open = { [self] in
            more()
            app.buttons["more-keyboard"].tap()
            XCTAssertTrue(app.buttons["keyboard-cancel"].waitForExistence(timeout: 5), app.debugDescription)
        }
        open()
        let notChoices = ["keyboard-picker", "keyboard-cancel"]
        let offered = h.elements().map(\.id).filter { $0.hasPrefix("keyboard-") && !notChoices.contains($0) }.map { String($0.dropFirst(9)) }
        app.buttons["keyboard-cancel"].tap()
        let seen = drawn(offered) { value in
            open()
            app.buttons["keyboard-\(value)"].tap()
        }
        XCTAssertEqual(seen, ["Full Text", "Keys18 Pinyin18", "Keys14 Pinyin14", "NineKeys Nine", "ZhuyinNine ZhuyinNine", "ZhuyinFull ZhuyinFull"])
    }

    /// 简繁, 全角 and 中英文标点 on ⋯, each named as it is; 繁体 types 中國, and is kept off again.
    // @From("testToggles")
    // @Uat("TB-15", "TB-16", "TB-129")
    func testToggles() throws {
        try launch()
        more()
        // a run before that failed may have left it on
        if app.buttons["more-trad_simp"].label == "繁体" {
            app.buttons["more-trad_simp"].tap()
            until(app.buttons["more-trad_simp"], "label == '简体'")
        }
        XCTAssertEqual(app.buttons["more-full_width"].label, "半角")
        XCTAssertEqual(app.buttons["more-punctuation"].label, "中文标点")
        step("b5-toggles")
        app.buttons["more-trad_simp"].tap()
        until(app.buttons["more-trad_simp"], "label == '繁体'")
        app.buttons["more-close"].tap()
        type("zhongguo")
        // the first, not only among them: 简体 lists 中國 too
        until(app.buttons["cand-0"], "label == '中國'")
        app.buttons["cand-0"].tap()
        until(field, "value == '中國'")
        more()
        app.buttons["more-trad_simp"].tap()
        until(app.buttons["more-trad_simp"], "label == '简体'")
        // the comma key's face follows the toggle, each way, and types what it shows
        app.buttons["more-punctuation"].tap()
        until(app.buttons["more-punctuation"], "label == '英文标点'")
        app.buttons["more-close"].tap()
        until(app.buttons["key-comma"], "label == ','")
        app.buttons["key-comma"].tap()
        until(field, "value ENDSWITH ','")
        more()
        app.buttons["more-punctuation"].tap()
        until(app.buttons["more-punctuation"], "label == '中文标点'")
        app.buttons["more-close"].tap()
        until(app.buttons["key-comma"], "label == '，'")
        app.buttons["key-comma"].tap()
        until(field, "value ENDSWITH '，'")
    }

    /// 网址's pieces go in whole and half width with 全角 on, the long ones two cells wide; ⌫ takes a character.
    // @Uat("PAN-61")
    func testAddressPieces() throws {
        try launch()
        more()
        app.buttons["more-full_width"].tap()
        until(app.buttons["more-full_width"], "label == '全角'")
        app.buttons["more-close"].tap()
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-url"].waitForExistence(timeout: 5))
        app.buttons["category-url"].tap()
        step("symbols-url")
        let www = app.buttons["symbol-www."].frame, https = app.buttons["symbol-https://"].frame
        XCTAssertEqual(https.width, www.width * 2, accuracy: 1)
        XCTAssertEqual(https.minY, www.minY)
        XCTAssertEqual(app.buttons["symbol-http://"].frame.minY, www.minY)
        XCTAssertEqual(app.buttons["symbol-.com"].frame.minX, www.minX)
        XCTAssertEqual(app.buttons["symbol-.com"].frame.minY, www.maxY, accuracy: 1)
        app.buttons["symbol-www."].tap()
        until(field, "value == 'www.'")
        app.buttons["key-symbols"].tap()
        // remembered: no category tapped
        XCTAssertTrue(app.buttons["symbol-.com"].waitForExistence(timeout: 5))
        app.buttons["symbol-.com"].tap()
        until(field, "value == 'www..com'")
        app.buttons["key-backspace"].tap()
        until(field, "value == 'www..co'")
        // the last row, after rows of two-cell pieces
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["symbol-www."].waitForExistence(timeout: 5))
        for _ in 0..<3 { app.scrollViews["symbols"].swipeUp(velocity: .fast) }
        XCTAssertTrue(app.buttons["symbol-+"].isHittable)
        step("symbols-url-end")
        app.buttons["symbol-+"].tap()
        until(field, "value == 'www..co+'")
    }

    /// A key's swipes set to 光标到开头, 光标到结尾, 切键盘 and 表情, the typing guard on: English's x still in the code is
    /// no typing to it, as on Android, so 光标到结尾 runs at once.
    // @From("testSwipeCommands")
    // @Uat("KB-177")
    func testSwipeCommands() throws {
        try launch(methods: "keyboard-us,engine-pinyin",
               options: "key_swipes=full/a.up\tfield_start\\nfull/s.up\tfield_end\\nfull/d.up\tchoose_keyboard\\nfull/f.up\temoji")
        type("ok")
        app.buttons["key-space"].tap()
        swipe("a")
        type("x")
        let start = Expect(predicate: NSPredicate { _, _ in self.fieldText().lowercased().hasPrefix("xok") }, object: nil)
        XCTAssertEqual(waiter([start], timeout: 5), .completed, fieldText())
        swipe("s")
        type("y")
        let end = Expect(predicate: NSPredicate { _, _ in self.fieldText().lowercased().hasSuffix("y") }, object: nil)
        XCTAssertEqual(waiter([end], timeout: 5), .completed, fieldText())
        swipe("d")
        XCTAssertTrue(app.buttons["keyboard-cancel"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["keyboard-cancel"].tap()
        until(app.buttons["keyboard-cancel"], "exists == false")
        swipe("f")
        XCTAssertTrue(app.cells["emoji-1-0"].waitForExistence(timeout: 5), app.debugDescription)
    }

    /// 0.8.0's: 符号面板 and 数字键盘 put what is typed in first; 拆字 is u, back on the letters; 候选词注音 says what it is now;
    /// 手写, which iOS has not, does nothing.
    // @Uat("KB-390", "KB-391")
    func testPanelAndToggleCommands() throws {
        try launch(options: "key_swipes=full/a.up\tsymbols\\nfull/s.up\tnumber_pad\\nfull/d.up\tchaizi\\nfull/f.up\tcandidate_reading"
            + "\\nfull/g.up\thandwriting\\nfull/h.up\tfull_width")
        swipe("h")
        more()
        until(app.buttons["more-full_width"], "label == '全角'")
        app.buttons["more-close"].tap()
        swipe("h")
        type("hao")
        swipe("a")
        XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(fieldText(), "好")
        app.buttons["category-ascii"].tap()
        app.buttons["symbol-@"].tap()
        XCTAssertTrue(app.buttons["key-s"].waitForExistence(timeout: 5))
        swipe("d")
        XCTAssertEqual(preedit, "u")
        type("niuniuniu")
        XCTAssertEqual(app.buttons["cand-0"].label, "犇")
        app.buttons["cand-0"].tap()
        swipe("f")
        XCTAssertTrue(app.staticTexts["notice"].waitForExistence(timeout: 5))
        XCTAssertEqual(app.staticTexts["notice"].label, "候选词注音：拼音")
        swipe("f")
        until(app.staticTexts["notice"], "label == '候选词注音：关'")
        let before = fieldText()
        swipe("g")
        XCTAssertEqual(fieldText(), before)
        swipe("s")
        XCTAssertTrue(app.buttons["key-1"].waitForExistence(timeout: 5))
    }

    /// 0.8.0's toggles while pinyin is typed: it goes in first, and the field is not begun anew, the number pad staying.
    // @Uat("KB-392")
    func testToggleCommandsPutWhatIsTypedInFirst() throws {
        try launch(options: "key_swipes=full/f.up\tcandidate_reading\\nfull/g.up\tpunctuation\\nfull/h.up\tfull_width"
            + "\\nfull/s.up\tnumber_pad\\nnum/1.up\tcandidate_reading")
        for (i, key) in ["f", "g", "g", "h", "h"].enumerated() {
            type("hao")
            swipe(key)
            XCTAssertEqual(fieldText(), String(repeating: "好", count: i + 1), key)
            until(app.staticTexts["preedit"], "label == ''", key)
        }
        // told to the engine: the candidates have their readings
        type("hao")
        func bar(in v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(bar).first }
        XCTAssertEqual(bar(in: h.controller.view)?.shown.readings.first, ["hǎo"])
        swipe("s")
        XCTAssertTrue(app.buttons["key-1"].waitForExistence(timeout: 5))
        swipe("1")
        until(app.staticTexts["notice"], "label == '候选词注音：关'")
        XCTAssertEqual(h.controller.keys.board, "Number")
    }

    /// 打字时不触发编辑类滑动, on as installed: typing pinyin, G's down swipe does nothing and the code stays; straight
    /// after Space it runs.
    // @Uat("KB-350", "KB-351")
    func testAnEditingSwipeWhileTypingDoesNothing() throws {
        try launch(["-text", "ok"], options: "key_swipes=full/g.down\tfield_start")
        type("hao")
        swipe("g", up: false)
        // the code kept shows by its candidates
        XCTAssertEqual(app.buttons["cand-0"].label, "好")
        XCTAssertEqual(fieldText(), "ok")
        XCTAssertEqual(h.proxy.selection.location, 2)
        app.buttons["key-space"].tap()
        XCTAssertEqual(preedit, "")
        XCTAssertGreaterThan(h.proxy.selection.location, 2, fieldText())
        swipe("g", up: false)
        XCTAssertEqual(h.proxy.selection.location, 0, fieldText())
    }

    /// 按键字符和快捷键's lists: Q's swipe types its first, ★; W's switched off has no first, its swipe a tap.
    // @From("testUserKeyLists")
    func testUserKeyLists() throws {
        try launch(methods: "keyboard-us", options: "key_lists=@2\\nfull/q\tset\t:★\tq\t★\\nfull/w\toff")
        swipe("q")
        until(field, "value == '★'")
        swipe("w")
        until(field, "value == '★w'")
    }

    /// 编辑器信息检查器: an ⓘ in ⋯ while the switch is on, what the field says of itself behind it.
    // @Uat("ST-29")
    func testTheFieldInspector() throws {
        try launch()
        more()
        XCTAssertFalse(app.buttons["more-field_info"].exists)
        app.buttons["more-close"].tap()
        h.settings.set(true, forKey: Journal.inspectorKey)
        defer { h.settings.removeObject(forKey: Journal.inspectorKey) }
        more()
        app.buttons["more-field_info"].tap()
        XCTAssertTrue(app.staticTexts["field-keyboardType"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(app.staticTexts["field-keyboardType"].label, "keyboardType：default (0)")
        app.buttons["field-info-close"].tap()
        XCTAssertFalse(app.staticTexts["field-keyboardType"].exists)
    }
}
