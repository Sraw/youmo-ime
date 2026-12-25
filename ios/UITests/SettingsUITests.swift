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

    /// 确定 with no pinyin fills it in to be checked; the next one saves.
    func pinyinFilled() {
        app.buttons["editDone"].tap()
        expectation(for: NSPredicate(format: "value MATCHES '[a-z ]+'"), evaluatedWith: app.textFields["wordPinyin"])
        waitForExpectations(timeout: 10)
    }

    /// A common word's guessed pinyin is filled in to be looked at, saved by the next 确定.
    func commonPinyinFilled() {
        app.buttons["editDone"].tap()
        expectation(for: NSPredicate(format: "value MATCHES '[a-z ]+'"), evaluatedWith: app.textFields["commonPinyin"])
        waitForExpectations(timeout: 10)
    }

    func said(_ id: String, _ text: String) {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label CONTAINS %@", text),
                                              object: app.staticTexts[id])
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 15), .completed, "\(id): no \(text)\n\(app.debugDescription)")
    }

    /// Two words searched, picked, deleted and taken back; one changed.
    // @Uat("WD-30", "WD-127")
    func testWordsPickedDeletedTakenBackAndEdited() throws {
        launch()
        open("settings-words")
        open("addedWords")
        func row(_ text: String) -> XCUIElement { app.descendants(matching: .any)["word-\(text)"].firstMatch }
        for text in ["澜境花园", "幽默"] {
            app.buttons["addWord"].tap()
            fill("wordText", text)
            pinyinFilled()
            done()
            XCTAssertTrue(row(text).waitForExistence(timeout: 10), app.debugDescription)
        }
        step("36-words")
        let search = app.searchFields.firstMatch
        for (query, left, gone) in [("lan", "澜境花园", "幽默"), ("幽", "幽默", "澜境花园")] {
            search.tap()
            search.typeText(query)
            expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: row(gone))
            waitForExpectations(timeout: 10)
            XCTAssertTrue(row(left).exists)
            // the way out of a search: 取消, an ✕ from iOS 26 on
            app.buttons.matching(NSPredicate(format: "label IN {'取消', '关闭', 'Cancel', 'close', 'Close'}")).firstMatch.tap()
            XCTAssertTrue(row(gone).waitForExistence(timeout: 10))
        }
        app.buttons["selectWords"].tap()
        row("澜境花园").tap()
        row("幽默").tap()
        XCTAssertTrue(app.navigationBars["已选 2 个"].waitForExistence(timeout: 5), app.debugDescription)
        step("37-words-selected")
        app.buttons["deleteSelected"].tap()
        XCTAssertTrue(app.alerts["删除这 2 个词？"].waitForExistence(timeout: 5), app.debugDescription)
        app.alerts.buttons["删除"].tap()
        XCTAssertTrue(app.buttons["undo"].waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertFalse(row("幽默").exists)
        step("38-words-undo")
        // no room to write the record anew: refused, said, and offered still
        let block = try group().appendingPathComponent("engine/learn.log.compacting")
        try FileManager.default.createDirectory(at: block.appendingPathComponent("x"), withIntermediateDirectories: true)
        app.buttons["undo"].tap()
        let said = app.staticTexts["undoSaid"]
        expectation(for: NSPredicate(format: "label BEGINSWITH '没撤销成'"), evaluatedWith: said)
        waitForExpectations(timeout: 10)
        step("40-words-undo-refused")
        try FileManager.default.removeItem(at: block)
        app.buttons["undo"].tap()
        XCTAssertTrue(row("幽默").waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertTrue(row("澜境花园").exists)
        row("幽默").tap()
        app.buttons["编辑"].firstMatch.tap()
        fill("wordText", "的")
        fill("wordPinyin", " de")
        done()
        XCTAssertTrue(row("幽默的").waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertFalse(row("幽默").exists)
        step("39-word-edited")
    }

    /// A word with a character held back says so on its row, and not once the character is let through there.
    // @Uat("WD-125")
    func testAWordHeldBackIsLetThroughOnItsRow() throws {
        try XCTSkipUnless((ProcessInfo.processInfo.environment["ENGINE_FILES"] ?? "").contains("charlevels"), "no charlevels")
        launch()
        let file = try group().appendingPathComponent("host/pinyin/rarechars.txt")
        // on with no group: another test's would hold nothing
        defer { try? FileManager.default.removeItem(at: file) }
        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try "# youmo-rare-chars 1\non\t1\ngroups\t\nallow\t\nblock\t龘\n".write(to: file, atomically: true, encoding: .utf8)
        open("settings-words")
        open("addedWords")
        app.buttons["addWord"].tap()
        fill("wordText", "龘龘")
        pinyinFilled()
        done()
        let row = app.descendants(matching: .any)["word-龘龘"].firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 10), app.debugDescription)
        let held = app.staticTexts.matching(NSPredicate(format: "label CONTAINS '含屏蔽的字：龘'")).firstMatch
        XCTAssertTrue(held.waitForExistence(timeout: 10) || row.label.contains("含屏蔽的字：龘"), app.debugDescription)
        step("42-word-held")
        row.tap()
        app.buttons["放行 龘"].firstMatch.tap()
        expectation(for: NSPredicate(format: "NOT (label CONTAINS '屏蔽')"), evaluatedWith: row)
        waitForExpectations(timeout: 10)
        XCTAssertFalse(held.exists)
        step("43-word-let-through")
        let kept = try String(contentsOf: file, encoding: .utf8)
        XCTAssertFalse(kept.contains("block\t龘"), kept)
    }

    /// Of a record with a word used 70 typing days ago and one used today, the filter shows the first alone.
    // @Uat("WD-124")
    func testTheLongUnusedAloneAreShown() throws {
        launch()
        let log = try group().appendingPathComponent("engine/learn.log")
        app.terminate()
        try XCTUnwrap(Data(base64Encoded: "RlhMUgAAAAEAAAAjIAHJQpgByUKYAAAAZAAAUUsAAAAAAAAACf////8AAAAAAAC6OuXwAAAAOSUACeaxquWwj+aYjgAOd2FuZyB4aWFvIG1pbmcAAAAACgAAAAAAAAABAAAAHgAAUQUAAAAAAAAAAf+1lAgAAAA3JQAJ6bK45Za15bG/AAxqaW5nIG1pYW8geXUAAAAACgAAAAAAAAACAAAAZAAAUUsAAAAAAAAAAlAJGFIAAAAkMAAJ5rGq5bCP5piOAA53YW5nIHhpYW8gbWluZwABAAAAHgAB7SkphAAAACIwAAnpsrjllrXlsb8ADGppbmcgbWlhbyB5dQABAAAAZAAB73HJoAAAAAlQAAAAHgAAUQWYQeShAAAACVAAAABkAABRS7pHcFgAAAABLZfds/g=")).write(to: log)
        launch()
        open("settings-words")
        open("learnedWords")
        let (old, new) = (app.descendants(matching: .any)["word-汪小明"].firstMatch, app.descendants(matching: .any)["word-鲸喵屿"].firstMatch)
        XCTAssertTrue(old.waitForExistence(timeout: 15), app.debugDescription)
        XCTAssertTrue(new.exists)
        app.buttons["arrangeWords"].tap()
        app.buttons["只看很久没用的"].firstMatch.tap()
        expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: new)
        waitForExpectations(timeout: 10)
        XCTAssertTrue(old.exists)
        step("44-words-long-unused")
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
        pinyinFilled()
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
        commonPinyinFilled()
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

    /// A phrase turned off and then edited is still off; no handle to drag, its place being its own number.
    // @Uat("WD-136")
    func testAPhraseTurnedOffStaysOffWhenEdited() {
        launch()
        open("settings-words")
        open("customPhrases")
        app.buttons["addPhrase"].tap()
        fill("phraseKey", "qzw")
        fill("phraseValue", "北京市")
        done()
        turn("phraseOn-qzw", false)
        app.buttons["phrase-qzw"].tap()
        fill("phraseValue", "上海")
        done()
        XCTAssertTrue(app.buttons["phrase-qzw"].label.contains("上海"), app.buttons["phrase-qzw"].label)
        XCTAssertEqual(app.switches["phraseOn-qzw"].firstMatch.value as? String, "0")
        XCTAssertFalse(app.images["Reorder"].exists || app.buttons.matching(NSPredicate(format: "label CONTAINS 'Reorder'")).firstMatch.exists)
        app.buttons["phrase-qzw"].swipeLeft()
        app.buttons["删除"].firstMatch.tap()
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
        said("undoSaid", "撤掉了 2 个导入的词")
        said("batchesNote", "还没有导入过词表")
        app.buttons["undo"].tap()
        XCTAssertTrue(drop.waitForExistence(timeout: 15), app.debugDescription)
        back()
        back()
        typeAgain()
        type("mohoubing")
        XCTAssertTrue(candidate("莫猴饼").waitForExistence(timeout: 5))
        for _ in 0..<9 { app.buttons["key-backspace"].tap() }
        open("settings-words")
        open("wordFiles")
        XCTAssertTrue(drop.waitForExistence(timeout: 15))
        drop.tap()
        app.alerts.buttons["撤掉这批"].tap()
        said("batchesNote", "还没有导入过词表")
        // not before the 撤销 tapped above: a picture takes most of the time it is offered
        step("39a-batch-undo")
        back()
        back()
        typeAgain()
        type("mohoubing")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertFalse(candidate("莫猴饼").exists)
    }

    /// English's words: added, refused, corrected again, several forgotten and taken back; the page under both its rows.
    // @Uat("EN-04", "EN-12")
    func testEnglishWords() {
        func row(_ text: String) -> XCUIElement { app.descendants(matching: .any)["word-\(text)"].firstMatch }
        launch()
        open("settings-words")
        open("englishWords")
        app.buttons["addWord"].tap()
        fill("wordText", "qw1")
        XCTAssertFalse(app.textFields["wordPinyin"].exists)
        app.buttons["editDone"].tap()
        XCTAssertTrue(app.staticTexts["只能是字母，中间可以有撇号或连字符"].waitForExistence(timeout: 10), app.debugDescription)
        fill("wordText", XCUIKeyboardKey.delete.rawValue + "zx")
        done()
        XCTAssertTrue(row("qwzx").waitForExistence(timeout: 10), app.debugDescription)
        app.buttons["addWord"].tap()
        fill("wordText", "teh")
        done()
        XCTAssertTrue(row("teh").waitForExistence(timeout: 10), app.debugDescription)
        step("41-english")
        step("42-english-dark")
        row("teh").tap()
        step("43-english-word-light")
        app.buttons["恢复自动改"].firstMatch.tap()
        expectation(for: NSPredicate(format: "exists == false"),
                    evaluatedWith: app.descendants(matching: .any)["word-teh"].firstMatch)
        waitForExpectations(timeout: 10)
        app.buttons["selectWords"].tap()
        app.buttons["selectAll"].tap()
        app.buttons["deleteSelected"].tap()
        app.alerts.buttons["忘掉"].tap()
        XCTAssertTrue(app.buttons["undo"].waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertFalse(row("qwzx").exists)
        app.buttons["undo"].tap()
        XCTAssertTrue(row("qwzx").waitForExistence(timeout: 10), app.debugDescription)
        back()
        back()
        open("inputMethods")
        open("method-keyboard-us")
        open("englishWords")
        XCTAssertTrue(row("qwzx").waitForExistence(timeout: 10), app.debugDescription)
    }

    /// Phrases and common words: several picked, deleted at once and taken back.
    // @Uat("WD-135")
    func testPhrasesPickedDeletedAndTakenBack() {
        launch()
        open("settings-words")
        open("customPhrases")
        for (key, value) in [("qzx", "一段话"), ("qzy", "另一段")] {
            app.buttons["addPhrase"].tap()
            fill("phraseKey", key)
            fill("phraseValue", value)
            done()
        }
        let first = app.descendants(matching: .any)["phrase-qzx"].firstMatch
        let second = app.descendants(matching: .any)["phrase-qzy"].firstMatch
        reveal(second)
        app.buttons["selectWords"].tap()
        first.tap()
        second.tap()
        XCTAssertTrue(app.navigationBars["已选 2 个"].waitForExistence(timeout: 5), app.debugDescription)
        step("44-phrases-selected")
        step("45-phrases-selected-dark")
        app.buttons["deleteSelected"].tap()
        XCTAssertTrue(app.buttons["undo"].waitForExistence(timeout: 5), app.debugDescription)
        said("undoSaid", "已移除 2 个项目")
        XCTAssertFalse(first.exists)
        app.buttons["undo"].tap()
        XCTAssertTrue(first.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(second.exists)
        back()
        open("commonWords")
        app.buttons["addCommon"].tap()
        fill("commonText", "猴王")
        fill("commonReplacements", "石")
        commonPinyinFilled()
        done()
        app.buttons["selectWords"].tap()
        app.buttons["selectAll"].tap()
        app.buttons["deleteSelected"].tap()
        let common = app.descendants(matching: .any)["common-猴王"].firstMatch
        XCTAssertTrue(app.buttons["undo"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(common.exists)
        app.buttons["undo"].tap()
        XCTAssertTrue(common.waitForExistence(timeout: 5), app.debugDescription)
        // none left to the tests after
        for page in ["", "customPhrases"] {
            if !page.isEmpty {
                back()
                open(page)
            }
            app.buttons["selectWords"].tap()
            app.buttons["selectAll"].tap()
            app.buttons["deleteSelected"].tap()
            XCTAssertTrue(app.buttons["undo"].waitForExistence(timeout: 5), app.debugDescription)
        }
        step("46-phrases-undo-light")
    }

    /// 撤销 of a phrase deleted before, tapped while others are picked: those picked are the ones that go.
    // @Uat("WD-135")
    func testPhrasePicksFollowTheList() {
        launch()
        open("settings-words")
        open("customPhrases")
        for (key, value) in [("qza", "甲段"), ("qzb", "乙段"), ("qzc", "丙段")] {
            app.buttons["addPhrase"].tap()
            fill("phraseKey", key)
            fill("phraseValue", value)
            done()
        }
        let row = { (key: String) in self.app.descendants(matching: .any)["phrase-\(key)"].firstMatch }
        reveal(row("qzc"))
        row("qza").swipeLeft()
        app.buttons["删除"].firstMatch.tap()
        XCTAssertTrue(app.buttons["undo"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["selectWords"].tap()
        row("qzb").tap()
        app.buttons["undo"].tap()
        XCTAssertTrue(row("qza").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.navigationBars["已选 1 个"].exists, app.debugDescription)
        app.buttons["deleteSelected"].tap()
        said("undoSaid", "已移除 1 个项目")
        XCTAssertFalse(row("qzb").exists)
        XCTAssertTrue(row("qza").exists && row("qzc").exists, app.debugDescription)
        // none left to the tests after
        app.buttons["selectWords"].tap()
        app.buttons["selectAll"].tap()
        app.buttons["deleteSelected"].tap()
        XCTAssertFalse(row("qza").waitForExistence(timeout: 1))
    }

    /// 取消 while a dictionary is read (a pipe, so that it is read for as long as the test takes): nothing of it is there,
    /// the page can import again. The steps after are Rust's `an_import_cancelled_at_any_step…`.
    // @Uat("WD-14i")
    func testABaseImportCancelled() throws {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("huge.txt")
        try? FileManager.default.removeItem(at: file)
        XCTAssertEqual(mkfifo(file.path, 0o600), 0)
        defer { try? FileManager.default.removeItem(at: file) }
        signal(SIGPIPE, SIG_IGN)
        let line = Data("莫猴饼\tmo hou bing\t10\n".utf8)
        let tapped = DispatchSemaphore(value: 0)
        // not the case's own expectation, which step waits for too
        let written = XCTestExpectation(description: "written")
        DispatchQueue.global().async {
            if let to = try? FileHandle(forWritingTo: file) {
                for _ in 0..<200 { try? to.write(contentsOf: line) }
                _ = tapped.wait(timeout: .now() + 120)
                for _ in 0..<20_000 { try? to.write(contentsOf: line) }
                try? to.close()
            }
            written.fulfill()
        }
        launch(["-importBase", file.path])
        open("settings-words")
        open("baseDictionaries")
        let cancel = app.buttons["importCancel"]
        XCTAssertTrue(cancel.waitForExistence(timeout: 20), app.debugDescription)
        step("47-import-reading")
        step("48-import-reading-dark")
        cancel.tap()
        said("importSaid", "正在取消")
        XCTAssertFalse(cancel.exists)
        tapped.signal()
        wait(for: [written], timeout: 30)
        expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: app.staticTexts["importSaid"])
        waitForExpectations(timeout: 60)
        XCTAssertFalse(app.alerts.firstMatch.exists)
        XCTAssertFalse(app.descendants(matching: .any)["base-huge"].exists)
        XCTAssertTrue(app.buttons["importBase"].isEnabled)
        let dir = try group().appendingPathComponent("host/pinyin/dictionaries")
        let left = (try? FileManager.default.contentsOfDirectory(atPath: dir.path)) ?? []
        XCTAssertEqual(left.filter { $0.contains("huge") || $0.hasSuffix(".tmp") }, [])
        step("49-import-cancelled-light")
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
