import XCTest
@testable import Youmo

/// The licences page reads the list in the app; what must be on it is app/licenses/test_licenses.py's.
final class LicensesTests: XCTestCase {
    // @Uat("ST-654")
    func testTheLicencesAreInTheApp() {
        let sections = CreditSection.all()
        XCTAssertEqual(sections.map(\.title), ["", "数据、模型和图标", "第三方代码和数据", "Rust 库"])
        XCTAssertTrue(sections.first?.credits.first?.text.contains("GNU LESSER GENERAL PUBLIC LICENSE") == true)
        XCTAssertTrue(sections.contains { $0.credits.contains { $0.name.contains("kfcd/chaizi") && $0.licence == "CC-BY-3.0" } })
        XCTAssertTrue(sections.contains { $0.credits.contains { $0.name.contains("amzxyz/rime_wanxiang") && $0.licence == "CC-BY-4.0" } })
        XCTAssertTrue(sections[1].credits.contains { $0.name.contains("Material Icons") }, "the keys' icons")
        XCTAssertTrue(sections[3].credits.contains { $0.name.contains("ed25519-dalek") && $0.text.contains("Redistribution") })
        for c in sections.flatMap(\.credits) {
            XCTAssertFalse(c.text.isEmpty, c.name)
            XCTAssertNotNil(URL(string: c.url)?.scheme, c.name)
        }
    }
}
