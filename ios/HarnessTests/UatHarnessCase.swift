import UIKit
import XCTest

/// What the tests of Android's cases share: fingers on the keys, what a key draws and lists, the bar, a table's rows.
class UatHarnessCase: HarnessCase {
    func wait(_ text: String, _ note: String = "", file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertTrue(h.until { fieldText() == text }, "\(note): \(fieldText()), not \(text)", file: file, line: line)
    }

    func first(_ text: String, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertTrue(h.until { app.buttons["cand-0"].exists && app.buttons["cand-0"].label == text },
                      "first: \(app.buttons["cand-0"].exists ? app.buttons["cand-0"].label : "none"), not \(text)", file: file, line: line)
    }

    var idle: Bool { !app.buttons["cand-0"].exists && (!app.staticTexts["preedit"].exists || preedit.isEmpty) }
    var empty: String { h.proxy.placeholder }

    // MARK: fingers

    func taps(_ keys: [String]) {
        for k in keys { app.buttons["key-\(k)"].tap() }
    }

    func swipe(_ key: String, _ dx: CGFloat = 0, _ dy: CGFloat = 0) {
        let c = at(key)
        h.drag(from: c, to: CGPoint(x: c.x + dx, y: c.y + dy), hold: 0.05, after: 0.1)
    }

    /// [key] held past its list's opening, then to [dx], [dy] off it and lifted.
    func hold(_ key: String, _ dx: CGFloat = 0, _ dy: CGFloat = 0) {
        let c = at(key), end = CGPoint(x: c.x + dx, y: c.y + dy)
        h.touches([[(c.x, c.y, 0), (c.x, c.y, 0.9), (end.x, end.y, 1.0), (end.x, end.y, 1.1)]])
    }

    /// [key]'s list opened and the finger moved in it till [item] is under it.
    func pick(_ item: String, on key: String, file: StaticString = #filePath, line: UInt = #line) {
        let c = at(key)
        for dy in stride(from: CGFloat(0), through: -120, by: -20) {
            for dx in stride(from: CGFloat(0), through: 200, by: 10).flatMap({ [$0, -$0] }) {
                var over: String?
                _ = KeyClock.after(1.05) {
                    if let up = self.h.controller.keys.touches.shownPopup, let i = up.picked { over = up.labels[i] }
                }
                // looked at first, then let go of below the keys
                h.touches([[(c.x, c.y, 0), (c.x, c.y, 0.8), (c.x + dx, c.y + dy, 0.9), (c.x + dx, c.y + dy, 1.1), (c.x, c.y + 400, 1.2), (c.x, c.y + 400, 1.3)]])
                if over == item { return hold(key, dx, dy) }
            }
        }
        XCTFail("no \(item) in \(key)'s list", file: file, line: line)
    }

    /// The list a key held opens, as drawn, and the one it opens on; nothing of it typed.
    func list(_ key: String) -> (labels: [String], first: String?) {
        var up: (labels: [String], picked: Int?)?
        _ = KeyClock.after(1.0) { up = self.h.controller.keys.touches.shownPopup }
        let c = at(key)
        // down, held past the list's opening, then out below the keys
        h.touches([[(c.x, c.y, 0), (c.x, c.y, 1.1), (c.x, c.y + 400, 1.2), (c.x, c.y + 400, 1.3)]])
        guard let up else { return ([], nil) }
        return (up.labels, up.picked.map { up.labels[$0] })
    }

    /// The candidate [word], of the bar or else of the whole list.
    func take(_ word: String, file: StaticString = #filePath, line: UInt = #line) {
        if candidate(word).exists { return candidate(word).tap() }
        app.buttons["expand"].tap()
        let cell = app.cells.matching(NSPredicate(format: "identifier BEGINSWITH 'expanded-' AND label == %@", word)).firstMatch
        XCTAssertTrue(cell.waitForExistence(timeout: 5), "\(word): \(app.debugDescription)", file: file, line: line)
        cell.tap()
    }

    // MARK: what is drawn

    func face(_ id: String) -> KeyNode? { h.controller.keys.scene?.keys.first { $0.id == id } }

    /// The texts drawn on a key as it stands.
    func drawn(_ id: String) -> [String] {
        guard let k = face(id), let ops = k.faces[[]] ?? k.faces.values.first else { return [] }
        return ops.compactMap { if case .text(let t) = $0 { t.text } else { nil } }
    }

    /// The nine keys' column.
    var column: [String] { (0..<9).map { app.buttons["nine-side-\($0)"] }.filter(\.exists).map(\.label) }

    // MARK: the bar

    func toolbar() {
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].exists, app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
    }

    func more() {
        toolbar()
        app.buttons["bar-more"].tap()
        XCTAssertTrue(app.buttons["more-close"].waitForExistence(timeout: 5), app.debugDescription)
    }
}
