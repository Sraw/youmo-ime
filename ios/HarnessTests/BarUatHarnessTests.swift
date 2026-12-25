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
        more()
        XCTAssertFalse(app.buttons["more-keyboard"].exists)
        app.buttons["more-close"].tap()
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
            let slot = im == "engine-wubi" ? "table" : "shuangpin"
            h.settings.set("@1\n\(slot) my-number my-\(layout)", forKey: "keyboard_layouts_offered")
            try launch(methods: "\(im),keyboard-us", options: options, key: key)
            XCTAssertFalse(offered(), "\(im): a number pad types none of its letters")
            try putLayout(layout) { layout == "luan17" ? $0.replacingOccurrences(of: "family=\"letters\"", with: "family=\"luan17\"") : $0 }
            XCTAssertFalse(KeyboardPicker.offered(im, scheme: Typing.shared.scheme), "\(im): not read again in this field")
            h.otherField()
            XCTAssertTrue(offered(), "\(im): \(app.debugDescription)")
            more()
            app.buttons["more-keyboard"].tap()
            XCTAssertTrue(app.buttons["keyboard-cancel"].waitForExistence(timeout: 5), app.debugDescription)
            let names = h.elements().map(\.id).filter { $0.hasPrefix("keyboard-") && !["keyboard-cancel", "keyboard-picker"].contains($0) }
            XCTAssertEqual(names.count, 2, "\(im): \(names)")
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
}
