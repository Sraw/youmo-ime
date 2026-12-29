import XCTest

/// Android's cases (uat/) of the app's pages that no other test here asserts.
extension TypingUITests {
    private func any(_ id: String) -> XCUIElement { app.descendants(matching: .any)[id].firstMatch }

    private func menu(_ starts: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH %@", "menu-\(starts)")).firstMatch
    }

    private func holds(_ e: XCUIElement, _ format: String, _ note: String = "") {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: format), object: e)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 8), .completed, "\(note) \(format): \(e.exists ? e.label : "not there")")
    }

    /// The first English word of a field, mistyped, is corrected at Space.
    // @Uat("EN-02")
    func testTheFirstEnglishWordIsCorrected() {
        launch(["-fieldCaps", "never"], methods: "keyboard-us,engine-pinyin")
        type("teh")
        holds(app.buttons["cand-0"], "label == 'the'")
        app.buttons["key-space"].tap()
        wait("the ")
    }

    /// A tap on the notice puts it away.
    // @Uat("MN-01")
    func testANoticeTapped() {
        launch(["-testUndoSeconds", "10"], options: "key_swipes=full/f.up\tcandidate_reading")
        let f = app.buttons["key-f"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        f.press(forDuration: 0.05, thenDragTo: f.withOffset(CGVector(dx: 0, dy: -50)), withVelocity: .fast, thenHoldForDuration: 0.1)
        let said = app.staticTexts["notice"]
        XCTAssertTrue(said.waitForExistence(timeout: 3), app.debugDescription)
        let began = Date()
        said.tap()
        XCTAssertTrue(said.waitForNonExistence(timeout: 1.5), app.debugDescription)
        XCTAssertLessThan(Date().timeIntervalSince(began), 2.8, "by the tap, not by itself")
    }

    /// The home page's rows in their order, each with its line of what is there.
    // @Uat("ST-01")
    func testHomePage() {
        start(["-focusField"])
        ensurePack()
        app.terminate()
        start([])
        var last: CGFloat = -1
        var before = ""
        for (id, title, says) in [("inputMethods", "输入法", "添加"), ("settings-shared", "通用输入", "联想"),
                                  ("settings-words", "词库与短语", "你的词"), ("themes", "外观", "主题"), ("layouts", "布局", "布局"),
                                  ("settings-keys", "按键", "长按"), ("settings-sound", "声音与振动", "按键音"),
                                  ("settings-clipboard", "剪贴板与表情", "剪贴板历史"), ("settings-backup", "备份与恢复", "设置"),
                                  ("about", "关于", "版本")] {
            reveal(any(id))
            XCTAssertTrue(any(id).label.hasPrefix(title) && any(id).label.contains(says), "\(id): \(any(id).label)")
            if !before.isEmpty, any(before).exists { last = any(before).frame.minY } else { last = -1 }
            XCTAssertGreaterThan(any(id).frame.minY, last, "\(id) after \(before)")
            before = id
        }
        step("100-home")
    }

    /// 输入法 as installed is 拼音 and 英文; seven to add, 五笔 first and 笔画 last, no 九键 nor 手写 among them; one added is
    /// at the end.
    // @Uat("SET-03", "SET-12")
    func testInputMethodsAsInstalled() {
        launch()
        open("inputMethods")
        let mine = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'method-' AND NOT identifier BEGINSWITH 'method-add-'"))
        XCTAssertTrue(mine.firstMatch.waitForExistence(timeout: 5))
        let rows = mine.allElementsBoundByIndex.map(\.label)
        XCTAssertEqual(rows.count, 2, "\(rows)")
        // each says the keyboard it types on after its name
        XCTAssertTrue(rows.first?.hasPrefix("拼音、全键盘") == true && rows.last?.hasPrefix("英文、全键盘") == true, "\(rows)")
        reveal(any("method-add-engine-stroke"))
        let more = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'method-add-'")).allElementsBoundByIndex
            .sorted { $0.frame.minY < $1.frame.minY }.map(\.label)
        XCTAssertEqual(more.count, 7, "\(more)")
        XCTAssertTrue(more.first?.hasPrefix("五笔") == true && more.last?.hasPrefix("笔画") == true, "\(more)")
        XCTAssertFalse(more.contains { $0.contains("九键拼音") || $0.hasPrefix("手写") }, "\(more)")
        app.buttons["method-add-engine-wubi"].tap()
        reveal(any("method-engine-pinyin"), up: true)
        holds(any("method-engine-wubi"), "exists == true", "added")
        XCTAssertGreaterThan(any("method-engine-wubi").frame.minY, any("method-keyboard-us").frame.minY)
        step("101-input-methods")
    }

    /// 在常用的两个之间切换 off on its page: 🌐 goes down the list however long the pause.
    // @Uat("SET-26")
    func testTheQuickSwitchOnItsPage() {
        launch(methods: "engine-pinyin,keyboard-us,engine-wubi")
        open("inputMethods")
        let quick = "quick_switch_input_methods"
        turn(quick, false)
        back()
        typeAgain()
        var seen: [String] = []
        for _ in 0..<2 {
            sleep(2)
            app.buttons["key-lang"].tap()
            seen.append(method)
        }
        XCTAssertEqual(seen, ["英文", "五笔"])
        open("inputMethods")
        turn(quick, true)
        back()
    }

    /// A dark theme picked in 外观 is the keyboard's at its next showing.
    // @Uat("ST-05")
    func testADarkThemePicked() {
        launch()
        let light = ScreenLooks.luminance(app.buttons["key-q"].screenshot())
        open("themes")
        let card = app.buttons["theme-amoled-black"]
        reveal(card)
        let was = ScreenLooks.luminance(card.screenshot())
        XCTAssertLessThan(was, 0.4, "drawn dark on its card")
        card.tap()
        holds(card, "isSelected == true")
        step("102-dark-theme")
        back()
        typeAgain()
        XCTAssertLessThan(ScreenLooks.luminance(app.buttons["key-q"].screenshot()), light - 0.3)
        open("themes")
        let pixel = app.buttons["theme-pixel"]
        reveal(pixel, up: true)
        pixel.tap()
        holds(pixel, "isSelected == true")
        back()
    }

    /// An English word blocked from its candidate: no longer completed; listed in 屏蔽的词, and given back there offered again.
    // @Uat("EN-27")
    func testAnEnglishWordBlockedAndGivenBack() {
        launch(["-fieldCaps", "never"], methods: "keyboard-us,engine-pinyin")
        type("th")
        let the = candidate("the")
        XCTAssertTrue(the.waitForExistence(timeout: 5), app.debugDescription)
        the.press(forDuration: 0.8)
        XCTAssertTrue(menu("屏蔽").waitForExistence(timeout: 5), app.debugDescription)
        step("103-english-menu")
        menu("屏蔽").tap()
        XCTAssertTrue(menu("确定屏蔽").waitForExistence(timeout: 5), app.debugDescription)
        menu("确定屏蔽").tap()
        holds(the, "exists == false", "blocked")
        for _ in 0..<2 { app.buttons["key-backspace"].tap() }
        open("settings-words")
        open("blockedWords")
        let row = any("word-the")
        XCTAssertTrue(row.waitForExistence(timeout: 10), app.debugDescription)
        step("104-blocked-english")
        row.swipeLeft()
        app.buttons["恢复显示"].firstMatch.tap()
        if app.alerts.buttons["恢复显示"].waitForExistence(timeout: 3) { app.alerts.buttons["恢复显示"].tap() }
        holds(row, "exists == false", "given back")
        back()
        back()
        typeAgain()
        type("th")
        holds(the, "exists == true", "offered again")
    }

    /// A sentence of characters blocked: gone under its pinyin, its characters still there; listed with its pinyin, and
    /// given back.
    // @Uat("PY-114", "PY-29")
    func testASentenceBlockedAndGivenBack() {
        launch()
        type("azhi")
        let cell = candidate("啊之")
        XCTAssertTrue(cell.waitForExistence(timeout: 5), app.debugDescription)
        cell.press(forDuration: 0.8)
        XCTAssertTrue(menu("屏蔽").waitForExistence(timeout: 5), app.debugDescription)
        menu("屏蔽").tap()
        XCTAssertTrue(menu("确定屏蔽").waitForExistence(timeout: 5))
        XCTAssertTrue(any("menu-said").exists, "what the block does is said first\n\(app.debugDescription)")
        step("105-block-asked")
        menu("确定屏蔽").tap()
        holds(cell, "exists == false", "blocked")
        for _ in 0..<4 { app.buttons["key-backspace"].tap() }
        for (code, text) in [("a", "啊"), ("zhi", "之")] {
            type(code)
            XCTAssertTrue(candidate(text).waitForExistence(timeout: 5), "\(text) under \(code)")
            for _ in code { app.buttons["key-backspace"].tap() }
        }
        open("settings-words")
        open("blockedWords")
        let row = any("word-啊之")
        XCTAssertTrue(row.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'a zhi'")).firstMatch.exists || row.label.contains("a zhi"),
                      app.debugDescription)
        row.swipeLeft()
        app.buttons["恢复显示"].firstMatch.tap()
        if app.alerts.buttons["恢复显示"].waitForExistence(timeout: 3) { app.alerts.buttons["恢复显示"].tap() }
        holds(row, "exists == false", "given back")
    }

    /// 九键's section of 拼音's page: 连按选字母 and 按键字母 alone, no way there to the long presses.
    // @Uat("ST-107")
    func testTheNineKeysSection() {
        launch(nine: true)
        open("inputMethods")
        open("method-engine-pinyin")
        reveal(any("t9_letters"))
        XCTAssertTrue(app.staticTexts["连按选字母"].exists, app.debugDescription)
        XCTAssertFalse(app.staticTexts.matching(NSPredicate(format: "label CONTAINS '长按' OR label CONTAINS '九键符号'")).firstMatch.exists,
                       app.debugDescription)
        back()
        back()
        open("settings-keys")
        open("setting-key_swipes")
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS '九键'")).firstMatch.waitForExistence(timeout: 10),
                      app.debugDescription)
    }

    /// A dictionary of a million words merged into the base: imported, and the keyboard types on, its memory under the gate at
    /// the step after.
    // @Uat("WD-14d")
    func testAMillionWordsInTheBase() throws {
        // a hundred characters of one reading each, by threes
        let chars = Array("安八百班北本比边别冰波不才参草层茶产长车成吃出春此从村大带丹刀的灯地点电丁东读短对多恩儿发翻方飞分风夫该干高歌根工古瓜关光归国海寒好喝黑红后湖花怀欢黄灰火机家见江交街今京九居军开看康考刻空口快宽来兰蓝")
        let read = ("an ba bai ban bei ben bi bian bie bing bo bu cai can cao ceng cha chan chang che cheng chi chu chun ci cong cun da dai dan dao de "
            + "deng di dian dian ding dong du duan dui duo en er fa fan fang fei fen feng fu gai gan gao ge gen gong gu gua guan guang gui guo hai "
            + "han hao he hei hong hou hu hua huai huan huang hui huo ji jia jian jiang jiao jie jin jing jiu ju jun kai kan kang kao ke kong kou "
            + "kuai kuan lai lan lan").split(separator: " ")
        XCTAssertEqual(chars.count, 100)
        XCTAssertEqual(read.count, 100)
        var text = ""
        text.reserveCapacity(40_000_000)
        for a in 0..<100 {
            for b in 0..<100 {
                for c in 0..<100 { text += "\(chars[a])\(chars[b])\(chars[c])\t\(read[a]) \(read[b]) \(read[c])\t10\n" }
            }
        }
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("百万词.txt")
        try text.write(to: file, atomically: true, encoding: .utf8)
        text = ""
        launch(level: "HIGH", ["-importBase", file.path])
        open("settings-words")
        open("baseDictionaries")
        let ok = app.alerts.buttons["导入词库"]
        XCTAssertTrue(ok.waitForExistence(timeout: 120), app.debugDescription)
        XCTAssertTrue(app.alerts.staticTexts.containing(NSPredicate(format: "label CONTAINS '1000000 个词'")).firstMatch.exists, app.debugDescription)
        ok.tap()
        let row = app.buttons["base-百万词"]
        XCTAssertTrue(row.waitForExistence(timeout: 600), app.debugDescription)
        holds(row, "label CONTAINS '已开启' OR value CONTAINS '已开启'")
        back()
        back()
        typeAgain()
        type("anbabai")
        XCTAssertTrue(candidate("安八百").waitForExistence(timeout: 20), app.debugDescription)
        app.buttons["key-space"].tap()
        step("level-million-words-HIGH")
        open("settings-words")
        open("baseDictionaries")
        // the page imports the file of the launch each time it is opened
        XCTAssertTrue(ok.waitForExistence(timeout: 120), app.debugDescription)
        app.alerts.buttons["取消"].tap()
        row.tap()
        app.buttons["删除"].firstMatch.tap()
        app.alerts.buttons["删除"].tap()
        XCTAssertTrue(row.waitForNonExistence(timeout: 120))
    }

    /// 扩展区's characters of din are held once 生僻字屏蔽 is on, the row says how many; off, they are back.
    // @Uat("WD-50")
    func testRareCharactersHeldAndBack() throws {
        try XCTSkipUnless((ProcessInfo.processInfo.environment["ENGINE_FILES"] ?? "").contains("charlevels"), "no charlevels")
        // off, its groups the default ones, whatever a test before left
        try? FileManager.default.removeItem(at: try group().appendingPathComponent("host/pinyin/rarechars.txt"))
        launch()
        func rare() -> Bool {
            type("din")
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
            let there = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'cand-'")).allElementsBoundByIndex
                .contains { $0.label.unicodeScalars.contains { $0.value >= 0x20000 } }
            for _ in 0..<3 { app.buttons["key-backspace"].tap() }
            return there
        }
        XCTAssertTrue(rare(), app.debugDescription)
        for on in [true, false] {
            open("settings-words")
            open("rareChars")
            turn("rareOn", on)
            let said = app.staticTexts.matching(NSPredicate(format: on ? "label BEGINSWITH '已屏蔽'" : "label BEGINSWITH '关'")).firstMatch
            XCTAssertTrue(said.waitForExistence(timeout: 5), app.debugDescription)
            back()
            back()
            typeAgain()
            XCTAssertEqual(rare(), !on)
            type("da")
            XCTAssertTrue(candidate("大").waitForExistence(timeout: 5) && candidate("打").exists)
            for _ in 0..<2 { app.buttons["key-backspace"].tap() }
        }
    }
}
