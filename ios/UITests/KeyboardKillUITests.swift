import XCTest

/// The keyboard's process killed (SIGKILL, as jetsam does) while it is up: what was learned just before is kept, and
/// what was only on the bar is gone without reaching the field. sim-test.sh kills at the `*-kill-keyboard` steps.
extension TypingUITests {
    private func skipUnlessKilled() throws {
        try XCTSkipIf((ProcessInfo.processInfo.environment["SHOTS_DIR"] ?? "").isEmpty, "no SHOTS_DIR: nothing kills the keyboard at the steps")
    }

    /// The keyboard back in the field after the kill at the step just taken, a process other than [before].
    private func shownAfterKill(_ before: Int?, _ note: String) {
        // the system may bring it back by itself or leave the field without one: the globe as for any showing
        show(app.buttons["key-n"])
        let other = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in self.opened("preedit").first != before }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [other], timeout: 10), .completed, "\(note): still process \(before ?? -1)")
        XCTAssertEqual(preedit, "", note)
    }

    /// 后莫, further back for houmo (no other test types it), picked twice, and the process killed at once: the keyboard
    /// shown again offers it first.
    func testAWordLearnedJustBeforeAKillIsKept() throws {
        try skipUnlessKilled()
        launch()
        var before: Int?
        for time in 0..<2 {
            type("houmo")
            XCTAssertTrue(candidate("后莫").waitForExistence(timeout: 5), app.debugDescription)
            if time == 0 { XCTAssertNotEqual(app.buttons["cand-0"].label, "后莫", "first before it is learned") }
            before = opened("preedit").first
            candidate("后莫").tap()
        }
        step("kill-0-learned-kill-keyboard")
        shownAfterKill(before, "after the commit")
        wait("后莫后莫", "the field as it was")
        type("houmo")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertEqual(app.buttons["cand-0"].label, "后莫", "learned across the kill")
        // iOS made one controller more as the new process started, and dropped it unshown: nothing of it is left
        app.terminate()
        launch()
        XCTAssertEqual(Array(cameBack("after the kill").dropFirst().prefix(2)), [1, 1], "scenes and bars alive")
    }

    /// Killed with the code on the bar: the field has only what was committed, and typing goes on.
    func testAKillWithCodeOnTheBarLeavesTheFieldAsCommitted() throws {
        try skipUnlessKilled()
        launch()
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好")
        type("shijie")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let before = opened("preedit").first
        step("kill-1-composing-kill-keyboard")
        shownAfterKill(before, "with the code on the bar")
        wait("你好", "nothing of the code in the field")
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好你好", "typing goes on")
    }

    /// The keyboard up again (after a relaunch), and its Debug figures read off Backspace: the process, scenes and bars
    /// alive, the footprint's KB.
    @discardableResult
    func cameBack(_ note: String) -> [Int] {
        XCTAssertTrue(app.buttons["key-space"].waitForExistence(timeout: 10), "\(note): the keyboard did not come back")
        let value = app.buttons["key-backspace"].value as? String ?? ""
        let said = value.split(separator: " ").compactMap { Int($0) }
        XCTAssertEqual(said.count, 4, "\(note): [\(value)]")
        guard said.count == 4 else { return said }
        XCTAssertGreaterThan(said[3], 0, "\(note): no footprint")
        print("youmo: \(note): pid \(said[0]), \(said[1]) scenes, \(said[2]) bars, footprint \(said[3] / 1024) MB")
        return said
    }
}
