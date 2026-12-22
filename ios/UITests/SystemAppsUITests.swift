import XCTest

/// The keyboard in the system's own apps and around their overlays: Safari's address bar, Control Centre pulled down.
extension TypingUITests {
    /// Safari's address bar is an address field: `https://` and `www.` on the bar, a host's suffixes after it, no
    /// capital at the start.
    // @Uat("KB-347")
    func testSafarisAddressBar() {
        // ours the last used: it comes up in Safari too
        launch()
        app.terminate()
        let safari = XCUIApplication(bundleIdentifier: "com.apple.mobilesafari")
        safari.launch()
        defer { safari.terminate() }
        let bar = safari.textFields.firstMatch
        if !bar.waitForExistence(timeout: 5) {
            let address = safari.buttons.matching(NSPredicate(format: "identifier CONTAINS 'URL' OR label CONTAINS '地址' OR label CONTAINS 'Address'")).firstMatch
            XCTAssertTrue(address.waitForExistence(timeout: 10), safari.debugDescription)
            address.tap()
        } else {
            bar.tap()
        }
        let first = safari.buttons["address-0"]
        XCTAssertTrue(first.waitForExistence(timeout: 10), safari.debugDescription)
        let labels = (0..<4).map { safari.buttons["address-\($0)"] }.filter(\.exists).map(\.label)
        XCTAssertTrue(labels.contains("https://") && labels.contains("www."), "\(labels)")
        // English: the pinyin keyboard composes the letters
        safari.buttons["key-lang"].tap()
        for c in "github" { safari.buttons["key-\(c)"].tap() }
        let com = safari.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'address-' AND label == '.com'")).firstMatch
        XCTAssertTrue(com.waitForExistence(timeout: 5), safari.debugDescription)
        XCTAssertTrue("\(safari.textFields.firstMatch.value ?? "")".hasPrefix("github"), "no capital at the start")
    }

    /// Control Centre pulled down over the keyboard and put away: the code on the bar is dropped, a bracket still comes
    /// in pairs with the cursor between, in the same field.
    // @Uat("LC-42")
    func testControlCentreAndBack() {
        launch()
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let board = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        let corner = board.coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.005))
        corner.press(forDuration: 0.05, thenDragTo: board.coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.6)))
        step("lc-0-control-centre")
        board.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.9))
            .press(forDuration: 0.05, thenDragTo: board.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.1)))
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 10), "the keyboard back without another tap")
        let gone = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in self.preedit.isEmpty }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [gone], timeout: 5), .completed, "the code dropped: \(preedit)")
        XCTAssertEqual(fieldText(), field.placeholderValue ?? "", "nothing typed")
        app.buttons["key-k"].press(forDuration: 1.5)
        type("ni")
        app.buttons["key-space"].tap()
        wait("（你）", "still in pairs, the cursor between")
    }
}
