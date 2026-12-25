import XCTest

/// The keyboard's defaults, written by hand where it reads the settings, against the shared table's.
final class SettingDefaultsTests: XCTestCase {
    func testASettingNotSetIsReadAsTheTablesDefault() throws {
        let name = UUID().uuidString
        let set = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { set.removePersistentDomain(forName: name) }
        let rows = settingRows(stored: [:], facts: [])
        // these texts' defaults are read out of an empty one too, by the engine
        for (key, row) in rows where !["two_finger_gestures", "key_lists", "scroll_lists"].contains(key) {
            switch row.value {
            case .bool(let on): set.set(on, forKey: key)
            case .int(let number): set.set(Int(number), forKey: key)
            case .float(let number): set.set(number, forKey: key)
            case .text(let text): set.set(text, forKey: key)
            }
        }
        XCTAssertNotNil(rows["keyboard_long_press_delay"])
        XCTAssertEqual(KeySettings(nil), KeySettings(set))
        XCTAssertEqual(KeySettings(), KeySettings(set))
        XCTAssertEqual(FxSettings(nil), FxSettings(set))
        XCTAssertEqual(FxSettings(), FxSettings(set))
        XCTAssertEqual(SizeStyle(nil), SizeStyle(set))
        XCTAssertEqual(SizeStyle(), SizeStyle(set))
    }
}
