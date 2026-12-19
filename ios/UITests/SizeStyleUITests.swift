import XCTest

/// 大小与样式 on the keyboard (height, paddings, candidates' size and readings, the first's block, key style) and
/// 单手模式 from ⋯.
extension TypingUITests {
    private func frame(_ key: String) -> CGRect { app.buttons["key-\(key)"].frame }

    private func waitFor(_ what: String, _ check: @escaping () -> Bool) {
        let e = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in check() }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [e], timeout: 5), .completed, "\(what): \(app.debugDescription)")
    }

    /// 键盘高度 taller and 紧凑, the side and bottom paddings: the keys where the settings put them.
    func testSizes() {
        launch()
        let plain = (q: frame("q"), space: frame("space"))
        step("s1-sizes-plain")
        launch(options: "keyboard_height_follow_theme=false,keyboard_height_percent=38")
        waitFor("taller keys") { self.frame("q").height > plain.q.height + 3 }
        step("s2-sizes-tall")
        launch(options: "keyboard_height_follow_theme=false,keyboard_height_percent=20")
        waitFor("紧凑's lower keys") { self.frame("q").height < plain.q.height - 3 }
        step("s3-sizes-compact")
        launch(options: "keyboard_side_padding_follow_theme=false,keyboard_side_padding=24,"
               + "keyboard_bottom_padding_follow_theme=false,keyboard_bottom_padding=20")
        waitFor("padded") {
            self.frame("q").minX >= plain.q.minX + 20 && self.frame("space").maxY <= plain.space.maxY - 16
        }
        step("s4-sizes-padded")
    }

    /// 候选字号 larger and 候选词注音 拼音: the candidates' line taller; 注音 and 首选词加底色, and key styles, drawn.
    func testCandidateLooks() {
        launch()
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        let plain = candidate("你好").frame
        launch(options: "candidate_text_size=28,CandidateReading=Pinyin")
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        let read = candidate("你好").frame
        XCTAssertGreaterThan(read.height, plain.height + 10, "a readings line and larger text")
        XCTAssertGreaterThan(read.width, plain.width, "larger text")
        step("s5-candidates-pinyin")
        launch(options: "CandidateReading=Zhuyin,candidate_first_block=true,code_row_style=Embedded,"
               + "key_border_choice=Off,key_h_spacing_choice=Loose,key_radius_choice=Round")
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertGreaterThan(candidate("你好").frame.width, plain.width + 10, "注音 beside each character")
        step("s6-candidates-zhuyin-block")
        candidate("你好").tap()
        waitFor("picked") { self.fieldText() == "你好" }
    }

    /// 候选栏最多显示几个词 4: no more than four candidates in view, each about a quarter of the bar, as 联想's × comes and
    /// the screen turns.
    func testBarCount() {
        defer { XCUIDevice.shared.orientation = .portrait }
        launch(["-allowLandscape", "YES"], options: "candidate_bar_count=Four")
        // one the words' scroll clips at its edge is not hittable
        func inView() -> [CGRect] {
            (0..<12).map { app.buttons["cand-\($0)"] }.filter { $0.exists && $0.isHittable }.map(\.frame)
        }
        func check(_ what: String) {
            for _ in 0..<25 where inView().count != 4 { Thread.sleep(forTimeInterval: 0.2) }
            XCTAssertEqual(inView().count, 4, "\(what): \(inView()) before the bar's buttons")
            let shown = inView(), bar = shown.last!.maxX - shown.first!.minX
            XCTAssertGreaterThan(shown.map(\.width).min()!, bar / 4 - 14, "\(what): a quarter each \(shown)")
        }
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        check("typing")
        step("s9-bar-count-four")
        candidate("你好").tap()
        if app.buttons["drop-predictions"].waitForExistence(timeout: 3) { waitFor("联想 at most four") { inView().count <= 4 } }
        step("s10-bar-count-predictions")
        XCUIDevice.shared.orientation = .landscapeLeft
        type("nihao")
        check("landscape")
        step("s11-bar-count-landscape")
    }

    /// 单手模式 from ⋯: the keys at the right, moved left, the whole width again; typing goes on.
    func testOneHanded() {
        launch()
        let whole = frame("q")
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-more"].tap()
        XCTAssertTrue(app.buttons["more-one_handed"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["more-one_handed"].tap()
        XCTAssertTrue(app.buttons["one-handed-exit"].waitForExistence(timeout: 5), app.debugDescription)
        waitFor("at the right, narrower") { self.frame("q").width < whole.width && self.frame("q").minX > whole.minX + 30 }
        step("s7-one-handed-right")
        app.buttons["one-handed-move"].tap()
        waitFor("at the left") { self.frame("q").minX <= whole.minX + 2 && self.frame("p").maxX < self.app.frame.maxX - 40 }
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        candidate("你好").tap()
        waitFor("typed one-handed") { self.fieldText() == "你好" }
        step("s8-one-handed-left")
        app.buttons["one-handed-exit"].tap()
        waitFor("the whole width") { abs(self.frame("q").width - whole.width) < 1 }
        XCTAssertFalse(app.buttons["one-handed-exit"].exists)
    }
}
