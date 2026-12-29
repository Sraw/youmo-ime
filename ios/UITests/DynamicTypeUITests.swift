import XCTest

/// The largest text size (Dynamic Type's accessibility XXXL, set by sim-test.sh at the `*-text-huge` step): 开始使用,
/// the settings pages and the keyboard's keys and candidates all still reachable.
extension TypingUITests {
    private func hittable(_ id: String, _ note: String = "") {
        let e = app.descendants(matching: .any)[id].firstMatch
        // a page is several times as long at this size
        for _ in 0..<4 where !(e.exists && e.isHittable) { reveal(e) }
        XCTAssertTrue(e.exists && e.isHittable, "\(id) \(note)\n\(app.debugDescription)")
    }

    private func backPage() { app.navigationBars.buttons.firstMatch.tap() }

    func testHugeText() {
        step("dt-0-text-huge")
        addTeardownBlock { self.step("dt-9-text-normal") }
        start(["-newUser", "YES"], setUp: false)
        XCTAssertTrue(app.descendants(matching: .any)["setup-step-1"].firstMatch.waitForExistence(timeout: 10), app.debugDescription)
        for id in ["setup-step-1", "setup-settings", "setup-step-3"] { hittable(id, "on 开始使用") }
        step("dt-1-setup")
        app.terminate()

        launch()
        for k in ["q", "p", "n", "shift", "backspace", "symbols", "lang", "space", "enter"] { hittable("key-\(k)", "on the keyboard") }
        type("shi")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        for id in ["cand-0", "expand"] { hittable(id, "on the bar") }
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.cells["expanded-0"].isHittable)
        step("dt-2-expanded")
        app.buttons["expand"].tap()
        app.buttons["key-space"].tap()

        // its row is as high as half the screen: XCTest calls it hittable with its middle under the keyboard
        let row = app.descendants(matching: .any)["settings-shared"].firstMatch
        reveal(row)
        for _ in 0..<3 where row.frame.midY > app.frame.height * 0.45 {
            app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.45))
                .press(forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.25)))
        }
        open("settings-shared")
        XCTAssertTrue(app.navigationBars["通用输入"].waitForExistence(timeout: 5))
        hittable("setting-Prediction", "on 通用输入")
        hittable("setting-Fuzzy", "on 通用输入")
        open("setting-Fuzzy")
        hittable("setting-Fuzzy/L_N", "on 模糊音")
        step("dt-3-fuzzy")
        // 模糊音 unfolds in the page: one back to the first page
        backPage()
        open("settings-words")
        open("clipboardPage")
        for id in ["setting-clipboard_enable", "clipAdd"] { hittable(id, "on 剪贴板") }
        app.buttons["clipAdd"].tap()
        XCTAssertTrue(app.descendants(matching: .any)["clipText"].firstMatch.waitForExistence(timeout: 5))
        hittable("editorOK", "in the half sheet")
        step("dt-4-clip-editor")
    }
}
