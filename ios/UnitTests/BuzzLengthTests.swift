import XCTest

/// 按键振动时长 read by Android's names, in its 0–100 ms; none set, the system's tap.
final class BuzzLengthTests: XCTestCase {
    func testBuzzLengths() throws {
        let name = "buzz-length-test"
        let store = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { store.removePersistentDomain(forName: name) }
        XCTAssertEqual(KeySettings(store).buzzMs, 0)
        store.set(30, forKey: "button_vibration_press_milliseconds")
        store.set(80, forKey: "button_vibration_long_press_milliseconds")
        let s = KeySettings(store)
        XCTAssertEqual([s.buzzMs, s.longBuzzMs], [30, 80])
        store.set(500, forKey: "button_vibration_press_milliseconds")
        XCTAssertEqual(KeySettings(store).buzzMs, 0, "out of the setting's bounds")
    }
}
