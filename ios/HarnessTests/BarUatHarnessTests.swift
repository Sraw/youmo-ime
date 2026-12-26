import UIKit
import XCTest

/// Android's cases of the bar, its panels, the notice and the keyboard's life, on the iPhone's own keyboard.
final class BarUatHarnessTests: UatHarnessCase {
    private func clipboard() {
        toolbar()
        app.buttons["bar-clipboard"].tap()
        XCTAssertTrue(app.buttons["clip-back"].waitForExistence(timeout: 5), app.debugDescription)
    }

    private func clip(_ text: String, _ kind: String = "clip-") -> HElement {
        app.cells.matching(NSPredicate(format: "identifier BEGINSWITH %@ AND label BEGINSWITH %@", kind, text)).firstMatch
    }

    /// The toolbar while idle, the candidates while typing.
    // @Uat("TB-01")
    func testTheBarWhileIdleAndTyping() throws {
        try launch()
        XCTAssertTrue(app.buttons["bar-menu"].exists && app.buttons["bar-emoji"].exists && app.buttons["bar-hide"].exists, app.debugDescription)
        type("n")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["bar-emoji"].exists)
        app.buttons["key-backspace"].tap()
        XCTAssertTrue(app.buttons["bar-emoji"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["cand-0"].exists)
    }

    /// ⌄ asks the system to put the keyboard away; it comes again in the field.
    // @Uat("TB-04")
    func testTheHideButton() throws {
        try launch()
        app.buttons["bar-hide"].tap()
        XCTAssertEqual(h.system.dismissed, 1)
        XCTAssertFalse(app.buttons["key-n"].exists)
        h.show()
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
    }

    // a field with a password's kind of content, shown as typed
    private func password(_ text: String = "") { h.otherField(text: text) { $0.textContentType = .password } }

    private var toolbarButtons: [String] {
        h.elements().filter { $0.id.hasPrefix("bar-") }.map { ($0.id, h.frame(of: $0.object).minX) }.sorted { $0.1 < $1.1 }.map(\.0)
    }

    private func row(_ shown: Bool, _ why: String = "", line: UInt = #line) {
        XCTAssertEqual(app.buttons["key-1"].exists, shown, why + app.debugDescription, line: line)
        XCTAssertEqual(app.buttons["bar-menu"].exists, !shown, why, line: line)
    }

    private func sum(_ offered: Bool, _ why: String, line: UInt = #line) throws {
        h.proxy.appSets("12+3")
        h.settle()
        app.buttons["key-numbers"].tap()
        app.buttons["key-4"].tap()
        XCTAssertEqual(h.proxy.text, "12+34", line: line)
        XCTAssertEqual(h.find("calculation") != nil, offered, why, line: line)
        app.buttons["key-back"].tap()
    }

    private func theToolbar() throws -> Toolbar {
        func bar(_ v: UIView) -> Toolbar? { v as? Toolbar ?? v.subviews.lazy.compactMap(bar).first }
        return try XCTUnwrap(bar(h.window))
    }

    private func swipeFromHide() throws {
        let bar = try theToolbar()
        let from = h.frame(of: try XCTUnwrap(h.find("bar-hide")))
        let pan = try XCTUnwrap(bar.gestureRecognizers?.first { $0 is UIPanGestureRecognizer })
        let real: AnyClass? = object_getClass(pan)
        object_setClass(pan, PanDone.self)
        defer { if let real { object_setClass(pan, real) } }
        PanDone.moved = CGPoint(x: -90, y: 0)
        PanDone.at = bar.convert(CGPoint(x: from.midX - 90, y: from.midY), from: nil)
        _ = bar.perform(NSSelectorFromString("swiped:"), with: pan)
        h.settle()
    }

    private func putRowAway() throws {
        let one = h.frame(of: try XCTUnwrap(h.find("key-1"))), y = one.midY
        h.drag(from: CGPoint(x: one.midX, y: y), to: CGPoint(x: one.midX + 90, y: y), hold: 0.02)
        h.advance(0.3)
    }

    /// A password shown as typed: the toolbar is open, 数字行 its first; the row types digits, goes by a swipe to the right.
    // @Uat("PR-05")
    func testAPasswordsNumberRow() throws {
        try launch()
        password()
        XCTAssertEqual(Array(toolbarButtons.prefix(2)), ["bar-menu", "bar-number_row"])
        XCTAssertEqual(app.buttons["bar-number_row"].label, "数字行")
        app.buttons["bar-number_row"].tap()
        row(true)
        XCTAssertFalse(app.buttons["bar-hide"].exists, "over all of the bar")
        for c in "120" { app.buttons["key-\(c)"].tap() }
        XCTAssertEqual(h.proxy.text, "120")
        try putRowAway()
        row(false)
        XCTAssertEqual(h.proxy.text, "120", "the swiped key types nothing")
        XCTAssertTrue(app.buttons["bar-number_row"].exists, "the toolbar is open again")
        try swipeFromHide()
        row(true, "⌄ swiped sideways")
        XCTAssertTrue(try theToolbar().accessibilityPerformEscape())
        h.settle()
        row(false, "VoiceOver's scrub")
        XCTAssertTrue(app.buttons["bar-hide"].exists)

        app.buttons["bar-menu"].tap()
        XCTAssertFalse(app.buttons["bar-number_row"].exists)
        type("a")
        XCTAssertFalse(app.buttons["bar-number_row"].exists, "folded, it stays so in this field")
        app.buttons["bar-menu"].tap()
        XCTAssertTrue(app.buttons["bar-number_row"].exists)
        app.buttons["key-numbers"].tap()
        XCTAssertFalse(app.buttons["bar-number_row"].exists, "the number board has digits")
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["bar-number_row"].exists)

        app.buttons["bar-number_row"].tap()
        h.otherField()
        row(false, "another field")
        XCTAssertFalse(app.buttons["bar-number_row"].exists)
        XCTAssertTrue(app.buttons["bar-clipboard"].exists, "opened by the user above, it stays so")
    }

    /// The eye tapped: a field seen secret, no more so by what iOS says. The page's next field of another kind is none.
    // @Uat("PR-05")
    func testAPasswordShownByItsEyeHasTheNumberRow() throws {
        try launch()
        h.otherField { $0.isSecureTextEntry = true }
        XCTAssertTrue(app.buttons["bar-number_row"].exists)
        h.proxy.isSecureTextEntry = false
        h.advance(2)
        h.proxy.appSets("mima")
        h.settle()
        XCTAssertTrue(app.buttons["bar-number_row"].exists)
        NotificationCenter.default.post(name: Shared.packChangedNote, object: nil)
        h.settle()
        XCTAssertTrue(app.buttons["bar-number_row"].exists, "started again")
        app.buttons["bar-number_row"].tap()
        for c in "33" { app.buttons["key-\(c)"].tap() }
        XCTAssertEqual(h.proxy.text, "mima33")
        XCTAssertFalse(h.controller.learning)
        try putRowAway()
        try sum(false, "a password is no sum")
        h.proxy.keyboardType = .emailAddress
        h.proxy.tell(.otherField)
        h.settle()
        XCTAssertFalse(app.buttons["bar-number_row"].exists, "an address's field beside it")
        XCTAssertFalse(h.controller.learning)
        h.otherField()
        try sum(true, "any other field's is")
    }

    /// Typed with the nine keys the digits are digits, no codes.
    // @Uat("PR-05")
    func testTheNumberRowOverTheNineKeys() throws {
        try launch(nine: true)
        h.proxy.isSecureTextEntry = true
        XCTAssertFalse(h.controller.learning)
        h.proxy.isSecureTextEntry = false
        h.settle()
        app.buttons["bar-number_row"].tap()
        for c in "24" { app.buttons["key-\(c)"].tap() }
        XCTAssertEqual(h.proxy.text, "24")
        XCTAssertFalse(app.buttons["cand-0"].exists)
    }

    /// The whole list, scrolled, a pick typed and the keys back.
    // @Uat("TB-05")
    func testTheWholeList() throws {
        try launch()
        type("shi")
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        app.collectionViews["expanded"].swipeUp(velocity: .fast)
        let single = NSPredicate { o, _ in ((o as? HElement)?.label.count ?? 0) == 1 }
        let cells = (0..<200).map { app.cells["expanded-\($0)"] }.filter { $0.exists && single.evaluate(with: $0) && $0.isHittable }
        let cell = try XCTUnwrap(cells.first, app.debugDescription)
        let word = cell.label
        cell.tap()
        wait(word)
        XCTAssertFalse(app.collectionViews["expanded"].exists)
        XCTAssertTrue(app.buttons["key-n"].exists)
    }

    /// ⋯ → 切键盘 lists the input method's own keyboards, the one in use ticked, a pick drawn at once and kept for it alone.
    // @Uat("TB-47")
    func testEachInputMethodsKeyboards() throws {
        try launch(methods: "engine-pinyin,keyboard-us,engine-shuangpin,engine-wubi", options: "ShuangpinProfile=MS")
        func listed() -> [String] {
            more()
            app.buttons["more-keyboard"].tap()
            XCTAssertTrue(app.buttons["keyboard-cancel"].waitForExistence(timeout: 5), app.debugDescription)
            return h.elements().map(\.id).filter { $0.hasPrefix("keyboard-") && !["keyboard-cancel", "keyboard-picker"].contains($0) }.map { String($0.dropFirst(9)) }
        }
        func to(_ name: String) {
            for _ in 0..<9 where method != name {
                h.advance(0.1)
                app.buttons["key-lang"].tap()
            }
            XCTAssertEqual(method, name)
        }
        XCTAssertEqual(Set(listed()), ["Full", "Keys18", "Keys14", "NineKeys", "ZhuyinNine", "ZhuyinFull"])
        XCTAssertTrue(app.buttons["keyboard-Full"].isSelected)
        app.buttons["keyboard-NineKeys"].tap()
        XCTAssertTrue(app.buttons["key-reset"].waitForExistence(timeout: 5))
        _ = listed()
        XCTAssertTrue(app.buttons["keyboard-NineKeys"].isSelected)
        app.buttons["keyboard-cancel"].tap()
        XCTAssertEqual(h.settings.string(forKey: Shared.pinyinKeyboardKey), "NineKeys")
        to("英文")
        XCTAssertEqual(Set(listed()), ["Full", "NineKeys"])
        app.buttons["keyboard-NineKeys"].tap()
        XCTAssertTrue(app.buttons["key-6"].waitForExistence(timeout: 5))
        to("双拼")
        XCTAssertEqual(Set(listed()), ["Full", "Keys18", "NineKeys"], "微软 has no 14 keys")
        app.buttons["keyboard-Keys18"].tap()
        XCTAssertTrue(app.buttons["key-r1c1"].waitForExistence(timeout: 5))
        to("五笔")
        XCTAssertEqual(Set(listed()), ["Full", "Keys18", "Keys14", "NineKeys"])
        XCTAssertTrue(app.buttons["keyboard-Full"].isSelected, "双拼's pick is its own")
        app.buttons["keyboard-cancel"].tap()
        to("拼音")
        XCTAssertTrue(app.buttons["key-reset"].exists, "the nine keys still pinyin's")
    }

    /// The app's layout [board] as one of the user's, my-[board].
    private func putLayout(_ board: String, _ change: (String) -> String = { $0 }) throws {
        let file = try XCTUnwrap(Bundle(for: KeyboardHarness.self).url(forResource: board, withExtension: "xml"))
        var text = change(try String(contentsOf: file, encoding: .utf8))
        let head = try XCTUnwrap(text.range(of: "id=\"\(board)\" name=\"[^\"]*\"", options: .regularExpression))
        text.replaceSubrange(head, with: "id=\"my-\(board)\" name=\"我的\" based-on=\"\(board)\"")
        let dir = h.home.appendingPathComponent("layouts", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try text.write(to: dir.appendingPathComponent("my-\(board).xml"), atomically: true, encoding: .utf8)
    }

    /// 键盘 is in ⋯ for an input method with no keyboard of the app's to choose once the user has a layout its letters can be
    /// typed on, and only then; the layouts are read once a field.
    // @Uat("TB-47", "TBL-135")
    func testATablesKeyboardsAreTheUsersLayouts() throws {
        func offered() -> Bool {
            more()
            defer { app.buttons["more-close"].tap() }
            return app.buttons["more-keyboard"].exists
        }
        let rows = [("engine-wubi", "", "qwerty", "key-q"), ("engine-shuangpin", "ShuangpinProfile=Luan17", "luan17", "key-lang")]
        try eachRow(rows, { $0.0 }) { im, options, layout, key in
            try harness()
            try putLayout("number")
            let slot = im == "engine-wubi" ? "wubi" : "shuangpin"
            h.settings.set("@1\n\(slot) my-number my-\(layout)", forKey: "keyboard_layouts_offered")
            try launch(methods: "\(im),keyboard-us", options: options, key: key)
            // 五笔 has the app's four without one of the user's
            let own = im == "engine-wubi" ? 4 : 1
            XCTAssertEqual(offered(), own > 1, "\(im): a number pad types none of its letters")
            try putLayout(layout) { layout == "luan17" ? $0.replacingOccurrences(of: "family=\"letters\"", with: "family=\"luan17\"") : $0 }
            XCTAssertEqual(KeyboardPicker.offered(im, scheme: Typing.shared.scheme), own > 1, "\(im): not read again in this field")
            h.otherField()
            XCTAssertTrue(offered(), "\(im): \(app.debugDescription)")
            more()
            app.buttons["more-keyboard"].tap()
            XCTAssertTrue(app.buttons["keyboard-cancel"].waitForExistence(timeout: 5), app.debugDescription)
            let names = h.elements().map(\.id).filter { $0.hasPrefix("keyboard-") && !["keyboard-cancel", "keyboard-picker"].contains($0) }
            XCTAssertEqual(names.count, own + 1, "\(im): \(names)")
            XCTAssertTrue(app.buttons["keyboard-Full"].isSelected, "\(im): \(names)")
            app.buttons["keyboard-cancel"].tap()
        }
    }

    /// 注音 with 简体 on is told once that it usually goes with 繁体.
    // @Uat("TB-47")
    func testZhuyinSaysOnceItGoesWithTraditional() throws {
        UserDefaults.standard.removeObject(forKey: "zhuyin_traditional_told")
        try launch()
        func pick(_ keyboard: String) {
            more()
            app.buttons["more-keyboard"].tap()
            app.buttons["keyboard-\(keyboard)"].tap()
        }
        pick("ZhuyinFull")
        XCTAssertTrue(app.staticTexts["notice"].waitForExistence(timeout: 3), app.debugDescription)
        XCTAssertEqual(said, Self.zhuyin)
        assertNoticeWhole()
        h.advance(9)
        pick("ZhuyinNine")
        XCTAssertFalse(app.staticTexts["notice"].exists)
    }

    private static let zhuyin = "注音一般配繁体字：要繁体，在 ⋯ 里点「繁体」。"

    // where what an engine could not read of its record waits to be told
    private static let aside = "kept_aside_unsaid", lost = "学到的词有一部分读不出来了，可在 App 的「学习备份」里恢复"

    private var said: String { app.staticTexts["notice"].exists ? app.staticTexts["notice"].label : "" }

    /// Said however the 注音 keyboard comes up, never with 繁体 on, which does not use it up.
    // @Uat("TB-47")
    func testZhuyinIsToldOfAsItComesUp() throws {
        let told = "zhuyin_traditional_told"
        UserDefaults.standard.removeObject(forKey: told)
        func traditional() {
            more()
            app.buttons["more-trad_simp"].tap()
            app.buttons["more-close"].tap()
        }
        try launch()
        traditional()
        more()
        app.buttons["more-keyboard"].tap()
        app.buttons["keyboard-ZhuyinFull"].tap()
        XCTAssertEqual(said, "", "with 繁体")
        h.otherField()
        XCTAssertEqual(said, "", "with 繁体")
        XCTAssertFalse(UserDefaults.standard.bool(forKey: told))
        traditional()
        h.otherField()
        XCTAssertEqual(said, Self.zhuyin, "as the field starts")
        h.otherField()
        XCTAssertEqual(said, "", "once")
        UserDefaults.standard.removeObject(forKey: told)
        try launch(methods: "keyboard-us,engine-pinyin", options: "pinyin_keyboard=ZhuyinFull")
        XCTAssertEqual(said, "")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(said, Self.zhuyin, "by 🌐")
    }

    /// Said at once where the pick ends what is typed; it waits for another field where it would cover what is said of the
    /// words.
    // @Uat("TB-47")
    func testZhuyinIsToldOfOverNothingElse() throws {
        let told = "zhuyin_traditional_told"
        UserDefaults.standard.removeObject(forKey: told)
        try launch()
        type("ni")
        h.controller.panels.act("keyboard")
        app.buttons["keyboard-ZhuyinFull"].tap()
        XCTAssertEqual(h.proxy.text, "")
        XCTAssertEqual(said, Self.zhuyin, "no code left to cover")

        UserDefaults.standard.removeObject(forKey: told)
        try launch(methods: "keyboard-us,engine-pinyin", options: "pinyin_keyboard=ZhuyinFull")
        // as an engine that could not read its record leaves it
        UserDefaults.standard.set(true, forKey: Self.aside)
        app.buttons["key-lang"].tap()
        XCTAssertEqual(said, Self.lost)
        h.otherField()
        XCTAssertEqual(said, Self.zhuyin)
    }

    /// 🌐 puts away what was said of the last input method, not what its own putting in had to say.
    // @Uat("WD-84")
    func testWhatIsSaidOfTheWordsStaysThroughTheKey() throws {
        try launch()
        type("ni")
        UserDefaults.standard.set(true, forKey: Self.aside)
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "英文")
        XCTAssertEqual(said, Self.lost, "what 🌐 put in had it told")
    }

    /// 剪贴板 locked: one clip after another goes in with the panel up; unlocked, one goes back to the keys.
    // @Uat("TB-77")
    func testTheClipboardsLock() throws {
        try launch(["-testPanels", "YES", "-fillClips", "2"])
        clipboard()
        let lock = app.buttons["clip-lock"]
        XCTAssertFalse(lock.isSelected)
        XCTAssertTrue(["clip-back", "clip-recent", "clip-favorites", "clip-search", "clip-clear", "clip-paste"].map { app.buttons[$0] }
            .filter(\.exists).allSatisfy { $0.frame.maxX <= lock.frame.minX + 1 || $0.frame.minX >= lock.frame.maxX - 1 })
        lock.tap()
        let a = clip("第 1 条").label, b = clip("第 0 条").label
        XCTAssertTrue(app.buttons["clip-lock"].isSelected)
        clip("第 1 条").tap()
        XCTAssertTrue(h.until { fieldText() == a }, fieldText())
        clip("第 0 条").tap()
        XCTAssertTrue(h.until { fieldText() == a + b }, fieldText())
        XCTAssertTrue(app.buttons["clip-back"].exists, "still up")
        app.buttons["clip-lock"].tap()
        clip("第 0 条").tap()
        XCTAssertTrue(h.until { fieldText() == a + b + b }, fieldText())
        XCTAssertTrue(app.buttons["key-n"].exists, "back at the keys")
    }

    /// The clipboard's search by pinyin, initials and English in both pages; a hit pasted.
    // @Uat("TB-80")
    func testTheClipboardsSearch() throws {
        try launch(["-testPanels", "YES", "-fillClips", "0"])
        let dir = h.home.appendingPathComponent("clipboard")
        let clips: [[String: Any]] = [("去公园散步", false), ("北京", true), ("my Gmail", false), ("散会", false)].enumerated().map {
            ["id": $0.offset + 1, "text": $0.element.0, "favorite": $0.element.1, "time": $0.offset + 1]
        }
        try JSONSerialization.data(withJSONObject: ["v": 1, "next": 9, "clips": clips] as [String: Any])
            .write(to: dir.appendingPathComponent("clips.json"), options: .atomic)
        h.relaunch()
        clipboard()
        app.buttons["clip-search"].tap()
        func typed(_ letters: String) {
            for c in letters { app.buttons["clip-key-\(c)"].tap() }
        }
        func hits() -> [String] { (0..<9).map { app.cells["clip-hit-\($0)"] }.filter(\.exists).map(\.label) }
        for (letters, found) in [("gy", ["去公园散步"]), ("bj", ["北京，收藏"]), ("gmail", ["my Gmail"])] {
            typed(letters)
            XCTAssertEqual(app.staticTexts["clip-search-typed"].label, letters)
            XCTAssertTrue(h.until { hits() == found }, "\(letters): \(hits())")
            if letters != "gmail" { for _ in letters { app.buttons["clip-key-back"].tap() } }
        }
        app.cells["clip-hit-0"].tap()
        wait("my Gmail")
        XCTAssertTrue(app.buttons["key-n"].exists)
    }

    /// The notice where the bar is, inside the keyboard; a tap takes it off, left alone it goes by itself.
    // @Uat("MN-01")
    func testTheNotice() throws {
        try launch(["-text", "长文本"])
        func say() {
            h.controller.gesture(.command("candidate_reading"))
            XCTAssertTrue(app.staticTexts["notice"].waitForExistence(timeout: 1), app.debugDescription)
        }
        say()
        let f = app.staticTexts["notice"].frame, view = h.controller.view!
        XCTAssertTrue(view.convert(view.bounds, to: nil).contains(f), "\(f)")
        XCTAssertLessThanOrEqual(f.maxY, app.buttons["key-q"].frame.minY + 1, "over no key")
        h.advance(4)
        XCTAssertFalse(app.staticTexts["notice"].exists, "gone by itself")
        say()
        func bar(in v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(bar).first }
        try XCTUnwrap(bar(in: view)).tapNotice()
        XCTAssertFalse(app.staticTexts["notice"].exists, "taken off by a tap")
    }

    // MARK: the keyboard's life

    /// The screen turned with pinyin typed: the code and its candidates stay, nothing of it in the field.
    // @Uat("LC-01")
    func testTurnedWhileTyping() throws {
        try launch()
        let window = h.window, whole = window.frame
        addTeardownBlock { window.frame = whole }
        type("nihao")
        for size in [CGSize(width: whole.height, height: whole.width), whole.size] {
            window.frame = CGRect(origin: .zero, size: size)
            h.controller.view.setNeedsLayout()
            h.settle()
            XCTAssertEqual(preedit, "ni hao")
            XCTAssertEqual(app.buttons["cand-0"].label, "你好")
            XCTAssertEqual(fieldText(), empty)
        }
        app.buttons["key-space"].tap()
        wait("你好")
    }

    /// Left for another app with pinyin typed and back: none of it in the field nor on the keyboard.
    // @Uat("LC-03")
    func testLeftForAnotherAppWhileTyping() throws {
        try launch()
        type("ni")
        h.hostLeaves()
        XCTAssertFalse(h.proxy.text.contains("ni"), h.proxy.text)
        h.hostBack()
        XCTAssertTrue(idle, preedit)
        type("hao")
        app.buttons["key-space"].tap()
        wait("好")
    }

    /// Another field tapped with pinyin typed: neither holds any of it.
    // @Uat("LC-04")
    func testAnotherFieldWhileTyping() throws {
        try launch()
        type("ni")
        let calls = h.proxy.calls.count
        h.otherField()
        XCTAssertEqual(h.proxy.calls.count, calls, "nothing put in either: \(h.proxy.calls)")
        XCTAssertTrue(idle, preedit)
        XCTAssertEqual(fieldText(), empty)
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好")
    }

    /// What ⋯ switched is kept though the process is killed at once.
    // @Uat("LC-13", "TB-15")
    func testSwitchedThenKilled() throws {
        try launch()
        more()
        app.buttons["more-trad_simp"].tap()
        app.buttons["more-punctuation"].tap()
        XCTAssertEqual([app.buttons["more-trad_simp"], app.buttons["more-punctuation"]].map { $0.value as? String }, ["已开", "已关"])
        app.buttons["more-close"].tap()
        try h.killed()
        h.show()
        type("guojia")
        app.buttons["key-space"].tap()
        wait("國家")
        app.buttons["key-comma"].tap()
        wait("國家,")
        more()
        XCTAssertEqual([app.buttons["more-trad_simp"], app.buttons["more-punctuation"]].map { $0.value as? String }, ["已开", "已关"])
    }

    // @Uat("TB-452")
    func testOneHandedIsSaidOnAndOff() throws {
        try launch()
        more()
        XCTAssertEqual(app.buttons["more-one_handed"].value as? String, "已关")
        app.buttons["more-one_handed"].tap()
        h.settle()
        more()
        XCTAssertEqual(app.buttons["more-one_handed"].value as? String, "已开")
        app.buttons["more-one_handed"].tap()
        h.settle()
        h.settings.set("undo,|,one_handed,hide", forKey: "toolbar_buttons")
        h.otherField()
        XCTAssertEqual(app.buttons["bar-one_handed"].value as? String, "已关")
        app.buttons["bar-one_handed"].tap()
        h.settle()
        XCTAssertEqual(app.buttons["bar-one_handed"].value as? String, "已开")
    }

    /// 繁体 and the others on: lit in ⋯, on the bar in the colours they have off.
    // @Uat("TB-452")
    func testTheBarDoesNotLightTheEnginesToggles() throws {
        try launch()
        h.settings.set("trad_simp,full_width,punctuation,|,hide", forKey: "toolbar_buttons")
        h.otherField()
        app.buttons["bar-menu"].tap()
        h.settle()
        func looks(_ key: String) throws -> (value: String?, tint: UIColor?, ground: ToolButton.Ground) {
            let b = try XCTUnwrap(h.find("bar-\(key)") as? ToolButton, key)
            return (b.accessibilityValue, b.tintColor, b.ground)
        }
        for key in ["trad_simp", "full_width", "punctuation"] {
            if try looks(key).value == "已开" {
                app.buttons["bar-\(key)"].tap()
                h.settle()
            }
            let off = try looks(key)
            XCTAssertEqual(off.value, "已关", key)
            app.buttons["bar-\(key)"].tap()
            h.settle()
            let on = try looks(key)
            XCTAssertEqual(on.value, "已开", key)
            XCTAssertEqual(on.tint, off.tint, key)
            XCTAssertEqual(on.ground, off.ground, key)
        }
    }

    /// Killed and shown again: the settings and what was learned are there, and it types.
    // @Uat("LC-11")
    func testKilledAndShownAgain() throws {
        try launch(options: "english_keyboard=NineKeys")
        type("wangxiaoming")
        first("王小明")
        for _ in 0..<2 {
            h.otherField()
            type("wangxiaoming")
            for word in ["汪", "小明"] { take(word) }
            wait("汪小明")
        }
        h.otherField()
        try h.killed()
        h.show()
        type("wangxiaoming")
        first("汪小明")
        app.buttons["key-space"].tap()
        wait("汪小明")
        app.buttons["key-lang"].tap()
        XCTAssertTrue(app.buttons["key-6"].exists, "the keyboard chosen")
    }

    /// Without the text pack the keyboard's place says so, no key under it; the button is the system's next keyboard. The
    /// pack there, the keys come.
    // @Uat("ST-60")
    func testWithoutTheTextPack() throws {
        try harness(pack: false)
        h.show()
        XCTAssertEqual(app.staticTexts["gateTitle"].label, "需要导入文字包才能打字")
        XCTAssertFalse(app.buttons["key-n"].exists)
        app.buttons["gateSwitch"].tap()
        XCTAssertEqual(h.system.advanced, 1)
        XCTAssertEqual(fieldText(), empty)
        h.hide()
        try h.putPack()
        h.show()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(app.staticTexts["gateTitle"].exists)
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好")
    }

    private func view(_ id: String) throws -> UIView { try XCTUnwrap(h.find(id) as? UIView, "no \(id): \(app.debugDescription)") }

    private func theBar() throws -> CandidateBar {
        try XCTUnwrap(sequence(first: try view("preedit"), next: { $0?.superview }).lazy.compactMap { $0 as? CandidateBar }.first)
    }

    private func shown(_ words: [String], code: String = "a", lead: Int = 0) -> Typing.Shown {
        var s = Typing.Shown.empty
        (s.preedit, s.code, s.candidates, s.lead) = (code, code, words, lead)
        return s
    }

    private func inBar(_ i: Int) throws -> CGRect { try view("cand-\(i)").convert(try view("cand-\(i)").bounds, to: try theBar()) }

    /// A long candidate takes no more than half the bar, "…" at its end, and is picked and read whole; the first is whole,
    /// drawn smaller where the bar is too narrow.
    // @Uat("TB-480")
    func testALongCandidateIsCutButTheFirst() throws {
        try launch()
        let bar = try theBar(), long = "中华人民共和国万岁世界人民大团结万岁"
        bar.show(shown(["好", long, "短"]))
        bar.layoutIfNeeded()
        let room = bar.wordsFrame.width
        XCTAssertLessThanOrEqual(try inBar(1).width, room / 2)
        XCTAssertGreaterThan(try inBar(1).width, room / 3, "as much as its share holds")
        XCTAssertLessThan(try inBar(2).maxX, bar.bounds.width - bar.endSlot, "the next in sight")
        XCTAssertEqual(app.buttons["cand-1"].label, long)
        var picked: String?
        bar.picked = { picked = $1 }
        app.buttons["cand-1"].tap()
        XCTAssertEqual(picked, long)
        bar.show(shown([long + long, "短"]))
        bar.layoutIfNeeded()
        let first = try inBar(0)
        XCTAssertLessThanOrEqual(first.maxX, bar.bounds.width - bar.endSlot + 1, "whole in the bar")
        XCTAssertGreaterThan(first.width, room * 0.8)
        bar.show(shown(["好", "五个字以内"]))
        bar.layoutIfNeeded()
        XCTAssertEqual(try view("cand-1").intrinsicContentSize.width, try inBar(1).width, accuracy: 1)
    }

    /// A code longer than its row is dragged along; the next key brings the cursor back in sight.
    // @Uat("TB-481")
    func testALongCodeFollowsTheCursorAndIsDragged() throws {
        try launch()
        type("womenmingtianyiqiqugongyuanchifanranhouhuijiashuijiao")
        let code = try view("preedit"), row = try XCTUnwrap(code.superview as? UIScrollView)
        row.layoutIfNeeded()
        let end = row.contentSize.width - row.bounds.width
        XCTAssertGreaterThan(end, 0, "longer than its row")
        XCTAssertEqual(row.contentOffset.x, end, accuracy: 1)
        let f = row.convert(row.bounds, to: nil)
        // the harness's fingers are the keys' alone: the finger is the system's scroll's here, put where it would drag to
        XCTAssertTrue(h.window.hitTest(CGPoint(x: f.midX, y: f.midY), with: nil)?.isDescendant(of: row) == true && row.isScrollEnabled)
        row.contentOffset.x = end - 100
        h.advance(1)
        row.layoutIfNeeded()
        XCTAssertEqual(row.contentOffset.x, end - 100, accuracy: 1, "stays where it was dragged")
        type("l")
        row.layoutIfNeeded()
        XCTAssertEqual(row.contentOffset.x, row.contentSize.width - row.bounds.width, accuracy: 1)
        try theBar().codeTapped?(0)
        row.layoutIfNeeded()
        XCTAssertEqual(row.contentOffset.x, 0, accuracy: 1, "the cursor at the start")
    }

    /// A table's keys still to press are beside the candidates of the whole list too.
    // @Uat("TBL-06")
    func testTheWholeListHasTheCodeHints() throws {
        try launch(methods: "engine-wubi", options: "Wubi/Hint=True", key: "key-q")
        type("g")
        XCTAssertTrue(h.elements().contains { $0.id.hasPrefix("hint-") }, app.debugDescription)
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        let hints = Typing.shared.candidates(from: 0, count: 60).map { [$0.text, $0.hint] }
        let cell = try XCTUnwrap((try view("expanded") as? UICollectionView)?.visibleCells.first { $0.accessibilityValue != nil })
        let hint = try XCTUnwrap(cell.accessibilityValue)
        XCTAssertTrue(hints.contains([cell.accessibilityLabel ?? "", hint]), "\(hint) of \(cell.accessibilityLabel ?? "")")
        let label = try XCTUnwrap(cell.contentView.subviews.compactMap { $0 as? UILabel }.first { $0.text == hint })
        XCTAssertTrue(cell.contentView.bounds.insetBy(dx: -1, dy: -1).contains(label.frame), "\(label.frame)")
    }

    /// With 空格上屏联想词 on, the prediction space commits is drawn as the first once space takes it; off, none is.
    // @Uat("KB-128")
    func testThePredictionSpaceCommitsIsMarked() throws {
        for on in [false, true] {
            try harness()
            try launch(options: "candidate_first_block=true,SpacePicksPrediction=\(on ? "True" : "False")")
            let bar = try theBar()
            type("nihao")
            app.buttons["key-space"].tap()
            XCTAssertTrue(app.buttons["drop-predictions"].waitForExistence(timeout: 5), app.debugDescription)
            let lit = bar.wordLook(first: true), plain = bar.wordLook()
            XCTAssertNotEqual(lit, plain, "a look of its own")
            func looks() throws -> [Bool] { try bar.shown.candidates.indices.map { (try view("cand-\($0)") as? CandidateFace)?.look == lit } }
            // as told at the commit: the harness's clock may be past the 0.3 s
            var told = bar.shown
            told.leadIn = on ? 0.3 : 0
            bar.show(told)
            XCTAssertFalse(try looks().contains(true), "space is still a space")
            func places() throws -> [CGRect] {
                bar.layoutIfNeeded()
                return try bar.shown.candidates.indices.map(inBar)
            }
            let before = try places()
            h.advance(0.5)
            XCTAssertEqual(try places(), before, "no word moves as the mark comes")
            XCTAssertEqual(try looks().filter { $0 }.count, on ? 1 : 0)
            if on {
                // the engine's 0.3 s are the phone's own, not the harness's
                Thread.sleep(forTimeInterval: 0.35)
                let at = try XCTUnwrap(try looks().firstIndex(of: true)), word = bar.shown.candidates[at], text = fieldText()
                app.buttons["key-space"].tap()
                XCTAssertEqual(fieldText(), text + word)
            }
        }
    }

    /// English's words have three equal places over the whole row; one longer takes what it needs from the others.
    // @Uat("TB-480")
    func testEnglishHasThreeEqualPlaces() throws {
        try launch(methods: "keyboard-us")
        let bar = try theBar()
        bar.show(shown(["a", "the", "them", "they"]))
        bar.layoutIfNeeded()
        let row = try XCTUnwrap(sequence(first: try view("cand-0"), next: { $0?.superview }).lazy.compactMap { $0 as? UIScrollView }.first)
        let places = try (0..<3).map { try inBar($0) }
        for p in places { XCTAssertEqual(p.width, places[0].width, accuracy: 1) }
        XCTAssertEqual(places[2].maxX, row.convert(row.bounds, to: bar).maxX, accuracy: 20, "the three fill the row")
        XCTAssertGreaterThan(places[0].width, row.bounds.width / 4)
        bar.show(shown(["a", "internationalization", "them"]))
        bar.layoutIfNeeded()
        XCTAssertGreaterThan(try inBar(1).width, try inBar(0).width)
    }

    /// ⌄ swiped down puts the keyboard away, a tap on it opens the list.
    // @Uat("TB-29")
    func testASwipeDownOnTheListsButtonHides() throws {
        try launch()
        type("shi")
        func swipe(_ dx: CGFloat, _ dy: CGFloat, inside: Bool = true) throws {
            let pan = try XCTUnwrap(try view("expand").gestureRecognizers?.first { $0 is UIPanGestureRecognizer })
            object_setClass(pan, PanDone.self)
            PanDone.moved = CGPoint(x: dx, y: dy)
            PanDone.at = inside ? CGPoint(x: 22, y: 20) : CGPoint(x: 22, y: 90)
            try theBar().perform(NSSelectorFromString("swipedExpand:"), with: pan)
            h.settle()
        }
        let list = app.collectionViews["expanded"], line = try theBar().lineHeight
        // a finger that slips is a tap
        for (dx, dy) in [(15, 1), (15, -1), (0, 15)] as [(CGFloat, CGFloat)] {
            try swipe(dx, dy)
            XCTAssertTrue(list.waitForExistence(timeout: 5), "\(dx), \(dy)")
            app.buttons["expand"].tap()
            XCTAssertFalse(list.exists)
        }
        for (dx, dy) in [(0, -60), (70, line + 1), (0, line - 1)] as [(CGFloat, CGFloat)] {
            try swipe(dx, dy, inside: false)
            XCTAssertFalse(list.exists, "\(dx), \(dy)")
        }
        XCTAssertEqual(h.system.dismissed, 0)
        try swipe(5, line, inside: false)
        XCTAssertEqual(h.system.dismissed, 1)
        XCTAssertFalse(list.exists)
    }

    /// An emoji the system's font lacks is no candidate, asked of the font once for all.
    // @Uat("TB-482")
    func testWhatNoFontDrawsIsNoCandidate() throws {
        // one begun at an earlier case's engine asks the real fonts and would be kept
        let ends = Date() + 60
        while FontGaps.asking, Date() < ends { RunLoop.main.run(until: Date() + 0.05) }
        XCTAssertFalse(FontGaps.asking)
        FontGaps.forget()
        var asked: [String: Int] = [:]
        let lock = NSLock()
        FontGaps.drawn = { e in
            lock.lock()
            defer { lock.unlock() }
            asked[e, default: 0] += 1
            return e != "😄"
        }
        defer {
            FontGaps.drawn = nil
            FontGaps.forget()
        }
        try launch()
        func listed() -> Bool {
            type("xiao")
            defer { while !Typing.Shown.empty.preedit.elementsEqual((try? theBar())?.shown.preedit ?? "") { app.buttons["key-backspace"].tap() } }
            return Typing.shared.candidates(from: 0, count: 60).contains { $0.text == "😄" }
        }
        // on a background queue, which a busy machine keeps waiting longer than the 3 s [until] gives it
        XCTAssertTrue((0..<10).contains { _ in h.until(20) { UserDefaults.standard.dictionary(forKey: "fonts_lack") != nil } })
        XCTAssertFalse(listed())
        XCTAssertEqual(asked.values.max(), 1)
        let count = asked.count
        h.otherField()
        XCTAssertFalse(listed())
        XCTAssertEqual(asked.count, count, "kept")
        FontGaps.drawn = nil
        XCTAssertTrue(["😀", "👍"].allSatisfy(EmojiShows.draws))
        XCTAssertEqual(SystemFonts.lacking(["中", "\u{10FFFF}"]), [1])
    }
}

/// A pan as its finger lifts, [moved] from where it came down.
private final class PanDone: UIPanGestureRecognizer {
    static var moved = CGPoint.zero, at = CGPoint.zero
    override var state: UIGestureRecognizer.State { get { .ended } set {} }
    override func translation(in view: UIView?) -> CGPoint { Self.moved }
    override func location(in view: UIView?) -> CGPoint { Self.at }
}
