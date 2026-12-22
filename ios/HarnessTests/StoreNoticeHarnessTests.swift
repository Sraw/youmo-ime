import XCTest

/// What went wrong with what was learned, said above the keys.
final class StoreNoticeHarnessTests: HarnessCase {
    private var notice: String { app.staticTexts["notice"].waitForExistence(timeout: 3) ? app.staticTexts["notice"].label : "" }

    // @Uat("WD-47")
    func testLearningSetAsideIsSaidOnce() throws {
        try launch()
        type("shijie")
        XCTAssertTrue(candidate("世界").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        h.hide()
        let log = h.home.appendingPathComponent("engine/learn.log")
        // past its header, garbled and longer: no torn append, damage
        var bytes = try Data(contentsOf: log)
        bytes[bytes.count - 3] ^= 0xff
        bytes.append(0x5a)
        try bytes.write(to: log)
        h.relaunched(text: "")
        h.show()
        XCTAssertEqual(notice, "学到的词有一部分读不出来了，可在 App 的「学习备份」里恢复")
        assertNoticeWhole()
        h.hide()
        h.show()
        XCTAssertFalse(app.staticTexts["notice"].exists)
    }

    /// The words blocked cannot be written: a directory stands where their next version goes.
    // @Uat("WD-84")
    func testWordsNotSavedAreSaid() throws {
        try launch()
        type("shijie")
        let first = try XCTUnwrap(Typing.shared.candidates(from: 0, count: 1).first)
        try FileManager.default.createDirectory(at: h.home.appendingPathComponent("engine/words.blocked.new/x"),
                                                withIntermediateDirectories: true)
        let line = try XCTUnwrap(Typing.shared.menu(0, first, paged: false, learning: true).first { $0.label == "屏蔽" })
        let sure = try XCTUnwrap(line.then.last)
        let done = try XCTUnwrap(Typing.shared.menuAct(sure.id)).done
        XCTAssertEqual(done.said, "没存下：腾出空间，再试一次")
        app.buttons["key-space"].tap()
        XCTAssertEqual(notice, "学到的词现在存不下，键盘收起后会丢：请腾出手机空间")
        assertNoticeWhole()
    }
}
