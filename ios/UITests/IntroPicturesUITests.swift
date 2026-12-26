import XCTest

private var board: [CGFloat] = []

/// What the guide's and the intros' pictures are of, light and dark, for tools/intro-shots.py to cut out and draw the
/// swipes on. Not a check: run alone, by that script.
extension TypingUITests {
    func testIntroPictures() throws {
        guard ProcessInfo.processInfo.environment["INTRO_PICTURES"] != nil else { throw XCTSkip("the script's") }
        addSong()
        for look in ["light", "dark"] {
            launch(options: "key_drawing=StrokeFilter")
            type("shi")
            let q = app.buttons["key-w"], r = app.buttons["key-t"]
            swipe(q, to: r)
            picture("stroke_filter", look, [(centre(q), centre(r))])

            launch()
            type("uniuniuniu")
            XCTAssertTrue(app.buttons["cand-0"].label.hasPrefix("犇"), app.buttons["cand-0"].label)
            picture("chaizi", look)

            launch(methods: "engine-shuangpin,keyboard-us")
            app.buttons["key-shift"].tap()
            type("unqnqnq")
            XCTAssertTrue(app.buttons["cand-0"].label.hasPrefix("犇"), app.buttons["cand-0"].label)
            picture("sp_chaizi", look)

            launch()
            let (up, down) = (centre(app.buttons["key-q"]), centre(app.buttons["key-c"]))
            picture("swipe_keys", look, [(up, [up[0], up[1] - 30]), (down, [down[0], down[1] + 30])])

            launch()
            type("cangmangde")
            XCTAssertTrue(app.buttons["cand-1"].label.hasPrefix("苍茫的天涯"), app.buttons["cand-1"].label)
            picture("long_phrase", look)

            launch(options: "key_drawing=StrokeFilter")
            type("hao")
            app.buttons["expand"].tap()
            XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5))
            // what it says of its two sides goes by itself; drawn on the left, it comes back
            let list = app.collectionViews["expanded"]
            let from = list.coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.35)), by = CGVector(dx: -50, dy: 70)
            let at = [list.frame.minX + 0.4 * list.frame.width, list.frame.minY + 0.35 * list.frame.height]
            Thread.sleep(forTimeInterval: 2.5)
            from.press(forDuration: 0.05, thenDragTo: from.withOffset(by))
            Thread.sleep(forTimeInterval: 1)
            XCTAssertTrue(preedit.contains("丿"), preedit)
            picture("expanded_zones", look, [(at, [at[0] + by.dx, at[1] + by.dy])])
        }
    }

    private func addSong() {
        launch()
        open("settings-words")
        open("addedWords")
        app.buttons["addWord"].tap()
        fill("wordText", "苍茫的天涯是我的爱")
        pinyinFilled()
        done()
    }

    private func swipe(_ a: XCUIElement, to b: XCUIElement) {
        let middle = CGVector(dx: 0.5, dy: 0.5)
        a.coordinate(withNormalizedOffset: middle).press(forDuration: 0.05, thenDragTo: b.coordinate(withNormalizedOffset: middle))
    }

    private func centre(_ e: XCUIElement) -> [CGFloat] { [e.frame.midX, e.frame.midY] }

    private func picture(_ id: String, _ look: String, _ swipes: [([CGFloat], [CGFloat])] = []) {
        guard let dir = ProcessInfo.processInfo.environment["SHOTS_DIR"] else { return }
        // the board has no element of its own: its bar is over the keys, and the expanded page is as high
        let q = app.buttons["key-q"], space = app.buttons["key-space"]
        if q.exists { board = [q.frame.midY - 85, space.frame.maxY + 4] }
        let at: [String: Any] = ["width": app.frame.width, "board": board, "swipes": swipes.map { [$0.0, $0.1] }]
        try? JSONSerialization.data(withJSONObject: at).write(to: URL(fileURLWithPath: dir).appendingPathComponent("intro-\(id)-\(look).json"))
        step("intro-\(id)-\(look)")
    }
}
