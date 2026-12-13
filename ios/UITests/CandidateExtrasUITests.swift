import XCTest

/// A held candidate's card, strokes on the expanded page, the sum worked out on the idle bar, Unicode input.
extension TypingUITests {
    private func any(_ id: String) -> XCUIElement { app.descendants(matching: .any).matching(identifier: id).firstMatch }

    private func holds(_ e: XCUIElement, _ format: String, _ note: String = "") {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: format), object: e)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed, "\(note) \(format): \(e.exists ? "\(e.value ?? "")" : "not there")")
    }

    private func seen(_ id: String, _ note: String = "") {
        XCTAssertTrue(any(id).waitForExistence(timeout: 5), "\(id) \(note)\n\(app.debugDescription)")
    }

    /// 你好 held: its line opens the word card, a character's row its card and ‹ back to the word; 上屏 types the word.
    func testWordCard() {
        launch()
        type("nihao")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let word = app.buttons["cand-0"].label
        app.buttons["cand-0"].press(forDuration: 0.8)
        seen("card-open", "the compact line")
        step("card-line")
        any("card-open").tap()
        seen("card-row-0", "the word card")
        step("card-word")
        any("card-row-0").tap()
        seen("card-char", "the first character's card")
        seen("card-back")
        step("card-char")
        any("card-back").tap()
        seen("card-row-0", "back at the word")
        any("card-commit").tap()
        holds(field, "value == '\(word)'", "上屏 typed the word")
        XCTAssertFalse(any("candidate-menu").exists)
    }

    /// The expanded page's bar: a tone keeps the candidates by it, ✕ brings them back, 单 lists lone characters; a tap picks.
    func testFilterBar() {
        launch()
        type("shi")
        XCTAssertTrue(app.buttons["expand"].waitForExistence(timeout: 5))
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-6"].waitForExistence(timeout: 5), app.debugDescription)
        let first = app.cells["expanded-0"].label, typed = preedit
        step("filter-bar")
        app.buttons["key-tone-4"].tap()
        let others = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
            self.app.cells["expanded-0"].exists && self.app.cells["expanded-0"].label != first
        }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [others], timeout: 5), .completed, "the list kept by 四声")
        XCTAssertTrue(preedit.hasPrefix(typed), preedit)
        XCTAssertEqual(fieldText(), "在这里打字", "nothing picked by the tone")
        app.buttons["key-clear"].tap()
        app.buttons["key-singles"].tap()
        // 单 as the engine answers
        holds(app.buttons["key-singles"], "label == '只列单字：开'", "单 once the engine lists lone characters")
        step("filter-bar-singles")
        let pick = app.cells["expanded-0"].label
        XCTAssertEqual(pick.count, 1, pick)
        app.cells["expanded-0"].tap()
        holds(field, "value == '\(pick)'", "a tap still picks")
    }

}
