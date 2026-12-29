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

    /// A change here lasts till the app sets that key, and no longer; what the app left alone keeps it.
    func testTheAppsLaterChangeIsReadOverOneHere() throws {
        group.set("NineKeys", forKey: "pinyin_keyboard")
        let s = ReadOnlySettings(over: group, file: nil)
        s.set("Full", forKey: "pinyin_keyboard")
        s.set(true, forKey: "word_hint")
        s.removeObject(forKey: "n")
        s.reread()
        XCTAssertEqual(s.string(forKey: "pinyin_keyboard"), "Full", "the app set nothing since")
        group.set("Keys18", forKey: "pinyin_keyboard")
        group.set(3, forKey: "n")
        s.reread()
        XCTAssertEqual(s.string(forKey: "pinyin_keyboard"), "Keys18")
        XCTAssertEqual(s.integer(forKey: "n"), 3)
        XCTAssertTrue(s.bool(forKey: "word_hint"))

        try (["swipe": true] as NSDictionary).write(to: file)
        let f = ReadOnlySettings(over: nil, file: file)
        f.set(false, forKey: "swipe")
        try (["swipe": 2] as NSDictionary).write(to: file)
        f.reread()
        XCTAssertEqual(f.integer(forKey: "swipe"), 2, "its file, where the defaults give none")
    }

    /// Typed on after an update before the app is opened, the layouts' gestures are moved for now; what the app then
    /// stores, and an undo of it, is what the keyboard goes by.
    // @Uat("ST-600")
    func testTheAppsLongPressesAreReadOverThoseMovedHere() throws {
        let home = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: home) }
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        let s = ReadOnlySettings(over: group, file: nil)
        SettingsMigration.moveLayoutGestures(s, home: home)
        XCTAssertTrue((s.string(forKey: "key_lists") ?? "").contains("layouts"), "moved for now")
        XCTAssertNil(group.object(forKey: "key_lists"))
        s.reread()
        XCTAssertTrue((s.string(forKey: "key_swipes") ?? "").contains("layouts"), "still")
        for lists in ["@2\n#copied\tlayouts\nfull/q\tset\t*\tapp", "@2\n#copied\tlayouts"] {
            group.set(lists, forKey: "key_lists")
            group.set("@1\tfirst-up\n#copied\tlayouts", forKey: "key_swipes")
            s.reread()
            XCTAssertEqual(s.string(forKey: "key_lists"), lists)
            XCTAssertEqual(s.string(forKey: "key_swipes"), "@1\tfirst-up\n#copied\tlayouts")
        }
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
