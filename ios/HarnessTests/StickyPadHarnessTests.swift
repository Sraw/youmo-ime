import UIKit
import XCTest

/// 数字键盘's lock (long press 返回): it stays over ordinary fields as Android's does (board's `sticky_numbers`).
final class StickyPadHarnessTests: HarnessCase {
    private var numbers: Bool { app.buttons["key-back"].exists && app.buttons["key-1"].exists }

    private func lock() {
        app.buttons["key-numbers"].tap()
        app.buttons["key-back"].press(forDuration: 0.8)
        XCTAssertTrue(numbers, "a long press leaves the numbers up")
    }

    // @Uat("PAN-42")
    func testTheLockStaysOverOrdinaryFields() throws {
        try launch()
        lock()
        h.otherField()
        XCTAssertTrue(numbers, "another field")
        h.otherField { $0.keyboardType = .emailAddress }
        XCTAssertFalse(numbers, "an email field has its letters")
        h.otherField { $0.keyboardType = .default }
        XCTAssertTrue(numbers, "an ordinary one after it")
        h.hide()
        h.show()
        XCTAssertTrue(numbers, "put away and shown")
    }

    // @Uat("PAN-42")
    func testLetGoOf() throws {
        try launch()
        lock()
        app.buttons["key-back"].press(forDuration: 0.8)
        XCTAssertTrue(numbers, "unlocked, still up")
        h.hide()
        h.show()
        XCTAssertFalse(numbers, "unlocked by a second long press")
        lock()
        app.buttons["key-back"].tap()
        XCTAssertFalse(numbers, "返回 goes to the letters")
        h.otherField()
        XCTAssertFalse(numbers, "and lets go of the lock")
    }

    /// 123 without its lock: kept while the keyboard stays up.
    // @Uat("PAN-42")
    func testUnlockedTheyStayTillPutAway() throws {
        try launch()
        app.buttons["key-numbers"].tap()
        h.otherField()
        XCTAssertTrue(numbers, "another field")
        h.hide()
        h.show()
        XCTAssertFalse(numbers, "put away")
    }

    /// The symbols opened from the locked numbers go back to them; a number field's own numbers are no lock.
    // @Uat("PAN-42")
    func testTheLockAndOtherBoards() throws {
        try launch()
        h.otherField { $0.keyboardType = .numberPad }
        h.otherField { $0.keyboardType = .default }
        XCTAssertFalse(numbers, "a number field's")
        lock()
        h.otherField { $0.isSecureTextEntry = true }
        h.otherField { $0.isSecureTextEntry = false }
        XCTAssertTrue(numbers, "after a password")
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-shapes"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["category-shapes"].tap()
        app.buttons["symbol-★"].tap()
        XCTAssertTrue(numbers, "a symbol picked")
        h.otherField()
        XCTAssertTrue(numbers)
    }
}
