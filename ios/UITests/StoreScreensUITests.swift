import XCTest

/// The App Store's iPhone screenshots, as `store-*` steps (sim-test.sh on a simulator of the size wanted, SHOTS for
/// where they go; a build with TEXT_PACK for 自带 on the first page): the app's first page, a sentence in pinyin, the
/// nine keys, two themes on the keys.
extension TypingUITests {
    func testStoreScreens() {
        launch(["-text", "今天天气不错，"])
        dropEditMenu()
        type("xiawuyiqiqugongyuan")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
        step("store-1-pinyin")
        app.terminate()

        // jian mian
        launch(["-text", "明天下午三点"], nine: true)
        dropEditMenu()
        for k in "54266426" { app.buttons["key-\(k)"].tap() }
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
        step("store-2-nine")
        app.terminate()

        start([])
        XCTAssertTrue(app.buttons["importPack"].waitForExistence(timeout: 10), app.debugDescription)
        step("store-0-home")
        for (n, theme, text, typed) in [(3, "keycap", "周末一起去爬山吧", "haoa"), (4, "neon-cyber", "收到，", "xiexieni")] {
            app.terminate()
            start([])
            pickTheme(theme)
            app.terminate()
            launch(["-text", text])
            let look = XCTNSPredicateExpectation(predicate: NSPredicate(format: "value == %@", "\(theme) portrait"),
                                                 object: app.buttons["key-space"])
            XCTAssertEqual(XCTWaiter.wait(for: [look], timeout: 5), .completed, theme)
            dropEditMenu()
            type(typed)
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
            step("store-\(n)-\(theme)")
        }
        app.terminate()

        // the default again, for the tests after
        start([])
        pickTheme("pixel")
    }

    /// The system's edit menu a tap on the field with text in it brings up, put away: not in a screenshot.
    private func dropEditMenu() {
        let menu = app.menuItems.firstMatch
        guard menu.waitForExistence(timeout: 2) else { return }
        app.staticTexts["幽默输入法"].firstMatch.tap()
        XCTAssertTrue(menu.waitForNonExistence(timeout: 3), app.debugDescription)
    }

    private func pickTheme(_ id: String) {
        let themes = app.buttons["themes"]
        XCTAssertTrue(app.buttons["importPack"].waitForExistence(timeout: 10))
        for _ in 0..<4 where !themes.isHittable { app.swipeUp() }
        themes.tap()
        let theme = app.buttons["theme-\(id)"]
        for _ in 0..<6 where !theme.isHittable { app.swipeUp() }
        theme.tap()
        expectation(for: NSPredicate(format: "isSelected == true"), evaluatedWith: theme)
        waitForExpectations(timeout: 5)
    }
}
