import XCTest

/// The themes' page's ⋯, 关于 and 开发者, and the app on its side.
extension TypingUITests {
    private func any(_ id: String) -> XCUIElement { app.descendants(matching: .any)[id].firstMatch }

    // @Uat("ST-670")
    func testThemeInformation() throws {
        let dir = try XCTUnwrap(ProcessInfo.processInfo.environment["THEMES_DIR"])
        XCUIDevice.shared.orientation = .portrait
        start(["-importTheme", "\(dir)/picture.theme"])
        XCTAssertTrue(app.buttons["themeImport"].waitForExistence(timeout: 60), app.debugDescription)
        XCTAssertTrue(any("themePicture").exists, app.debugDescription)
        XCTAssertFalse(app.switches["themeLayouts"].exists, "a theme with no layouts asks of none")
        step("p95-import")
        step("p95-import-dark")
        step("p95-import-light")
        app.buttons["themeImport"].tap()
        open("themes")
        let more = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'theme-more-user:'"))
        XCTAssertTrue(more.firstMatch.waitForExistence(timeout: 10), app.debugDescription)
        reveal(more.firstMatch)
        step("p95-themes")
        step("p95-themes-dark")
        XCUIDevice.shared.orientation = .landscapeLeft
        defer { XCUIDevice.shared.orientation = .portrait }
        reveal(more.firstMatch)
        step("p95-themes-turned-dark")
        step("p95-themes-turned-light")
        XCUIDevice.shared.orientation = .portrait
        reveal(more.firstMatch)
        XCTAssertFalse(app.buttons["theme-more-pixel"].exists, "a built-in theme has nothing to delete")
        more.firstMatch.tap()
        XCTAssertTrue(app.buttons["导出"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["信息"].tap()
        XCTAssertTrue(app.staticTexts["themeInfo"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.staticTexts["themeInfo"].label.contains("主题格式"), app.staticTexts["themeInfo"].label)
        XCTAssertTrue(any("themePicture").exists)
        step("p95-info")
        step("p95-info-dark")
        step("p95-info-light")
        app.buttons["themeInfoDone"].tap()
        more.firstMatch.tap()
        app.buttons["删除"].tap()
        app.buttons["confirmDeleteTheme"].firstMatch.tap()
        XCTAssertTrue(more.firstMatch.waitForNonExistence(timeout: 10))
    }

    // @Uat("ST-29", "ST-672")
    func testDeveloperPage() {
        start(["-daysLater", "0"])
        XCTAssertTrue(any("inputMethods").waitForExistence(timeout: 10))
        XCTAssertFalse(any("data-outdated").exists)
        app.terminate()
        start(["-daysLater", "400"])
        XCTAssertTrue(any("data-outdated").waitForExistence(timeout: 10), app.debugDescription)
        step("p98-outdated")
        open("about")
        XCTAssertTrue(any("about-data").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(any("about-data").label.contains("words-"), any("about-data").label)
        for id in ["about-commit-time", "about-commit"] {
            reveal(any(id))
            XCTAssertTrue(any(id).exists, id)
        }
        step("p98-about")
        step("p98-about-dark")
        step("p98-about-light")
        open("developer")
        XCTAssertTrue(any("dev-panics").waitForExistence(timeout: 5), app.debugDescription)
        step("p99-developer")
        step("p99-developer-dark")
        step("p99-developer-text-huge")
        step("p99-developer-text-normal")
        step("p99-developer-light")
        open("dev-logs")
        let started = app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'app started'")).firstMatch
        XCTAssertTrue(started.waitForExistence(timeout: 5), app.debugDescription)
        step("p99-logs")
        app.buttons["log-clear"].tap()
        XCTAssertTrue(started.waitForNonExistence(timeout: 5))
    }

    // @Uat("ST-671")
    func testTheAppTurned() {
        start([])
        XCTAssertTrue(any("inputMethods").waitForExistence(timeout: 10))
        XCUIDevice.shared.orientation = .landscapeLeft
        defer { XCUIDevice.shared.orientation = .portrait }
        let turned = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in self.app.frame.width > self.app.frame.height }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [turned], timeout: 10), .completed, "upright still")
        step("p100-home")
        open("about")
        XCTAssertTrue(any("about-version").waitForExistence(timeout: 5))
        step("p98-about-turned")
        step("p98-about-turned-dark")
        reveal(any("developer"))
        open("developer")
        XCTAssertTrue(any("dev-logs").waitForExistence(timeout: 5))
        step("p99-developer-turned-dark")
        step("p99-developer-turned-light")
        for _ in 0..<2 { app.navigationBars.buttons.firstMatch.tap() }
        reveal(any("themes"), up: true)
        open("themes")
        open("settings-look")
        let preview = any("sizePreview")
        XCTAssertTrue(preview.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertLessThan(preview.frame.maxX, app.frame.width * 0.6, "beside the rows, which would have no room under it")
        step("p100-sizes")
        // the page's place is kept as the phone is turned back with it open
        let low = any("setting-key_radius_choice")
        reveal(low)
        XCTAssertTrue(low.isHittable, app.debugDescription)
        XCUIDevice.shared.orientation = .portrait
        let upright = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in self.app.frame.width < self.app.frame.height }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [upright], timeout: 10), .completed)
        XCTAssertTrue(low.waitForExistence(timeout: 5) && low.isHittable, "scrolled back to the top\n\(app.debugDescription)")
    }
}
