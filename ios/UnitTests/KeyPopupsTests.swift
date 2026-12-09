import XCTest

/// Which keys bubble, and what a key or a long press's item types (KeyPopups.swift).
final class KeyPopupsTests: XCTestCase {
    func testANineKeyWithoutAnEngineIsItsDigitNeverItsCode() {
        func press(_ key: String, composing: Bool) -> KeyPress { KeyPress.nine(key, composing: composing) { "code\($0)" } }
        XCTAssertEqual(press("6", composing: false), KeyPress(name: "code6", plain: "6"))
        XCTAssertEqual(press("0", composing: true), KeyPress(name: "code0", plain: "0"))
        XCTAssertEqual(press("0", composing: false), KeyPress(name: "0", plain: "0"))
        XCTAssertEqual(press("1", composing: true), KeyPress(name: "'", plain: "1"))
        XCTAssertEqual(press("1", composing: false), KeyPress(name: ",", plain: ","))
    }

    func testWhatAnItemTypes() {
        XCTAssertEqual(KeyPopups.typed("1", commit: "key"), .key("1"))
        XCTAssertEqual(KeyPopups.typed("ê", commit: "key"), .key("ê"))
        XCTAssertEqual(KeyPopups.typed(".com", commit: "key"), .text(".com"))
        XCTAssertEqual(KeyPopups.typed("?", commit: "text"), .text("?"))
        XCTAssertEqual(KeyPopups.typed("5", commit: "keypad:5"), .key("keypad:5"), "a keypad's, not the nine keys' 5")
        XCTAssertEqual(KeyPopups.typed("剪贴板", commit: "action:clipboard"), .nothing)
    }

    private func key(kind: String, role: String? = nil, label: String?, preview: String? = nil) -> KeyNode {
        let box = Box(left: 0, top: 0, right: 10, bottom: 10)
        return KeyNode(id: "k", kind: kind, role: role, shape: .rect(box, []), bounds: box, hit: .rect(box, []), states: [],
                       faces: [:], a11y: "", actions: preview.map { ["preview": $0] } ?? [:], label: label)
    }

    func testWhichKeysBubble() {
        XCTAssertTrue(KeyPopups.bubbles(key(kind: "letter", label: "q")))
        XCTAssertFalse(KeyPopups.bubbles(key(kind: "letter", label: "")))
        XCTAssertTrue(KeyPopups.bubbles(key(kind: "function", role: "comma", label: "，")))
        XCTAssertFalse(KeyPopups.bubbles(key(kind: "function", role: "space", label: "空格")))
        XCTAssertFalse(KeyPopups.bubbles(key(kind: "letter", label: "q", preview: "off")))
        XCTAssertTrue(KeyPopups.bubbles(key(kind: "function", role: "space", label: "空格", preview: "on")))
    }
}
