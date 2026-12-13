import XCTest

/// The toolbar's 文本编辑, 不用我的输入习惯, 清掉最近 and 单词提示, as Android's.
extension TypingUITests {
    private var said: String { app.staticTexts["notice"].waitForExistence(timeout: 5) ? app.staticTexts["notice"].label : "" }

    private func idleBar() {
        if app.buttons["drop-predictions"].waitForExistence(timeout: 3) { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
    }

    private func until(_ e: XCUIElement, label: String) {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label == %@", label), object: e)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed, "\(e.exists ? e.label : "not there"), not \(label)")
    }

    /// The toolbar's ← and →, ticked in 工具栏按钮: a tap moves the cursor a character, held it goes on (TB-355).
    func testCursorArrows() {
        launch()
        open("settings-keys")
        open("setting-toolbar_buttons")
        for key in ["cursor_left", "cursor_right"] { turn("toolbar-shown-\(key)", true) }
        back()
        back()
        typeAgain()
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好")
        idleBar()
        XCTAssertEqual(app.buttons["bar-cursor_left"].label, "向左移动光标", app.debugDescription)
        step("49-cursor-arrows")
        app.buttons["bar-cursor_left"].tap()
        app.buttons["key-backspace"].tap()
        wait("好", "← then ⌫ deletes 你")
        app.buttons["bar-cursor_right"].press(forDuration: 1.5)
        app.buttons["key-backspace"].tap()
        wait(field.placeholderValue ?? "", "→ held to the end, then ⌫ deletes 好")
    }
}
