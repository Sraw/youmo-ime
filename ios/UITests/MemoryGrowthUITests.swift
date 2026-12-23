import XCTest

/// Whether the keyboard's footprint levels off: GROWTH (TEST_RUNNER_GROWTH) rounds of one thing in one process, each alone
/// in a run, as an install gives a new process. Printed, not held.
extension TypingUITests {
    func barButton(_ id: String) {
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        app.buttons[id].tap()
    }

    func lettersAgain(_ back: [String]) {
        for id in back where !app.buttons["key-n"].exists && app.buttons[id].exists { app.buttons[id].tap() }
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), app.debugDescription)
    }

    private func rounds() throws -> Int {
        let n = Int(ProcessInfo.processInfo.environment["GROWTH"] ?? "") ?? 0
        try XCTSkipUnless(n > 0, "no GROWTH")
        return n
    }

    /// The process, scenes, bars and the footprint's KB; Shift builds the scene, and what its Backspace says, anew.
    @discardableResult
    private func weighed(_ what: String, _ first: [Int]? = nil) -> [Int] {
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        for _ in 0..<2 { app.buttons["key-shift"].tap() }
        let said = (app.buttons["key-backspace"].value as? String ?? "").split(separator: " ").compactMap { Int($0) }
        print("GROWTH \(what): \(said)")
        XCTAssertEqual(said.count, 4, what)
        if let first { XCTAssertEqual(said.first, first.first, "\(what): the keyboard's process ended") }
        return said
    }

    private func sentence(_ s: String) {
        type(s)
        app.buttons["key-space"].tap()
    }

    /// Each round is 25 showings; nothing asked of the screen meanwhile, as each question costs the keyboard memory too.
    func testGrowthShowings() throws {
        let n = try rounds()
        launch(level: "HIGH", ["-showings", "25"])
        sentence("nihao")
        let first = weighed("showings 0")
        for i in 1...n {
            app.buttons["showAgain"].tap()
            Thread.sleep(forTimeInterval: 25 * 2.6 + 3)
            XCTAssertTrue(app.buttons["key-shift"].waitForExistence(timeout: 30))
            weighed("showings \(i * 25)", first)
        }
    }

    /// The control: as many questions as [testGrowthShowings] asks, the keyboard up all along.
    func testGrowthStill() throws {
        let n = try rounds()
        launch(level: "HIGH")
        sentence("nihao")
        let first = weighed("still 0")
        for i in 1...n {
            Thread.sleep(forTimeInterval: 5)
            for _ in 0..<5 { weighed("still \(i)", first) }
        }
    }

    func testGrowthTyping() throws {
        let n = try rounds()
        launch(level: "HIGH")
        sentence("nihao")
        let first = weighed("typing 0")
        let all = ["woxiangchifanle", "jintiantianqizhenbucuo", "womenmingtianyiqiqukandianying", "zhegewentihaimeiyoujiejue",
                   "xiawukaihuitaolunxinfangan", "zhoumoquhaibianwanba"]
        for i in 1...n {
            for s in all { sentence(s) }
            weighed("typing \(i * all.count) sentences", first)
        }
    }

    func testGrowthSwitching() throws {
        let n = try rounds()
        launch(level: "HIGH", methods: "engine-pinyin,engine-wubi,keyboard-us")
        sentence("nihao")
        let first = weighed("switching 0")
        for i in 1...n {
            for _ in 0..<5 {
                for _ in 0..<3 {
                    app.buttons["key-lang"].tap()
                    sentence(method == "五笔" ? "wq" : "ni")
                }
            }
            weighed("switching \(i * 15)", first)
        }
    }

    /// 符号, 表情 and 剪贴板 opened and closed, four of each a round.
    func testGrowthPanels() throws {
        let n = try rounds()
        launch(level: "HIGH")
        sentence("nihao")
        let first = weighed("panels 0")
        for i in 1...n {
            for _ in 0..<4 {
                app.buttons["key-symbols"].tap()
                XCTAssertTrue(app.buttons["category-math"].waitForExistence(timeout: 5))
                app.buttons["category-math"].tap()
                app.scrollViews["symbols"].swipeUp(velocity: .fast)
                app.buttons["key-back"].tap()
                lettersAgain(["key-back"])
                barButton("bar-emoji")
                sleep(1)
                lettersAgain(["key-back"])
                barButton("bar-clipboard")
                XCTAssertTrue(app.buttons["clip-back"].waitForExistence(timeout: 10), app.debugDescription)
                app.buttons["clip-back"].tap()
                lettersAgain(["clip-back"])
            }
            weighed("panels \(i * 12)", first)
        }
    }
}
