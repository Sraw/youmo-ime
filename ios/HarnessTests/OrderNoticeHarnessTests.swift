import XCTest

/// The notice of the tables' new order, over what 0.7.3 left.
final class OrderNoticeHarnessTests: HarnessCase {
    /// What 0.7.3 wrote as 二笔 and 五笔 were typed with, 五笔 in the order of use.
    private static let record = """
        RlhMUgAAAAEAAAAjIAHJLVAByS1QAAAAAIAAAAAAAAAAAAAAEv////8ByS1QAADnWIlwAAAAEyEAAAAOdGI6ZW5naW5lLWVyYmk+\
        rdoOAAAALCIAAAACZGcAAQAD5525AAAAAQAAAAAAAgABAAAAAAACAAAAAAAAAAAAAAADRfbtIQAAABMhAAEADnRiOmVuZ2luZS13\
        dWJpRlSY3AAAAC0iAAEAA2ZjdQABAAPkupEAAAABAAAAAAACAAEAAAAAAAIAAAAAAAAAAAAAAAHdHRy/AAAAJiIAAQACaWcAAQAD\
        5rGqAAAAAQAAAAAAAQAAAAAAAAAAAAAAAAAHq20AxwAAACYiAAEAAmloAAEAA+WwjwAAAAEAAAAAAAEAAAAAAAAAAAAAAAAACNrC\
        JOoAAAA0IgABAARpaWplAAEACeaxquWwj+aYjgAAAAEAAAAAAAEAAQAAAAAAAQAAAAAAAAAAAAAAERq9QIoAAAAmIgABAAJqZQAB\
        AAPmmI4AAAABAAAAAAACAAAAAAAAAAAAAAAAAAbYt9mVAAAAJiIAAQACc2IAAQAD5p2OAAAAAQAAAAAAAQAAAAAAAAAAAAAAAAAF\
        pgPSEgAAACAjAAAAAmRnAAAAAQAD5525AAAAAAAAAAAAAAAAAAAABJDv9UAAAAAhIwABAANmY3UAAAABAAPkupEAAAAAAAAAAAAA\
        AAAAAAAClh/WKQAAACojAAEABGlpamUAAAAAAAEAAQAJ5rGq5bCP5piOAAAAAAAAAAAAAAAAABErgB5vAAAAFSYAA+WwjwAD5piO\
        AAAAAAABAAAAAH+tAC8AAAAVJgAD5p2OAAPmmI4AAAAAAAEAAAAAB17dNAAAABUmAAPmsaoAA+WwjwAAAAAAAQAAAAAdkq5tAAAA\
        IysAC2VuZ2luZS13dWJpAARpaWplAAnmsarlsI/mmI4AAAAA4C7NDgAAABAwAAPkupEAAAABAAAAAAACwdtLOwAAABAwAAPlsI8A\
        AAABAAAAAAABk/PEqAAAABAwAAPmmI4AAAABAAAAAAACaIOLGgAAABAwAAPmnY4AAAABAAAAAAABaSmtsAAAABAwAAPmsaoAAAAB\
        AAAAAAABQlfHnAAAABYwAAnmsarlsI/mmI4AAAABAAAAAAABUQkZPAAAABAwAAPnnbkAAAABAAAAAAACLOd7EAAAAAlQAAAAAAAA\
        UUaoRN1oAAAADUlldj4WXdZLIwAAAADfJKgKAAAADUlMvWZSMGLUlf/////DUdH4AAAAAS2X3bP4
        """

    func testOrderNoticeIsWhole() throws {
        try harness()
        let dir = try XCTUnwrap(Shared.learningDir())
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try XCTUnwrap(Data(base64Encoded: Self.record)).write(to: dir.appendingPathComponent("learn.log"))
        try launch(methods: "engine-erbi", options: "Wubi/OrderPolicy=Freq", key: "key-lang")
        let notice = app.staticTexts["notice"]
        XCTAssertTrue(notice.waitForExistence(timeout: 5))
        XCTAssertEqual(notice.label, "候选现在会按前文和你的选择排。要某个字一直第一，长按它选固定首位。")
        // one line of the bar's: smaller, not cut
        let said = try XCTUnwrap(label("notice", in: h.window))
        let width = try XCTUnwrap(said.text).size(withAttributes: [.font: UIFont.systemFont(ofSize: 14)]).width
        XCTAssertLessThanOrEqual(width * (said.adjustsFontSizeToFitWidth ? said.minimumScaleFactor : 1), said.bounds.width)
    }

    private func label(_ id: String, in view: UIView) -> UILabel? {
        if let l = view as? UILabel, l.accessibilityIdentifier == id { return l }
        return view.subviews.lazy.compactMap { self.label(id, in: $0) }.first
    }
}
