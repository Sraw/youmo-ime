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

    private func bar(in v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(bar).first }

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

    /// 五笔 on the 18, 14 and nine keys: 你好, w q v b where each has them (on the nine keys 这么, y p t c, is first of
    /// the same four), its code taken back, English and back, and 仓颉 on its own full keyboard.
    // @Uat("TBL-462")
    func testTableOnKeysOfSeveralLetters() throws {
        let on = [("Keys18", ["r1c2", "r1c1", "r3c3", "r3c4"], "你好"), ("Keys14", ["r1c1", "r1c1", "r3c2", "r3c3"], "你好"), ("NineKeys", ["9", "7", "8", "2"], "这么")]
        for (keyboard, keys, word) in on {
            try launch(methods: "engine-wubi,engine-cangjie,keyboard-us", options: "wubi_keyboard=\(keyboard)", key: "key-\(keys[0])")
            step("tables-\(keyboard)")
            XCTAssertTrue(h.elements().contains { $0.object.accessibilityLabel == "拼" }, keyboard)
            // lit as it is pressed, then out
            for lit in [true, false] {
                taps([keyboard != "NineKeys" ? "apostrophe" : lit ? "lookup" : "lookup-on"])
                XCTAssertEqual(h.controller.keys.method.table?.lookingUp, lit, keyboard)
            }
            taps(keys)
            XCTAssertTrue(candidate(word).waitForExistence(timeout: 5), "\(keyboard) \(app.debugDescription)")
            XCTAssertGreaterThan(try XCTUnwrap(bar(in: h.controller.view)).shown.syllables.count, 1, "\(keyboard): what the keys may be read as")
            if keyboard == "NineKeys" { XCTAssertEqual(app.buttons["key-1"].label, "万能") }
            let typed = try XCTUnwrap(bar(in: h.controller.view)).shown.preedit.count
            taps(["backspace"])
            XCTAssertLessThan(try XCTUnwrap(bar(in: h.controller.view)).shown.preedit.count, typed, keyboard)
            taps([keys[3]])
            candidate(word).tap()
            until(field, "value == '\(word)'", keyboard)
            h.controller.choose(InputMethod.english)
            XCTAssertTrue(app.buttons["key-q"].waitForExistence(timeout: 5), keyboard)
            h.controller.choose(InputMethod.wubi)
            XCTAssertTrue(app.buttons["key-\(keys[0])"].waitForExistence(timeout: 5), keyboard)
            taps([keys[0], "backspace"])
            h.controller.choose("engine-cangjie")
            XCTAssertTrue(app.buttons["key-q"].waitForExistence(timeout: 5), keyboard)
        }
    }

    /// 整句连打: codes typed on end are a sentence, a part of it changed by a tap, 分词 in Shift's place (拼's on the 14 keys).
    // @Uat("TBL-464")
    func testWubiTypedInSentences() throws {
        try launch(methods: "engine-wubi", options: "Wubi/Sentence=True", key: "key-q")
        XCTAssertTrue(app.buttons["key-shift"].exists)
        taps("itdutkbyijgsknyetr".map(String.init))
        let shown = { try XCTUnwrap(self.bar(in: self.h.controller.view)).shown }
        let sentence = "不知道啊就是可以用的"
        XCTAssertTrue(candidate(sentence).waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(try shown().preedit, "i tdut kb yijg skny et r")
        XCTAssertTrue(app.buttons["key-'"].exists)
        XCTAssertFalse(app.buttons["key-shift"].exists)
        func code(in v: UIView) -> UILabel? { v.accessibilityIdentifier == "preedit" ? v as? UILabel : v.subviews.lazy.compactMap(code).first }
        // the middle of yijg
        let width = try XCTUnwrap(code(in: h.controller.view)).intrinsicContentSize.width
        try XCTUnwrap(bar(in: h.controller.view)).tapCode(atX: width * 12.5 / 24)
        XCTAssertTrue(candidate("就是").waitForExistence(timeout: 5), app.debugDescription)
        let second = try shown().candidates[1]
        candidate(second).tap()
        let changed = sentence.replacingOccurrences(of: "就是", with: second)
        XCTAssertTrue(candidate(changed).waitForExistence(timeout: 5), app.debugDescription)
        taps(["space"])
        until(field, "value == '\(changed)'")
        taps(["w", "q", "'", "v"])
        XCTAssertEqual(try shown().preedit, "wq'v")
        try launch(methods: "engine-wubi", options: "Wubi/Sentence=True,wubi_keyboard=Keys14", key: "key-r1c1")
        taps(["r1c1", "r1c1", "'", "r3c2"])
        XCTAssertTrue(try shown().preedit.contains("'"))
        XCTAssertNotEqual(h.controller.keys.method.table?.lookingUp, true)
    }

    /// 五笔拼音's 整句连打: codes and pinyin in one sentence, on the nine keys 分词 beside space.
    // @Uat("TBL-467")
    func testWubiPinyinTypedInSentences() throws {
        try launch(methods: "engine-wubipinyin", options: "WubiPinyin/Sentence=True", key: "key-q")
        taps("trwudzhongguoipnu".map(String.init))
        XCTAssertTrue(candidate("我们在中国学习").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(try XCTUnwrap(bar(in: h.controller.view)).shown.preedit, "trwu d zhongguo ipnu")
        XCTAssertTrue(app.buttons["key-'"].exists)
        taps(["space"])
        until(field, "value == '我们在中国学习'")
        try launch(methods: "engine-wubipinyin", options: "WubiPinyin/Sentence=True,wubipinyin_keyboard=NineKeys", key: "key-9")
        taps(["9", "7", "'", "8"])
        XCTAssertTrue(try XCTUnwrap(bar(in: h.controller.view)).shown.preedit.contains("'"))
    }

    /// 二笔's `;` is a key of its own on each, 五笔's keyboards without one.
    // @Uat("TBL-463")
    func testErbisMarksOnKeysOfSeveralLetters() throws {
        for (keyboard, first) in [("Keys18", "r1c1"), ("Keys14", "r1c1"), ("NineKeys", "2")] {
            try launch(methods: "engine-erbi,engine-wubi", options: "erbi_keyboard=\(keyboard),wubi_keyboard=\(keyboard)", key: "key-\(first)")
            XCTAssertTrue(app.buttons["key-;"].waitForExistence(timeout: 5), keyboard)
            taps([first])
            let before = try XCTUnwrap(bar(in: h.controller.view)).shown.preedit.count
            taps([";"])
            XCTAssertGreaterThan(try XCTUnwrap(bar(in: h.controller.view)).shown.preedit.count, before, keyboard)
            h.controller.choose(InputMethod.wubi)
            XCTAssertTrue(app.buttons["key-\(first)"].waitForExistence(timeout: 5), keyboard)
            XCTAssertFalse(app.buttons["key-;"].exists, keyboard)
        }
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

    /// 简繁, 全角 and 中英文标点 on ⋯, each named by what it turns on and said on or off; 繁体 types 中國, and is kept off again.
    // @From("testToggles")
    // @Uat("TB-15", "TB-16", "TB-129")
    func testToggles() throws {
        try launch()
        more()
        // a run before that failed may have left it on
        if app.buttons["more-trad_simp"].value as? String == "已开" {
            app.buttons["more-trad_simp"].tap()
            until(app.buttons["more-trad_simp"], "value == '已关'")
        }
        XCTAssertEqual([app.buttons["more-trad_simp"], app.buttons["more-full_width"], app.buttons["more-punctuation"]].map(\.label), ["繁体", "全角", "中文标点"])
        XCTAssertEqual([app.buttons["more-trad_simp"], app.buttons["more-full_width"], app.buttons["more-punctuation"]].map { $0.value as? String }, ["已关", "已关", "已开"])
        step("b5-toggles")
        app.buttons["more-trad_simp"].tap()
        until(app.buttons["more-trad_simp"], "value == '已开'")
        app.buttons["more-close"].tap()
        type("zhongguo")
        // the first, not only among them: 简体 lists 中國 too
        until(app.buttons["cand-0"], "label == '中國'")
        app.buttons["cand-0"].tap()
        until(field, "value == '中國'")
        more()
        app.buttons["more-trad_simp"].tap()
        until(app.buttons["more-trad_simp"], "value == '已关'")
        // the comma key's face follows the toggle, each way, and types what it shows
        app.buttons["more-punctuation"].tap()
        until(app.buttons["more-punctuation"], "value == '已关'")
        app.buttons["more-close"].tap()
        until(app.buttons["key-comma"], "label == ','")
        app.buttons["key-comma"].tap()
        until(field, "value ENDSWITH ','")
        more()
        app.buttons["more-punctuation"].tap()
        until(app.buttons["more-punctuation"], "value == '已开'")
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
        until(app.buttons["more-full_width"], "value == '已开'")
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
        until(app.buttons["more-full_width"], "value == '已开'")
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

    private func holdSpace() {
        app.buttons["key-space"].press(forDuration: 1)
    }

    /// 长按空格: what each choice does, and 语音输入 of an Android phone's backup, kept and doing nothing.
    // @Uat("ST-17", "ST-660", "ST-661", "KB-38")
    func testAHeldSpaceDoesWhatIsChosen() throws {
        try launch(methods: "engine-pinyin,keyboard-us,engine-wubi", options: "space_long_press_behavior=Enumerate")
        holdSpace()
        XCTAssertEqual(method, InputMethod.name("keyboard-us"))
        try launch(methods: "engine-wubi", options: "space_long_press_behavior=Enumerate")
        holdSpace()
        XCTAssertTrue(app.buttons["pick-cancel"].waitForExistence(timeout: 5), "nothing said with nowhere to go")
        app.buttons["pick-cancel"].tap()

        try launch(methods: "engine-pinyin,keyboard-us,engine-wubi", options: "space_long_press_behavior=ToggleActivate")
        for _ in 0..<2 { app.buttons["key-lang"].tap() }
        var seen: [String] = []
        for _ in 0..<3 {
            holdSpace()
            seen.append(method)
        }
        XCTAssertEqual(seen, ["engine-pinyin", "engine-wubi", "engine-pinyin"].map { InputMethod.name($0) })

        try launch(options: "space_long_press_behavior=ShowPicker")
        holdSpace()
        XCTAssertTrue(app.buttons["pick-keyboard-us"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["pick-cancel"].tap()

        // a number pad opened by hand stays, as Android's
        try launch(options: "space_long_press_behavior=Enumerate")
        h.controller.gesture(.command("number_pad"))
        h.settle()
        holdSpace()
        XCTAssertEqual(h.controller.keys.board, "Number")
        XCTAssertEqual(Typing.shared.im, "keyboard-us")

        for none in ["None", "Voice", "Later"] {
            try launch(options: "space_long_press_behavior=\(none)")
            // a hold that does nothing is a tap: the space it types
            holdSpace()
            XCTAssertFalse(app.buttons["pick-cancel"].exists, none)
            XCTAssertEqual(method, InputMethod.name("engine-pinyin"), none)
            until(field, "value == ' '", none)
            XCTAssertEqual(h.settings.string(forKey: "space_long_press_behavior"), none)
        }
    }

    private var bottomRow: [KeyNode] {
        let keys = h.controller.keys.scene?.keys ?? []
        guard let space = keys.first(where: { $0.id == "space" }) else { return [] }
        return keys.filter { abs($0.bounds.bottom - space.bounds.bottom) < 2 }
    }

    /// The space's width, the row's right end, and whether 🌐 is among the keys.
    private var globeRow: (space: Double, right: Double, globe: Bool) {
        let row = bottomRow
        return (row.first { $0.id == "space" }.map { Double($0.bounds.right - $0.bounds.left) } ?? 0,
                (row.map { Double($0.hit.bounds.right) }.max() ?? 0).rounded(),
                h.controller.keys.scene?.keys.contains { $0.id == "lang" } == true)
    }

    private func globeGone(_ name: String) {
        h.controller.keys.touches.settings = with(h.controller.keys.touches.settings) { $0.langKey = true }
        let had = globeRow
        h.controller.keys.touches.settings = with(h.controller.keys.touches.settings) { $0.langKey = false }
        let now = globeRow
        XCTAssertTrue(had.globe, name)
        XCTAssertFalse(now.globe, name)
        XCTAssertGreaterThan(now.space, had.space, name)
        XCTAssertEqual(now.right, had.right, name)
    }

    private func with(_ s: KeySettings, _ change: (inout KeySettings) -> Void) -> KeySettings {
        var s = s
        change(&s)
        return s
    }

    /// 显示语言切换键 off: the space takes 🌐's room, on the app's keyboards and on one the user made.
    // @Uat("ST-20", "KB-113")
    func testNoLanguageKeyAWiderSpaceOnEveryKeyboard() throws {
        let boards = [("Full", "key-n"), ("NineKeys", "key-6"), ("Keys14", "key-r1c1"), ("Keys18", "key-r1c1"),
                      ("ZhuyinNine", "key-r1c1"), ("ZhuyinFull", "key-u")]
        for (board, key) in boards {
            try launch(options: "pinyin_keyboard=\(board)", key: key)
            globeGone(board)
        }
        for im in ["engine-stroke", "engine-wubi", "keyboard-us"] {
            try launch(methods: im, key: "key-space")
            globeGone(im)
        }
        let file = try XCTUnwrap(Bundle(for: KeyboardHarness.self).url(forResource: "qwerty", withExtension: "xml"))
        var text = try String(contentsOf: file, encoding: .utf8)
        let head = try XCTUnwrap(text.range(of: "id=\"qwerty\" name=\"[^\"]*\"", options: .regularExpression))
        text.replaceSubrange(head, with: "id=\"my-qwerty\" name=\"我的\" based-on=\"qwerty\"")
        // q and w swapped: the user's is what is drawn
        let keys = try ["q", "w"].map { try XCTUnwrap(text.range(of: "<key id=\"\($0)\"[\\s\\S]*?</key>", options: .regularExpression)) }
        let (q, w) = (String(text[keys[0]]), String(text[keys[1]]))
        text = text.replacingOccurrences(of: q, with: "@Q@").replacingOccurrences(of: w, with: q)
            .replacingOccurrences(of: "@Q@", with: w)
        let dir = h.home.appendingPathComponent("layouts", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try text.write(to: dir.appendingPathComponent("my-qwerty.xml"), atomically: true, encoding: .utf8)
        try launch(options: "pinyin_keyboard=Custom,pinyin_keyboard_layout=my-qwerty", key: "key-n")
        XCTAssertLessThan(app.buttons["key-w"].frame.minX, app.buttons["key-q"].frame.minX, "the app's keyboard, not the user's")
        globeGone("my-qwerty")
    }

    /// Stored off, 🌐 is not there from the first; a phone with no switch key of its own keeps it.
    // @Uat("ST-20", "KB-145")
    func testTheLanguageKeyStaysWhereThePhoneHasNoOther() throws {
        try launch(options: "show_lang_switch_key=false")
        XCTAssertFalse(app.buttons["key-lang"].exists)
        try launch(["-testSwitchKey", "YES"], options: "show_lang_switch_key=false")
        XCTAssertTrue(app.buttons["key-lang"].waitForExistence(timeout: 5), "🌐 gone with no switch key under the keyboard")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, InputMethod.name("keyboard-us"))
    }
}
