import XCTest

/// 基础词库 and 按键字符和快捷键: the app's pages over the shared base dictionaries and swipe editor.
extension TypingUITests {
    private func waitLabel(_ e: XCUIElement, _ text: String, _ timeout: TimeInterval = 20) {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label CONTAINS %@", text), object: e)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: timeout), .completed,
                       "no \(text) in \(e.exists ? e.label : "nothing")\n\(app.debugDescription)")
    }

    /// A dictionary merged into the base is listed on with its words, turned off, and deleted.
    // @Uat("WD-11")
    func testBaseDictionaries() throws {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("专业词.txt")
        try "莫猴饼\tmo hou bing\t10\n莫猴糕\tmo hou gao\t10\n莫猴面\tmo hou mian\t10\n".write(to: file, atomically: true, encoding: .utf8)
        launch(["-importBase", file.path])
        open("settings-words")
        open("baseDictionaries")
        let ok = app.alerts.buttons["导入词库"]
        XCTAssertTrue(ok.waitForExistence(timeout: 20), app.debugDescription)
        XCTAssertTrue(app.alerts.staticTexts.containing(NSPredicate(format: "label CONTAINS '3 个词'")).firstMatch.exists,
                      app.debugDescription)
        step("41-base-import")
        ok.tap()
        let row = app.buttons["base-专业词"]
        XCTAssertTrue(row.waitForExistence(timeout: 30), app.debugDescription)
        waitLabel(row, "已开启 · 3 个词")
        step("42-base-on")
        row.tap()
        app.buttons["关闭"].tap()
        waitLabel(row, "已关闭")
        row.tap()
        app.buttons["删除"].firstMatch.tap()
        let sure = app.alerts.containing(NSPredicate(format: "label CONTAINS '删除词库'")).buttons["删除"]
        XCTAssertTrue(sure.waitForExistence(timeout: 5), app.debugDescription)
        sure.tap()
        XCTAssertTrue(row.waitForNonExistence(timeout: 20), app.debugDescription)
    }

    /// 导入和导出词库 offers the base a file it takes, as Android; one of a name the base has, the user dictionary alone.
    // @Uat("WD-14m")
    func testImportTargets() throws {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("并入测试.txt")
        try "莫猴饼\tmo hou bing\t10\n莫猴糕\tmo hou gao\t10\n莫猴面\tmo hou mian\t10\n".write(to: file, atomically: true, encoding: .utf8)
        launch(["-importWords", file.path])
        open("settings-words")
        open("wordFiles")
        let base = app.alerts.buttons["并入基础词库（推荐）"]
        XCTAssertTrue(base.waitForExistence(timeout: 20), app.debugDescription)
        let question = app.alerts["并入哪个词库？"]
        XCTAssertTrue(question.staticTexts.containing(NSPredicate(format: "label CONTAINS '3 个词' AND label CONTAINS '用户词库：别的输入法'"))
            .firstMatch.exists, app.debugDescription)
        step("47-import-targets")
        base.tap()
        waitLabel(app.buttons["importWords"], "已并入基础词库：并入测试，3 个词", 30)
        back()
        open("baseDictionaries")
        let row = app.buttons["base-并入测试"]
        XCTAssertTrue(row.waitForExistence(timeout: 30), app.debugDescription)
        waitLabel(row, "已开启 · 3 个词")
        back()
        // the same file again (onAppear reads it): the base has it
        open("wordFiles")
        let user = app.alerts.buttons["并入用户词库"]
        XCTAssertTrue(user.waitForExistence(timeout: 20), app.debugDescription)
        XCTAssertTrue(app.alerts.staticTexts.containing(NSPredicate(format: "label CONTAINS '已有名为「并入测试」'")).firstMatch.exists,
                      app.debugDescription)
        step("48-import-clash")
        user.tap()
        // no second question: straight into the user dictionary
        XCTAssertTrue(app.buttons["drop-并入测试.txt"].waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertFalse(app.alerts.firstMatch.exists)
        app.buttons["drop-并入测试.txt"].tap()
        app.alerts.buttons["撤掉这批"].tap()
        back()
        open("baseDictionaries")
        XCTAssertTrue(row.waitForExistence(timeout: 30))
        row.tap()
        app.buttons["删除"].firstMatch.tap()
        let sure = app.alerts.containing(NSPredicate(format: "label CONTAINS '删除词库'")).buttons["删除"]
        XCTAssertTrue(sure.waitForExistence(timeout: 5), app.debugDescription)
        sure.tap()
        XCTAssertTrue(row.waitForNonExistence(timeout: 20), app.debugDescription)
    }

    /// 按键字母: 7 without q, the q told as on no key, then all back.
    func testNineKeyLetters() {
        launch()
        open("inputMethods")
        open("method-engine-pinyin")
        open("setting-pinyin_keyboard")
        app.buttons["九键"].firstMatch.tap()
        open("t9_letters")
        let seven = app.buttons["nineKey-7"]
        XCTAssertTrue(seven.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertFalse(app.buttons["nineKey-1"].isEnabled, "1 types punctuation")
        step("49-nine-letters")
        seven.tap()
        // an alert's field keeps no identifier of its own
        let field = app.alerts["7 键的字母"].textFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(field.value as? String, "pqrs")
        field.tap()
        field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 4) + "prs")
        app.alerts.buttons["确定"].tap()
        waitLabel(app.staticTexts["nineMissing"], "不在任何键上：Q", 5)
        XCTAssertTrue((seven.value as? String ?? "").contains("已编辑 7"), "\(seven.value ?? "")")
        step("50-nine-letters-edited")
        app.buttons["nineResetAll"].tap()
        app.alerts.buttons["确定"].tap()
        XCTAssertTrue(app.staticTexts["nineMissing"].waitForNonExistence(timeout: 5))
        XCTAssertFalse((seven.value as? String ?? "").contains("已编辑"))
        back()
        open("setting-pinyin_keyboard")
        app.buttons["全键盘"].firstMatch.tap()
        back()
        back()
    }

    /// A key's down swipe set to a text, its long press given one more, kept and drawn; 撤销 after leaving the page
    /// takes it back; a preset, 多选 and a scroll list.
    // @Uat("ST-97", "ST-98", "ST-99", "ST-218")
    func testSwipeKeysPage() {
        launch()
        open("settings-keys")
        open("setting-key_swipes")
        let q = app.buttons["swipeKey-full/q"]
        XCTAssertTrue(q.waitForExistence(timeout: 10), app.debugDescription)
        step("43-swipe-page")
        q.tap()
        let kind = app.segmentedControls["wayKind-down"]
        XCTAssertTrue(kind.waitForExistence(timeout: 5), app.debugDescription)
        kind.buttons["文字"].tap()
        let text = app.textFields["wayText-down"]
        text.tap()
        text.typeText("莫猴")
        let add = app.textFields["itemAdd"]
        for _ in 0..<6 where !add.isHittable { app.swipeUp() }
        add.tap()
        add.typeText("ä")
        app.buttons["itemAddButton"].tap()
        step("44-swipe-key")
        app.buttons["keyOK"].tap()
        waitLabel(app.buttons["swipeChangedUndo"], "撤销", 5)
        XCTAssertTrue((q.value as? String ?? "").contains("下滑 莫猴"), "\(q.value ?? "")")
        // left and opened again: the step is still there
        back()
        open("setting-key_swipes")
        XCTAssertTrue(q.waitForExistence(timeout: 10))
        XCTAssertTrue((q.value as? String ?? "").contains("已编辑"), "\(q.value ?? "")")
        app.buttons["swipeUndo"].tap()
        let plain = NSPredicate(format: "NOT (value CONTAINS '已编辑')")
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: plain, object: q)], timeout: 5), .completed,
                       "\(q.value ?? "")")
        // 多选: a and s set empty both ways
        app.buttons["swipeMulti"].tap()
        app.buttons["swipeKey-full/a"].tap()
        app.buttons["swipeKey-full/s"].tap()
        waitLabel(app.staticTexts["swipeSelected"], "已选 2 个", 5)
        app.buttons["设为空"].tap()
        app.buttons["全部"].tap()
        app.buttons["swipeDone"].tap()
        let a = app.buttons["swipeKey-full/a"]
        XCTAssertTrue((a.value as? String ?? "").contains("已编辑"), "\(a.value ?? "")")
        XCTAssertFalse((a.value as? String ?? "").contains("下滑"), "\(a.value ?? "")")
        // a preset takes every key back
        app.buttons["swipePresets"].tap()
        app.buttons["上滑长按首选，下滑快捷键"].tap()
        let sure = app.alerts.containing(NSPredicate(format: "label CONTAINS '上滑长按首选'")).buttons["确定"]
        XCTAssertTrue(sure.waitForExistence(timeout: 5), app.debugDescription)
        sure.tap()
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: plain, object: a)], timeout: 5), .completed,
                       "\(a.value ?? "")")
        // a scroll list: its first item deleted, then put back
        app.buttons["swipeTab-scroll"].tap()
        let nine = app.buttons["scrollList-nine"]
        XCTAssertTrue(nine.waitForExistence(timeout: 5), app.debugDescription)
        nine.tap()
        app.buttons["item-0"].tap()
        app.buttons["itemDelete"].tap()
        app.buttons["scrollOK"].tap()
        waitLabel(nine, "已修改", 5)
        step("45-swipe-scroll")
    }
}
