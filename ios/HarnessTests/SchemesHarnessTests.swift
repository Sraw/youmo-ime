import XCTest

/// 双拼 by a scheme of the user's own, its file in the container's `engine/shuangpin`.
final class SchemesHarnessTests: UatHarnessCase {
    /// 小鹤 with [moved] in its place, kept as the app keeps an import; its id.
    private func keep(_ moved: (String, String)) throws -> String {
        try harness()
        let dir = Schemes.dir
        _ = schemeAddReady(userDir: dir, id: "Sogou")
        let text = try XCTUnwrap(schemeText(userDir: dir, id: "Sogou"))
        XCTAssertTrue(text.contains(moved.0), text)
        let kept = schemeKeep(userDir: dir, bytes: Data(text.replacingOccurrences(of: moved.0, with: moved.1).utf8), name: "我的搜狗", over: "")
        XCTAssertNil(kept.error)
        XCTAssertNotEqual(kept.id, "Sogou")
        return kept.id
    }

    /// Its ; is a key; an edit in the app is typed from the next field; its file gone, 小鹤 types and says so once.
    // @Uat("SP-113", "SP-116")
    func testAnImportedSchemeTypes() throws {
        let id = try keep(("zh=V", "zh=;"))
        try launch(methods: "engine-shuangpin", options: "ShuangpinProfile=\(id)")
        XCTAssertTrue(app.buttons["key-;"].exists)
        XCTAssertFalse(app.staticTexts["notice"].exists)
        type("nihk")
        first("你好")
        app.buttons["key-space"].tap()
        wait("你好")
        let text = try XCTUnwrap(schemeText(userDir: Schemes.dir, id: id)).replacingOccurrences(of: "ao=K", with: "ao=C")
        XCTAssertNil(schemeKeep(userDir: Schemes.dir, bytes: Data(text.utf8), name: "我的搜狗", over: id).error)
        h.otherField()
        type("nihc")
        first("你好")
        XCTAssertNil(schemeDelete(userDir: Schemes.dir, id: id).error)
        h.otherField()
        XCTAssertEqual(app.staticTexts["notice"].label, "双拼方案「我的搜狗」读不出，暂用小鹤")
        XCTAssertFalse(app.buttons["key-;"].exists)
        type("nihc")
        first("你好")
        XCTAssertEqual(h.settings.string(forKey: EngineOptions.scheme), id, "the choice stays for its file to come back")
    }
}
