import XCTest

/// 括号成对输入 through the proxy.
extension TypingUITests {
    private func pairsHold(_ value: String, _ note: String) {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "value == %@", value), object: field)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed, "\(note): \(fieldText())")
    }

    // the panel closes after a pick
    private func pairsSymbol(_ s: String) {
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5))
        app.buttons["category-ascii"].tap()
        app.buttons["symbol-\(s)"].tap()
    }

    /// ( goes in with its ) and the cursor between them, a ) typed there steps over the one there, ⌫ in an empty pair
    /// takes both (KB-26–28).
    func testPairs() {
        launch()
        pairsSymbol("(")
        pairsHold("()", "the pair")
        step("pairs-open")
        pairsSymbol(")")
        pairsHold("()", "the closer stepped over")
        pairsSymbol("(")
        pairsHold("()()", "a pair after it: the cursor was past the first")
        app.buttons["key-backspace"].tap()
        pairsHold("()", "the empty pair taken whole")
    }
}
