import XCTest

/// A word's pinyin as one line over its characters (ReadingLine.swift), as ime-core's ReadingLineTest.
final class ReadingLineTests: XCTestCase {
    private let han: [CGFloat] = [24, 24, 24]

    private func gaps(_ lefts: [CGFloat?], _ widths: [CGFloat]) -> [CGFloat] {
        (1..<widths.count).map { lefts[$0]! - lefts[$0 - 1]! - widths[$0 - 1] }
    }

    func testSyllablesOfOneWidthStandEachOverItsCharacter() {
        let p = ReadingLine.place(han, [10, 10, 10], gap: 3)
        XCTAssertEqual(p.width, 72)
        XCTAssertEqual(p.textLeft, 0)
        for (i, c) in [12, 36, 60].enumerated() {
            XCTAssertEqual(p.lefts[i]! + 5, CGFloat(c), accuracy: 1e-4)
        }
    }

    func testNarrowerThanTheCharactersTheGapIsTheSameAndEachNearItsCharacter() {
        let widths: [CGFloat] = [20, 26, 10]
        let p = ReadingLine.place(han, widths, gap: 3.6)
        let g = gaps(p.lefts, widths)
        XCTAssertEqual(g[0], g[1], accuracy: 1e-4)
        XCTAssertGreaterThanOrEqual(g[0], 3.6)
        XCTAssertEqual(p.width, 72)
        for (i, c) in [12, 36, 60].enumerated() {
            XCTAssertLessThan(abs(p.lefts[i]! + widths[i] / 2 - CGFloat(c)), 2)
        }
    }

    func testWiderThanTheCharactersTheLineIsCentredAndTheWordWidensOnBothSides() {
        let widths: [CGFloat] = [20, 26, 33]
        let p = ReadingLine.place(han, widths, gap: 3.6)
        let line = 79 + 2 * 3.6 as CGFloat
        XCTAssertEqual(p.width, line, accuracy: 1e-4)
        XCTAssertEqual(p.textLeft, (line - 72) / 2, accuracy: 1e-4)
        XCTAssertEqual(p.lefts[0]!, 0, accuracy: 1e-4)
        for g in gaps(p.lefts, widths) { XCTAssertEqual(g, 3.6, accuracy: 1e-4) }
    }

    func testOneReadingIsCentredOverItsCharacterAndAWiderOneWidensIt() {
        let narrow = ReadingLine.place([24], [10], gap: 3)
        XCTAssertEqual(narrow.width, 24)
        XCTAssertEqual(narrow.lefts[0]!, 7, accuracy: 1e-4)
        let wide = ReadingLine.place([24], [40], gap: 3)
        XCTAssertEqual(wide.width, 40)
        XCTAssertEqual(wide.textLeft, 8, accuracy: 1e-4)
        XCTAssertEqual(wide.lefts[0]!, 0, accuracy: 1e-4)
    }

    // widths as a font measures them, where Kotlin's floats once put the line's bounds the wrong way round
    func testALineWiderByAnyFractionStandsCentred() {
        for (text, line) in [(24, 27.1), (21.265898, 28.517712), (104.44849, 190.26331)] as [(CGFloat, CGFloat)] {
            let p = ReadingLine.place([text], [line], gap: 3)
            XCTAssertEqual(p.width, line)
            XCTAssertEqual(p.textLeft, (line - text) / 2, accuracy: 1e-4)
            XCTAssertEqual(p.lefts[0]!, 0, accuracy: 1e-4)
        }
    }

    func testACharacterWithoutAReadingHasNoneAndTheLineStaysOverTheWord() {
        let p = ReadingLine.place([12, 24, 24], [0, 14, 30], gap: 3)
        XCTAssertNil(p.lefts[0])
        XCTAssertGreaterThanOrEqual(p.lefts[1]!, p.textLeft - 1e-4)
        XCTAssertLessThanOrEqual(p.lefts[2]! + 30, p.width + 1e-4)
        let none = ReadingLine.place([12, 12], [0, 0], gap: 3)
        XCTAssertEqual(none.width, 24)
        XCTAssertTrue(none.lefts.allSatisfy { $0 == nil })
    }
}
