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
}
