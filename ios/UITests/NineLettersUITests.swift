import XCTest

/// 九键's 按键字母 (KB T9-95): the nine keys drawn and typed by the user's letters, as Android's.
extension TypingUITests {
    func testNineLetters() {
        // n on 2 and i on 3: 2 3 spells ni
        launch(["-nineLetters", "abcn,defi,gh,jkl,mo,pqrs,tuv,wxyz"], nine: true, key: "key-2")
        step("nine-letters")
        XCTAssertTrue(app.buttons["key-2"].label.lowercased().contains("abcn"), app.buttons["key-2"].label)
        app.buttons["key-2"].tap()
        app.buttons["key-3"].tap()
        XCTAssertTrue(candidate("你").waitForExistence(timeout: 5), app.debugDescription)
        candidate("你").tap()
        let typed = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in self.fieldText() == "你" }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [typed], timeout: 5), .completed, fieldText())
    }
}
