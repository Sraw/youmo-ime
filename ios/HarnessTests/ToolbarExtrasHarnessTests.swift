import XCTest

/// The toolbar's ← →, 文本编辑, 不用我的输入习惯, 清掉最近 and 单词提示 (ToolbarExtrasUITests'), in the harness.
final class ToolbarExtrasHarnessTests: HarnessCase {
    private var said: String { app.staticTexts["notice"].waitForExistence(timeout: 5) ? app.staticTexts["notice"].label : "" }

    private func idleBar() {
        if app.buttons["drop-predictions"].waitForExistence(timeout: 3) { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
    }

    private func until(_ e: HElement, label: String) {
        let there = Expect(predicate: NSPredicate(format: "label == %@", label), object: e)
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "\(e.exists ? e.label : "not there"), not \(label)")
    }

    func wait(_ text: String, _ note: String = "") {
        let there = Expect(predicate: NSPredicate(format: "value == %@", text), object: field)
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "\(note): \(fieldText()), not \(text)")
    }

    /// What 工具栏按钮's page writes for [keys] turned on (the page itself: testToolbarPage), the keyboard shown again.
    private func shown(_ keys: [String], off: [String] = []) {
        h.hide()
        for (key, place) in off.map({ ($0, "panel") }) + keys.map({ ($0, "toolbar") }) { put(key, place) }
        h.show()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
    }

    private func put(_ key: String, _ place: String) {
        let moved = barMoved(stored: h.settings.string(forKey: ToolbarWorks.key) ?? "", works: ToolbarWorks.names.map { $0.key }, key: key,
                             place: place, at: nil, row: 390, preferred: 44, menu: true, reserved: 0)
        XCTAssertNotNil(moved, "\(key) \(place)")
        if let moved { h.settings.set(moved.stored, forKey: ToolbarWorks.key) }
    }

    /// The toolbar's ← and →, put there in 工具栏按钮 and pinned at the right: a tap moves the cursor a character, held it
    /// goes on (TB-355); on the toolbar a long press is its menu (testToolbarPin).
    // @From("testCursorArrows")
    // @Uat("TB-355")
    func testCursorArrows() throws {
        try launch()
        shown(["cursor_left", "cursor_right"])
        h.hide()
        for key in ["cursor_right", "cursor_left"] { put(key, "right") }
        h.show()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好")
        idleBar()
        XCTAssertEqual(app.buttons["bar-cursor_left"].label, "向左移动光标", app.debugDescription)
        step("49-cursor-arrows")
        app.buttons["bar-cursor_left"].tap()
        app.buttons["key-backspace"].tap()
        wait("好", "← then ⌫ deletes 你")
        app.buttons["bar-cursor_right"].press(forDuration: 1.5)
        app.buttons["key-backspace"].tap()
        wait(field.placeholderValue ?? "", "→ held to the end, then ⌫ deletes 好")
    }

    /// A notice is said in the code row over the toolbar, whose buttons stay where they are and are tapped, ⋯ too, as the
    /// user has the toolbar set and with a theme's own bar and pet.
    // @Uat("TB-485")
    func testTheToolbarIsUsedWhileANoticeIsSaid() throws {
        let fills = "toolbar_fills_code_row", none = Toolbar.names.keys.sorted().map { "+" + $0 }.joined(separator: ",")
        let rows: [(String, theme: String?, [String: Any])] = [
            ("as installed", nil, [:]), ("占满", nil, [fills: true]), ("no menu key", nil, ["toolbar_expand_button": false]),
            ("evenly", nil, ["toolbar_expand_button": false, "toolbar_even_spacing": true]),
            ("nothing on it", nil, [ToolbarWorks.key: none]), ("large icons", nil, [:]),
            ("a picture theme", "picture", [:]), ("a bar of its own", "fx-bar", [:]), ("a bar of its own, 占满", "fx-bar", [fills: true]),
        ]
        try eachRow(rows, { $0.0 }) { name, theme, set in
            try harness()
            try launch(theme.map { ["-testTheme", $0] } ?? [])
            h.settings.asTheApp { set.forEach { h.settings.set($1, forKey: $0) } }
            h.relaunch()
            let root = try XCTUnwrap(h.controller.view)
            func bar(in v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(bar).first }
            if name == "large icons" { try XCTUnwrap(bar(in: root)).iconSizes = BarIconSizes(all: 140, own: [:], icon: nil, onIcon: nil) }
            idleBar()
            // no menu key to open it by; evenly spaced, what is there of it shut
            if name == "no menu key" { h.controller.gesture(.command("toolbar")) }
            let buttons = { [self] in h.elements().compactMap { e in e.id.hasPrefix("bar-") ? (e.object as? UIButton).map { (e.id, $0) } : nil } }
            let places = { buttons().map { "\($0.0) \(Int($0.1.frame.minX.rounded())) \(Int($0.1.frame.width.rounded()))" }.sorted() }
            let before = places(), high = root.bounds.height
            XCTAssertEqual(app.buttons["bar-more"].exists, name != "evenly", app.debugDescription)
            XCTAssertFalse(before.isEmpty)
            h.controller.notices.say(FullAccess.learning(settings: true), lasts: Notices.once)
            h.settle()
            XCTAssertEqual(places(), before)
            XCTAssertEqual(root.bounds.height, high)
            let notice = app.staticTexts["notice"].frame
            for (id, b) in buttons() {
                XCTAssertTrue(h.reaches(b), id)
                XCTAssertGreaterThanOrEqual(h.frame(of: try XCTUnwrap(b.imageView)).minY, notice.maxY - 1, "\(id) under the notice")
            }
            if name != "evenly" {
                app.buttons["bar-more"].tap()
                XCTAssertTrue(app.buttons["more-close"].exists, app.debugDescription)
                XCTAssertTrue(app.staticTexts["notice"].exists)
                app.buttons["more-close"].tap()
            }
            h.advance(9)
            XCTAssertFalse(app.staticTexts["notice"].exists)
            XCTAssertEqual(places(), before)
        }
    }

    /// 撤销 beside what is said takes its own tap over the toolbar, and the words take theirs, which puts them away.
    // @Uat("TB-485")
    func testANoticesOwnTapsOverTheToolbar() throws {
        for fills in [false, true] {
            try launch(options: "toolbar_fills_code_row=\(fills)")
            idleBar()
            let pinned = { [self] in (h.settings.string(forKey: ToolbarWorks.key) ?? "").contains(",|,clipboard,") }
            app.buttons["bar-clipboard"].press(forDuration: 1)
            app.buttons["toolbar-left"].tap()
            XCTAssertEqual(said, "剪贴板在左边了")
            XCTAssertTrue(pinned())
            let undo = app.buttons["undo-act"].frame
            let under = h.window.hitTest(CGPoint(x: undo.midX, y: undo.maxY + 4), with: nil)
            XCTAssertEqual(under?.accessibilityIdentifier, "undo-act", "just under it: not the toolbar's button")
            // a tap is where a finger reaches it, or it fails
            app.buttons["undo-act"].tap()
            XCTAssertFalse(pinned())
            XCTAssertTrue(app.buttons["bar-more"].exists, app.debugDescription)
            h.controller.notices.say(FullAccess.learning(settings: true), lasts: Notices.once)
            let words = app.staticTexts["notice"].frame
            let hit = h.window.hitTest(CGPoint(x: words.midX, y: words.midY), with: nil)
            XCTAssertTrue(hit is UIStackView && hit?.gestureRecognizers?.isEmpty == false, "\(hit.map { "\($0)" } ?? "nothing")")
        }
    }

    /// A long press on a toolbar button: its menu over the keys, pinned at the left at once and said with its undo; folded,
    /// it stays after the menu key; the undo puts it back (TB-372). 🌐 on the toolbar is a tap's next input method (TB-374).
    // @Uat("TB-372")
    func testToolbarPin() throws {
        try launch()
        idleBar()
        XCTAssertTrue(app.buttons["bar-clipboard"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["bar-clipboard"].press(forDuration: 1)
        XCTAssertTrue(app.buttons["toolbar-left"].waitForExistence(timeout: 5), app.debugDescription)
        for choice in ["right", "panel", "hidden", "settings"] { XCTAssertTrue(app.buttons["toolbar-\(choice)"].exists, choice) }
        step("49-toolbar-menu")
        // the last line within reach on the keyboard's height
        app.buttons["toolbar-menu-cancel"].tap()
        XCTAssertTrue(app.buttons["toolbar-left"].waitForNonExistence(timeout: 5))
        app.buttons["bar-clipboard"].press(forDuration: 1)
        app.buttons["toolbar-left"].tap()
        XCTAssertEqual(said, "剪贴板在左边了")
        XCTAssertTrue((h.settings.string(forKey: ToolbarWorks.key) ?? "").contains(",|,clipboard,+"))
        app.buttons["undo-act"].tap()
        let undone = h.settings.string(forKey: ToolbarWorks.key) ?? ""
        XCTAssertFalse(undone.contains(",|,clipboard,+"), "undone")
        // again, the notice let go of the bar: folded, it stays after the menu key
        idleBar()
        app.buttons["bar-clipboard"].press(forDuration: 1)
        app.buttons["toolbar-left"].tap()
        sleep(4)
        app.buttons["bar-menu"].tap()
        XCTAssertTrue(app.buttons["bar-clipboard"].waitForExistence(timeout: 5), "pinned: there folded")
        XCTAssertGreaterThanOrEqual(app.buttons["bar-clipboard"].frame.minX, app.buttons["bar-menu"].frame.maxX - 1)
        step("49-toolbar-pinned")
        // a move undone under another button's menu stays undone
        idleBar()
        app.buttons["bar-emoji"].press(forDuration: 1)
        XCTAssertTrue(app.buttons["toolbar-left"].waitForExistence(timeout: 5), app.debugDescription)
        h.settings.set(undone, forKey: ToolbarWorks.key)
        app.buttons["toolbar-left"].tap()
        let stored = h.settings.string(forKey: ToolbarWorks.key) ?? ""
        XCTAssertTrue(stored.contains(",|,emoji,+"), stored)
    }

    /// 按钮均匀排开 with no menu key: three buttons over the whole bar, which opened has its row as ever.
    // @Uat("TB-396")
    func testEvenSpacing() throws {
        try launch()
        idleBar()
        h.hide()
        h.settings.set("cursor_move,|,emoji,clipboard,hide", forKey: ToolbarWorks.key)
        h.settings.set(false, forKey: ToolbarWorks.expandKey)
        h.settings.set(true, forKey: ToolbarWorks.evenKey)
        h.show()
        XCTAssertTrue(app.buttons["bar-hide"].waitForExistence(timeout: 5), app.debugDescription)
        if app.buttons["bar-cursor_move"].exists { flipBar() }
        let row = app.otherElements["toolbar"].frame
        let frames = ["emoji", "clipboard", "hide"].map { app.buttons["bar-\($0)"].frame }
        XCTAssertEqual(frames[0].minX, row.minX, accuracy: 0.5)
        XCTAssertEqual(frames[2].maxX, row.maxX, accuracy: 0.5)
        XCTAssertEqual(frames[0].maxX, frames[1].minX, accuracy: 0.5, "no dead spot")
        XCTAssertEqual(frames[1].midX, row.midX, accuracy: 0.5)
        step("80-even-spacing")
        flipBar()
        XCTAssertTrue(app.buttons["bar-cursor_move"].waitForExistence(timeout: 5))
        let cell = app.buttons["bar-hide"].frame.width
        XCTAssertEqual(app.buttons["bar-emoji"].frame.minX, row.maxX - 3 * cell, accuracy: 0.5, "the opened row as ever")
    }

    /// The suggestions cover the evenly spaced bar; put away by the arrow, they stay so as the app comes back to the field.
    // @Uat("TB-396")
    func testAddressesPutAwayStaySoInTheirField() throws {
        try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin", key: "key-y")
        h.hide()
        h.settings.set("cursor_move,|,emoji,clipboard,hide", forKey: ToolbarWorks.key)
        h.settings.set(false, forKey: ToolbarWorks.expandKey)
        h.settings.set(true, forKey: ToolbarWorks.evenKey)
        h.show()
        XCTAssertTrue(app.buttons["address-0"].waitForExistence(timeout: 5), app.debugDescription)
        // the arrow back opens the toolbar, folded again as by a swipe
        app.buttons["bar-menu"].tap()
        XCTAssertTrue(app.buttons["bar-cursor_move"].waitForExistence(timeout: 5), app.debugDescription)
        h.controller.gesture(.command("toolbar"))
        h.settle()
        XCTAssertFalse(app.buttons["address-0"].exists)
        h.covered()
        NotificationCenter.default.post(name: .NSExtensionHostDidEnterBackground, object: nil)
        h.settle()
        h.uncovered()
        XCTAssertFalse(app.buttons["address-0"].exists, "again over the bar")
        XCTAssertTrue(app.buttons["bar-clipboard"].exists)
        h.otherField { $0.keyboardType = .emailAddress }
        XCTAssertTrue(app.buttons["address-0"].waitForExistence(timeout: 5), "another field's")
    }

    /// 展开/收起工具栏 where the toolbar has ⋯ alone, over the candidates: its panel stays through a switch of its own.
    // @Uat("TB-375")
    func testTheToolbarCommandsPanelStaysOverCandidates() throws {
        try launch()
        h.hide()
        let works = ToolbarWorks.names.map { $0.key }
        let page = barPage(stored: "", works: works, row: 390, preferred: 44, menu: true)
        for b in page.toolbar where b.key != "more" { put(b.key, "panel") }
        put("vibration", "panel")  // hidden until it is put somewhere
        h.show()
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
        h.controller.gesture(.command("toolbar"))
        XCTAssertTrue(app.buttons["more-vibration"].waitForExistence(timeout: 5), app.debugDescription)
        let was = app.buttons["more-vibration"].label
        // said on a notice, at which the bar is laid anew
        app.buttons["more-vibration"].tap()
        XCTAssertTrue(app.buttons["more-vibration"].exists, "closed by its own switch")
        XCTAssertNotEqual(app.buttons["more-vibration"].label, was)
        h.controller.gesture(.command("toolbar"))
        XCTAssertTrue(app.buttons["more-vibration"].exists, "no second row to fold to")
        app.buttons["more-close"].tap()
        XCTAssertTrue(app.buttons["cand-0"].exists, "what was typed as it was")
    }

    // by the arrow, shown for the while: a swipe's recognizer is a UI test's
    private func flipBar() {
        h.settings.set(true, forKey: ToolbarWorks.expandKey)
        h.hide()
        h.show()
        XCTAssertTrue(app.buttons["bar-menu"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["bar-menu"].tap()
        h.settings.set(false, forKey: ToolbarWorks.expandKey)
        h.hide()
        h.show()
    }

    /// A long press in ⋯'s panel: the bar's menu, the panel open under it and after it; 清掉最近 put on the toolbar, and back
    /// with the undo; hidden, gone from the panel.
    // @Uat("TB-381")
    func testPanelLongPress() throws {
        try launch()
        idleBar()
        app.buttons["bar-more"].tap()
        XCTAssertTrue(app.buttons["more-clear_recent"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["more-clear_recent"].press(forDuration: 1)
        for choice in ["left", "right", "toolbar", "hidden", "settings"] { XCTAssertTrue(app.buttons["toolbar-\(choice)"].exists, choice) }
        XCTAssertFalse(app.buttons["toolbar-panel"].exists, "there already")
        step("49-panel-menu")
        app.buttons["toolbar-menu-cancel"].tap()
        XCTAssertTrue(app.buttons["more-clear_recent"].exists, "the panel again")
        app.buttons["more-clear_recent"].press(forDuration: 1)
        app.buttons["toolbar-toolbar"].tap()
        XCTAssertTrue(said.hasPrefix("清掉最近放进展开栏了"), said)
        XCTAssertFalse(app.buttons["more-clear_recent"].exists, "on the bar, not here too")
        XCTAssertTrue(app.buttons["more-habits"].exists, "the panel stays open")
        app.buttons["undo-act"].tap()
        XCTAssertTrue(app.buttons["more-clear_recent"].waitForExistence(timeout: 5), "undone")
        app.buttons["more-clear_recent"].press(forDuration: 1)
        app.buttons["toolbar-hidden"].tap()
        XCTAssertTrue(app.buttons["more-clear_recent"].waitForNonExistence(timeout: 5))
        XCTAssertTrue((h.settings.string(forKey: ToolbarWorks.key) ?? "").contains("!clear_recent"))
    }

    /// 文本编辑 from the toolbar, on by default: ← and ⌫ at the cursor, ⇥ to the end; no ↑ ↓ 选择 全选 (a keyboard here
    /// cannot select); 返回 to the keys.
    // @From("testTextEditing")
    // @Uat("TB-130")
    func testTextEditing() throws {
        try launch()
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好")
        idleBar()
        XCTAssertEqual(app.buttons["bar-cursor_move"].label, "文本编辑", app.debugDescription)
        app.buttons["bar-cursor_move"].tap()
        XCTAssertTrue(app.buttons["edit-left"].waitForExistence(timeout: 5), app.debugDescription)
        step("45-text-editing")
        for gone in ["edit-up", "edit-down", "edit-select", "edit-select_all"] { XCTAssertFalse(app.buttons[gone].exists, gone) }
        XCTAssertFalse(app.buttons["key-n"].isHittable, "the panel over the keys")
        app.buttons["edit-left"].tap()
        app.buttons["edit-backspace"].tap()
        wait("好", "← then ⌫ deletes 你")
        app.buttons["edit-end"].tap()
        app.buttons["edit-backspace"].tap()
        // an empty field's value is its placeholder
        wait(field.placeholderValue ?? "", "⇥ then ⌫ deletes 好")
        app.buttons["edit-copy"].tap()
        XCTAssertEqual(said, "先选中文字")
        app.buttons["edit-back"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["edit-left"].exists)
    }

    /// ⋯'s 不用我的输入习惯 and back, said; 清掉最近 asked by span and once more; 单词提示 on the bar where English
    /// suggests, put there on 工具栏按钮, with the others.
    // @From("testHabitsButtons")
    // @Uat("TB-131", "TB-132", "PR-17", "TB-87")
    func testHabitsButtons() throws {
        try launch()
        idleBar()
        app.buttons["bar-more"].tap()
        XCTAssertEqual(app.buttons["more-habits"].label, "不用我的输入习惯", app.debugDescription)
        XCTAssertTrue(app.buttons["more-clear_recent"].exists)
        XCTAssertFalse(app.buttons["more-word_hint"].exists, "English's alone")
        app.buttons["more-habits"].tap()
        XCTAssertEqual(said, "已不用我的输入习惯，在 ⋯ 里恢复")
        until(app.buttons["more-habits"], label: "恢复我的输入习惯")
        step("46-habits-off")
        app.buttons["more-habits"].tap()
        XCTAssertEqual(said, "已恢复用我的输入习惯")
        until(app.buttons["more-habits"], label: "不用我的输入习惯")

        app.buttons["more-clear_recent"].tap()
        XCTAssertTrue(app.buttons["clear-Hour"].waitForExistence(timeout: 5), app.debugDescription)
        for span in ["clear-TenMinutes", "clear-Today", "clear-cancel"] { XCTAssertTrue(app.buttons[span].exists, span) }
        app.buttons["clear-Hour"].tap()
        XCTAssertTrue(app.staticTexts["清掉最近 1 小时学到的？"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.staticTexts["clear-message"].label.hasSuffix("清掉以后不能再「退回恢复前」。"))
        step("47-clear-recent")
        app.buttons["clear-confirm"].tap()
        XCTAssertEqual(said, "已清掉")
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))

        // 🌐 off: the three have the toolbar's room
        shown(["habits", "clear_recent", "word_hint"], off: ["globe"])
        idleBar()
        XCTAssertEqual(app.buttons["bar-habits"].label, "不用我的输入习惯", app.debugDescription)
        XCTAssertEqual(app.buttons["bar-clear_recent"].label, "清掉最近")
        XCTAssertFalse(app.buttons["bar-word_hint"].exists, "not in pinyin")
        app.buttons["bar-habits"].tap()
        XCTAssertEqual(said, "已不用我的输入习惯，在 ⋯ 里恢复")
        until(app.buttons["bar-habits"], label: "恢复我的输入习惯")
        app.buttons["bar-habits"].tap()
        until(app.buttons["bar-habits"], label: "不用我的输入习惯")
        for _ in 0..<9 where app.buttons["key-space"].label.hasSuffix("英文") == false { app.buttons["key-lang"].tap() }
        idleBar()
        XCTAssertEqual(app.buttons["bar-word_hint"].label, "单词提示：开", app.debugDescription)
        app.buttons["bar-word_hint"].tap()
        XCTAssertEqual(said, "单词提示：关（逐个字母上屏）")
        until(app.buttons["bar-word_hint"], label: "单词提示：关")
        step("48-word-hint-off")
        type("teh")
        XCTAssertFalse(app.buttons["cand-0"].waitForExistence(timeout: 2), "no suggestions while off")
        for _ in 0..<3 { app.buttons["key-backspace"].tap() }
        idleBar()
        app.buttons["bar-word_hint"].tap()
        XCTAssertEqual(said, "单词提示：开")
        until(app.buttons["bar-word_hint"], label: "单词提示：开")
        for _ in 0..<9 where app.buttons["key-space"].label.hasSuffix("拼音") == false { app.buttons["key-lang"].tap() }
    }
}
