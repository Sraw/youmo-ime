import XCTest

/// The keyboard's sizes under the settings' names, which the app writes them under.
final class SizeStyleTests: XCTestCase {
    func testTheBottomIsReadForEachWayTheScreenIsHeld() throws {
        let name = UUID().uuidString
        let store = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { store.removePersistentDomain(forName: name) }
        XCTAssertEqual(SizeStyle(store).sizes.bottomOver, [-1, -1])
        XCTAssertFalse(SizeStyle(store).sizes.bottomFlush)
        store.set(12, forKey: "keyboard_bottom_over")
        store.set(7, forKey: "keyboard_bottom_over_landscape")
        store.set(1, forKey: "keyboard_bottom_flush")
        XCTAssertEqual(SizeStyle(store).sizes.bottomOver, [12, 7])
        XCTAssertTrue(SizeStyle(store).sizes.bottomFlush)
    }
}
