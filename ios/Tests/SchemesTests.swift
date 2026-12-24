import XCTest
@testable import Youmo

/// 我的双拼方案 over a container and settings of the test's own.
final class SchemesTests: XCTestCase {
    private var home: URL!
    private let suite = "schemes-test"
    private let model = SchemeModel.shared

    override func setUpWithError() throws {
        home = FileManager.default.temporaryDirectory.appendingPathComponent("schemes-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        UserDefaults.standard.removePersistentDomain(forName: suite)
        Shared.testContainer = home
        Shared.testSettings = UserDefaults(suiteName: suite)
    }

    override func tearDown() {
        (model.opened, model.added, model.message, model.later) = (nil, nil, nil, nil)
        Shared.testContainer = nil
        Shared.testSettings = nil
        UserDefaults.standard.removePersistentDomain(forName: suite)
        try? FileManager.default.removeItem(at: home)
    }

    private func names() -> [String] { model.shown.map { $0.row.name + ($0.row.inUse ? "*" : "") } }

    // @Uat("SP-113", "SP-123")
    func testAddedUsedAndDeleted() throws {
        model.add(ready: "Sogou")
        XCTAssertNil(model.message)
        let ready = try XCTUnwrap(model.added)
        XCTAssertEqual(ready.stored, "Sogou")
        let text = try XCTUnwrap(schemeText(userDir: Schemes.dir, id: "Sogou")).replacingOccurrences(of: "ing=;", with: "ing=Y")
        model.look(Data(text.utf8), file: "群友.txt")
        let opened = try XCTUnwrap(model.opened)
        XCTAssertEqual(opened.look.map.rows.count, 3)
        model.keep(opened, name: "群友的", over: "")
        let id = try XCTUnwrap(model.added).stored
        model.use(id)
        XCTAssertEqual(names(), ["自然码", "微软", "小鹤", "首道", "乱序17", "搜狗", "群友的*"])
        XCTAssertEqual(Schemes.stored, id)
        // the one typed with deleted: 小鹤
        model.delete(try XCTUnwrap(model.shown.first { $0.id == id }).row)
        XCTAssertEqual(names(), ["自然码", "微软", "小鹤*", "首道", "乱序17", "搜狗"])
        XCTAssertEqual(Schemes.stored, Schemes.xiaohe)
    }

    // chosen while it is deleted, a ready-made one would be there again, its edits gone
    // @Uat("SP-123")
    func testAReadyMadeOneInUseIsDeletedForGood() throws {
        model.add(ready: "Sogou")
        model.use("Sogou")
        let text = try XCTUnwrap(schemeText(userDir: Schemes.dir, id: "Sogou"))
        XCTAssertNil(model.edit("Sogou", text.replacingOccurrences(of: "ing=;", with: "ing=Y")))
        model.delete(try XCTUnwrap(model.shown.first { $0.id == "Sogou" }).row)
        XCTAssertNil(model.message)
        XCTAssertEqual(names(), ["自然码", "微软", "小鹤*", "首道", "乱序17"])
        XCTAssertEqual(Schemes.stored, Schemes.xiaohe)
        XCTAssertTrue(schemeReadyMade(userDir: Schemes.dir).contains { $0.stored == "Sogou" })
    }

    // @Uat("SP-117", "SP-119")
    func testWhatIsWrongWithTypedTextIsSaidOverItAndUnusedLinesAfterIt() throws {
        XCTAssertFalse((model.paste("你好") ?? "").isEmpty)
        XCTAssertNil(model.message)
        XCTAssertNil(model.later)
        model.add(ready: "Sogou")
        let text = try XCTUnwrap(schemeText(userDir: Schemes.dir, id: "Sogou"))
        XCTAssertNil(model.paste(text))
        // the sheet it was typed in is still there
        XCTAssertNil(model.opened)
        model.closed()
        XCTAssertNotNil(model.opened)
        model.opened = nil
        XCTAssertNil(model.edit("Sogou", text + "shi=i\n"))
        XCTAssertNil(model.message)
        model.closed()
        XCTAssertTrue((model.message ?? "").contains("shi 的键不对"), model.message ?? "")
    }

    // @Uat("SP-117")
    func testAFileThatIsNoSchemeIsToldAndNothingKept() {
        model.refresh()
        for bad in [Data(), Data([0xff, 0xfe, 0]), Data("你好".utf8), Data(repeating: 65, count: 1 << 20)] {
            model.message = nil
            model.look(bad, file: "x.ini")
            XCTAssertNil(model.opened)
            XCTAssertFalse((model.message ?? "").isEmpty)
        }
        XCTAssertEqual(names().count, 5)
    }

    // @Uat("SP-125")
    func testOnlyItsOwnFilesAreOpenedFromOutside() {
        let takes = ["a.youmosp", "a.YOUMOSP", "a.ini", "a.txt", "a.youmopack"].map { SchemeModel.takes(URL(fileURLWithPath: "/\($0)")) }
        XCTAssertEqual(takes, [true, true, false, false, false])
    }
}
