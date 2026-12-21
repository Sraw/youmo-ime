import SwiftUI
import XCTest
@testable import Youmo

/// 工具栏按钮's drag onto the rows as the keyboard has left them since the page read them.
final class ToolbarMoveTests: XCTestCase {
    private func rows(_ keys: String) -> [ToolbarRow] {
        keys.split(separator: " ").map { ToolbarRow(key: String($0), shown: $0 != "c") }
    }

    private func moved(_ from: Int, _ to: Int, _ seen: String, in now: String) -> String {
        let next = ToolbarButtonsView.moved([from], to, seen: rows(seen), in: rows(now))
        XCTAssertEqual(next.first { $0.key == "c" }?.shown, false, "shown as it was")
        return next.map(\.key).joined(separator: " ")
    }

    func testAsAListMovesThemWhereNothingChanged() {
        let seen = "|left a |toolbar b c d |right e"
        for from in [1, 3, 4, 5, 7] {
            for to in 0...8 {
                var list = rows(seen)
                list.move(fromOffsets: [from], toOffset: to)
                XCTAssertEqual(moved(from, to, seen, in: seen), list.map(\.key).joined(separator: " "), "\(from) to \(to)")
            }
        }
    }

    func testAButtonPinnedMeanwhileStaysPinned() {
        let seen = "|left a |toolbar b c d |right e", now = "|left a |toolbar b d |right e c"
        XCTAssertEqual(moved(5, 3, seen, in: now), "|left a |toolbar d b |right e c")
        XCTAssertEqual(moved(3, 6, seen, in: now), "|left a |toolbar d b |right e c")
    }
}
