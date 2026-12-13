import XCTest

/// 大小与样式 on the keyboard (height, paddings, candidates' size and readings, the first's block, key style) and
/// 单手模式 from ⋯.
extension TypingUITests {
    private func frame(_ key: String) -> CGRect { app.buttons["key-\(key)"].frame }

    private func waitFor(_ what: String, _ check: @escaping () -> Bool) {
        let e = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in check() }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [e], timeout: 5), .completed, "\(what): \(app.debugDescription)")
    }

}
