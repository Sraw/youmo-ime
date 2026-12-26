import UIKit
import XCTest

/// Text put in with a word half typed goes in after it, as Android's commitAndReset has it (board's `pending_input`);
/// and what a private field's symbols leave behind: nothing.
final class PendingInputHarnessTests: HarnessCase {
    // an empty field's text is its hint
    private var typedText: String { fieldText() == h.proxy.placeholder ? "" : fieldText() }

    private func symbol(_ s: String, _ category: String) {
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-\(category)"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["category-\(category)"].tap()
        app.buttons["symbol-\(s)"].tap()
        XCTAssertTrue(app.buttons["key-symbols"].waitForExistence(timeout: 5), app.debugDescription)
    }

    // what is typed to be the first candidate, then [put], [text] after it and nothing left on the bar
    private func afterTheFirst(_ keys: [String], _ text: String, line: UInt = #line, _ put: () throws -> Void) rethrows {
        let had = typedText
        for k in keys { app.buttons["key-\(k)"].tap() }
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription, line: line)
        let first = app.buttons["cand-0"].label
        try put()
        XCTAssertEqual(fieldText(), had + first + text, line: line)
        XCTAssertTrue(!app.staticTexts["preedit"].exists || preedit.isEmpty, "left on the bar", line: line)
    }

    /// Whatever is typed with.
    // @Uat("KB-481")
    func testASymbolGoesInAfterTheFirstCandidate() throws {
        for (method, nine, keys) in [("engine-pinyin", false, ["n", "i"]), ("engine-pinyin", true, ["6", "4"]),
                                     ("engine-shuangpin", false, ["n", "i"]), ("engine-wubi", false, ["g", "g"]),
                                     ("engine-cangjie", false, ["a", "b"]), ("engine-stroke", false, ["h", "s"])] {
            try launch(nine: nine, methods: "\(method),keyboard-us", key: "key-symbols")
            afterTheFirst(keys, "★") { symbol("★", "shapes") }
        }
    }

    /// English's word is in the field already: the symbol after it, as ever.
    // @Uat("KB-481")
    func testASymbolGoesInAfterEnglishsWord() throws {
        try launch(methods: "keyboard-us,engine-pinyin", key: "key-y")
        type("th")
        symbol("★", "shapes")
        XCTAssertEqual(fieldText().lowercased(), "th★")
    }

    // @Uat("KB-481")
    func testEmojiAndKaomojiGoInAfterTheFirstCandidate() throws {
        try launch()
        for board in ["Emoji", "Emoticon"] {
            type("ni")
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
            let had = typedText + app.buttons["cand-0"].label
            h.controller.keys.board = board
            let cell = app.cells["emoji-1-0"]
            XCTAssertTrue(cell.waitForExistence(timeout: 5), app.debugDescription)
            let text = cell.label
            cell.tap()
            XCTAssertTrue(fieldText().hasPrefix(had) && fieldText().count > had.count, "\(text): \(fieldText()), not after \(had)")
            h.controller.keys.board = "Text"
        }
    }

    /// 123's keys: a mark after the first candidate, a digit picks as it does on Android; both sides' columns.
    // @Uat("KB-481", "PAN-37")
    func testTheNumberPadWithAWordHalfTyped() throws {
        try launch()
        type("ni")
        XCTAssertTrue(app.buttons["cand-1"].waitForExistence(timeout: 5), app.debugDescription)
        let second = app.buttons["cand-1"].label
        app.buttons["key-numbers"].tap()
        app.buttons["key-2"].tap()
        XCTAssertEqual(fieldText(), second, "the second picked")
        app.buttons["key-2"].tap()
        XCTAssertEqual(fieldText(), second + "2", "nothing typed: the digit")
        app.buttons["key-back"].tap()
        for key in ["scroll-+", "key-."] {
            afterTheFirst(["n", "i"], key == "key-." ? "." : "+") {
                app.buttons["key-numbers"].tap()
                app.buttons[key].tap()
            }
            app.buttons["key-back"].tap()
        }
        // English's word on its full keyboard: no candidate picked, the digit after it
        app.buttons["key-lang"].tap()
        h.otherField()
        type("th")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-numbers"].tap()
        app.buttons["key-2"].tap()
        XCTAssertEqual(fieldText().lowercased(), "th2")
    }

    /// A long press's or a swipe's text of several characters, a theme's key that puts its own in.
    // @Uat("KB-481")
    func testAKeysTextGoesInAfterTheFirstCandidate() throws {
        try launch()
        afterTheFirst(["n", "i"], ".com") { h.controller.keys.touches.type(".com", commit: "text") }
        afterTheFirst(["n", "i"], "谢谢") { h.controller.keys.typed("谢谢") }
    }

    /// 粘贴 as a key's command and the clipboard's: after the first candidate, once.
    // @Uat("KB-481")
    func testAPasteGoesInAfterTheFirstCandidate() throws {
        try launch(["-testPanels", "YES", "-fillClips", "2"])
        UIPasteboard.general.string = "贴的"
        afterTheFirst(["n", "i"], "贴的") { h.controller.gesture(.command("paste")) }
        let had = typedText
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
        let first = app.buttons["cand-0"].label
        h.controller.gesture(.command("clipboard"))
        let clip = app.descendants(matching: 0)["clip-0"].firstMatch
        XCTAssertTrue(clip.waitForExistence(timeout: 5), app.debugDescription)
        clip.tap()
        XCTAssertTrue(fieldText().hasPrefix(had + first) && fieldText().count > (had + first).count, fieldText())
    }

    /// 快速输入's keyword half typed: its first entry, then the symbol; quick input over. From English too.
    // @Uat("KB-481")
    func testASymbolInQuickInput() throws {
        for (i, methods) in ["engine-pinyin,keyboard-us", "keyboard-us,engine-pinyin"].enumerated() {
            try launch(methods: methods, key: "key-symbols")
            let book = QuickPhrases(host: try XCTUnwrap(ClipStore.host))
            if i == 0 {
                XCTAssertTrue(try book.put(old: nil, phrase: QuickPhrase(key: "gh", content: "https://github.com/", note: "", folder: "", variables: false),
                                           now: ClipStore.now))
            }
            h.controller.gesture(.command("quick_input"))
            type("gh")
            XCTAssertTrue(candidate("https://github.com/").waitForExistence(timeout: 5), app.debugDescription)
            symbol("★", "shapes")
            XCTAssertEqual(fieldText(), "https://github.com/★", methods)
            XCTAssertTrue(!app.staticTexts["preedit"].exists || preedit.isEmpty, "left on the bar")
        }
    }

    /// Nor is a digit a pick in an address, or a mark what the input method makes of it: zhang1, zhang_.
    // @Uat("KB-481")
    func testInAnAddressDigitsAndMarksAreTyped() throws {
        for nine in [false, true] {
            try launch(["-fieldKeyboard", "email"], nine: nine, key: "key-numbers")
            let typed = nine ? "ni" : "zhang"
            for k in nine ? ["6", "4"] : typed.map(String.init) { app.buttons["key-\(k)"].tap() }
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
            if nine { XCTAssertFalse(preedit.contains("64"), "the nine keys' digits still spell") }
            app.buttons["key-numbers"].tap()
            app.buttons["key-1"].tap()
            let first = fieldText()
            XCTAssertTrue(first.hasSuffix("1") && first.count == typed.count + 1, first)
            XCTAssertFalse(app.buttons["cand-0"].exists)
            app.buttons["key-back"].tap()
            for mark in ["_", "?"] { h.controller.keys.tapped(mark, nil) }
            h.settle()
            XCTAssertEqual(fieldText(), first + "_?")
        }
    }

    /// The divider is still pinyin's while typing there.
    // @Uat("KB-481")
    func testInAnAddressTheDividerDivides() throws {
        try launch(["-fieldKeyboard", "email"])
        type("xi")
        h.controller.keys.tapped("'", nil)
        h.settle()
        type("an")
        XCTAssertEqual(preedit, "xi'an")
    }

    /// In an address half-typed pinyin is meant as it is: baidu★, not 百度★; before a command and 换行 too.
    // @Uat("KB-481")
    func testInAnAddressTheLettersGoIn() throws {
        try launch(["-fieldKeyboard", "email"])
        type("baidu")
        symbol("★", "shapes")
        XCTAssertEqual(fieldText(), "baidu★")
        type("baidu")
        h.controller.gesture(.command("quick_input"))
        XCTAssertEqual(fieldText(), "baidu★baidu")
    }

    /// The cursor moved away from what is typed: it is dropped, the symbol alone goes in.
    // @Uat("KB-481")
    func testTheCursorMovedTheSymbolGoesInAlone() throws {
        try launch(["-text", "甲乙"])
        type("ni")
        h.proxy.tapCursor(at: 1)
        symbol("★", "shapes")
        XCTAssertEqual(fieldText(), "甲★乙")
    }

    /// Nothing of what is picked in a private field is among the recently used, which are still there to pick.
    // @Uat("PAN-07")
    func testNoRecentSymbolOfAPrivateField() throws {
        try launch()
        symbol("★", "shapes")
        for (i, content) in [UITextContentType.username, .oneTimeCode, .creditCardNumber].enumerated() {
            h.otherField { $0.textContentType = content }
            let mark = ["◆", "●", "■"][i]
            symbol(mark, "shapes")
            XCTAssertEqual(fieldText(), mark)
        }
        h.otherField()
        app.buttons["key-symbols"].tap()
        app.buttons["category-recent"].tap()
        XCTAssertTrue(app.buttons["symbol-★"].exists, app.debugDescription)
        for mark in ["◆", "●", "■"] { XCTAssertFalse(app.buttons["symbol-\(mark)"].exists, mark) }
    }

    /// A field that turns secret as it is typed in, untold: what is picked from then on is not kept.
    // @Uat("PAN-07")
    func testNoRecentSymbolOnceTheFieldIsSecret() throws {
        try launch()
        symbol("★", "shapes")
        XCTAssertTrue(h.controller.learning)
        h.proxy.isSecureTextEntry = true
        XCTAssertFalse(h.controller.learning)
        symbol("◆", "shapes")
        h.proxy.isSecureTextEntry = false
        h.otherField()
        app.buttons["key-symbols"].tap()
        app.buttons["category-recent"].tap()
        XCTAssertTrue(app.buttons["symbol-★"].exists, app.debugDescription)
        XCTAssertFalse(app.buttons["symbol-◆"].exists)
    }
}
