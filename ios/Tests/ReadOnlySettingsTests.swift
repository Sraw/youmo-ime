import XCTest
@testable import Youmo

/// What the keyboard reads and keeps without 允许完全访问, and which text pack it types with.
final class ReadOnlySettingsTests: XCTestCase {
    private let suite = "readonly.\(UUID().uuidString)"
    private lazy var group = UserDefaults(suiteName: suite)!
    private let file = FileManager.default.temporaryDirectory.appendingPathComponent("readonly-\(UUID().uuidString).plist")

    override func tearDown() {
        group.removePersistentDomain(forName: suite)
        try? FileManager.default.removeItem(at: file)
    }

    func testReadsTheGroupAndWritesNothing() {
        group.set("NineKeys", forKey: "pinyin_keyboard")
        group.set(true, forKey: Shared.useHabitsKey)
        let s = ReadOnlySettings(over: group, file: nil)
        XCTAssertEqual(s.string(forKey: "pinyin_keyboard"), "NineKeys")
        XCTAssertEqual(s.object(forKey: Shared.useHabitsKey) as? Bool, true, "what was learned is used")
        s.set(["x"], forKey: "picker_recently_used.symbol")
        XCTAssertNil(s.object(forKey: "picker_recently_used.symbol"), "最近 learns nothing")
        s.set("Full", forKey: "pinyin_keyboard")
        s.set(7, forKey: "n")
        XCTAssertEqual(s.string(forKey: "pinyin_keyboard"), "Full")
        XCTAssertEqual(s.integer(forKey: "n"), 7)
        s.removeObject(forKey: "pinyin_keyboard")
        XCTAssertNil(s.string(forKey: "pinyin_keyboard"))
        XCTAssertEqual(group.string(forKey: "pinyin_keyboard"), "NineKeys")
        XCTAssertNil(group.object(forKey: "n"))
    }

    /// The defaults system refuses the group: its file is read; neither: the defaults.
    func testReadsTheFileWhereTheDefaultsGiveNone() throws {
        try (["swipe": true, "limit": 12, "pinyin_keyboard": "NineKeys"] as NSDictionary).write(to: file)
        let s = ReadOnlySettings(over: nil, file: file)
        XCTAssertEqual(s.string(forKey: "pinyin_keyboard"), "NineKeys")
        XCTAssertTrue(s.bool(forKey: "swipe"))
        XCTAssertEqual(s.object(forKey: "limit") as? Int, 12)
        try (["pinyin_keyboard": "Full"] as NSDictionary).write(to: file)
        s.reread()
        XCTAssertEqual(s.string(forKey: "pinyin_keyboard"), "Full")
        XCTAssertNil(ReadOnlySettings(over: nil, file: nil).object(forKey: "limit"))
    }

    /// A setting the app took away may still be in the file not written yet.
    func testTheFileIsLeftWhereTheGroupIsRead() throws {
        try (["kept": 1, "gone": 2] as NSDictionary).write(to: file)
        group.set(1, forKey: "kept")
        XCTAssertNil(ReadOnlySettings(over: group, file: file).object(forKey: "gone"))
    }

    func testSaidThreeTimesAndAnewOnceOn() {
        let says = { FullAccess.says(readOnly: $0, in: self.group) }
        XCTAssertEqual((0..<5).map { _ in says(true) }, [true, true, true, false, false])
        XCTAssertFalse(says(false))
        XCTAssertTrue(says(true))
    }

    func testImportedPackOnlyWhereNewer() {
        XCTAssertTrue(Shared.packNewer(imported: 4, bundled: 3))
        XCTAssertFalse(Shared.packNewer(imported: 3, bundled: 3))
        XCTAssertFalse(Shared.packNewer(imported: 2, bundled: 3), "an app updated past it")
        XCTAssertFalse(Shared.packNewer(imported: nil, bundled: 3), "one this build does not take")
        XCTAssertTrue(Shared.packNewer(imported: 1, bundled: nil))
    }
}
