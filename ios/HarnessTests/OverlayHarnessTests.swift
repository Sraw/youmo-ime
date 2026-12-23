import UIKit
import XCTest

/// Control Centre or an alert of the system's over the keyboard and gone again: LifecycleTable.overAndBack.
final class OverlayHarnessTests: HarnessCase {
    private func typeNi() -> String {
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
        return app.buttons["cand-0"].label
    }

    private var idle: Bool { !app.staticTexts["preedit"].exists || preedit.isEmpty }

    /// What is typed is there on return, and goes in once.
    // @Uat("LC-42")
    func testWhatIsTypedIsThereOnReturn() throws {
        try launch()
        let first = typeNi()
        h.covered()
        XCTAssertEqual(preedit, "ni")
        h.uncovered()
        XCTAssertEqual(preedit, "ni")
        XCTAssertEqual(app.buttons["cand-0"].label, first)
        XCTAssertEqual(fieldText(), h.proxy.placeholder, "nothing put in")
        type("hao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好")
        XCTAssertTrue(idle)
    }

    /// Another field in its place meanwhile, untold: what was typed is not for it.
    // @Uat("LC-42")
    func testWhatIsTypedGoesIntoNoOtherField() throws {
        try launch()
        _ = typeNi()
        h.covered()
        h.proxy.another(text: "别的")
        h.uncovered()
        XCTAssertTrue(idle, preedit)
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "别的 ")
    }

    /// Pinyin typed in a password's field is not left to be seen beside the overlay, nor in the app switcher's picture.
    // @Uat("LC-42")
    func testAPasswordHalfTypedIsDropped() throws {
        try launch()
        _ = typeNi()
        // a password's keyboard starts in English: Chinese typed in one is after a switch, or as the field turned into one
        h.proxy.textContentType = .password
        XCTAssertEqual(preedit, "ni")
        h.covered()
        XCTAssertTrue(idle, preedit)
        h.uncovered()
        XCTAssertTrue(idle, preedit)
        XCTAssertEqual(fieldText(), h.proxy.placeholder)
    }

    /// 清除 going on as it comes (one press at a time where a chat's @ may be) stops there and says so.
    // @Uat("LC-42")
    func testClearingStops() throws {
        try launch(["-text", String(repeating: "@甲", count: 20)])
        h.controller.gesture(.command("clear"))
        NotificationCenter.default.post(name: .NSExtensionHostWillResignActive, object: nil)
        let left = h.proxy.text.count
        h.settle()
        h.uncovered()
        // said once the wait for the app to tell of the last press is over
        sleep(1)
        XCTAssertGreaterThan(left, 0, "nothing was interrupted")
        XCTAssertEqual(h.proxy.text.count, left, "deleted on")
        XCTAssertEqual(app.staticTexts["notice"].exists ? app.staticTexts["notice"].label : "", "没能全部清除")
    }

    /// It comes between the app's textWillChange and textDidChange: the proxy is asked nothing till then, the password on
    /// the bar gone at once, and nothing learned.
    // @Uat("LC-42")
    func testNothingIsAskedMidChange() throws {
        try launch()
        h.otherField { $0.textContentType = .password }
        app.buttons["key-lang"].tap()
        _ = typeNi()
        h.controller.textWillChange(nil)
        let asked = h.proxy.asked
        NotificationCenter.default.post(name: .NSExtensionHostWillResignActive, object: nil)
        XCTAssertFalse(h.controller.learning)
        XCTAssertTrue(idle, preedit)
        XCTAssertEqual(h.proxy.asked, asked, "asked while the app's change goes on")
        NotificationCenter.default.post(name: .NSExtensionHostDidEnterBackground, object: nil)
        XCTAssertEqual(h.proxy.asked, asked, "asked while the app's change goes on")
        h.controller.textDidChange(nil)
        h.settle()
        XCTAssertTrue(idle, preedit)
    }

    /// An address half typed is kept only while the app may be gone.
    // @Uat("LC-42")
    func testAnAddressHalfTypedIsNotKept() throws {
        try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin", key: "key-y")
        h.controller.typeText("zhang@gmail.co")
        h.settle()
        h.covered()
        XCTAssertEqual(try kept(), ["zhang@gmail.co 1"])
        h.uncovered()
        XCTAssertEqual(try kept(), [], "the app is back, the address goes on")
        h.controller.typeText("m")
        h.settle()
        h.hide()
        XCTAssertEqual(try kept(), ["zhang@gmail.com 1"])
    }

    /// Nor is one the app was left over, once its field is back: the keyboard still up, or made anew.
    // @Uat("LC-42")
    func testAnAddressHalfTypedIsNotKeptAcrossTheBackground() throws {
        let back: [(why: String, leave: () -> Void, back: () -> Void)] = [
            ("still up", {
                self.h.covered()
                NotificationCenter.default.post(name: .NSExtensionHostDidEnterBackground, object: nil)
                self.h.settle()
            }, { self.h.uncovered() }),
            ("made anew", { self.h.hostLeaves() }, { self.h.hostBack() }),
        ]
        for i in back.indices {
            try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin", key: "key-y")
            let row = back[i]
            h.controller.typeText("zhang\(i)@gmail.co")
            h.settle()
            row.leave()
            XCTAssertTrue(try kept().contains("zhang\(i)@gmail.co 1"), "\(row.why): the app may be gone")
            row.back()
            XCTAssertFalse(try kept().contains("zhang\(i)@gmail.co 1"), "\(row.why): the address goes on")
            h.controller.typeText("m")
            h.settle()
            h.hide()
            XCTAssertEqual(try kept().filter { $0.hasPrefix("zhang\(i)") }, ["zhang\(i)@gmail.com 1"], row.why)
        }
    }

    // @Uat("LC-42")
    func testAnAddressOfAFieldTurnedSecretIsNotKept() throws {
        try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin", key: "key-y")
        h.controller.typeText("li@qq.com")
        h.settle()
        h.proxy.isSecureTextEntry = true
        h.covered()
        XCTAssertEqual(try kept(), [])
        h.uncovered()
        h.hide()
        XCTAssertEqual(try kept(), [])
    }

    /// The next field is a password, not told of yet: the address before it is still the user's.
    // @Uat("LC-42")
    func testAnAddressBeforeAPasswordIsKept() throws {
        try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin", key: "key-y")
        h.controller.typeText("li@qq.com")
        h.settle()
        h.proxy.another()
        h.proxy.keyboardType = .default
        h.proxy.isSecureTextEntry = true
        h.covered()
        h.uncovered()
        h.hide()
        XCTAssertEqual(try kept(), ["li@qq.com 1"])
    }

    /// A field turned secret as it is typed in, the app left mid-change: seen before, as nothing can be asked then.
    // @Uat("LC-42")
    func testAFieldTurnedSecretIsDroppedMidChange() throws {
        try launch()
        _ = typeNi()
        h.proxy.isSecureTextEntry = true
        h.controller.textWillChange(nil)
        h.controller.textDidChange(nil)
        h.settle()
        XCTAssertEqual(preedit, "ni")
        h.controller.textWillChange(nil)
        NotificationCenter.default.post(name: .NSExtensionHostWillResignActive, object: nil)
        XCTAssertTrue(idle, preedit)
        h.controller.textDidChange(nil)
        h.settle()
    }

    /// What a field says of itself is asked at each word, not only as it starts.
    // @Uat("LC-42")
    func testAFieldTurnedACodesIsNotLearnedFrom() throws {
        try launch()
        XCTAssertTrue(h.controller.learning)
        for type in [UITextContentType.oneTimeCode, .username, .password] {
            h.proxy.textContentType = type
            XCTAssertFalse(h.controller.learning, type.rawValue)
        }
    }

    /// A password shown by its eye is not told from the page's next field: neither is learned from.
    // @Uat("LC-42")
    func testAShownPasswordIsNotLearnedFrom() throws {
        try launch()
        h.proxy.isSecureTextEntry = true
        XCTAssertFalse(h.controller.learning)
        h.proxy.isSecureTextEntry = false
        // sooner, a change may be the field's text come late
        h.advance(2)
        h.proxy.appSets("mima")
        h.settle()
        XCTAssertFalse(h.controller.learning, "the cursor moved")
        NotificationCenter.default.post(name: Shared.packChangedNote, object: nil)
        h.settle()
        XCTAssertFalse(h.controller.learning, "started again")
        h.proxy.keyboardType = .emailAddress
        h.proxy.tell(.otherField)
        h.settle()
        XCTAssertFalse(h.controller.learning, "another kind in the document")
        h.otherField()
        XCTAssertTrue(h.controller.learning, "another document")
        h.otherField { $0.isSecureTextEntry = true }
        h.proxy.isSecureTextEntry = false
        h.hide()
        h.show()
        XCTAssertTrue(h.controller.learning, "the keyboard shown anew")
    }

    /// Text of a password not told of yet, asked at a timer of the address before it.
    // @Uat("LC-42")
    func testAPasswordIsNoAddress() throws {
        try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin", key: "key-y")
        h.controller.typeText("li@qq.com")
        h.settle()
        h.advance(2)
        h.proxy.another(text: "mi@ma.com")
        h.proxy.isSecureTextEntry = true
        h.controller.selectionDidChange(nil)
        h.settle()
        h.hide()
        XCTAssertEqual(try kept(), ["li@qq.com 1"])
    }

    private func kept() throws -> [String] {
        let dir = try XCTUnwrap(Shared.container).appendingPathComponent("addresses", isDirectory: true).path
        return try addressesRemembered(dir: dir).map { "\($0.address) \($0.count)" }
    }

    /// An address typed is learned as it comes, once, and is typed on after.
    // @Uat("LC-42")
    func testAnAddressIsKept() throws {
        try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin", key: "key-y")
        for t in ["zhang", "@", "qq.com"] { h.controller.typeText(t) }
        h.settle()
        XCTAssertEqual(try kept(), [])
        h.covered()
        XCTAssertEqual(try kept(), ["zhang@qq.com 1"])
        h.uncovered()
        h.covered()
        h.uncovered()
        h.hide()
        XCTAssertEqual(try kept(), ["zhang@qq.com 1"], "counted again")
    }

    /// A ⌫ held as it comes deletes nothing more.
    // @Uat("LC-42")
    func testAHeldBackspaceStops() throws {
        try launch(["-text", String(repeating: "字", count: 200)])
        var left = 0
        _ = KeyClock.after(1) { [h] in
            NotificationCenter.default.post(name: .NSExtensionHostWillResignActive, object: nil)
            left = h!.proxy.text.count
        }
        app.buttons["key-backspace"].press(forDuration: 3)
        XCTAssertLessThan(left, 199, "held")
        XCTAssertGreaterThan(left, 0)
        XCTAssertEqual(fieldText().count, left)
    }

    /// The host in the background: the store is let go of, for the app and before a suspension.
    // @Uat("LC-42")
    func testTheStoreIsLetGoInTheBackground() throws {
        try launch()
        _ = typeNi()
        h.covered()
        XCTAssertFalse(try storeFree(), "still typed with")
        NotificationCenter.default.post(name: .NSExtensionHostDidEnterBackground, object: nil)
        h.settle()
        XCTAssertTrue(try storeFree())
    }

    private func storeFree() throws -> Bool {
        let store = try XCTUnwrap(Shared.learningDir())
        guard let engine = try? Keyboard.onStore(data: try XCTUnwrap(Shared.pack).path, userDir: store.path, offsetMs: Shared.offsetMs,
                                                 lockWaitMs: 50, clearing: false) else { return false }
        _ = try engine.close(timeoutMs: 5000)
        return true
    }
}
