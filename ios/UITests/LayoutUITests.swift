import XCTest

/// The user's layouts, 布局's page and the keyboard; the files are the web page's examples, in THEMES_DIR.
extension TypingUITests {
    private func importLayout(_ file: String, _ more: [String] = [], methods: String = "engine-pinyin,keyboard-us") throws {
        let dir = try XCTUnwrap(ProcessInfo.processInfo.environment["THEMES_DIR"])
        launch(methods: methods)
        // the page's rows without the keyboard over them
        app.terminate()
        // asked about on the first page, as another app's file is
        start(["-importLayout", "\(dir)/\(file).layout"] + more)
    }

    private func key(_ name: String) -> CGRect { app.buttons["key-\(name)"].frame }

    // @Uat("ST-161", "ST-162", "ST-163", "ST-178")
    func testLayouts() throws {
        let methods = "engine-pinyin,keyboard-us,engine-shuangpin"
        let choice = "keyboard-engine-shuangpin"
        launch(methods: methods)
        open("inputMethods")
        open("method-engine-shuangpin")
        XCTAssertTrue(app.navigationBars["双拼"].waitForExistence(timeout: 5), app.debugDescription)
        // 双拼's own keyboards (全键盘, 18 键, 九键) are chosen there before any layout; none of the user's yet
        let row = app.descendants(matching: .any)[choice].firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse((row.value as? String ?? "").contains("（自定义）"), app.debugDescription)
        app.terminate()
        try importLayout("azerty", methods: methods)
        XCTAssertTrue(app.buttons["layoutImport"].waitForExistence(timeout: 20), app.debugDescription)
        XCTAssertTrue(app.descendants(matching: .any)["layoutPicture"].firstMatch.exists, app.debugDescription)
        step("40-layout-ask")
        app.buttons["layoutImport"].tap()
        XCTAssertTrue(app.switches["layout-slot-engine-pinyin"].waitForExistence(timeout: 10), app.debugDescription)
        for im in ["pinyin", "shuangpin"] { app.switches["layout-slot-engine-\(im)"].switches.firstMatch.tap() }
        app.buttons["layout-slots-done"].tap()
        open("layouts")
        XCTAssertTrue(app.staticTexts["用在：拼音、双拼"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["layout-azerty"].tap()
        XCTAssertTrue(app.otherElements["layoutPreview"].waitForExistence(timeout: 5), app.debugDescription)
        step("41-layouts")
        back()
        typeAgain("key-lang")
        // azerty's a is where q is
        XCTAssertLessThan(key("a").midY, key("q").midY)
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5))
        candidate("你好").tap()
        step("42-layout-typed")
        // English stays on the app's
        app.buttons["key-lang"].tap()
        XCTAssertLessThan(key("q").midY, key("a").midY)

        open("inputMethods")
        // on for 双拼, the layout is its keyboard now
        open("method-engine-shuangpin")
        let now = app.descendants(matching: .any)[choice].firstMatch
        XCTAssertTrue(now.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(now.value as? String, "AZERTY（自定义）", app.debugDescription)
        back()
        open("method-engine-pinyin")
        open("setting-pinyin_keyboard")
        app.buttons["九键"].firstMatch.tap()
        back()
        back()
        open("layouts")
        app.buttons["layout-more-azerty"].tap()
        app.buttons["删除"].tap()
        app.alerts.buttons["删除"].tap()
        let card = app.buttons["layout-azerty"]
        expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: card)
        waitForExpectations(timeout: 10)
    }

    /// The keyboard ended twice as it drew the layout: the app's board, then said in the app.
    func testLayoutThatCrashed() throws {
        try importLayout("big-number", ["-testLayoutEnds", "YES"])
        XCTAssertTrue(app.buttons["layoutImport"].waitForExistence(timeout: 20), app.debugDescription)
        app.buttons["layoutImport"].tap()
        XCTAssertTrue(app.alerts.buttons["用"].waitForExistence(timeout: 10), app.debugDescription)
        app.alerts.buttons["用"].tap()
        app.alerts.buttons["好"].tap()
        // each time the board is drawn the keyboard ends, until the app's is
        for _ in 0..<4 {
            typeAgain("key-lang")
            app.buttons["key-numbers"].tap()
            if app.buttons["scroll-+"].waitForExistence(timeout: 3) { break }
        }
        XCTAssertTrue(app.buttons["scroll-+"].exists, "the app's number board")
        step("43-layout-ended")
        start([])
        let said = app.alerts.staticTexts.matching(NSPredicate(format: "label CONTAINS '上次显示时出错'")).firstMatch
        XCTAssertTrue(said.waitForExistence(timeout: 10), app.debugDescription)
        app.alerts.buttons["好"].tap()
    }

    // the switch is at the page's top, its row gone once scrolled past
    private func autoBackup(_ on: Bool) {
        app.swipeDown()
        turn("setting-learning.auto_backup", on)
    }

    private func clearLearned(all: Bool) {
        open("clearLearned")
        if all { turn("clearAll", true) }
        app.buttons["clearNow"].tap()
        let cleared = NSPredicate(format: "label CONTAINS '已清掉'")
        expectation(for: cleared, evaluatedWith: app.descendants(matching: .any)["clearLearned"].firstMatch)
        waitForExpectations(timeout: 20)
    }

    /// A backup's [act], chosen and confirmed; what is said after.
    private func backup(_ act: String, says: String?) {
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'backup-'")).firstMatch.tap()
        app.buttons[act].firstMatch.tap()
        confirm(says)
    }

    private func confirm(_ says: String?) {
        let ok = app.alerts.buttons["确定"]
        XCTAssertTrue(ok.waitForExistence(timeout: 5), app.debugDescription)
        ok.tap()
        guard let says else { return }
        XCTAssertTrue(app.alerts.staticTexts[says].waitForExistence(timeout: 20), app.debugDescription)
        app.alerts.buttons["好"].tap()
    }

    /// The word added by hand typed, or no more, by the keyboard shown after the page.
    private func types(_ there: Bool) {
        back()
        back()
        typeAgain()
        type("mohoujian")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertEqual(candidate("莫猴键").waitForExistence(timeout: there ? 5 : 1), there)
        for _ in 0..<9 { app.buttons["key-backspace"].tap() }
        open("settings-words")
    }

    /// A 退回恢复前 left before its record went back (as a kill leaves it), finished by the keyboard as it opens over a
    /// heavy user's learning (the most words an import takes, in the copy too): its memory against sim-test.sh's gate,
    /// beside the open before it without one.
    func testRevertAtOpenHeavy() throws {
        let kept = URL(fileURLWithPath: try XCTUnwrap(ProcessInfo.processInfo.environment["THEMES_DIR"]))
            .deletingLastPathComponent().appendingPathComponent("engine/backups")
        let copy = kept.appendingPathComponent("before-restore.fxlb")
        launch()
        open("settings-words")
        autoBackup(false)
        // no backup left, so the first commit after the import makes one of it
        clearLearned(all: true)
        autoBackup(true)
        app.terminate()
        try importFull()
        back()
        back()
        typeAgain()
        type("nihao")
        app.buttons["key-space"].tap()
        var made: URL?
        for _ in 0..<60 where made == nil {
            made = (try? FileManager.default.contentsOfDirectory(at: kept, includingPropertiesForKeys: nil))?
                .first { $0.pathExtension == "fxlb" && $0 != copy }
            if made == nil { Thread.sleep(forTimeInterval: 0.5) }
        }
        let backup = try XCTUnwrap(made, "an automatic backup of the import")
        step("47-revert-heavy-open-restart-keyboard")
        typeAgain()
        type("nihao")
        app.buttons["key-space"].tap()
        step("47-revert-heavy-reopened")
        let fm = FileManager.default
        for name in ["before-restore.fxlb", "before-restore.revert"] {
            try? fm.removeItem(at: kept.appendingPathComponent(name))
            try fm.copyItem(at: backup, to: kept.appendingPathComponent(name))
        }
        try Data("revert".utf8).write(to: kept.appendingPathComponent("before-restore.unsaved"))
        step("47-revert-heavy-left-restart-keyboard")
        typeAgain()
        type("nihao")
        app.buttons["key-space"].tap()
        XCTAssertFalse(fm.fileExists(atPath: copy.path), "finished by the keyboard")
        step("level-revert-HIGH-restart-keyboard")
        typeAgain()
        open("settings-words")
        clearLearned(all: true)
    }

    /// The keyboard's automatic backup restored, taken back and deleted; none made by a clear while it is off.
    // @Uat("PR-27")
    func testLearningBackups() {
        launch()
        open("settings-words")
        autoBackup(false)
        // no backup left, so the first commit once it is on makes one
        clearLearned(all: true)
        open("learningBackups")
        // an earlier test in the same boot may have typed, and the keyboard kept that day's backup
        let listed = app.descendants(matching: .any).matching(NSPredicate(format: "label == '还没有备份' OR identifier BEGINSWITH 'backup-auto-'")).firstMatch
        XCTAssertTrue(listed.waitForExistence(timeout: 15), app.debugDescription)
        XCTAssertFalse(app.buttons["revertRestore"].isEnabled)
        step("44-backups")
        back()
        autoBackup(true)
        open("addedWords")
        app.buttons["addWord"].tap()
        fill("wordText", "莫猴键")
        pinyinFilled()
        done()
        back()
        back()
        typeAgain()
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5))
        candidate("你好").tap()
        open("settings-words")
        open("addedWords")
        let word = app.descendants(matching: .any)["word-莫猴键"].firstMatch
        XCTAssertTrue(word.waitForExistence(timeout: 15))
        word.swipeLeft()
        app.buttons["delete-莫猴键"].tap()
        app.alerts.buttons["删除"].tap()
        expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: word)
        waitForExpectations(timeout: 15)
        back()

        open("learningBackups")
        backup("恢复", says: "已恢复")
        step("45-restored")
        types(true)
        open("learningBackups")
        XCTAssertTrue(app.buttons["revertRestore"].waitForExistence(timeout: 5))
        expectation(for: NSPredicate(format: "isEnabled == true"), evaluatedWith: app.buttons["revertRestore"])
        waitForExpectations(timeout: 15)
        app.buttons["revertRestore"].tap()
        // says when the copy it goes back to is from
        XCTAssertTrue(app.alerts.staticTexts.matching(NSPredicate(format: "label CONTAINS '那次恢复之前'")).firstMatch
            .waitForExistence(timeout: 5), app.debugDescription)
        confirm("已退回恢复前")
        XCTAssertFalse(app.buttons["revertRestore"].isEnabled)
        types(false)
        open("learningBackups")
        backup("删除", says: nil)
        XCTAssertTrue(app.staticTexts["还没有备份"].waitForExistence(timeout: 15), app.debugDescription)
        back()

        autoBackup(false)
        clearLearned(all: false)
        open("learningBackups")
        XCTAssertTrue(app.staticTexts["还没有备份"].waitForExistence(timeout: 15), app.debugDescription)
        back()
        autoBackup(true)
    }
}
