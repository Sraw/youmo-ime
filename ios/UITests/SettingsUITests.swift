import XCTest

/// The app's settings pages, and what the keyboard does of them at its next showing.
extension TypingUITests {
    func back() {
        app.navigationBars.buttons.firstMatch.tap()
    }

    /// The switch of the row [id] turned to [on]: a Toggle's row is a switch holding the switch itself.
    func turn(_ id: String, _ on: Bool) {
        let row = app.switches[id].firstMatch
        for _ in 0..<4 where !(row.waitForExistence(timeout: 2) && row.isHittable) { app.swipeUp() }
        guard (row.value as? String) != (on ? "1" : "0") else { return }
        let inner = row.switches.firstMatch
        (inner.exists ? inner : row).tap()
        XCTAssertEqual(row.value as? String, on ? "1" : "0")
    }

    /// Back at the home page's top, the keyboard in its field.
    func typeAgain(_ key: String = "key-n") {
        for _ in 0..<4 where !field.waitForExistence(timeout: 1) { app.swipeDown() }
        show(app.buttons[key])
    }

    /// 通用输入's and 拼音's settings reach the keyboard: 模糊音, 联想, the nine keys; kept by the app.
    // @Uat("ST-40")
    func testSettings() {
        launch()
        type("nanse")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertFalse(candidate("蓝色").exists)
        for _ in 0..<5 { app.buttons["key-backspace"].tap() }
        type("lanse")
        XCTAssertTrue(candidate("蓝色").waitForExistence(timeout: 5))
        candidate("蓝色").tap()
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), "words predicted while it is on")
        open("settings-shared")
        XCTAssertTrue(app.navigationBars["通用输入"].waitForExistence(timeout: 5))
        step("30-shared")
        turn("setting-Prediction", false)
        open("setting-Fuzzy")
        turn("setting-Fuzzy/L_N", true)
        step("31-fuzzy")
        back()
        typeAgain()
        type("nanse")
        XCTAssertTrue(candidate("蓝色").waitForExistence(timeout: 5), "l and n read as one")
        candidate("蓝色").tap()
        XCTAssertFalse(app.buttons["cand-0"].waitForExistence(timeout: 2), "nothing predicted")
        open("settings-shared")
        turn("setting-Prediction", true)
        for _ in 0..<4 where !app.buttons["setting-Fuzzy"].waitForExistence(timeout: 1) { app.swipeUp() }
        XCTAssertTrue(app.staticTexts["l ↔ n"].waitForExistence(timeout: 5), "the pair under 模糊音")
        open("setting-Fuzzy")
        turn("setting-Fuzzy/L_N", false)
        back()
        open("inputMethods")
        open("method-engine-pinyin")
        open("setting-pinyin_keyboard")
        app.buttons["九键"].firstMatch.tap()
        step("32-pinyin")
        back()
        back()
        typeAgain("key-6")
    }

    func fill(_ id: String, _ text: String) {
        let f = app.descendants(matching: .any)[id].firstMatch
        XCTAssertTrue(f.waitForExistence(timeout: 5), id)
        f.tap()
        f.typeText(text)
    }

    func done() {
        app.buttons["editDone"].tap()
        let gone = NSPredicate(format: "exists == false")
        expectation(for: gone, evaluatedWith: app.buttons["editDone"])
        waitForExpectations(timeout: 10)
    }

    func said(_ id: String, _ text: String) {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label CONTAINS %@", text),
                                              object: app.staticTexts[id])
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 15), .completed, "\(id): no \(text)\n\(app.debugDescription)")
    }

    /// A word added by hand, a custom phrase and a common word are typed at the keyboard's next showing, and no more
    /// once they are deleted.
    // @Uat("WD-03", "WD-18", "WD-39")
    func testWords() {
        launch()
        open("settings-words")
        open("addedWords")
        app.buttons["addWord"].tap()
        fill("wordText", "莫猴键")
        done()
        XCTAssertTrue(app.descendants(matching: .any)["word-莫猴键"].waitForExistence(timeout: 10))
        step("33-added")
        back()
        open("customPhrases")
        app.buttons["addPhrase"].tap()
        fill("phraseKey", "qzx")
        fill("phraseValue", "一段话 1")
        done()
        step("34-phrases")
        back()
        open("commonWords")
        app.buttons["addCommon"].tap()
        fill("commonText", "猴王")
        fill("commonReplacements", "石")
        done()
        XCTAssertTrue(app.buttons["common-猴王"].waitForExistence(timeout: 5))
        step("35-common")
        back()
        back()
        typeAgain()
        for (keys, text) in [("mohoujian", "莫猴键"), ("qzx", "一段话 1"), ("houwang", "石")] {
            type(keys)
            XCTAssertTrue(candidate(text).waitForExistence(timeout: 5), "\(keys): \(app.buttons["cand-0"].label)")
            candidate(text).tap()
        }
        wait("莫猴键一段话 1石")
        open("settings-words")
        open("addedWords")
        // asked before it goes
        app.descendants(matching: .any)["word-莫猴键"].firstMatch.swipeLeft()
        app.buttons["delete-莫猴键"].tap()
        app.alerts.buttons["取消"].tap()
        XCTAssertTrue(app.descendants(matching: .any)["word-莫猴键"].exists)
        back()
        open("customPhrases")
        let phrase = app.buttons["phrase-qzx"]
        XCTAssertTrue(app.switches["phraseOn-qzx"].exists, "the switch apart from the row's button")
        for back in [true, false] {
            phrase.swipeLeft()
            app.buttons["删除"].firstMatch.tap()
            XCTAssertTrue(app.buttons["undo"].waitForExistence(timeout: 5))
            XCTAssertFalse(phrase.exists)
            if back {
                app.buttons["undo"].tap()
                XCTAssertTrue(phrase.waitForExistence(timeout: 5))
            }
        }
        back()
        open("commonWords")
        app.buttons["common-猴王"].swipeLeft()
        app.buttons["删除"].firstMatch.tap()
        back()
        open("clearLearned")
        turn("clearAll", true)
        app.buttons["clearNow"].tap()
        XCTAssertTrue(app.staticTexts["已清掉"].waitForExistence(timeout: 15), app.debugDescription)
        back()
        typeAgain()
        for (keys, text) in [("mohoujian", "莫猴键"), ("qzx", "一段话 1"), ("houwang", "石")] {
            type(keys)
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
            XCTAssertFalse(candidate(text).exists, "\(text) is gone")
            for _ in keys { app.buttons["key-backspace"].tap() }
        }
    }

    /// 生僻字屏蔽 turned on holds 扩展区; one character more held is a candidate no more, and one again once let through.
    func testRareChars() throws {
        try XCTSkipUnless((ProcessInfo.processInfo.environment["ENGINE_FILES"] ?? "").contains("charlevels"), "no charlevels")
        launch()
        type("biaoben")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        app.buttons["key-space"].tap()
        for held in [true, false] {
            open("settings-words")
            open("rareChars")
            XCTAssertTrue(app.switches["rareOn"].waitForExistence(timeout: 20), app.debugDescription)
            turn("rareOn", true)
            step(held ? "36-rare" : "37-rare-held")
            let search = app.searchFields.firstMatch
            search.tap()
            search.typeText("囧")
            let cell = app.buttons["rare-囧"]
            XCTAssertTrue(cell.waitForExistence(timeout: 5), app.debugDescription)
            XCTAssertEqual(cell.label.hasSuffix("已屏蔽"), !held)
            cell.tap()
            XCTAssertEqual(cell.label.hasSuffix("已屏蔽"), held)
            app.buttons.matching(NSPredicate(format: "label IN {'取消', '关闭', 'Cancel', 'close'}")).firstMatch.tap()
            back()
            back()
            typeAgain()
            type("jiong")
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
            XCTAssertEqual(candidate("囧").exists, !held, "held \(held)")
            for _ in 0..<5 { app.buttons["key-backspace"].tap() }
        }
    }

    /// A word list imported is typed, listed as one batch, and gone once the batch is taken back.
    func testWordFiles() throws {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("list.txt")
        try "莫猴饼\tmo hou bing\t10\n莫猴糕\tmo hou gao\t10\n".write(to: file, atomically: true, encoding: .utf8)
        launch(["-importWords", file.path])
        open("settings-words")
        open("wordFiles")
        // a list the base takes too: 并入哪个词库？
        let ok = app.alerts.buttons["并入用户词库"]
        XCTAssertTrue(ok.waitForExistence(timeout: 15), app.debugDescription)
        step("38-import")
        ok.tap()
        let drop = app.buttons["drop-list.txt"]
        XCTAssertTrue(drop.waitForExistence(timeout: 15), app.debugDescription)
        step("39-batch")
        back()
        back()
        typeAgain()
        type("mohoubing")
        XCTAssertTrue(candidate("莫猴饼").waitForExistence(timeout: 5))
        for _ in 0..<9 { app.buttons["key-backspace"].tap() }
        app.terminate()
        launch()
        open("settings-words")
        open("wordFiles")
        XCTAssertTrue(drop.waitForExistence(timeout: 15))
        drop.tap()
        app.alerts.buttons["撤掉这批"].tap()
        said("batchesNote", "还没有导入过词表")
        back()
        back()
        typeAgain()
        type("mohoubing")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertFalse(candidate("莫猴饼").exists)
    }

    /// The most words an import takes, at the highest level: the keyboard's memory with them (sim-test.sh's
    /// gate, with LEVEL_LIMIT_MB=60: 47 MB).
    func testWordFilesFull() throws {
        try importFull()
        step("40-full")
        back()
        back()
        typeAgain()
        for keys in ["cunbaban", "woxiangchifan", "jintiantianqihenhao"] {
            type(keys)
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 10))
            app.buttons["key-space"].tap()
        }
        step("level-words-HIGH-restart-keyboard")
    }

    /// The most words an import takes (100,000), imported at the highest level; on 导入词库's page after.
    func importFull() throws {
        let chars = Array(zip(Array("八巴搬班帮包杯奔笔边标别冰波不猜参藏草层查产长超车陈城吃虫抽出穿床春次从粗村大带单刀灯"),
                              ("ba ba ban ban bang bao bei ben bi bian biao bie bing bo bu cai can cang cao ceng cha chan chang chao " +
                                  "che chen cheng chi chong chou chu chuan chuang chun ci cong cu cun da dai dan dao deng").split(separator: " ")))
        let more = Array(zip(Array("低点电东"), "di dian dian dong".split(separator: " ")))
        let all = chars + more
        var lines = ""
        var n = 0
        make: for a in all { for b in all { for c in all {
            lines += "\(a.0)\(b.0)\(c.0)\t\(a.1) \(b.1) \(c.1)\t1\n"
            n += 1
            if n == 100_000 { break make }
        } } }
        XCTAssertEqual(n, 100_000)
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("full.txt")
        try lines.write(to: file, atomically: true, encoding: .utf8)
        launch(level: "HIGH", ["-importWords", file.path])
        open("settings-words")
        open("wordFiles")
        let ok = app.alerts.buttons["并入用户词库"]
        XCTAssertTrue(ok.waitForExistence(timeout: 60), app.debugDescription)
        ok.tap()
        XCTAssertTrue(app.buttons["drop-full.txt"].waitForExistence(timeout: 120), app.debugDescription)
    }
}
