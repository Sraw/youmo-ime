import UIKit
import XCTest

/// The expanded candidates at 候选字号 and with 候选词注音, as the bar has them (Android's GridPagingCandidateViewAdapter).
final class ExpandedLooksHarnessTests: HarnessCase {
    private func cell(_ options: String) throws -> (cell: UIView, face: CandidateFace) {
        try launch(options: options)
        type("zhang")
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        let cell = try XCTUnwrap(h.find("expanded-0") as? UIView)
        return (cell, try XCTUnwrap(face(in: cell), "no CandidateFace in the cell"))
    }

    private func face(in v: UIView) -> CandidateFace? {
        v as? CandidateFace ?? v.subviews.lazy.compactMap { self.face(in: $0) }.first
    }

    private func plain(_ text: String, _ size: CGFloat) -> CGFloat {
        CandidateFace(text, readings: [], look: .init(size: size)).intrinsicContentSize.width
    }

    // @Uat("PY-111")
    func testTheirSizeIsTheBars() throws {
        let (small, face) = try cell("candidate_text_size=14")
        XCTAssertEqual(face.intrinsicContentSize.width, plain(app.cells["expanded-0"].label, 14), accuracy: 0.5)
        let (large, big) = try cell("candidate_text_size=28")
        XCTAssertEqual(big.intrinsicContentSize.width, plain(app.cells["expanded-0"].label, 28), accuracy: 0.5)
        XCTAssertLessThan(small.bounds.height, large.bounds.height)
        XCTAssertGreaterThanOrEqual(large.bounds.width, big.intrinsicContentSize.width)
    }

    // @Uat("PY-121")
    func testTheirReadings() throws {
        let off = try cell("").cell.bounds.height
        for reading in ["Pinyin", "Zhuyin"] {
            let (cell, face) = try cell("CandidateReading=\(reading)")
            XCTAssertGreaterThan(face.intrinsicContentSize.width, plain(app.cells["expanded-0"].label, 20), reading)
            XCTAssertGreaterThanOrEqual(cell.bounds.width, face.intrinsicContentSize.width, reading)
            if reading == "Pinyin" { XCTAssertGreaterThan(cell.bounds.height, off, "a line taller") }
        }
    }
}
