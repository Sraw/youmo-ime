import XCTest

/// What a key or a long press's item types (KeyPopups.swift).
final class KeyPopupsTests: XCTestCase {
    func testWhatAnItemTypes() {
        XCTAssertEqual(KeyPopups.typed("1", commit: "key"), .key("1"))
        XCTAssertEqual(KeyPopups.typed("ê", commit: "key"), .key("ê"))
        XCTAssertEqual(KeyPopups.typed(".com", commit: "key"), .text(".com"))
        XCTAssertEqual(KeyPopups.typed("?", commit: "text"), .text("?"))
        XCTAssertEqual(KeyPopups.typed("5", commit: "keypad:5"), .key("keypad:5"), "a keypad's, not the nine keys' 5")
        XCTAssertEqual(KeyPopups.typed("剪贴板", commit: "action:clipboard"), .nothing)
    }
}
