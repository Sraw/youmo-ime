import XCTest

/// What the word pages must not lose or say wrongly: changes left by a jump, a store that does not open, the habits off.
extension TypingUITests {
    /// The App Group's directory, the one with the pack in: a simulator's test runner reads the same disk.
    func group() throws -> URL {
        let all = URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("../../../Shared/AppGroup").standardizedFileURL
        let dirs = try FileManager.default.contentsOfDirectory(at: all, includingPropertiesForKeys: nil)
        return try XCTUnwrap(dirs.first { FileManager.default.fileExists(atPath: $0.appendingPathComponent("text.youmopack").path) })
    }

    /// Characters held in a group's page are kept when the app is left there, and when the back button's menu goes past
    /// 生僻字屏蔽's first page.
    func testRareKept() throws {
        try XCTSkipUnless((ProcessInfo.processInfo.environment["ENGINE_FILES"] ?? "").contains("charlevels"), "no charlevels")
        launch()
        let file = try group().appendingPathComponent("host/pinyin/rarechars.txt")
        func kept(_ char: String) -> Bool {
            for _ in 0..<25 {
                let text = (try? String(contentsOf: file, encoding: .utf8)) ?? ""
                if text.split(separator: "\n").contains(where: { $0.hasPrefix("block") && $0.contains(char) }) { return true }
                Thread.sleep(forTimeInterval: 0.2)
            }
            return false
        }
        open("settings-words")
        open("rareChars")
        XCTAssertTrue(app.switches["rareOn"].waitForExistence(timeout: 20))
        turn("rareOn", true)
        app.buttons["rareGroup-trad"].tap()
        XCTAssertTrue(app.navigationBars["繁体字"].waitForExistence(timeout: 10))
        let cells = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'rare-' AND label ENDSWITH '已放行'"))
        func hold() -> String {
            let id = cells.firstMatch.identifier
            app.buttons[id].tap()
            XCTAssertTrue(app.buttons[id].label.hasSuffix("已屏蔽"))
            return String(id.dropFirst("rare-".count))
        }
        let first = hold()
        XCUIDevice.shared.press(.home)
        XCTAssertTrue(kept(first), "left from a group's page")
        app.activate()
        XCTAssertTrue(cells.firstMatch.waitForExistence(timeout: 10))
        let second = hold()
        let button = app.navigationBars.buttons.firstMatch.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        // its second item, 词库与短语: lifted where it is, the finger picks the first
        stepWhile("41-back-menu") {
            button.press(forDuration: 1.5, thenDragTo: button.withOffset(CGVector(dx: 45, dy: 60)), withVelocity: .slow,
                         thenHoldForDuration: 2)
        }
        // 词库与短语 comes back scrolled as it was left, its first rows out of the tree: its title says it
        XCTAssertTrue(app.staticTexts["packStatus"].waitForExistence(timeout: 5) ||
            app.navigationBars["词库与短语"].waitForExistence(timeout: 2), "no jump:\n\(app.debugDescription)")
        XCTAssertTrue(kept(second), "past the first page")
    }

    /// A store that does not open (a full disk) is said, not shown as no words, nor as cleared.
    func testStoreShut() throws {
        launch()
        type("nihao")
        app.buttons["key-space"].tap()
        let engine = try group().appendingPathComponent("engine")
        open("settings-words")
        // a block, as a failure ends the test past any defer
        addTeardownBlock { try? FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: engine.path) }
        try FileManager.default.setAttributes([.posixPermissions: 0o555], ofItemAtPath: engine.path)
        open("addedWords")
        said("wordsNote", "词库现在打不开")
        back()
        open("clearLearned")
        app.buttons["clearNow"].tap()
        XCTAssertTrue(app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS '没清掉：词库现在打不开'"))
            .firstMatch.waitForExistence(timeout: 15), app.debugDescription)
    }

    /// The word pages' half of 用我的输入习惯 (the keyboard's: PanelsHarnessTests.testHabits): a word 我加的词 adds is
    /// offered, the switch reaches the keyboard, and 最近 is gone with 清空学到的.
    // @Uat("PR-17")
    func testHabits() {
        func recent() -> Bool {
            app.buttons["key-symbols"].tap()
            XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5))
            let there = app.buttons["category-recent"].exists
            app.buttons["category-ascii"].tap()
            app.buttons["symbol-@"].tap()
            return there
        }
        launch()
        // a failure part way leaves it off for the tests after this one
        addTeardownBlock { self.start(["-engineOptions", "learning.use_habits=true"]) }
        open("settings-words")
        open("addedWords")
        app.buttons["addWord"].tap()
        fill("wordText", "莫猴键")
        pinyinFilled()
        done()
        back()
        back()
        typeAgain()
        _ = recent()
        open("settings-words")
        turn("setting-learning.use_habits", false)
        back()
        typeAgain()
        type("mohoujian")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertFalse(candidate("莫猴键").exists, "off from the page")
        for _ in 0..<9 { app.buttons["key-backspace"].tap() }
        open("settings-words")
        turn("setting-learning.use_habits", true)
        back()
        typeAgain()
        type("mohoujian")
        XCTAssertTrue(candidate("莫猴键").waitForExistence(timeout: 5), "the page's word")
        for _ in 0..<9 { app.buttons["key-backspace"].tap() }
        XCTAssertTrue(recent())
        open("settings-words")
        open("clearLearned")
        turn("clearAll", true)
        app.buttons["clearNow"].tap()
        XCTAssertTrue(app.staticTexts["已清掉"].waitForExistence(timeout: 15), app.debugDescription)
        back()
        typeAgain()
        XCTAssertFalse(recent(), "cleared")
    }
}
