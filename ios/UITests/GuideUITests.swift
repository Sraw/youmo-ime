import XCTest

/// The first-run guide, a version's intro over the first page, and the intros under 关于.
extension TypingUITests {
    private var next: XCUIElement { app.buttons["guide-next"] }

    private func titled(_ title: String) {
        XCTAssertTrue(app.staticTexts[title].waitForExistence(timeout: 5), "\(title)\n\(app.debugDescription)")
    }

    // @Uat("GD-18", "SET-01")
    func testGuideOfANewInstall() {
        XCUIDevice.shared.orientation = .portrait
        start(["-guide", "NEW", "-inputMethods", "engine-pinyin,keyboard-us", "-pinyinKeyboard", "Full"], setUp: false)
        titled("欢迎使用幽默输入法")
        XCTAssertFalse(app.buttons["guide-back"].exists)
        XCTAssertFalse(app.staticTexts["packStatus"].exists, "what is under it is not read out")
        looks("guide-1-welcome")
        next.tap()
        titled("添加键盘")
        XCTAssertTrue(app.staticTexts["fullAccessWhy"].label.contains("不开也能打字"))
        looks("guide-2-enable")
        next.tap()
        titled("选中文输入法")
        let pinyin = app.buttons["guide-engine-pinyin"], shuangpin = app.buttons["guide-engine-shuangpin"]
        XCTAssertEqual(pinyin.value as? String, "已选，第 1 个")
        shuangpin.tap()
        XCTAssertEqual(shuangpin.value as? String, "已选，第 2 个")
        pinyin.tap()
        XCTAssertEqual(shuangpin.value as? String, "已选，第 1 个")
        looks("guide-3-methods")
        // a finger across writes them as the button does
        app.swipeLeft()
        titled("笔画/声调筛选")
        XCTAssertTrue(app.images["guide-picture"].exists)
        looks("guide-4-stroke")
        next.tap()
        titled("拆字")
        XCTAssertTrue(app.staticTexts["guide-body"].label.contains("⇧U"), "双拼's way")
        looks("guide-5-chaizi")
        next.tap()
        titled("上滑和下滑")
        XCTAssertTrue(app.staticTexts["guide-not-ready"].exists)
        looks("guide-6-swipes")
        next.tap()
        app.swipeUp()
        app.buttons["inputMethods"].tap()
        XCTAssertTrue(app.buttons["method-engine-shuangpin"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(app.buttons["method-engine-pinyin"].exists, "the page reads what the guide wrote")
    }

    /// A real backup restored on the page before the ticks, which were touched: 选中文输入法 is the list as restored, the
    /// backup's and then the phone's 五笔, without what was only ticked.
    func testGuideRestoresABackup() {
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("app/src/test/resources/backups/xplat/harmony-0.7.2.youmobackup")
        start(["-guide", "NEW", "-inputMethods", "engine-wubi,keyboard-us", "-pinyinKeyboard", "Full", "-testBackup", file.path], setUp: false)
        next.tap()
        titled("添加键盘")
        next.tap()
        titled("选中文输入法")
        app.buttons["guide-engine-shuangpin"].tap()
        app.buttons["guide-back"].tap()
        titled("添加键盘")
        for _ in 0..<4 where !app.buttons["guide-restore"].isHittable { app.swipeUp() }
        app.buttons["guide-restore"].tap()
        XCTAssertTrue(app.buttons["backup-restore"].waitForExistence(timeout: 30), app.debugDescription)
        app.buttons["backup-restore"].tap()
        let said = app.alerts.staticTexts.matching(NSPredicate(format: "label BEGINSWITH '已恢复'")).firstMatch
        XCTAssertTrue(said.waitForExistence(timeout: 60), app.debugDescription)
        app.alerts.buttons["好"].tap()
        titled("添加键盘")
        next.tap()
        titled("选中文输入法")
        XCTAssertEqual(app.buttons["guide-engine-pinyin"].value as? String, "已选，第 1 个")
        XCTAssertEqual(app.buttons["guide-engine-wubi"].value as? String, "已选，第 2 个")
        XCTAssertFalse((app.buttons["guide-engine-shuangpin"].value as? String ?? "").hasPrefix("已选"))
    }

    // @Uat("GD-13")
    func testIntroAfterAnUpdateAndFromAbout() {
        start(["-guide", "OLD", "-inputMethods", "engine-pinyin,keyboard-us"])
        titled("展开候选分左右")
        XCTAssertTrue(app.switches["guide-never"].exists)
        step("intro-080")
        next.tap()
        XCTAssertTrue(app.staticTexts["packStatus"].waitForExistence(timeout: 5))
        for _ in 0..<6 where !app.buttons["about"].isHittable { app.swipeUp() }
        app.buttons["about"].tap()
        let intros = app.buttons["version_intros"]
        XCTAssertTrue(intros.waitForExistence(timeout: 5))
        for _ in 0..<4 where !intros.isHittable { app.swipeUp() }
        intros.tap()
        app.buttons["intro-0.7.0"].tap()
        titled("长句联想")
        step("intro-070")
        for _ in 0..<2 { next.tap() }
        titled("九键、14 键、18 键也能拆字")
        XCTAssertFalse(app.switches["guide-never"].exists)
        next.tap()
        XCTAssertTrue(app.buttons["intro-0.7.0"].waitForExistence(timeout: 5))
    }

    // @Uat("GD-17")
    func testGuideInTheLargestText() {
        XCUIDevice.shared.orientation = .portrait
        start(["-guide", "NEW", "-inputMethods", "engine-pinyin,keyboard-us", "-pinyinKeyboard", "Full"], setUp: false)
        step("guide-big-0-text-huge")
        defer { step("guide-big-9-text-normal") }
        for (i, page) in ["欢迎使用幽默输入法", "添加键盘", "选中文输入法", "笔画/声调筛选", "拆字", "上滑和下滑"].enumerated() {
            titled(page)
            XCTAssertTrue(next.isHittable, page)
            step("guide-big-\(i + 1)")
            next.tap()
        }
        XCTAssertFalse(next.waitForExistence(timeout: 1))
    }

    private func looks(_ name: String) {
        step("\(name)-dark")
        step("\(name)-light")
    }

    /// Turned: the picture beside the words, the page kept.
    func testGuideTurned() {
        defer { XCUIDevice.shared.orientation = .portrait }
        start(["-guide", "NEW", "-inputMethods", "engine-pinyin,keyboard-us", "-pinyinKeyboard", "Full"])
        for _ in 0..<3 { next.tap() }
        titled("笔画/声调筛选")
        XCUIDevice.shared.orientation = .landscapeLeft
        let picture = app.images["guide-picture"], body = app.staticTexts["guide-body"]
        let beside = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in picture.frame.maxX <= body.frame.minX }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [beside], timeout: 5), .completed)
        XCTAssertTrue(next.isHittable)
        step("guide-landscape")
    }
}
