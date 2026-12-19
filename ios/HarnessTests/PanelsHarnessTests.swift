import XCTest

/// The clipboard panel's and 用我的输入习惯's keyboard halves (PanelsUITests', TypingUITests'), in the harness.
final class PanelsHarnessTests: HarnessCase {
    /// Opened as the user does, from the idle bar: 联想 put away, the toolbar open.
    private func panel(_ name: String) {
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-\(name)"].tap()
    }

    private func cell(_ id: String) -> HElement { app.descendants(matching: 0)[id].firstMatch }

    private var notice: String { app.staticTexts["notice"].waitForExistence(timeout: 3) ? app.staticTexts["notice"].label : "" }

    /// Nothing read or kept of a copy marked secret, or of a file's (the password's field: testClipboardPrivate's
    /// XCUITest; what ours does in one: ClipTakeTests).
    // @From("testClipboardPrivate")
    func testClipboardPrivate() throws {
        try launch(["-testPanels", "YES", "-fillClips", "0"])
        // what TestPanelFields' 复制保密的 and 复制文件 copy
        let copies: [(String, [[String: Any]], String)] = [
            ("copySecret", [["public.utf8-plain-text": "hush", "org.nspasteboard.ConcealedType": Data()]], "这段内容标了保密，键盘不读，请用系统的粘贴"),
            ("copyFile", [["public.file-url": URL(fileURLWithPath: "/tmp/a.png")]], "剪贴板里没有文字"),
        ]
        for (copy, items, said) in copies {
            UIPasteboard.general.items = items
            panel("clipboard")
            XCTAssertTrue(cell("clip-empty").waitForExistence(timeout: 5))
            app.buttons["clip-paste"].tap()
            XCTAssertEqual(notice, said)
            app.buttons["clip-back"].tap()
            panel("clipboard")
            XCTAssertFalse(cell("clip-0").waitForExistence(timeout: 2), "\(copy) kept")
            app.buttons["clip-back"].tap()
        }
    }

    /// 用我的输入习惯 off: neither the user's words nor the symbol panel's 最近; both there again once it is on (the
    /// pages that add the word, turn it and clear: testHabits' XCUITest).
    // @From("testHabits")
    func testHabits() throws {
        func recent() -> Bool {
            app.buttons["key-symbols"].tap()
            XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5))
            let there = app.buttons["category-recent"].exists
            app.buttons["category-ascii"].tap()
            app.buttons["symbol-@"].tap()
            return there
        }
        try launch()
        // the word put as 我加的词's page puts it, through an engine on the store the keyboard let go of
        h.hide()
        let store = try XCTUnwrap(Shared.learningDir())
        let engine = try Keyboard.onStore(data: try XCTUnwrap(Shared.pack).path, userDir: store.path, offsetMs: Shared.offsetMs,
                                          lockWaitMs: Shared.appLockWaitMs, clearing: false)
        XCTAssertEqual(try engine.putWord(text: "莫猴键", pinyin: "", block: false), .done)
        _ = try engine.close(timeoutMs: 5000)
        h.show()
        _ = recent()
        for on in [false, true] {
            // as 词库's switch writes it, read at the next showing
            h.hide()
            h.settings.set(on, forKey: Shared.useHabitsKey)
            h.show()
            type("mohoujian")
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
            XCTAssertEqual(candidate("莫猴键").exists, on)
            for _ in 0..<9 { app.buttons["key-backspace"].tap() }
            XCTAssertEqual(recent(), on)
        }
    }

    /// The host app ended with the clipboard open, which tells the keyboard nothing: the panel goes with its controller,
    /// its clips (2 MB at most, and the search's copy of them) not kept for as long as the process lives.
    func testHostEndedLetsTheClipboardGo() throws {
        for how in ["cards", "search", "typed"] {
            let before = ClipboardPanel.alive
            try autoreleasepool {
                try launch(["-testPanels", "YES", "-fillClips", "8"])
                app.buttons["bar-menu"].tap()
                app.buttons["bar-clipboard"].tap()
                XCTAssertTrue(app.buttons["clip-search"].waitForExistence(timeout: 5), app.debugDescription)
                if how != "cards" { app.buttons["clip-search"].tap() }
                if how == "typed" { for c in "clip" { app.buttons["clip-key-\(c)"].tap() } }
                XCTAssertEqual(ClipboardPanel.alive, before + 1, how)
                h.hostEnded()
            }
            h.settle()
            XCTAssertEqual(ClipboardPanel.alive, before, how)
        }
    }
}
