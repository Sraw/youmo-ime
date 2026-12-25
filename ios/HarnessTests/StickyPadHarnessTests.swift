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
    // @Uat("PAN-42", "PAN-39")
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

    /// Put away before the app is left: another app's field has its letters, one of the same app after Control Center the
    /// numbers.
    // @Uat("PAN-42")
    func testTheLockGoesIntoNoOtherApp() throws {
        try launch()
        lock()
        h.hide()
        h.covered()
        h.uncovered()
        h.proxy.another()
        h.show()
        XCTAssertTrue(numbers, "the same app's")
        h.hide()
        h.covered()
        h.proxy.another()
        h.show()
        XCTAssertFalse(numbers, "another app's")
    }

    /// The controller let go of behind 控制中心, no word of the host's return coming to it: the same field's next one still has
    /// the lock, and so has another field after it.
    // @Uat("PAN-42")
    func testTheLockOutlivesItsController() throws {
        try launch()
        lock()
        h.covered()
        let root = h.hostEnded()
        h.show()
        h.uncovered()
        root?.removeFromSuperview()
        XCTAssertTrue(numbers, "the same field")
        h.otherField()
        XCTAssertTrue(numbers, "another field")
    }

    /// Another app active before its keyboard is up, the controller put away told so too.
    // @Uat("PAN-42")
    func testAnotherAppActiveBeforeItsField() throws {
        try launch()
        lock()
        h.hostLeaves()
        h.proxy.another()
        h.hostBack(activeFirst: true)
        XCTAssertFalse(numbers, "another app's")
        h.hostLeaves()
        h.hostBack(activeFirst: true)
        lock()
        h.hostLeaves()
        h.hostBack(activeFirst: true)
        XCTAssertTrue(numbers, "the same field again")
    }

    /// The keyboard put away before the app is left: whose word it is that a host is active tells the two apart.
    // @Uat("PAN-42")
    func testAnotherHostsNews() throws {
        try launch()
        let own = NSExtensionContext(), other = NSExtensionContext()
        func tell(_ name: Notification.Name, _ host: NSExtensionContext) {
            NotificationCenter.default.post(name: name, object: host)
            h.settle()
        }
        h.controller.testContext = own
        lock()
        h.hide()
        tell(.NSExtensionHostWillResignActive, own)
        tell(.NSExtensionHostDidBecomeActive, own)
        h.proxy.another()
        h.show()
        XCTAssertTrue(numbers, "the same app's")
        h.controller.testContext = own
        h.hide()
        tell(.NSExtensionHostWillResignActive, other)
        h.proxy.another()
        h.show()
        XCTAssertTrue(numbers, "not its app that was left")
        h.controller.testContext = own
        h.hide()
        tell(.NSExtensionHostWillResignActive, own)
        tell(.NSExtensionHostDidBecomeActive, other)
        h.proxy.another()
        h.show()
        XCTAssertFalse(numbers, "another app's")
    }

    /// A web page's fields share a document: another keyboard asked for is another field.
    // @Uat("PAN-42")
    func testAnotherFieldOfTheSameDocument() throws {
        try launch()
        lock()
        h.proxy.keyboardType = .emailAddress
        h.proxy.tell(.otherField)
        h.settle()
        XCTAssertFalse(numbers, "an email field has its letters")
    }

    // @Uat("PAN-42")
    func testTheLockStaysAsTheInputMethodIsSwitched() throws {
        try launch()
        lock()
        h.controller.gesture(.command("switch_input_method"))
        h.settle()
        XCTAssertTrue(numbers)
        h.otherField()
        XCTAssertTrue(numbers, "still locked")
    }

    // @Uat("PAN-42")
    func testTheLockStaysAsAKeyboardIsPicked() throws {
        try launch()
        lock()
        h.controller.gesture(.command("choose_keyboard"))
        XCTAssertTrue(app.buttons["keyboard-Keys18"].waitForExistence(timeout: 3))
        app.buttons["keyboard-Keys18"].tap()
        h.settle()
        XCTAssertTrue(numbers)
        h.otherField()
        XCTAssertTrue(numbers, "still locked")
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-r1c1"].waitForExistence(timeout: 5), "the one picked")
    }

    /// KeyboardWindow.lettersForSwitch: 切输入法, 选输入法 and 切键盘 over the numbers opened by hand show the letters they are
    /// for, which could not be seen under them; a number field keeps its own (the lock its: the two tests above).
    // @Uat("KB-113", "KB-488")
    func testTheSwitchesShowTheLettersOverNumbersOpenedByHand() throws {
        try launch()
        // each with the 取消 of the list it opens over the keys, where it opens one
        let runs: [(String, () -> Void, String?)] = [
            ("切输入法", { self.h.controller.gesture(.command("switch_input_method")) }, nil),
            ("🌐", { self.h.controller.keyTapped("lang", nil) }, nil),
            ("🌐 held", { self.h.controller.keys.langHeld() }, "pick-cancel"),
            ("选输入法", { self.h.controller.gesture(.command("choose_input_method")) }, "pick-cancel"),
            ("a pick of 选输入法's menu", { self.h.controller.gesture(.method("engine-pinyin")) }, nil),
            ("切键盘", { self.h.controller.gesture(.command("choose_keyboard")) }, "keyboard-cancel"),
        ]
        for (name, run, cancel) in runs {
            app.buttons["key-numbers"].tap()
            XCTAssertEqual(h.controller.keys.board, "Number", name)
            run()
            h.settle()
            XCTAssertEqual(h.controller.keys.board, "Text", name)
            if let cancel { app.buttons[cancel].tap() }
        }
        h.otherField { $0.keyboardType = .numberPad }
        for (name, run, cancel) in runs {
            run()
            h.settle()
            XCTAssertEqual(h.controller.keys.board, "Number", "a number field: \(name)")
            if let cancel { app.buttons[cancel].tap() }
        }
    }

    /// A number layout's own lock key, tapped: 0.6.2's had one.
    // @Uat("PAN-42")
    func testALayoutsLockKey() throws {
        try harness()
        let file = try XCTUnwrap(Bundle(for: KeyboardHarness.self).url(forResource: "number", withExtension: "xml"))
        let text = try String(contentsOf: file, encoding: .utf8)
            .replacingOccurrences(of: "id=\"number\" name=\"数字\"", with: "id=\"my-number\" name=\"我的\" based-on=\"number\"")
            .replacingOccurrences(of: "<key id=\"=\" kind=\"letter\" class=\"alt-text\" width=\"18\" label=\"=\" text-size=\"23\" send=\"sym:KP_Equal\"/>",
                                  with: "<key id=\"lock\" role=\"lock\" kind=\"function\" width=\"18\" icon=\"{lock-icon}\" a11y=\"a11y_key_panel_lock\" send=\"panel-lock\"/>")
        let dir = h.home.appendingPathComponent("layouts", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try text.write(to: dir.appendingPathComponent("my-number.xml"), atomically: true, encoding: .utf8)
        try launch(options: "number_keyboard_layout=my-number")
        app.buttons["key-numbers"].tap()
        app.buttons["key-lock"].tap()
        h.hide()
        h.show()
        XCTAssertTrue(numbers)
        app.buttons["key-lock"].tap()
        h.hide()
        h.show()
        XCTAssertFalse(numbers, "unlocked by a second tap")
    }
}
