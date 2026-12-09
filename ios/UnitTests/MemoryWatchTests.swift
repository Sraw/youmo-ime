import XCTest

final class MemoryWatchTests: XCTestCase {
    private let short = MemoryWatch.reserve - 1
    private let enough = MemoryWatch.reserve + MemoryWatch.largeModel

    private func look(_ w: inout MemoryWatch, _ left: UInt64, loaded: Bool, high: Bool = true) -> MemoryWatch.Act? {
        w.note(left)
        return w.look(high: high, loaded: loaded)
    }

    func testNothingWhileThereIsEnoughOrItIsNotKnown() {
        var w = MemoryWatch()
        for _ in 0..<3 {
            XCTAssertNil(look(&w, enough, loaded: false))
            XCTAssertNil(look(&w, MemoryWatch.reserve, loaded: true))
            XCTAssertNil(look(&w, 0, loaded: true))
            XCTAssertNil(look(&w, 0, loaded: false))
        }
        XCTAssertFalse(w.small)
    }

    func testAModelThatWouldNotFitIsNotLoaded() {
        var w = MemoryWatch()
        XCTAssertEqual(look(&w, enough - 1, loaded: false), .small)
        XCTAssertTrue(w.small)
    }

    func testTheModelGoesAfterWhatCanBeBuiltAgainAndStaysGone() {
        var w = MemoryWatch()
        XCTAssertEqual(look(&w, short, loaded: true), .rebuild)
        XCTAssertFalse(w.small)
        XCTAssertNil(look(&w, enough, loaded: false))
        XCTAssertEqual(look(&w, short, loaded: true), .small)
        // plenty again, then short again: neither back to HIGH nor an engine opened at every word
        for left in [enough * 4, short, enough * 4, short] {
            XCTAssertNil(look(&w, left, loaded: false))
            XCTAssertTrue(w.small)
        }
    }

    func testTheLeastLeftInAWordCounts() {
        var w = MemoryWatch()
        for left in [enough, short, enough] { w.note(left) }
        XCTAssertEqual(w.look(high: true, loaded: true), .rebuild)
        XCTAssertNil(w.look(high: true, loaded: true), "told once")
    }

    func testOtherLevelsKeepTheirModels() {
        var w = MemoryWatch()
        XCTAssertNil(look(&w, enough - 1, loaded: false, high: false))
        XCTAssertEqual(look(&w, short, loaded: false, high: false), .rebuild)
        XCTAssertNil(look(&w, short, loaded: false, high: false))
        XCTAssertFalse(w.small)
    }

    func testAWarningTakesTheModelUnlessThereIsEnough() {
        var w = MemoryWatch()
        w.warn()
        XCTAssertEqual(look(&w, enough, loaded: true), .rebuild, "the device's shortage, not this keyboard's")
        XCTAssertFalse(w.small)
        w.warn()
        XCTAssertEqual(look(&w, 0, loaded: true), .small)
        w.warn()
        XCTAssertEqual(look(&w, 0, loaded: false), .rebuild)
    }
}
