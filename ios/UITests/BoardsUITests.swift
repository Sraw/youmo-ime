import XCTest

/// The letter keyboards past the full one (the 14 keys, zhuyin, English's nine keys), 选键盘, the engine's toggles on ⋯,
/// and the swipes that open panels or move to the field's edges.
extension TypingUITests {
    private func until(_ e: XCUIElement, _ format: String, _ note: String = "") {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: format), object: e)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed, "\(note) \(format): \(e.exists ? e.label : "not there")")
    }

    private func taps(_ keys: [String]) {
        for k in keys { app.buttons["key-\(k)"].tap() }
    }

    /// ⋯ open, from the idle bar.
    private func more() {
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-more"].tap()
        XCTAssertTrue(app.buttons["more-close"].waitForExistence(timeout: 5), app.debugDescription)
    }

    private func swipe(_ key: String, up: Bool = true) {
        let f = app.buttons["key-\(key)"].frame
        let c = app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: f.midX, dy: f.midY))
        c.press(forDuration: 0.05, thenDragTo: c.withOffset(CGVector(dx: 0, dy: up ? -50 : 50)), withVelocity: .default,
                thenHoldForDuration: 0.1)
    }

}
