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
