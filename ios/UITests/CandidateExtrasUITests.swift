import XCTest

/// A held candidate's card, the sum worked out on the idle bar, Unicode input.
extension TypingUITests {
    private func any(_ id: String) -> XCUIElement { app.descendants(matching: .any).matching(identifier: id).firstMatch }

    private func holds(_ e: XCUIElement, _ format: String, _ note: String = "") {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: format), object: e)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed, "\(note) \(format): \(e.exists ? "\(e.value ?? "")" : "not there")")
    }

    private func seen(_ id: String, _ note: String = "") {
        XCTAssertTrue(any(id).waitForExistence(timeout: 5), "\(id) \(note)\n\(app.debugDescription)")
    }

    /// 你好 held: its line opens the word card, a character's row its card and ‹ back to the word; 上屏 types the word.
    // @Uat("PY-124")
    func testWordCard() {
        launch()
        type("nihao")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let word = app.buttons["cand-0"].label
        app.buttons["cand-0"].press(forDuration: 0.8)
        seen("card-open", "the compact line")
        step("card-line")
        any("card-open").tap()
        seen("card-row-0", "the word card")
        step("card-word")
        any("card-row-0").tap()
        seen("card-char", "the first character's card")
        seen("card-back")
        step("card-char")
        any("card-back").tap()
        seen("card-row-0", "back at the word")
        any("card-commit").tap()
        holds(field, "value == '\(word)'", "上屏 typed the word")
        XCTAssertFalse(any("candidate-menu").exists)
    }
}
