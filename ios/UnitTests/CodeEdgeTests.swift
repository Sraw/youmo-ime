import XCTest

/// Where in the code row's line a finger is (CodeEdge.swift).
final class CodeEdgeTests: XCTestCase {
    private var measures = 0

    // 10 a character, whatever it is
    private func width(_ t: String) -> CGFloat {
        measures += 1
        return CGFloat(t.count * 10)
    }

    private func edge(_ text: String, _ x: CGFloat) -> Int { codeEdge(text, at: x, width: width) }

    func testTheNearestEdgeTheOneBeforeOnATie() {
        for (x, at) in [(-5, 0), (0, 0), (4, 0), (5, 0), (6, 1), (14, 1), (26, 3), (60, 6), (999, 6)] as [(CGFloat, Int)] {
            XCTAssertEqual(edge("ni hao", x), at, "\(x)")
        }
        XCTAssertEqual(edge("", 7), 0)
    }

    func testACharacterOfManyUnitsIsNotSplit() {
        // 👨‍👩‍👧 is eight units
        XCTAssertEqual(edge("a👨‍👩‍👧b", 14), 1)
        XCTAssertEqual(edge("a👨‍👩‍👧b", 17), 9)
        XCTAssertEqual(edge("a👨‍👩‍👧b", 30), 10)
    }

    func testALongLineIsMeasuredAFewTimes() {
        let long = String(repeating: "zhuang ", count: 9)
        for x in stride(from: CGFloat(0), through: 630, by: 37) {
            measures = 0
            XCTAssertEqual(edge(long, x), Int((x / 10 - 0.01).rounded()), "\(x)")
            XCTAssertLessThanOrEqual(measures, 7)
        }
    }
}
