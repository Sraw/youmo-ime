import UIKit
import XCTest

/// What the keyboard shows of variables, kept current while it is seen, and typed as it is when chosen.
final class VariablesHarnessTests: HarnessCase {
    private var live: LiveVariables { h.controller.keys.live }

    private func now(_ template: String) -> String { LiveVariables.filled(template) }

    /// On to [part] of a second.
    private func onto(_ part: Double) {
        let into = KeyClock.date().timeIntervalSince1970.truncatingRemainder(dividingBy: 1)
        h.advance((part - into + 1).truncatingRemainder(dividingBy: 1))
    }

    // the engine's clock is the system's
    private func realWait(_ s: TimeInterval) { Thread.sleep(forTimeInterval: s) }

    private func quick(_ all: [(String, String, Bool)]) throws {
        let book = QuickPhrases(host: try XCTUnwrap(ClipStore.host))
        for (key, content, variables) in all {
            let p = QuickPhrase(key: key, content: content, note: "", folder: "", variables: variables)
            XCTAssertTrue(try book.put(old: nil, phrase: p, now: ClipStore.now))
        }
        h.controller.panels.act("quick_input")
        h.advance(0.3)
    }

    private func face(_ id: String) throws -> CandidateFace { try XCTUnwrap(h.find(id) as? CandidateFace, app.debugDescription) }

    // @Uat("KB-540")
    func testNoTimerWithoutAVariableInSight() throws {
        try launch(options: "key_swipes=full/a.up\ttext:$second\\nfull/s.up\tvtext:$$5")
        type("ni")
        h.advance(600)
        XCTAssertFalse(live.waits)
        XCTAssertEqual(live.wakeups, 0)

        try launch(options: "key_swipes=full/a.up\tvtext:$minute")
        XCTAssertTrue(live.waits)
        let from = live.wakeups
        h.advance(600)
        XCTAssertEqual(live.wakeups - from, 10, "once a minute")
        app.buttons["key-numbers"].tap()
        XCTAssertFalse(live.waits, "a board without it")
        app.buttons["key-back"].tap()
        XCTAssertTrue(live.waits)
        let before = live.wakeups, unseen = live
        h.hide()
        h.advance(600)
        XCTAssertEqual(unseen.wakeups, before, "hidden")
        XCTAssertFalse(unseen.waits)
    }

    // @Uat("KB-541")
    func testOnlyTheKeyOfVariablesIsDrawnAgain() throws {
        try launch(options: "key_swipes=full/a.up\tvtext:$minute:$second\\nfull/s.up\ttext:晚安")
        let keys = h.controller.keys
        XCTAssertEqual(keys.cornersTurned, [])
        onto(0.5)
        let from = keys.cornersTurned.count
        h.advance(3)
        XCTAssertEqual(Array(keys.cornersTurned.dropFirst(from)), ["full/a", "full/a", "full/a"])
        // swiped, the moment's
        onto(0.8)
        let a = at("a")
        let later = KeyClock.date().addingTimeInterval(0.35)
        h.drag(from: a, to: CGPoint(x: a.x, y: a.y - 40), hold: 0.05, move: 0.05, after: 0.25)
        XCTAssertEqual(fieldText(), fillIn(template: "$minute:$second", clock: clockNow(later)))
    }

    // @Uat("KB-542")
    func testAPopupsItemTurnsWhereItIsAndTypesTheMoments() throws {
        try launch(options: "key_lists=@3\\nfull/k\tset\t*\tv|$minute:$second\t|k")
        let k = at("k")
        onto(0.1)
        var seen: [[String]] = []
        for wait in [0.7, 1.7] { _ = KeyClock.after(wait) { seen.append(self.h.controller.keys.touches.shownPopup?.labels ?? []) } }
        let end = KeyClock.date().addingTimeInterval(2)
        h.touches([[(k.x, k.y, 0), (k.x, k.y, 2)]])
        XCTAssertEqual(seen.map(\.count), [2, 2])
        XCTAssertNotEqual(seen[0][0], seen[1][0])
        XCTAssertEqual(seen[0][1], seen[1][1])
        XCTAssertEqual(fieldText(), fillIn(template: "$minute:$second", clock: clockNow(end)))
    }

    /// The item turns under a finger, which picks it still; it goes only as fast as what is in sight.
    // @Uat("KB-542")
    func testAColumnsItemTurnsUnderAFinger() throws {
        try launch(options: "scroll_lists=@2\\nnumber\tv|$minute:$second\tt|%\tt|+\tt|-\tt|a\tt|b\tt|c\tt|d")
        app.buttons["key-numbers"].tap()
        let item = app.buttons["scroll-$minute:$second"]
        XCTAssertEqual(item.label, now("$minute:$second"))
        onto(0.9)
        let was = item.label
        item.press(forDuration: 0.2)
        XCTAssertNotEqual(item.label, was)
        XCTAssertEqual(fieldText(), item.label)
        let list = try XCTUnwrap((h.find("scroll-%") as? UIView)?.superview as? SlotList)
        list.row = 4
        h.settle()
        let from = live.wakeups
        h.advance(5)
        XCTAssertEqual(live.wakeups, from, "scrolled out of sight")
        list.row = 0
        h.settle()
        XCTAssertEqual(item.label, now("$minute:$second"), "seen again, the moment's")
    }

    // @Uat("QU-340", "QU-341")
    func testACandidateKeepsItsRoomAndTypesTheMoments() throws {
        try launch()
        try quick([("sj", "$second", true), ("sj", "共 $5 $second", false)])
        type("sj")
        XCTAssertTrue(candidate("共 $5 $second").exists, "as it is without the tick")
        XCTAssertTrue(live.waits, "from the first, not once something lays the bar out again")
        let at = try XCTUnwrap((0..<4).first { app.buttons["cand-\($0)"].label.count == 2 })
        let face = try self.face("cand-\(at)")
        let listed = try XCTUnwrap(face.accessibilityLabel), frame = face.frame
        realWait(1.1)
        h.advance(1.1)
        XCTAssertTrue(try self.face("cand-\(at)") === face, "drawn again, not made again")
        XCTAssertNotEqual(face.accessibilityLabel, listed)
        XCTAssertEqual(face.frame, frame)
        let shown = face.accessibilityLabel
        realWait(1.1)
        app.buttons["cand-\(at)"].tap()
        XCTAssertNotEqual(fieldText(), listed)
        XCTAssertNotEqual(fieldText(), shown, "the moment's, not the one drawn")
        XCTAssertEqual(fieldText().count, 2)
        XCTAssertFalse(live.waits)
    }

    // @Uat("QU-340")
    func testAHeldPhraseIsCopiedAsItIsThen() throws {
        try launch()
        try quick([("sj", "$minute:$second", true)])
        let at = try XCTUnwrap((0..<4).first { app.buttons["cand-\($0)"].label.count == 5 })
        let listed = app.buttons["cand-\(at)"].label
        app.buttons["cand-\(at)"].press(forDuration: 0.6)
        XCTAssertTrue(app.buttons["menu-复制"].waitForExistence(timeout: 5), app.debugDescription)
        realWait(1.1)
        app.buttons["menu-复制"].tap()
        let copied = try XCTUnwrap(UIPasteboard.general.string)
        XCTAssertEqual(copied.count, 5, copied)
        XCTAssertNotEqual(copied, listed)
        XCTAssertFalse(copied.contains("$"))
    }

    // @Uat("QU-341")
    func testTheListsRowsTurn() throws {
        try launch()
        h.settings.set(true, forKey: KeyboardPanels.quickListKey)
        try quick([("sj", "$second", true)])
        func table(_ v: UIView) -> UITableView? { v as? UITableView ?? v.subviews.lazy.compactMap(table).first }
        let list = try XCTUnwrap(h.find("quick-list").flatMap { $0 as? UIView }.flatMap(table))
        h.until { live.waits }
        XCTAssertTrue(live.waits)
        let cell = try XCTUnwrap(list.cellForRow(at: IndexPath(row: 0, section: 0)))
        let text = { (cell.contentConfiguration as? UIListContentConfiguration)?.text }
        let was = text()
        realWait(1.1)
        h.advance(1.1)
        XCTAssertNotEqual(text(), was)
        app.buttons["quick-list-back"].tap()
        XCTAssertTrue(live.waits, "the bar has it now")
        app.buttons["key-backspace"].tap()
        XCTAssertFalse(live.waits, "quick input left")
    }
}
