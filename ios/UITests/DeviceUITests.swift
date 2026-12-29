import XCTest

#if !targetEnvironment(simulator)
/// Run on a phone, by hand (xcodebuild -destination id=<UDID>, the build signed for development; uat 01-setup SET-31): what
/// a simulator cannot say. The keyboard's footprint and jetsam's limit are in its own log lines, by the time printed here.
extension TypingUITests {
    private func mark(_ step: String) {
        print("DEVICE \(Date().timeIntervalSince1970) \(step)")
    }

    /// A word typed, as the keyboard logs its footprint with each; the process still the one it was.
    private func weigh(_ step: String, _ pid: inout Int?) {
        type("nihao")
        app.buttons["key-space"].tap()
        usleep(300_000)
        mark(step)
        type("n")
        let now = opened("preedit").first
        app.buttons["key-backspace"].tap()
        XCTAssertTrue(pid == nil || now == pid, "\(step): the keyboard's process ended")
        pid = now
    }

    /// SET-31, after the upgrade over a version used ([testUpgradeBefore] there): nothing set by the launch.
    func testUpgradeAfter() {
        start([])
        XCTAssertTrue(app.staticTexts["packStatus"].waitForExistence(timeout: 10))
        mark("pack \(app.staticTexts["packStatus"].label)")
        show(app.buttons["key-space"])
        mark("keyboard up, \(method)")
        for _ in 0..<4 where method != "拼音" { app.buttons["key-lang"].tap() }
        type("nihao")
        app.buttons["key-space"].tap()
        XCTAssertTrue(fieldText().hasSuffix("你好"), fieldText())
        type("mohou")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertEqual(app.buttons["cand-0"].label, "莫猴", "learned before the upgrade")
        app.terminate()
        start([])
        open("inputMethods")
        XCTAssertTrue(app.buttons["method-engine-wubi"].waitForExistence(timeout: 5), "五笔, added before the upgrade")
    }

    /// `-fillClips` writes over the clipboard history on the phone.
    func testDeviceMemory() {
        var pid: Int?
        launch(level: "HIGH", ["-testPanels", "YES", "-fillClips", "zh"], methods: "engine-pinyin,keyboard-us")
        weigh("idle", &pid)
        for s in ["woxiangchifanle", "jintiantianqizhenbucuo", "womenmingtianyiqiqukandianying"] {
            for _ in 0..<5 { type(s); app.buttons["key-space"].tap() }
        }
        weigh("long typing", &pid)
        app.buttons["key-symbols"].tap()
        for c in ["common", "chinese", "ascii", "brackets", "arrows", "math", "ordinals", "fullwidth", "shapes"] {
            XCTAssertTrue(app.buttons["category-\(c)"].waitForExistence(timeout: 5), c)
            app.buttons["category-\(c)"].tap()
            for _ in 0..<2 { app.scrollViews["symbols"].swipeUp(velocity: .fast) }
        }
        app.buttons["key-back"].tap()
        lettersAgain(["key-back"])
        weigh("symbols", &pid)
        barButton("bar-emoji")
        sleep(1)
        let tabs = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'emoji-tab-'")).allElementsBoundByIndex.map(\.identifier)
        for t in tabs where app.buttons[t].exists {
            app.buttons[t].tap()
            usleep(300_000)
        }
        mark("emoji, \(tabs.count) tabs")
        lettersAgain(["key-back"])
        weigh("emoji", &pid)
        barButton("bar-clipboard")
        XCTAssertTrue(app.buttons["clip-search"].waitForExistence(timeout: 10), app.debugDescription)
        app.buttons["clip-search"].tap()
        for c in "jtb" { app.buttons["clip-key-\(c)"].tap() }
        XCTAssertTrue(app.descendants(matching: .any)["clip-hit-0"].firstMatch.waitForExistence(timeout: 20))
        mark("clipboard searched")
        app.buttons["clip-search"].tap()
        app.buttons["clip-back"].tap()
        lettersAgain(["clip-back"])
        weigh("clipboard search", &pid)
        // in one process: every method opened, the pinyin again between them
        app.terminate()
        launch(level: "HIGH", methods: "engine-pinyin,engine-wubi")
        for i in 1...10 {
            app.buttons["key-lang"].tap()
            type(method == "五笔" ? "wq" : "nihao")
            app.buttons["key-space"].tap()
            mark("switched \(i) to \(method)")
        }
        XCTAssertEqual(opened("preedit").first, pid, "the keyboard's process ended")
    }

    /// The system's buzz and sound asked for at each key: their errors are in the log. 按键振动时长 is not among them, as
    /// `-engineOptions` cannot write a number.
    func testDeviceFeedback() {
        launch(options: "haptic_on_keypress=Enabled,sound_on_keypress=Enabled")
        mark("feedback")
        type("nihao")
        app.buttons["key-space"].tap()
        app.buttons["key-backspace"].press(forDuration: 1)
    }

    /// 备份全部 made and held open BACKUP_HOLD seconds, for the Mac to take the file from the app's tmp (devicectl).
    func testDeviceBackup() throws {
        let hold = TimeInterval(ProcessInfo.processInfo.environment["BACKUP_HOLD"] ?? "") ?? 0
        try XCTSkipUnless(hold > 0, "no BACKUP_HOLD")
        start([])
        open("settings-backup")
        app.buttons["backup-export"].tap()
        XCTAssertTrue(app.otherElements["ActivityListView"].firstMatch.waitForExistence(timeout: 60), app.debugDescription)
        mark("backup made")
        Thread.sleep(forTimeInterval: hold)
        app.buttons.matching(NSPredicate(format: "identifier == 'header.closeButton' OR label IN {'关闭', 'Close'}")).firstMatch.tap()
    }

    /// What VoiceOver reads: each key, candidate and toolbar button has a name that is not its id.
    func testDeviceNames() throws {
        launch()
        // one snapshot: elements bound by index are asked for again one by one, and the keys drawn meanwhile fall out
        func buttons(_ e: XCUIElementSnapshot) -> [(String, String)] {
            (e.elementType == .button && !e.identifier.isEmpty ? [(e.identifier, e.label)] : []) + e.children.flatMap(buttons)
        }
        func names(_ of: String) throws {
            let all = buttons(try app.snapshot())
            print("DEVICE names \(of): " + all.map { "\($0.0)=\($0.1)" }.joined(separator: " | "))
            for (id, label) in all { XCTAssertFalse(label.isEmpty || label == id, "\(of): \(id) has no name") }
            for c in "qwertyuiopasdfghjklzxcvbnm" { XCTAssertTrue(all.contains { $0.0 == "key-\(c)" }, "\(of): no \(c)") }
        }
        try names("letters")
        type("nihao")
        XCTAssertTrue(app.buttons["cand-1"].waitForExistence(timeout: 5))
        try names("candidates")
        app.buttons["key-space"].tap()
        if app.buttons["drop-predictions"].waitForExistence(timeout: 2) { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        try names("toolbar")
    }

    /// What a full `<input maxlength>` is left with after 「adn」 and Space, and a field with room beside it. Printed, not
    /// held: the fault is known.
    func testDeviceFullWebField() {
        for limit in ["maxlength=12", "maxlength=12", ""] {
            launch(["-webField", "page <input \(limit) value=olderwords12>"], methods: "keyboard-us,engine-pinyin")
            let web = app.webViews.textFields.firstMatch
            XCTAssertTrue(web.waitForExistence(timeout: 10))
            web.coordinate(withNormalizedOffset: CGVector(dx: 0.97, dy: 0.5)).tap()
            XCTAssertTrue(app.buttons["key-t"].waitForExistence(timeout: 5))
            sleep(1)
            type("adn")
            let seen = ["", "key-space", "key-backspace"].map { key -> String in
                if !key.isEmpty { app.buttons[key].tap() }
                usleep(700_000)
                return "\(web.value ?? "")"
            }
            print("DEVICE web field [\(limit)]: \(seen)")
            app.terminate()
        }
    }

    /// 完全访问 switched in Settings, as a user does: FULL_ACCESS (TEST_RUNNER_FULL_ACCESS) `on` or `off`.
    func testDeviceSwitchFullAccess() throws {
        let want = ProcessInfo.processInfo.environment["FULL_ACCESS"] ?? ""
        try XCTSkipUnless(["on", "off"].contains(want), "no FULL_ACCESS")
        let settings = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
        settings.terminate()
        settings.launch()
        // the page's title says it opened: a tap while the list still scrolls opens nothing
        func row(_ labels: [String], opens titles: [String]) {
            let named = NSPredicate(format: "label IN %@ OR label BEGINSWITH %@", labels, labels[0] + ",")
            let kinds = [settings.cells, settings.buttons, settings.staticTexts].map { $0.matching(named).firstMatch }
            let there = { kinds.first { $0.exists && $0.isHittable } }
            for _ in 0..<8 where there() == nil {
                sleep(1)
                if there() == nil { settings.swipeUp(velocity: .slow) }
            }
            let opened = { titles.contains { settings.navigationBars[$0].waitForExistence(timeout: 2) } }
            for kind in kinds where !opened() {
                if kind.exists, kind.isHittable { kind.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap() }
            }
            XCTAssertTrue(opened(), "no \(labels)\n\(settings.debugDescription)")
        }
        row(["General", "通用"], opens: ["General", "通用"])
        row(["Keyboard", "键盘"], opens: ["Keyboards", "Keyboard", "键盘"])
        // its row and its page have the last page's name in Chinese: known by the list's own Edit
        for one in [settings.cells, settings.buttons, settings.staticTexts].map({ $0.matching(NSPredicate(format: "label BEGINSWITH 'Keyboards' OR label BEGINSWITH '键盘'")).firstMatch })
        where !settings.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH '幽默输入法'")).firstMatch.waitForExistence(timeout: 3) {
            if one.exists { one.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap() }
        }
        let own = settings.cells["io.github.sraw.youmo.keyboard"]
        XCTAssertTrue(own.waitForExistence(timeout: 5), settings.debugDescription)
        own.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
        let access = settings.switches.matching(NSPredicate(format: "label CONTAINS 'Full Access' OR label CONTAINS '完全访问'")).firstMatch
        XCTAssertTrue(access.waitForExistence(timeout: 5), settings.debugDescription)
        if (access.value as? String == "1") != (want == "on") {
            access.coordinate(withNormalizedOffset: CGVector(dx: 0.93, dy: 0.5)).tap()
            let allow = settings.alerts.buttons.matching(NSPredicate(format: "label IN {'Allow', '允许'}")).firstMatch
            if want == "on", allow.waitForExistence(timeout: 5) { allow.tap() }
        }
        sleep(1)
        print("DEVICE full access: \(access.value ?? "")")
        XCTAssertEqual(access.value as? String, want == "on" ? "1" : "0")
        settings.terminate()
    }

    /// Without 完全访问: 你好 typed, and the buzz and sound asked for as with it.
    func testDeviceNoAccess() {
        launch()
        type("nihao")
        app.buttons["key-space"].tap()
        XCTAssertTrue(fieldText().hasSuffix("你好"), fieldText())
        app.terminate()
        testDeviceFeedback()
    }
}
#endif
