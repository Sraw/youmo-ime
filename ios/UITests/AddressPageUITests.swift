import XCTest

/// 通用输入 → 网址和邮箱: the app's page over the suffix lists and the book the keyboard learns into.
extension TypingUITests {
    /// A remembered address listed and forgotten; a suffix added, one swiped away, the list reset; the switch kept.
    func testAddressPage() {
        launch(["-testAddresses", "2\tzhang@qq.com"])
        open("settings-shared")
        // the keyboard's two beside it, which only this page writes
        XCTAssertTrue(app.switches["setting-auto_pairs"].firstMatch.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.switches["setting-calculation_replaces_sum"].firstMatch.exists, app.debugDescription)
        open("setting-addresses")
        let zhang = app.buttons["addressRemembered-zhang@qq.com"]
        XCTAssertTrue(zhang.waitForExistence(timeout: 10), app.debugDescription)
        step("51-address-page")
        zhang.tap()
        app.alerts.buttons["删除"].tap()
        XCTAssertTrue(zhang.waitForNonExistence(timeout: 5), app.debugDescription)
        // what the keyboard learned since the seed (an earlier test's field ending) goes with 全部清空
        let all = app.buttons["addressForgetAll"]
        if all.exists {
            all.tap()
            XCTAssertTrue(app.alerts.staticTexts.containing(NSPredicate(format: "label BEGINSWITH '删掉记住的全部'")).firstMatch.exists)
            app.alerts.buttons["删除"].tap()
        }
        XCTAssertTrue(app.staticTexts["addressNone"].waitForExistence(timeout: 5), app.debugDescription)

        turn("addressRemember", false)
        back()
        open("setting-addresses")
        XCTAssertEqual(app.switches["addressRemember"].firstMatch.value as? String, "0")
        turn("addressRemember", true)

        open("addressEmail")
        let qq = app.staticTexts["suffix-qq.com"]
        XCTAssertTrue(qq.waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["suffixAdd"].tap()
        let field = app.alerts.textFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5), app.debugDescription)
        field.typeText("@Company.com")
        app.alerts.buttons["确定"].tap()
        XCTAssertTrue(app.staticTexts["suffix-company.com"].waitForExistence(timeout: 5), app.debugDescription)
        let delete = {
            qq.swipeLeft()
            self.app.buttons["Delete"].exists ? self.app.buttons["Delete"].tap() : self.app.buttons["删除"].tap()
            XCTAssertTrue(qq.waitForNonExistence(timeout: 5), self.app.debugDescription)
        }
        delete()
        // 已移除 · 撤销, as Android's snackbar: put back where it was
        let undo = app.buttons["suffixUndo"]
        XCTAssertTrue(undo.waitForExistence(timeout: 2) && app.staticTexts["已移除 @qq.com"].exists, app.debugDescription)
        undo.tap()
        XCTAssertTrue(qq.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertLessThan(qq.frame.minY, app.staticTexts["suffix-163.com"].frame.minY)
        XCTAssertTrue(undo.waitForNonExistence(timeout: 2))
        delete()
        // after the undo's checks: the screenshot outlasts the bar's 4 s
        step("52-address-suffixes")
        back()
        let email = app.buttons["addressEmail"].firstMatch
        XCTAssertTrue(email.label.contains("@163.com") && email.label.contains("@company.com") && !email.label.contains("@qq.com"),
                      email.label)

        open("addressEmail")
        app.buttons["suffixMore"].tap()
        app.buttons["suffixReset"].tap()
        app.alerts.buttons["确定"].tap()
        XCTAssertTrue(app.staticTexts["suffix-qq.com"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(app.staticTexts["suffix-company.com"].exists)
        back()
        back()
        back()
    }
}
