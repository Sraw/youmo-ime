import XCTest

/// A word's pinyin as one line over its characters (ReadingLine.swift).
final class ReadingLineTests: XCTestCase {
    func testEveryPlatformPlacesTheseAlike() throws {
        // contract: PLACED's rows, whose columns HarmonyOS's test says
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let ets = try String(contentsOf: root.appendingPathComponent("harmony/entry/src/test/ReadingLine.test.ets"), encoding: .utf8)
        let rows = ets.split(separator: "\n").filter { $0.hasPrefix("  '") && $0.contains("|") }
        XCTAssertGreaterThan(rows.count, 10)
        for row in rows {
            let f = row.split(separator: "'")[1].split(separator: "|").map { $0.split(separator: " ").map { Double($0).map { CGFloat($0) } } }
            let p = ReadingLine.place(f[0].map { $0! }, f[1].map { $0! }, gap: f[2][0]!)
            XCTAssertEqual(p.width, f[3][0]!, accuracy: 1e-4, "\(row)")
            XCTAssertEqual(p.textLeft, f[4][0]!, accuracy: 1e-4, "\(row)")
            XCTAssertEqual(p.lefts.map { $0 == nil }, f[5].map { $0 == nil }, "\(row)")
            for case let (left?, told?) in zip(p.lefts, f[5]) { XCTAssertEqual(left, told, accuracy: 1e-4, "\(row)") }
        }
    }
}
