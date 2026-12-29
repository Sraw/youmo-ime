import XCTest

/// 快速输入 and the clipboard, in the keyboard (opened from the toolbar) and as the app's pages (`-testPanels YES`: the app's
/// fields for them).
extension TypingUITests {
    /// Opened as the user does, from the idle bar: 联想 put away, the toolbar open; 快速输入, which comes hidden, from ⋯.
    private func panel(_ name: String) {
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        if name == "quick_input" {
            app.buttons["bar-more"].tap()
            app.buttons["more-quick_input"].tap()
        } else {
            app.buttons["bar-\(name)"].tap()
        }
    }

    private func cell(_ id: String) -> XCUIElement { app.descendants(matching: .any)[id].firstMatch }

    // a plain one stays 1 s, no longer than a first look takes: read it in tests launched with -testUndoSeconds
    private var notice: String { app.staticTexts["notice"].waitForExistence(timeout: 3) ? app.staticTexts["notice"].label : "" }

    /// ⋯'s rows are more than its room: a finger down on one of its buttons, which cover it, scrolls them, and taps none.
    // @Uat("TB-487")
    func testTheMorePanelIsScrolledByAFingerOnAButton() {
        // on its side: and low, two rows are more than there is
        XCUIDevice.shared.orientation = .landscapeLeft
        defer { XCUIDevice.shared.orientation = .portrait }
        launch(options: "keyboard_height_follow_theme=false,keyboard_height_percent_landscape=30")
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-more"].tap()
        let close = app.buttons["more-close"], first = app.buttons["more-quick_input"], last = app.buttons["more-punctuation"]
        XCTAssertTrue(close.waitForExistence(timeout: 5), app.debugDescription)
        step("150-more-top")
        let foot = close.frame, from = first.frame
        XCTAssertFalse(last.isHittable, "all fit")
        let finger = app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: from.midX, dy: from.maxY - 5))
        for _ in 0..<3 { finger.press(forDuration: 0.02, thenDragTo: finger.withOffset(CGVector(dx: 0, dy: -60))) }
        step("151-more-end")
        XCTAssertTrue(close.exists, "a button was tapped")
        XCTAssertEqual(close.frame, foot)
        XCTAssertTrue(last.isHittable, app.debugDescription)
        XCTAssertLessThan(last.frame.maxY, foot.minY + 1)
        last.press(forDuration: 1)
        XCTAssertTrue(app.buttons["toolbar-menu-cancel"].waitForExistence(timeout: 3), app.debugDescription)
    }

    /// The system's question about a paste from another app, if it asks, answered.
    @discardableResult
    private func allowPaste(_ allow: Bool = true, within s: TimeInterval = 4) -> Bool {
        let want = NSPredicate(format: "label IN %@", allow ? ["允许粘贴", "Allow Paste"] : ["不允许粘贴", "Don’t Allow Paste"])
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        let until = Date().addingTimeInterval(s)
        repeat {
            for a in [springboard, app!] {
                let b = a.buttons.matching(want).firstMatch
                if b.exists {
                    step("61-paste-asked")
                    b.tap()
                    return true
                }
            }
        } while Date() < until
        return false
    }

    /// The question a phone asks and a simulator cannot, of a copy the keyboard reads; no wait there, a notice is short.
    private func allowPhonePaste() {
        #if !targetEnvironment(simulator)
        allowPaste(within: 8)
        #endif
    }

    /// What is copied with the keyboard up is offered with no question of the system's, which comes as the offer is tapped.
    // @Uat("TB-09", "TB-13", "PR-08")
    func testCopiedOffer() {
        launch(["-testPanels", "YES", "-fillClips", "0"])
        let offer = app.buttons["clip-offer"]
        // the system tells the keyboard nothing of another app's copy: seen as the bar comes to rest
        func rested() {
            type("n")
            app.buttons["key-backspace"].tap()
        }
        UIPasteboard.general.string = "https://example.com/a?id=1&utm_source=x"
        rested()
        XCTAssertTrue(offer.waitForExistence(timeout: 8), app.debugDescription)
        XCTAssertFalse(allowPaste(within: 2), "asked for the offer")
        XCTAssertEqual(offer.label, "粘贴复制的链接")
        step("92-offer-light")
        step("93-offer-dark")
        offer.tap()
        allowPaste()
        wait("https://example.com/a?id=1")
        UIPasteboard.general.items = [["public.utf8-plain-text": "hush", "org.nspasteboard.ConcealedType": Data()]]
        rested()
        XCTAssertTrue(offer.waitForExistence(timeout: 8), app.debugDescription)
        XCTAssertEqual(offer.label, "粘贴，敏感内容，已隐藏")
        step("94-offer-dots-dark")
        step("95-offer-dots-light")
        // the arrow, then the panel, which reads it
        app.buttons["bar-menu"].tap()
        XCTAssertTrue(offer.waitForNonExistence(timeout: 3))
        panel("clipboard")
        allowPaste()
        XCTAssertTrue(cell("clip-1").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(cell("clip-0").label, "敏感内容，已隐藏")
        XCTAssertEqual(cell("clip-1").label, "https://example.com/a?id=1")
        step("96-clips-light")
        app.buttons["clip-back"].tap()
        step("97-keys-dark")
        panel("clipboard")
        XCTAssertTrue(cell("clip-1").waitForExistence(timeout: 5), app.debugDescription)
        step("97-clips-dark")
        // what turns each of them off
        launch()
        open("settings-words")
        open("clipboardPage")
        step("98-clip-settings-light")
        step("99-clip-settings-dark")
    }

    /// What is typed over a clip in the app stays through a turn and another app, and is asked about before it goes.
    // @Uat("TB-453")
    func testAClipEditedIsAskedAboutBeforeItGoes() {
        launch()
        open("settings-words")
        open("clipboardPage")
        app.buttons["clipAdd"].tap()
        let text = app.descendants(matching: .any)["clipText"].firstMatch
        XCTAssertTrue(text.waitForExistence(timeout: 5))
        app.buttons["editorCancel"].tap()
        XCTAssertTrue(text.waitForNonExistence(timeout: 5), "nothing typed, nothing asked")
        app.buttons["clipAdd"].tap()
        fill("clipText", "qugongyuan")
        XCUIDevice.shared.orientation = .landscapeLeft
        defer { XCUIDevice.shared.orientation = .portrait }
        XCUIDevice.shared.press(.home)
        app.activate()
        XCUIDevice.shared.orientation = .portrait
        XCTAssertTrue(text.waitForExistence(timeout: 5))
        XCTAssertEqual(text.value as? String, "qugongyuan")
        app.swipeDown(velocity: .fast)
        XCTAssertTrue(text.exists, "not dragged away")
        app.buttons["editorCancel"].tap()
        XCTAssertTrue(app.buttons["放弃"].firstMatch.waitForExistence(timeout: 5), app.debugDescription)
        // a popover has no 继续编辑 (iOS leaves its cancel out): a tap over it, clear of the keyboard, is that
        let stay = app.buttons["继续编辑"].firstMatch
        if stay.exists { stay.tap() } else { app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.3)).tap() }
        XCTAssertTrue(app.buttons["放弃"].firstMatch.waitForNonExistence(timeout: 5))
        XCTAssertEqual(text.value as? String, "qugongyuan")
        app.buttons["editorCancel"].tap()
        app.buttons["放弃"].firstMatch.tap()
        XCTAssertTrue(text.waitForNonExistence(timeout: 5))
    }

    /// A copy of another app's kept as the panel opens, pasted by a tap; 收藏, 切词, the search, a deletion taken back.
    // @Uat("TB-08", "TB-70", "TB-44", "TB-352")
    func testClipboard() {
        launch(["-testUndoSeconds", "10", "-testPanels", "YES", "-fillClips", "0", "-searchField", "YES"])
        panel("clipboard")
        XCTAssertTrue(cell("clip-empty").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["clip-back"].tap()
        step("60-copy")
        type("ni")
        // the toolbar is the idle bar's: what is typed goes in first
        app.buttons["key-space"].tap()
        panel("clipboard")
        let asked = allowPaste(within: 8)
        step("61-clipboard-new")
        XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 10), "asked \(asked): \(app.debugDescription)")
        XCTAssertEqual(cell("clip-0").label, "我在北京 hello")
        step("62-clipboard")
        let first = fieldText()
        XCTAssertEqual(first.count, 1, "what was typed went in first: \(first)")
        cell("clip-0").tap()
        wait(first + "我在北京 hello")
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 3), "back at the keys")

        panel("clipboard")
        cell("clip-0").press(forDuration: 0.8)
        step("63-clip-menu")
        app.buttons["clip-act-Favorite"].tap()
        XCTAssertEqual(notice, "已收藏")
        cell("clip-0").press(forDuration: 0.8)
        app.buttons["clip-act-Split"].tap()
        XCTAssertTrue(cell("clip-piece-2").waitForExistence(timeout: 5))
        cell("clip-piece-0").press(forDuration: 0.05, thenDragTo: cell("clip-piece-2"))
        step("64-clip-split")
        app.buttons["clip-split-commit"].tap()
        wait(first + "我在北京 hello我在北京")

        panel("clipboard")
        app.buttons["clip-search"].tap()
        for c in "beij" { app.buttons["clip-key-\(c)"].tap() }
        XCTAssertTrue(cell("clip-hit-0").waitForExistence(timeout: 3))
        XCTAssertTrue(cell("clip-hit-0").label.hasSuffix("收藏"))
        step("65-clip-search")
        app.buttons["clip-search"].tap()
        cell("clip-0").press(forDuration: 0.8)
        app.buttons["clip-act-Delete"].tap()
        XCTAssertTrue(cell("clip-empty").waitForExistence(timeout: 3))
        app.buttons["undo"].tap()
        XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 3))
        cell("clip-0").swipeLeft(velocity: .fast)
        XCTAssertTrue(cell("clip-empty").waitForExistence(timeout: 3), "swiped away")
        // 撤销 outlives the panel
        app.buttons["clip-back"].tap()
        app.buttons["undo"].tap()
        panel("clipboard")
        XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 3), "taken back with the panel closed")
        cell("clip-0").swipeLeft(velocity: .fast)
        XCTAssertTrue(cell("clip-empty").waitForExistence(timeout: 3))
        app.buttons["clip-back"].tap()
        panel("clipboard")
        XCTAssertFalse(cell("clip-0").waitForExistence(timeout: 2), "the same copy is not read again")
        app.buttons["clip-favorites"].tap()
        XCTAssertEqual(cell("clip-0").label, "我在北京 hello")
        app.buttons["clip-recent"].tap()

        step("60-copy-again")
        app.buttons["clip-paste"].tap()
        allowPaste()
        wait(first + "我在北京 hello我在北京再来")

        // 锁: the pastes stay, a ⏎ between them that is a new line; none unlocked
        panel("clipboard")
        XCTAssertFalse(app.buttons["clip-enter"].exists, "no ⏎ while a paste goes back")
        app.buttons["clip-lock"].tap()
        XCTAssertTrue(app.buttons["clip-enter"].waitForExistence(timeout: 3))
        step("68-clip-enter")
        app.buttons["clip-enter"].tap()
        app.buttons["clip-favorites"].tap()
        cell("clip-0").tap()
        wait(first + "我在北京 hello我在北京再来\n我在北京 hello")
        app.buttons["clip-lock"].tap()
        XCTAssertFalse(app.buttons["clip-enter"].waitForExistence(timeout: 1), "gone once unlocked")
        // a field whose Return acts (搜索) has it too: it does what long-press 换行 does there
        app.buttons["clip-back"].tap()
        let search = app.textFields["searchField"]
        for _ in 0..<4 where !search.isHittable { app.swipeUp() }
        search.tap()
        panel("clipboard")
        app.buttons["clip-lock"].tap()
        XCTAssertTrue(app.buttons["clip-enter"].waitForExistence(timeout: 3), "locked, there in every field")
        app.buttons["clip-lock"].tap()
    }

    /// 收藏's folders made, renamed and moved in the app, which the keyboard shows at once; what it does to them is in the app.
    // @Uat("TB-436", "TB-438", "TB-441", "TB-455")
    func testClipFoldersInTheApp() {
        launch(["-testUndoSeconds", "10", "-testPanels", "YES", "-fillClips", "2"])
        panel("clipboard")
        XCTAssertTrue(app.buttons["clip-favorites"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["clip-favorites"].tap()
        XCTAssertTrue(app.buttons["clip-folder-new"].waitForExistence(timeout: 5), app.debugDescription)
        step("150-clip-nothing-kept-light")
        step("150-dark")
        // its colours are read as it opens
        app.buttons["clip-back"].tap()
        panel("clipboard")
        XCTAssertTrue(app.buttons["clip-folder-new"].waitForExistence(timeout: 5), app.debugDescription)
        step("150-clip-nothing-kept-dark")
        step("150-light")
        app.buttons["clip-folder-new"].tap()
        XCTAssertEqual(notice, "在幽默输入法 App 的「剪贴板」里新建分类")
        app.buttons["clip-back"].tap()
        open("settings-words")
        open("clipboardPage")
        let said = app.staticTexts["said"]
        func say(_ text: String) {
            XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "identifier == 'said' AND label == %@", text)).firstMatch.waitForExistence(timeout: 5),
                          "\(text): \(said.exists ? said.label : "nothing")")
        }
        func named(_ name: String) {
            let f = app.alerts.textFields.firstMatch
            XCTAssertTrue(f.waitForExistence(timeout: 5), app.debugDescription)
            f.tap()
            f.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 12) + name)
            app.buttons["确定"].firstMatch.tap()
        }
        // asked again, what was typed still there
        func refused(_ name: String, _ why: String) {
            named(name)
            XCTAssertTrue(app.alerts.staticTexts[why].waitForExistence(timeout: 5), app.debugDescription)
            XCTAssertEqual(app.alerts.textFields.firstMatch.value as? String, name)
        }
        func chip(_ name: String) -> XCUIElement { app.buttons["clipFolder-\(name)"] }
        func hold(_ e: XCUIElement, _ lines: String...) {
            e.press(forDuration: 1)
            for l in lines {
                XCTAssertTrue(app.buttons[l].firstMatch.waitForExistence(timeout: 5), app.debugDescription)
                app.buttons[l].firstMatch.tap()
            }
        }
        reveal(app.buttons["收藏"].firstMatch)
        app.buttons["收藏"].firstMatch.tap()
        reveal(app.buttons["clipFolderNew"])
        XCTAssertTrue(chip("全部").isSelected, "there with nothing kept")
        XCTAssertTrue(app.staticTexts["clipsEmpty"].exists)
        step("151-clip-nothing-kept-app")
        app.buttons["clipFolderNew"].tap()
        named("work")
        XCTAssertTrue(chip("work").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.staticTexts["这个分类里还没有收藏"].exists)
        app.buttons["clipFolderNew"].tap()
        refused("work", "已经有这个分类了")
        refused("ALL", "「ALL」是固定的分类，换个名字")
        app.alerts.buttons["取消"].tap()
        XCTAssertTrue(app.alerts.firstMatch.waitForNonExistence(timeout: 5))
        XCTAssertFalse(chip("ALL").exists)
        // kept from 最近 straight into a new one
        app.buttons["最近"].firstMatch.tap()
        let first = app.buttons["clipRow-0"]
        reveal(first)
        hold(first, "收藏到…", "新建分类")
        // the clip is still the one to keep
        refused("work", "已经有这个分类了")
        named("home")
        say("已收藏到「home」")
        hold(app.buttons["clipRow-1"], "收藏到…", "work")
        say("已收藏到「work」")
        app.buttons["收藏"].firstMatch.tap()
        XCTAssertTrue(chip("home").waitForExistence(timeout: 5))
        step("152-clip-folders-light")
        step("153-clip-folders-dark")
        step("154-clip-folders-light")
        chip("home").tap()
        XCTAssertTrue(app.buttons["clipRow-0"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["clipRow-1"].exists)
        app.buttons["clipRow-0"].press(forDuration: 1)
        app.buttons["移到分类"].firstMatch.tap()
        XCTAssertTrue(app.buttons["未分类"].firstMatch.waitForExistence(timeout: 5), app.debugDescription)
        step("155-clip-folders-targets")
        app.buttons["work"].firstMatch.tap()
        say("已移到「work」")
        XCTAssertTrue(app.staticTexts["这个分类里还没有收藏"].waitForExistence(timeout: 5))
        chip("work").tap()
        XCTAssertTrue(app.buttons["clipRow-1"].waitForExistence(timeout: 5))
        hold(chip("work"), "改名")
        named("job")
        XCTAssertTrue(chip("job").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(chip("job").isSelected, "still the one chosen")
        XCTAssertTrue(app.buttons["clipRow-1"].exists, "with its clips")
        chip("job").press(forDuration: 1)
        XCTAssertTrue(app.buttons["右移"].firstMatch.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(app.buttons["左移"].exists)
        step("156-clip-folders-menu")
        app.buttons["右移"].firstMatch.tap()
        expectation(for: NSPredicate { _, _ in chip("home").frame.minX < chip("job").frame.minX }, evaluatedWith: nil)
        waitForExpectations(timeout: 5)
        hold(chip("job"), "删除分类")
        say("已删除分类「job」，内容还在收藏里")
        XCTAssertFalse(chip("job").exists)
        app.buttons["undo"].tap()
        XCTAssertTrue(chip("job").waitForExistence(timeout: 5))
        // more than fit: the one just made comes into sight
        for name in ["a long name", "another long", "the last one"] {
            app.buttons["clipFolderNew"].tap()
            named(name)
            XCTAssertTrue(chip(name).waitForExistence(timeout: 5), app.debugDescription)
        }
        expectation(for: NSPredicate { _, _ in chip("the last one").frame.maxX <= self.app.buttons["clipFolderNew"].frame.minX + 1 }, evaluatedWith: nil)
        waitForExpectations(timeout: 5)
        step("158-clip-folders-made")

        for _ in 0..<2 { app.navigationBars.buttons.firstMatch.tap() }
        for _ in 0..<4 where !(field.exists && field.isHittable) { app.swipeDown() }
        show(app.buttons["key-n"])
        panel("clipboard")
        app.buttons["clip-favorites"].tap()
        XCTAssertTrue(cell("clip-folder-job").waitForExistence(timeout: 5), app.debugDescription)
        cell("clip-folder-job").tap()
        XCTAssertTrue(cell("clip-1").waitForExistence(timeout: 5))
        step("157-clip-folders-keyboard")
        cell("clip-folder-job").press(forDuration: 0.8)
        app.buttons["clip-folder-act-Left"].tap()
        cell("clip-folder-home").press(forDuration: 0.8)
        app.buttons["clip-folder-act-Delete"].tap()
        XCTAssertEqual(notice, "已删除分类「home」，内容还在收藏里")
        XCTAssertFalse(cell("clip-folder-home").exists)
        app.buttons["clip-back"].tap()
        open("settings-words")
        open("clipboardPage")
        reveal(app.buttons["收藏"].firstMatch)
        app.buttons["收藏"].firstMatch.tap()
        XCTAssertTrue(chip("job").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(chip("home").exists)
    }

    /// A search's hit held: its card's menu, and the search stays open with its letters, up to date after each action.
    // @Uat("TB-379")
    func testClipboardSearchMenu() {
        launch(["-testUndoSeconds", "10", "-testPanels", "YES", "-fillClips", "2"])
        panel("clipboard")
        XCTAssertTrue(app.buttons["clip-search"].waitForExistence(timeout: 5))
        app.buttons["clip-search"].tap()
        for c in "clip" { app.buttons["clip-key-\(c)"].tap() }
        XCTAssertTrue(cell("clip-hit-1").waitForExistence(timeout: 5))
        func starred(_ i: Int, _ wanted: Bool = true) {
            let format = wanted ? "label ENDSWITH '，收藏'" : "NOT label ENDSWITH '，收藏'"
            let there = expectation(for: NSPredicate(format: format), evaluatedWith: cell("clip-hit-\(i)"))
            XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed, app.debugDescription)
        }
        cell("clip-hit-1").press(forDuration: 0.8)
        XCTAssertTrue(app.buttons["clip-act-Favorite"].waitForExistence(timeout: 3), app.debugDescription)
        XCTAssertFalse(app.buttons["clip-act-Unfavorite"].exists)
        step("66-clip-search-menu")
        app.buttons["clip-act-Favorite"].tap()
        XCTAssertEqual(notice, "已收藏")
        starred(1)
        cell("clip-hit-1").press(forDuration: 0.8)
        XCTAssertTrue(app.buttons["clip-act-Unfavorite"].waitForExistence(timeout: 3))
        XCTAssertFalse(app.buttons["clip-act-Favorite"].exists, "a favourite is not favourited again")
        app.buttons["clip-act-Unfavorite"].tap()
        starred(1, false)
        app.buttons["undo"].tap()
        starred(1)
        cell("clip-hit-0").press(forDuration: 0.8)
        app.buttons["clip-act-Delete"].tap()
        starred(0)
        XCTAssertFalse(cell("clip-hit-1").exists)
        app.buttons["undo"].tap()
        XCTAssertTrue(cell("clip-hit-1").waitForExistence(timeout: 5), "taken back")
        XCTAssertEqual(app.staticTexts["clip-search-typed"].label, "clip")
        cell("clip-hit-0").press(forDuration: 0.8)
        app.buttons["clip-act-Split"].tap()
        XCTAssertTrue(cell("clip-piece-0").waitForExistence(timeout: 5))
        app.buttons["clip-split-back"].tap()
        XCTAssertTrue(cell("clip-hit-1").waitForExistence(timeout: 5), "back in the search")
    }

    /// 切词's 复制: joined as 上屏 joins them, nothing typed, the picks cleared and the pieces still up; in 最近 at the
    /// panel's next opening, as any copy, and compared there: the runner reading the pasteboard would be asked 允许粘贴.
    // @Uat("TB-403")
    func testPiecesCopied() {
        launch(["-testUndoSeconds", "10", "-testPanels", "YES", "-fillClips", "1"])
        panel("clipboard")
        XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 5), app.debugDescription)
        cell("clip-0").press(forDuration: 0.8)
        app.buttons["clip-act-Split"].tap()
        XCTAssertTrue(cell("clip-piece-1").waitForExistence(timeout: 5), app.debugDescription)
        let buttons = ["clip-split-reset", "clip-split-copy", "clip-split-commit"]
        let places = buttons.map { app.buttons[$0].frame }
        XCTAssertFalse(app.buttons["clip-split-copy"].isEnabled)
        XCTAssertFalse(app.buttons["clip-split-commit"].isEnabled)
        step("66-clip-split-copy")
        let first = cell("clip-piece-0").label
        cell("clip-piece-0").tap()
        XCTAssertTrue(app.buttons["clip-split-copy"].isEnabled)
        XCTAssertEqual(buttons.map { app.buttons[$0].frame }, places)
        let count = UIPasteboard.general.changeCount
        app.buttons["clip-split-copy"].tap()
        XCTAssertNotEqual(UIPasteboard.general.changeCount, count)
        XCTAssertEqual(notice, "已复制")
        XCTAssertFalse(app.buttons["clip-split-copy"].isEnabled, "still picked")
        XCTAssertTrue(cell("clip-piece-0").exists, "the pieces gone")
        app.buttons["clip-split-back"].tap()
        app.buttons["clip-back"].tap()
        panel("clipboard")
        XCTAssertTrue(cell("clip-1").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(cell("clip-0").label, first)
    }

    /// A thousand clips at HIGH: the keyboard's log says how long each opening took, the last step its memory.
    func testClipboardFull() {
        launch(level: "HIGH", ["-testPanels", "YES", "-fillClips", "1000"])
        type("woxiangchifanle")
        app.buttons["key-space"].tap()
        for _ in 0..<5 {
            panel("clipboard")
            XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 5))
            app.buttons["clip-back"].tap()
        }
        panel("clipboard")
        XCTAssertTrue(cell("clip-0").label.hasPrefix("第 999 条"))
        for _ in 0..<4 { app.collectionViews["clip-cards"].swipeUp(velocity: .fast) }
        app.buttons["clip-search"].tap()
        for c in "jtb" { app.buttons["clip-key-\(c)"].tap() }
        XCTAssertTrue(cell("clip-hit-0").waitForExistence(timeout: 5))
        step("level-clips-HIGH-search")
        app.buttons["clip-search"].tap()
        app.buttons["clip-back"].tap()
        type("nihao")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        step("level-clips-HIGH-restart-keyboard")
    }

    /// All the 2 MB there is room for, searched at HIGH within the memory gate, from a new keyboard process as the other
    /// levels. The app ends with the search open, which tells the keyboard nothing: the second fill's reading has nothing
    /// of the first's.
    func testClipboardRoom() {
        step("level-clips-room-start-restart-keyboard")
        for (fill, typed) in [("zh", "jtb"), ("en", "clip")] {
            launch(level: "HIGH", ["-testPanels", "YES", "-fillClips", fill])
            type("woxiangchifanle")
            app.buttons["key-space"].tap()
            panel("clipboard")
            XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 5))
            app.buttons["clip-search"].tap()
            for c in typed { app.buttons["clip-key-\(c)"].tap() }
            XCTAssertTrue(cell("clip-hit-0").waitForExistence(timeout: 20))
            step("level-clips-HIGH-\(fill)-search")
            app.terminate()
        }
    }

    /// A copy of 297,000 characters (891 KB, under ClipTake.pasteBytes) is not kept, being over 100,000, but typed whole;
    /// the keyboard's process lives, its memory under the gate at the step after.
    // @Uat("TB-54")
    func testClipboardLong() {
        launch(level: "HIGH", ["-testPanels", "YES", "-fillClips", "0"])
        type("ni")
        app.buttons["key-space"].tap()
        let typed = fieldText()
        let first = opened("preedit")
        step("62-copy-long")
        panel("clipboard")
        allowPhonePaste()
        XCTAssertTrue(app.staticTexts["刚复制的内容太长，没记下"].waitForExistence(timeout: 20), app.debugDescription)
        app.buttons["clip-paste"].tap()
        allowPhonePaste()
        let whole = XCTNSPredicateExpectation(predicate: NSPredicate { [self] _, _ in fieldText().utf16.count == typed.utf16.count + 297_000 },
                                              object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [whole], timeout: 120), .completed, "\(fieldText().utf16.count) characters")
        XCTAssertTrue(fieldText().hasSuffix("长文的尾"), String(fieldText().suffix(8)))
        step("level-long-paste-HIGH")
        XCTAssertEqual(opened("preedit").first, first.first, "the keyboard's process ended")
    }

    /// A copy of 20 MB, over ClipTake.pasteBytes, is told from its size, and the keyboard's process lives; its log says the
    /// memory.
    func testClipboardHuge() {
        launch(level: "LOW", ["-testUndoSeconds", "10", "-testPanels", "YES", "-fillClips", "0"])
        type("ni")
        app.buttons["key-space"].tap()
        let first = opened("preedit")
        step("60-copy-huge")
        panel("clipboard")
        allowPhonePaste()
        XCTAssertTrue(app.staticTexts["刚复制的内容太长，没记下"].waitForExistence(timeout: 20), app.debugDescription)
        app.buttons["clip-paste"].tap()
        XCTAssertTrue(app.staticTexts["内容太长，键盘不读，请用系统的粘贴"].waitForExistence(timeout: 20))
        step("61-huge-read")
        app.buttons["clip-back"].tap()
        // it has the preedit's row while it stays
        if app.staticTexts["notice"].exists { app.staticTexts["notice"].tap() }
        XCTAssertEqual(opened("preedit").first, first.first, "the keyboard's process ended")
    }

    /// A phrase made in the app picked by its keyword, also by English's keys; the tables' own; ＋添加 says what it saved or why not.
    // @Uat("QU-31")
    func testQuickInput() {
        launch(["-testUndoSeconds", "10", "-testPanels", "YES", "-fillClips", "0"])
        // in 词库与短语, as Android's
        open("settings-words")
        open("quickPhrases")
        app.buttons["quickAdd"].tap()
        let key = app.textFields["quickKey"]
        XCTAssertTrue(key.waitForExistence(timeout: 5))
        key.tap()
        key.typeText("dz2")
        let content = app.descendants(matching: .any)["quickContent"].firstMatch
        content.tap()
        content.typeText("home")
        app.buttons["editorOK"].tap()
        XCTAssertTrue(cell("quick-0").waitForExistence(timeout: 5))
        step("66-quick-page")
        for _ in 0..<2 { app.navigationBars.buttons.firstMatch.tap() }
        for _ in 0..<4 where !(field.exists && field.isHittable) { app.swipeDown() }
        show(app.buttons["key-n"])
        panel("quick_input")
        XCTAssertTrue(candidate("home").waitForExistence(timeout: 5), app.debugDescription)
        type("dz")
        step("67-quick-input")
        candidate("home").tap()
        wait("home")
        panel("quick_input")
        UIPasteboard.general.string = "上门取件"
        candidate("＋添加").tap()
        allowPaste()
        XCTAssertEqual(notice, "已存为快速输入：上门取件")
        app.buttons["undo"].tap()
        app.buttons["key-lang"].tap()
        panel("quick_input")
        XCTAssertTrue(candidate("home").waitForExistence(timeout: 5))
        // the engine is not opened again under it
        step("67-memory-warning")
        type("dz")
        XCTAssertEqual(fieldText(), "home", "the keyword is not the field's")
        XCTAssertTrue(candidate("home").waitForExistence(timeout: 5))
        candidate("home").tap()
        wait("homehome")

        // 列表: the phrases in place of the keys, a tap commits one
        open("settings-words")
        open("quickPhrases")
        let list = app.switches["quickList"]
        for _ in 0..<4 where !list.isHittable { app.swipeUp() }
        list.switches.firstMatch.tap()
        XCTAssertEqual(list.value as? String, "1", "the list is on")
        for _ in 0..<2 { app.navigationBars.buttons.firstMatch.tap() }
        for _ in 0..<4 where !(field.exists && field.isHittable) { app.swipeDown() }
        show(app.buttons["key-n"])
        panel("quick_input")
        XCTAssertTrue(cell("quick-list-0").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(app.buttons["key-n"].isHittable, "the keys gave way")
        step("69-quick-list")
        cell("quick-list-0").tap()
        wait("homehomehome")
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 3), "back at the keys")
    }

    /// The app's clipboard page: a clip added, saved as a quick phrase; the limit; all cleared, the favourites too.
    // @Uat("ST-196")
    func testPanelPages() {
        launch(["-testPanels", "YES", "-fillClips", "3"])
        open("settings-words")
        open("clipboardPage")
        XCTAssertTrue(cell("setting-clipboard_enable").waitForExistence(timeout: 5))
        step("68-clipboard-page")
        app.buttons["clipAdd"].tap()
        let text = app.descendants(matching: .any)["clipText"].firstMatch
        XCTAssertTrue(text.waitForExistence(timeout: 5))
        text.tap()
        text.typeText("mine")
        app.buttons["editorOK"].tap()
        for _ in 0..<3 where !(cell("clipRow-0").exists && cell("clipRow-0").isHittable) { app.swipeUp() }
        XCTAssertEqual(cell("clipRow-0").label, "mine")
        cell("clipRow-0").press(forDuration: 1)
        app.buttons["clipAct-SaveQuickPhrase"].tap()
        XCTAssertTrue(app.textFields["quickKey"].waitForExistence(timeout: 5))
        app.buttons["editorOK"].tap()
        XCTAssertEqual(app.staticTexts["editorProblem"].label, "关键词不能为空")
        app.textFields["quickKey"].tap()
        app.textFields["quickKey"].typeText("mi")
        app.buttons["editorOK"].tap()
        XCTAssertTrue(app.staticTexts["已存为快速输入"].waitForExistence(timeout: 5))
        for _ in 0..<4 where !(cell("clipLimit").exists && cell("clipLimit").isHittable) { app.swipeDown() }
        // selected whole, as the cursor lands at either end of it
        cell("clipLimit").doubleTap()
        cell("clipLimit").typeText("2")
        app.buttons["clipLimitSet"].tap()
        XCTAssertTrue(app.staticTexts["将删除 2 条，收藏的不受影响"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["删除"].firstMatch.tap()
        reach(cell("clipRow-1"))
        XCTAssertTrue(cell("clipRow-1").exists)
        XCTAssertFalse(cell("clipRow-2").exists, "past the limit")
        cell("clipRow-0").press(forDuration: 1)
        app.buttons["clipAct-Favorite"].tap()
        open("clipClearAll")
        app.buttons["clipClearNow"].firstMatch.tap()
        for _ in 0..<4 where !(app.buttons["收藏"].exists && app.buttons["收藏"].isHittable) { app.swipeDown() }
        XCTAssertTrue(cell("clipsEmpty").waitForExistence(timeout: 5))
        app.buttons["收藏"].tap()
        XCTAssertTrue(cell("clipsEmpty").waitForExistence(timeout: 5))
        XCTAssertFalse(cell("clipRow-0").exists)
    }

    /// The page scrolled until [e] is on it, by its edge above the keyboard: a swipe's middle is on the keys.
    func reach(_ e: XCUIElement) {
        let from = app.coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.5))
        let to = app.coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.2))
        for _ in 0..<8 where !(e.waitForExistence(timeout: 1) && e.isHittable) { from.press(forDuration: 0.05, thenDragTo: to) }
    }

    /// 分享 in a clip's menu: the system's sheet, in the keyboard's place; a tap beside it goes back to the clips, another
    /// field to the keys.
    // @Uat("TB-486")
    func testClipboardShare() {
        launch(["-testPanels", "YES", "-fillClips", "2", "-searchField", "YES"])
        type("nihao")
        app.buttons["key-space"].tap()
        panel("clipboard")
        let copy = app.cells["拷贝"].firstMatch
        func share() {
            cell("clip-1").press(forDuration: 0.8)
            XCTAssertTrue(app.buttons["clip-act-Share"].waitForExistence(timeout: 3), app.debugDescription)
            app.buttons["clip-act-Share"].tap()
            XCTAssertTrue(copy.waitForExistence(timeout: 10), app.debugDescription)
        }
        share()
        step("share-sheet")
        let list = app.descendants(matching: .any)["ActivityListView"].firstMatch.frame
        app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: list.midX, dy: list.minY - 8)).tap()
        XCTAssertTrue(app.buttons["clip-back"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(copy.exists)
        share()
        copy.tap()
        XCTAssertTrue(app.buttons["clip-back"].waitForExistence(timeout: 5), "shared")
        share()
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.5)).tap()
        XCTAssertTrue(copy.waitForNonExistence(timeout: 5), "the cursor moved")
        share()
        app.textFields["searchField"].tap()
        XCTAssertTrue(app.buttons["key-space"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(copy.exists)
    }

    /// 拷贝 in the sheet of a clip shown as dots: copied as marked as it was, no second clip that can be read.
    // @Uat("TB-486")
    func testClipboardShareMarked() {
        launch(["-testPanels", "YES", "-fillClips", "0"])
        app.buttons["copySecret"].tap()
        panel("clipboard")
        allowPaste()
        XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(cell("clip-0").label, "敏感内容，已隐藏")
        cell("clip-0").press(forDuration: 0.8)
        app.buttons["clip-act-Share"].tap()
        let copy = app.cells["拷贝"].firstMatch
        XCTAssertTrue(copy.waitForExistence(timeout: 10), app.debugDescription)
        copy.tap()
        XCTAssertTrue(app.buttons["clip-back"].waitForExistence(timeout: 5))
        app.buttons["clip-back"].tap()
        panel("clipboard")
        allowPaste()
        XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(cell("clip-0").label, "敏感内容，已隐藏")
        XCTAssertFalse(cell("clip-1").exists, "copied without its mark")

        // the app's page shares it alike
        launch()
        open("settings-words")
        open("clipboardPage")
        let row = cell("clipRow-0")
        for _ in 0..<3 where !(row.exists && row.isHittable) { app.swipeUp() }
        XCTAssertEqual(row.label, "敏感内容，已隐藏")
        row.press(forDuration: 1)
        XCTAssertTrue(app.buttons["clipAct-Share"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["clipAct-Share"].tap()
        XCTAssertTrue(copy.waitForExistence(timeout: 10), app.debugDescription)
        copy.tap()
        XCTAssertTrue(copy.waitForNonExistence(timeout: 5))
        launch(["-testPanels", "YES"])
        panel("clipboard")
        allowPaste()
        XCTAssertEqual(cell("clip-0").label, "敏感内容，已隐藏")
        XCTAssertFalse(cell("clip-1").exists, "copied without its mark in the app")
    }

    /// A native app's password: hidden it is the system's keyboard's, shown by its eye ours, with 数字行 where the app says
    /// what the field is for.
    // @Uat("PR-05")
    func testAPasswordShownByItsEye() {
        launch(["-testPanels", "YES", "-eyeField", "password", "-fillClips", "0"])
        app.buttons["askPassword"].tap()
        let password = app.descendants(matching: .any)["eyeField"].firstMatch
        app.buttons["eye"].tap()
        password.tap()
        XCTAssertTrue(app.buttons["bar-number_row"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["eye"].tap()
        XCTAssertTrue(app.buttons["key-space"].waitForNonExistence(timeout: 5), "ours in a hidden one")
        app.buttons["eye"].tap()
        XCTAssertTrue(app.buttons["bar-number_row"].waitForExistence(timeout: 5), app.debugDescription)
        step("number-row-button")
        app.buttons["bar-number_row"].tap()
        for c in "120" { app.buttons["key-\(c)"].tap() }
        XCTAssertEqual(password.value as? String, "120")
        step("number-row")
        let five = app.buttons["key-5"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        stepWhile("number-row-held") { five.press(forDuration: 3) }
        XCTAssertEqual(password.value as? String, "1205")
        five.press(forDuration: 0.05, thenDragTo: five.withOffset(CGVector(dx: 120, dy: 0)))
        XCTAssertTrue(app.buttons["bar-number_row"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(password.value as? String, "1205", "the swiped key types nothing")
    }

    /// A password's field, also one shown as typed, is the system's keyboard's (the copies the keyboard does not read:
    /// PanelsHarnessTests.testClipboardPrivate).
    func testClipboardPrivate() {
        launch(["-testPanels", "YES", "-fillClips", "0"])
        app.buttons["askPassword"].tap()
        app.textFields["passwordField"].tap()
        XCTAssertTrue(app.buttons["key-space"].waitForNonExistence(timeout: 5), "ours in a password's field")
        step("69-password")
    }

    /// PAN-111: a finger held on a symbol opens its variants, and lifted where it is types the one under it; the harness has
    /// no gesture recognizers.
    // @Uat("PAN-111")
    func testASymbolHeld() {
        launch()
        app.buttons["key-symbols"].tap()
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'category-' AND label == '英文'")).firstMatch.tap()
        let comma = app.buttons["symbol-,"]
        XCTAssertTrue(comma.waitForExistence(timeout: 5), app.debugDescription)
        comma.press(forDuration: 0.9)
        XCTAssertTrue(app.buttons["key-q"].waitForExistence(timeout: 5), "a variant typed, back at the letters")
        XCTAssertNotEqual(fieldText(), ",", "the symbol itself, not its variant")
        XCTAssertEqual(fieldText().count, 1, fieldText())
    }

    // MARK: lists of buttons, which a finger that comes down on a button scrolls

    private static let low = "keyboard_height_follow_theme=false,keyboard_height_percent_landscape=30"

    /// A finger down on [first] and away by [by]: its list, which [open] tells of, goes along, and nothing is tapped.
    private func scrolls(_ first: XCUIElement, by: CGVector, open: XCUIElement, _ shot: String) {
        XCTAssertTrue(first.waitForExistence(timeout: 5), app.debugDescription)
        step(shot)
        let at = first.frame, from = app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: at.midX, dy: at.midY))
        from.press(forDuration: 0.02, thenDragTo: from.withOffset(by))
        XCTAssertTrue(open.exists, "\(shot): a button was tapped")
        // one scrolled out of sight is not there
        XCTAssertTrue(!first.exists || abs(first.frame.minX - at.minX) + abs(first.frame.minY - at.minY) > 15, "\(shot): not scrolled")
    }

    /// One of the buttons named [prefix]… in sight once the list has come to rest: a tap on a gliding one only stops it.
    private func inSight(_ prefix: String, but: [String] = [], in list: XCUIElement? = nil) -> XCUIElement {
        Thread.sleep(forTimeInterval: 2)
        let all = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH %@", prefix)).allElementsBoundByIndex
        guard let b = all.last(where: { !but.contains($0.identifier) && !$0.isSelected && $0.isHittable && list?.frame.contains($0.frame) != false }) else {
            XCTFail("no \(prefix) in sight: \(app.debugDescription)")
            return app
        }
        return app.buttons[b.identifier]
    }

    /// A tap of a finger that is not quite still.
    private func wobble(_ b: XCUIElement) {
        let c = b.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        c.press(forDuration: 0.05, thenDragTo: c.withOffset(CGVector(dx: 4, dy: 4)))
    }

    // @Uat("TB-488")
    func testTheKeyboardPickerIsScrolledByAFingerOnAButton() {
        XCUIDevice.shared.orientation = .landscapeLeft
        defer { XCUIDevice.shared.orientation = .portrait }
        launch(options: Self.low)
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-more"].tap()
        app.buttons["more-keyboard"].tap()
        let lines = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'keyboard-' AND identifier != 'keyboard-cancel'"))
        let cancel = app.buttons["keyboard-cancel"]
        XCTAssertTrue(cancel.waitForExistence(timeout: 5), app.debugDescription)
        let first = app.buttons[lines.element(boundBy: 0).identifier]
        scrolls(first, by: CGVector(dx: 0, dy: -45), open: cancel, "152-keyboards")
        wobble(inSight("keyboard-", but: ["keyboard-cancel"]))
        waitFor(cancel, "exists == false", "a tap that wobbles picks")
    }

    // @Uat("TB-488")
    func testTheMethodPickerIsScrolledByAFingerOnAButton() {
        XCUIDevice.shared.orientation = .portrait
        launch(methods: "engine-pinyin,keyboard-us,engine-shuangpin,engine-wubi,engine-wubipinyin,engine-cangjie,engine-ziranma,engine-erbi,engine-stroke")
        app.buttons["key-lang"].press(forDuration: 1)
        scrolls(app.buttons["pick-engine-shuangpin"], by: CGVector(dx: 0, dy: -60), open: app.buttons["pick-cancel"], "153-methods")
        let one = inSight("pick-", but: ["pick-cancel", "pick-system"]), name = one.label
        wobble(one)
        waitFor(app.buttons["pick-cancel"], "exists == false", "a tap that wobbles picks")
        XCTAssertEqual(method, name)
    }

    /// Nothing to scroll: a finger that slips on a button taps it, as it always did.
    // @Uat("TB-488")
    func testAListThatFitsLeavesASlippingFingerToTheButton() {
        XCUIDevice.shared.orientation = .portrait
        launch()
        app.buttons["key-lang"].press(forDuration: 1)
        let us = app.buttons["pick-keyboard-us"]
        XCTAssertTrue(us.waitForExistence(timeout: 5), app.debugDescription)
        let c = us.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        c.press(forDuration: 0.05, thenDragTo: c.withOffset(CGVector(dx: 0, dy: -20)))
        waitFor(app.buttons["pick-cancel"], "exists == false", "the slip picks")
        XCTAssertEqual(method, "英文")
    }

    // @Uat("TB-488")
    func testTheCandidateMenuIsScrolledByAFingerOnALine() {
        XCUIDevice.shared.orientation = .landscapeLeft
        defer { XCUIDevice.shared.orientation = .portrait }
        launch(options: Self.low)
        type("shi")
        XCTAssertTrue(app.buttons["cand-2"].waitForExistence(timeout: 5))
        app.buttons["cand-2"].press(forDuration: 0.8)
        let outside = app.buttons["menu-outside"]
        XCTAssertTrue(outside.waitForExistence(timeout: 5), app.debugDescription)
        // a tap on it closes the menu
        let first = app.buttons["menu-固定首位"]
        scrolls(first, by: CGVector(dx: 0, dy: -45), open: outside, "154-candidate-menu")
        outside.tap()
        app.buttons["cand-2"].press(forDuration: 0.8)
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        wobble(first)
        waitFor(outside, "exists == false", "a tap that wobbles is one")
    }

    // @Uat("TB-488")
    func testTheFoundEmojiAreScrolledByAFingerOnOne() {
        XCUIDevice.shared.orientation = .portrait
        launch()
        panel("emoji")
        XCTAssertTrue(app.buttons["key-search"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-search"].tap()
        XCTAssertTrue(app.buttons["key-x"].waitForExistence(timeout: 5), app.debugDescription)
        type("xiao")
        let first = app.buttons["emoji-found-2"]
        XCTAssertTrue(app.buttons["emoji-found-3"].waitForExistence(timeout: 5), app.debugDescription)
        let empty = fieldText()
        scrolls(first, by: CGVector(dx: -60, dy: 0), open: app.staticTexts["emoji-query"], "155-emoji-found")
        XCTAssertEqual(fieldText(), empty, "an emoji was typed")
        let shown = inSight("emoji-found-"), emoji = shown.label
        wobble(shown)
        wait(emoji)
    }

    // @Uat("TB-488")
    func testTheAddressEndingsAreScrolledByAFingerOnOne() {
        XCUIDevice.shared.orientation = .portrait
        // a copy another test left would be offered in their place
        UIPasteboard.general.items = []
        launch(["-fieldKeyboard", "email"], key: "key-n")
        // shown where the toolbar is folded, which an earlier test may have left open
        if app.buttons["bar-more"].waitForExistence(timeout: 2) { app.buttons["bar-menu"].tap() }
        let first = app.buttons["address-1"]
        let empty = fieldText()
        scrolls(first, by: CGVector(dx: -60, dy: 0), open: app.buttons["address-0"], "156-addresses")
        XCTAssertEqual(fieldText(), empty, "an ending was typed")
        let shown = inSight("address-", in: app.scrollViews["address-row"]), text = shown.label
        wobble(shown)
        wait(text)
    }
}
