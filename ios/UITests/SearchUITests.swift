import XCTest

/// 搜索设置 in the app: from the home page's title bar to a row, and back to what was typed.
extension TypingUITests {
    private func search(_ words: String) {
        let field = app.textFields["searchField"]
        XCTAssertTrue(field.waitForExistence(timeout: 10), app.debugDescription)
        if app.buttons["searchClear"].exists { app.buttons["searchClear"].tap() }
        field.tap()
        field.typeText(words)
    }

    private func found(_ id: String) -> XCUIElement { app.buttons["found-\(id)"] }

    // @Uat("ST-02")
    func testSettingsSearch() {
        start([])
        app.buttons["searchSettings"].tap()
        let field = app.textFields["searchField"]
        XCTAssertTrue(field.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertFalse(app.staticTexts["searchNone"].exists, "nothing typed yet")
        search("没有这样的设置")
        XCTAssertTrue(app.staticTexts["searchNone"].waitForExistence(timeout: 5), app.debugDescription)
        step("p82-none")
        search("粘贴后")
        let row = found("pref:clipboard_return_after_paste")
        XCTAssertTrue(row.waitForExistence(timeout: 5), app.debugDescription)
        step("p82-results-dark")
        step("p82-results-light")
        row.tap()
        XCTAssertTrue(app.switches["setting-clipboard_return_after_paste"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.switches["setting-clipboard_return_after_paste"].isHittable)
        back()
        XCTAssertTrue(row.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(field.value as? String, "粘贴后")
        XCTAssertFalse(app.keyboards.firstMatch.exists, "the list is wanted, not the keyboard")
        search("屏蔽生僻字")
        XCTAssertTrue(found("pref:rare/switch").waitForExistence(timeout: 5), app.debugDescription)
        step("p82-rare-dark")
        found("pref:rare/switch").tap()
        XCTAssertTrue(app.switches["rareOn"].waitForExistence(timeout: 15), app.debugDescription)
        step("p82-rare-light")
    }

    /// 文字包 is on the first page: back to it, not one more of it.
    // @Uat("ST-156")
    func testSearchFindsThePack() {
        start([])
        app.buttons["searchSettings"].tap()
        search("文字包")
        let row = found("page:Packs")
        XCTAssertTrue(row.waitForExistence(timeout: 5), app.debugDescription)
        row.tap()
        XCTAssertTrue(app.staticTexts["packStatus"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.staticTexts["packStatus"].isHittable)
        XCTAssertFalse(app.textFields["searchField"].exists)
    }

    /// A backup opened from elsewhere goes back to the first page: the search is not left open over it, empty.
    func testABackupOpenedLeavesTheSearch() {
        start([])
        app.buttons["searchSettings"].tap()
        search("粘贴后")
        XCTAssertTrue(found("pref:clipboard_return_after_paste").waitForExistence(timeout: 5), app.debugDescription)
        step("p82-open-backup")
        XCTAssertTrue(app.textFields["searchField"].waitForNonExistence(timeout: 20), app.debugDescription)
    }

    /// A command is of no row: its page says how a key is given it, until told.
    // @Uat("ST-157")
    func testSearchSaysHowACommandIsSet() {
        start([])
        app.buttons["searchSettings"].tap()
        search("复制")
        let row = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'found-cmd:'")).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 5), app.debugDescription)
        row.tap()
        XCTAssertTrue(app.staticTexts["searchHint"].waitForExistence(timeout: 5), app.debugDescription)
        step("p82-command")
        app.buttons["searchGotIt"].tap()
        XCTAssertTrue(app.staticTexts["searchHint"].waitForNonExistence(timeout: 5))
    }

    func testSearchInTheLargestTextAndOnItsSide() {
        addTeardownBlock { self.step("p82-9-text-normal") }
        start([])
        app.buttons["searchSettings"].tap()
        search("候选")
        let results = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'found-'"))
        XCTAssertTrue(results.firstMatch.waitForExistence(timeout: 5), app.debugDescription)
        XCUIDevice.shared.orientation = .landscapeLeft
        defer { XCUIDevice.shared.orientation = .portrait }
        XCTAssertTrue(results.firstMatch.waitForExistence(timeout: 5))
        XCTAssertTrue(app.textFields["searchField"].isHittable)
        step("p82-landscape-dark")
        step("p82-landscape-light")
        XCUIDevice.shared.orientation = .portrait
        step("p82-text-huge")
        XCTAssertTrue(app.textFields["searchField"].isHittable)
        results.firstMatch.tap()
        XCTAssertTrue(app.textFields["searchField"].waitForNonExistence(timeout: 5))
        step("p82-huge-row")
    }
}
