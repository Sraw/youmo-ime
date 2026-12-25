import XCTest
@testable import Youmo

/// What an earlier build kept under its own names is found under the schema's after an update.
final class SettingsMigrationTests: XCTestCase {
    private let suite = "SettingsMigrationTests"
    private var settings: UserDefaults!

    override func setUp() {
        settings = UserDefaults(suiteName: suite)
        settings.removePersistentDomain(forName: suite)
    }

    override func tearDown() {
        settings.removePersistentDomain(forName: suite)
    }

    private var kept: [String: String]? { settings.persistentDomain(forName: suite) as? [String: String] }

    func testEachLevelMoved() {
        for (old, new) in [("LOW", "Low"), ("MEDIUM", "Medium"), ("HIGH", "High")] {
            settings.removePersistentDomain(forName: suite)
            settings.set(old, forKey: "modelLevel")
            SettingsMigration.run(settings)
            XCTAssertEqual(kept, ["ModelLevel": new])
            SettingsMigration.run(settings)
            XCTAssertEqual(kept, ["ModelLevel": new], "run again by the other process")
        }
    }

    func testPinyinKeyboardMoved() {
        for keyboard in ["Full", "NineKeys"] {
            settings.removePersistentDomain(forName: suite)
            settings.set(keyboard, forKey: "pinyinKeyboard")
            SettingsMigration.run(settings)
            XCTAssertEqual(kept, ["pinyin_keyboard": keyboard])
        }
        XCTAssertEqual(Shared.pinyinKeyboardKey, "pinyin_keyboard")
    }

    func testChosenSinceStays() {
        settings.set("LOW", forKey: "modelLevel")
        settings.set("High", forKey: "ModelLevel")
        SettingsMigration.run(settings)
        XCTAssertEqual(kept, ["ModelLevel": "High"])
    }

    func testNothingKept() {
        SettingsMigration.run(settings)
        XCTAssertNil(settings.object(forKey: "ModelLevel"), "the default is not written down")
    }

    func testUnknownValueDropped() {
        settings.set("HUGE", forKey: "modelLevel")
        SettingsMigration.run(settings)
        XCTAssertNil(settings.object(forKey: "modelLevel"))
        XCTAssertNil(settings.object(forKey: "ModelLevel"))
    }

    func testEngineLevels() {
        XCTAssertEqual([nil, "Auto", "Low", "Medium", "High"].map(Shared.engineLevel), ["HIGH", "HIGH", "LOW", "MEDIUM", "HIGH"])
    }

    /// What 0.8.0 took from a layout's file becomes the user's, once: a second start and what the user set since stay.
    func testLayoutGesturesMovedOnce() throws {
        let home = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: home) }
        let layouts = home.appendingPathComponent("layouts")
        try FileManager.default.createDirectory(at: layouts, withIntermediateDirectories: true)
        try """
        <keyboard xmlns="https://youmo-ime/layout/1" id="mine" name="Mine" family="letters" based-on="qwerty">
          <row><key id="ha" label="哈" send="commit:哈" shortcut="mine/ha" swipe-up="commit:哈哈" swipe-down="commit:呵"/></row>
        </keyboard>
        """.write(to: layouts.appendingPathComponent("mine.xml"), atomically: true, encoding: .utf8)
        let text = { (key: String) in self.settings.string(forKey: key) ?? "" }

        FileManager.default.createFile(atPath: home.appendingPathComponent(".youmo-restore").path, contents: nil)
        SettingsMigration.moveLayoutGestures(settings, home: home)
        XCTAssertEqual(kept, [:], "a restore half done: nothing yet")

        SettingsMigration.moveLayoutGestures(settings, home: home, restored: true)
        XCTAssertTrue(text("key_lists").contains("哈哈"), text("key_lists"))
        XCTAssertTrue(text("key_swipes").contains("呵"), text("key_swipes"))

        let removed = text("key_swipes").split(separator: "\n").filter { !$0.hasPrefix("mine/ha") }.joined(separator: "\n")
        settings.set(removed, forKey: "key_swipes")
        SettingsMigration.moveLayoutGestures(settings, home: home, restored: true)
        XCTAssertEqual(text("key_swipes"), removed, "not put back")
    }
}
