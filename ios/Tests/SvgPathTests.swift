import CoreGraphics
import XCTest
@testable import Youmo

final class SvgPathTests: XCTestCase {
    /// A number after Z has no command to take it: the path ends there, as one without it would.
    func testANumberAfterZEnds() {
        let p = CGMutablePath()
        SvgPath.add("M0 0L1 1Z 5", to: p)
        XCTAssertEqual(p.boundingBoxOfPath, CGRect(x: 0, y: 0, width: 1, height: 1))
    }
}
