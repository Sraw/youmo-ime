import XCTest

/// The keyboard's first showing in a host just launched, over and over, as test1Import's once crashed in UIKit when the
/// field's traits were read (sim-test.sh fails on any new YoumoKeyboard crash report).
extension TypingUITests {
    func testFirstShowLoop() {
        let fields: [[String]] = [
            [], ["-fieldKeyboard", "email"], ["-submitLabel", "search"], ["-codeField", "YES"], ["-fieldTests", "YES"],
            ["-webField", "page <input type=email autofocus>"], ["-nativeFields", "YES"],
        ]
        launch()
        for round in 0..<3 {
            for (i, more) in fields.enumerated() {
                // the last host killed with the keyboard up, or put away, or killed while the keyboard was still coming
                switch (round + i) % 3 {
                case 0: app.terminate()
                case 1: XCUIDevice.shared.press(.home)
                default: break
                }
                start(["-focusField"] + more)
                if (round + i) % 3 == 2 {
                    app.terminate()
                    start(["-focusField"] + more)
                }
                XCTAssertTrue(app.buttons["key-space"].waitForExistence(timeout: 15), "round \(round) \(more): \(app.debugDescription)")
            }
        }
    }

    /// test1Import's own steps again and again: the picker over the app with the keyboard up and closed unused, then the
    /// pack deleted and imported through it, the keyboard told of each change while it is up or coming back.
    func testPickerLoop() {
        launch()
        for round in 0..<6 {
            app.buttons["importPack"].tap()
            let cancel = app.buttons.matching(NSPredicate(format: "label IN {'取消', 'Cancel'}")).firstMatch
            XCTAssertTrue(cancel.waitForExistence(timeout: 10), "round \(round): \(app.debugDescription)")
            cancel.tap()
            field.tap()
            XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 10), "round \(round): \(app.debugDescription)")
            guard round % 3 == 2 else { continue }
            app.buttons["deletePack"].tap()
            let confirm = app.buttons["confirmDelete"].firstMatch
            XCTAssertTrue(confirm.waitForExistence(timeout: 5))
            confirm.tap()
            XCTAssertTrue(app.staticTexts["gateTitle"].waitForExistence(timeout: 10), "round \(round): \(app.debugDescription)")
            ensurePack()
            XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 10), "round \(round): \(app.debugDescription)")
        }
    }
}
