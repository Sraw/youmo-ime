import XCTest

/// 括号成对输入 through the proxy.
extension TypingUITests {
    private func pairsHold(_ value: String, _ note: String) {
        // an empty field's value is its placeholder
        let value = value.isEmpty ? field.placeholderValue ?? "" : value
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

    /// k held while typing Chinese gives the full-width （ with its ）, the cursor between; ⌫ takes the empty pair; a
    /// word committed inside, then ） from l held, steps over the one there.
    // @Uat("KB-26")
    func testFullWidthPairs() {
        launch()
        app.buttons["key-k"].press(forDuration: 1.5)
        pairsHold("（）", "the pair")
        app.buttons["key-backspace"].tap()
        pairsHold("", "the empty pair taken whole")
        app.buttons["key-k"].press(forDuration: 1.5)
        pairsHold("（）", "the pair again")
        type("nihao")
        app.buttons["key-space"].tap()
        pairsHold("（你好）", "the word between")
        app.buttons["key-l"].press(forDuration: 1.5)
        pairsHold("（你好）", "the closer stepped over")
        type("ni")
        app.buttons["key-space"].tap()
        pairsHold("（你好）你", "the cursor past it")
    }
}
