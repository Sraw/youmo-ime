import XCTest

/// 我的双拼方案: what follows a sheet comes up once it is gone.
extension TypingUITests {
    private func alert(_ text: String) -> XCUIElement {
        app.alerts.containing(NSPredicate(format: "label CONTAINS %@", text)).firstMatch
    }

    private func answer(_ text: String, _ button: String) {
        XCTAssertTrue(alert(text).waitForExistence(timeout: 10), "no \(text)\n\(app.debugDescription)")
        app.alerts.buttons[button].firstMatch.tap()
    }

    // @Uat("SP-113", "SP-115", "SP-117", "SP-119", "SP-123")
    func testSchemesPage() {
        start(["-inputMethods", "engine-shuangpin,keyboard-us", "-engineOptions", "ShuangpinProfile=Xiaohe"])
        ensurePack(["-inputMethods", "engine-shuangpin,keyboard-us"])
        open("inputMethods")
        open("method-engine-shuangpin")
        open("schemes")
        // left by a run before
        deleteOwn()

        app.buttons["scheme-ready"].tap()
        // not by [open]: its scrolling would press a row, and the system answers an alert it does not expect
        let sogou = app.buttons["scheme-ready-Sogou"]
        XCTAssertTrue(sogou.waitForExistence(timeout: 10), app.debugDescription)
        sogou.tap()
        answer("「搜狗」加好了", "使用")
        step("54-scheme-in-use")

        for _ in 0..<5 where !more("Sogou").isHittable { app.swipeUp() }
        more("Sogou").tap()
        app.buttons["修改"].tap()
        let text = app.textViews["scheme-text"]
        XCTAssertTrue(text.waitForExistence(timeout: 5), app.debugDescription)
        text.coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.95)).tap()
        text.typeText("\nshi=i")
        app.buttons["scheme-done"].tap()
        answer("shi 的键不对", "好")

        toTop()
        app.buttons["scheme-paste"].tap()
        XCTAssertTrue(text.waitForExistence(timeout: 5), app.debugDescription)
        text.tap()
        text.typeText("ch=i")
        app.buttons["scheme-done"].tap()
        XCTAssertTrue(app.staticTexts["scheme-wrong"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual((text.value as? String)?.lowercased(), "ch=i", "what was typed stays")
        text.typeText(" zh=v sh=u ai=d an=j ang=h ao=c ei=w en=f eng=g er=r ia=x ian=m iang=l iao=n ie=p in=b ing=k iong=s iu=q "
            .replacingOccurrences(of: " ", with: "\n"))
        text.typeText("ong=s ou=z ua=x uai=k uan=r uang=l ue=t ui=v un=y uo=o ve=t v=v shi=ij".replacingOccurrences(of: " ", with: "\n"))
        app.buttons["scheme-done"].tap()
        XCTAssertTrue(app.buttons["scheme-导入"].waitForExistence(timeout: 10), app.debugDescription)
        step("55-scheme-preview")
        app.buttons["scheme-导入"].tap()
        answer("加好了，现在就用？", "以后再说")

        deleteOwn()
        for _ in 0..<5 { app.swipeUp() }
        XCTAssertFalse(more("Sogou").exists, "in use as it was deleted, it is gone for good")
    }

    // 「更多」 of one by its id, or the user's own by `own-`: SwiftUI gives it its header's identifier
    private func more(_ id: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH %@", "scheme-\(id)")).firstMatch
    }

    /// Those added, last on the page, deleted.
    private func deleteOwn() {
        for _ in 0..<5 { app.swipeUp() }
        for id in ["own-", "Sogou"] {
            let menu = more(id)
            guard menu.waitForExistence(timeout: 1) else { continue }
            menu.tap()
            app.buttons["删除"].firstMatch.tap()
            answer("它学到的顺序留着", "删除")
            XCTAssertTrue(menu.waitForNonExistence(timeout: 5), app.debugDescription)
        }
        toTop()
    }

    // not by [reveal]: its drags start on the rows that open a sheet
    private func toTop() {
        for _ in 0..<6 { app.swipeDown() }
        XCTAssertTrue(app.buttons["scheme-paste"].waitForExistence(timeout: 5), app.debugDescription)
    }
}
