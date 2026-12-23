import XCTest

/// What went wrong with what was learned, said above the keys.
final class StoreNoticeHarnessTests: HarnessCase {
    private var notice: String { app.staticTexts["notice"].waitForExistence(timeout: 3) ? app.staticTexts["notice"].label : "" }

    // @Uat("WD-47")
    func testLearningSetAsideIsSaidOnce() throws {
        try launch()
        try garble()
        h.relaunched(text: "")
        h.show()
        XCTAssertEqual(notice, "学到的词有一部分读不出来了，可在 App 的「学习备份」里恢复")
        assertNoticeWhole()
        h.hide()
        h.show()
        XCTAssertFalse(app.staticTexts["notice"].exists)
    }

    /// The pack's notice first; the learning's waits for the next field rather than going unseen.
    // @Uat("WD-47")
    func testLearningSetAsideWaitsForABrokenPacksNotice() throws {
        try launch()
        try garble()
        let own = h.home.appendingPathComponent("own.youmopack"), imported = h.home.appendingPathComponent("text.youmopack")
        try FileManager.default.moveItem(at: imported, to: own)
        h.relaunched(text: "")
        Shared.testBundledPack = own
        try TestPack.make(version: 99_999).write(to: imported)
        h.show()
        XCTAssertTrue(notice.hasPrefix("导入的文字包打不开"), notice)
        type("nihao")
        app.buttons["key-space"].tap()
        XCTAssertFalse(app.staticTexts["notice"].exists)
        h.hide()
        h.show()
        XCTAssertEqual(notice, "学到的词有一部分读不出来了，可在 App 的「学习备份」里恢复")
    }

    /// The keyboard's process ended before the notice was said: the next one, its record sound, says it.
    // @Uat("WD-47")
    func testLearningSetAsideIsSaidByTheNextProcess() throws {
        try launch()
        try garble()
        h.relaunched(text: "")
        XCTAssertNil(Typing.shared.opened())
        h.relaunched(text: "")
        h.show()
        XCTAssertEqual(notice, "学到的词有一部分读不出来了，可在 App 的「学习备份」里恢复")
        h.relaunched(text: "")
        h.show()
        XCTAssertFalse(app.staticTexts["notice"].exists)
    }

    private func garble() throws {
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
    }

    /// The words blocked cannot be written: a directory stands where their next version goes.
    // @Uat("WD-84")
    func testWordsNotSavedAreSaid() throws {
        try launch()
        type("shijie")
        let first = try XCTUnwrap(Typing.shared.candidates(from: 0, count: 1).first?.text)
        try FileManager.default.createDirectory(at: h.home.appendingPathComponent("engine/words.blocked.new/x"),
                                                withIntermediateDirectories: true)
        let line = try XCTUnwrap(Typing.shared.menu(0, first, paged: false, learning: true).first { $0.label == "屏蔽" })
        let sure = try XCTUnwrap(line.then.last)
        let done = try XCTUnwrap(Typing.shared.menuAct(sure.id)).done
        XCTAssertEqual(done.said, "没存下：腾出空间，再试一次")
        XCTAssertTrue(Typing.shared.candidates(from: 0, count: 1).map(\.text).contains(first), "taken back, to try again")
        app.buttons["key-space"].tap()
        XCTAssertEqual(notice, "学到的词现在存不下，键盘收起后会丢：请腾出手机空间")
        assertNoticeWhole()
    }

    /// Refused with nothing typed after it: said at the next field.
    // @Uat("WD-84")
    func testWordsNotSavedAreSaidAtTheNextField() throws {
        try launch()
        type("shijie")
        let first = try XCTUnwrap(Typing.shared.candidates(from: 0, count: 1).first?.text)
        try FileManager.default.createDirectory(at: h.home.appendingPathComponent("engine/words.blocked.new/x"),
                                                withIntermediateDirectories: true)
        let line = try XCTUnwrap(Typing.shared.menu(0, first, paged: false, learning: true).first { $0.label == "屏蔽" })
        _ = Typing.shared.menuAct(try XCTUnwrap(line.then.last).id)
        h.hide()
        h.show()
        XCTAssertEqual(notice, "学到的词现在存不下，键盘收起后会丢：请腾出手机空间")
    }

    /// The app has the store: a word learned in memory alone meanwhile is not said to want room once the store is back.
    // @Uat("WD-84")
    func testWhatMemoryAloneLearnedIsNotSaidToWantRoom() throws {
        try launch()
        type("nihao")
        app.buttons["key-space"].tap()
        var wanted = false
        Shared.onStoreWanted { wanted = true }
        Shared.wantStore()
        XCTAssertTrue(h.until { wanted })
        type("shijie")
        XCTAssertTrue(candidate("世界").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        XCTAssertFalse(Typing.shared.keeps)
        h.hide()
        sleep(2)
        h.show()
        XCTAssertTrue(Typing.shared.keeps)
        XCTAssertEqual(notice, "")
    }
}
