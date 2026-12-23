import XCTest

/// The notice of the tables' new order, over what 0.7.3 left.
final class OrderNoticeHarnessTests: HarnessCase {
    func testOrderNoticeIsWhole() throws {
        try harness()
        let dir = try XCTUnwrap(Shared.learningDir())
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try XCTUnwrap(Data(base64Encoded: LearnLog073.orders)).write(to: dir.appendingPathComponent("learn.log"))
        try launch(methods: "engine-erbi", options: "Wubi/OrderPolicy=Freq", key: "key-lang")
        let notice = app.staticTexts["notice"]
        XCTAssertTrue(notice.waitForExistence(timeout: 5))
        XCTAssertEqual(notice.label, "候选现在会按前文和你的选择排。要某个字一直第一，长按它选固定首位。")
        assertNoticeWhole()
    }
}
