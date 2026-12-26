import XCTest

/// What a user gets from the App Store: a Release build without the tests' hooks, the text pack in it, nothing imported
/// (sim-test.sh's `fresh`, after `RELEASE_HOOKS=off TEXT_PACK=… CONFIGURATION=Release build.sh app`).
final class FreshInstallUITests: XCTestCase {
    private let app = XCUIApplication()

    override func setUp() { continueAfterFailure = false }

    private func opens(first: Bool) {
        app.launch()
        // the first opening's guide, left here; the second opening has none
        if first {
            XCTAssertTrue(app.staticTexts["欢迎使用幽默输入法"].waitForExistence(timeout: 10), app.debugDescription)
            app.buttons["guide-skip"].tap()
        }
        let status = app.staticTexts["packStatus"]
        XCTAssertTrue(status.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertFalse(app.buttons["guide-next"].exists)
        XCTAssertTrue(status.label.hasPrefix("自带 v"), status.label)
        XCTAssertFalse(app.buttons["deletePack"].exists)
        let field = app.descendants(matching: .any)["field"].firstMatch
        field.tap()
        for _ in 0..<4 {
            if app.buttons["key-n"].waitForExistence(timeout: 5) { break }
            let globe = ["Next keyboard", "下一个键盘"].map { app.buttons[$0] }.first { $0.exists }
            if let globe { globe.tap() } else { field.tap() }
        }
        XCTAssertTrue(app.buttons["key-n"].exists, app.debugDescription)
    }

    private func typesASentence() {
        for c in "jintiantianqihenhao" { app.buttons["key-\(c)"].tap() }
        let first = app.buttons["cand-0"]
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label == '今天天气很好'"), object: first)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 10), .completed, app.debugDescription)
        app.buttons["key-space"].tap()
        let field = app.descendants(matching: .any)["field"].firstMatch
        XCTAssertEqual(field.value as? String, "今天天气很好")
    }

    func testWithoutFullAccess() {
        opens(first: true)
        XCTAssertTrue(app.staticTexts["notice"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.staticTexts["notice"].label.contains("不学新词"), app.staticTexts["notice"].label)
        // the keyboard's coming up reaches the app without 完全访问
        for (n, title) in [(1, "添加键盘"), (3, "试打字")] {
            let step = app.descendants(matching: .any)["setup-step-\(n)"].firstMatch
            let ticked = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label == %@", "第 \(n) 步，\(title)，已完成"), object: step)
            XCTAssertEqual(XCTWaiter.wait(for: [ticked], timeout: 5), .completed, step.label)
        }
        shot("fresh-no-access")
        typesASentence()
        shot("fresh-no-access-typed")
    }

    /// After testWithoutFullAccess, the app not opened since its keyboard first came up.
    func testWithFullAccess() {
        opens(first: false)
        XCTAssertTrue(app.descendants(matching: .any)["setup-done"].firstMatch.exists, "the steps folded")
        XCTAssertFalse(app.staticTexts["notice"].waitForExistence(timeout: 2))
        typesASentence()
        shot("fresh-access-typed")
    }

    private func shot(_ name: String) {
        let a = XCTAttachment(screenshot: app.screenshot())
        a.name = name
        a.lifetime = .keepAlways
        add(a)
    }
}
