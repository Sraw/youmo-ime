import XCTest

/// A long press's keys placed and picked by the finger, and what an item types (KeyPopups.swift).
final class KeyPopupsTests: XCTestCase {
    func testPlaces() {
        XCTAssertEqual(Places(row: 0, first: -1, focus: 0, count: 2), Places(split: 0, inRow: -1, focus: 0))
        XCTAssertEqual(Places(row: 0, first: 1, focus: 0, count: 2), Places(split: 0, inRow: -1, focus: 1))
        // a focus past the row: the row's middle under the key
        XCTAssertEqual(Places(row: 3, first: -1, focus: 5, count: 8), Places(split: 3, inRow: 1, focus: 5))
    }

    // q's list (1 Q) over a key at the keyboard's left edge, 100 px of bar above
    private let outer = Box(left: 0, top: -100, right: 400, bottom: 300)
    private let trigger = Box(left: 0, top: 10, right: 40, bottom: 60)

    private func qGrid() -> PopupGrid {
        var grid = PopupGrid(count: 2, places: Places(row: 0, first: 0, focus: 0, count: 2), keyHeight: 40, lift: 6,
                             outer: outer, trigger: trigger)
        grid.place(keyWidth: 50, keyHeight: 40, lift: 6, outer: outer, trigger: trigger)
        return grid
    }

    func testGridAtTheEdge() {
        let grid = qGrid()
        XCTAssertEqual(grid.columns, 2)
        XCTAssertEqual(grid.rowCount, 1)
        // the first column over the key, kept inside the keyboard, its foot the lift above the key
        XCTAssertEqual(grid.keyOrders, [[0, 1]])
        XCTAssertEqual(grid.focusColumn, 0)
        XCTAssertEqual(grid.left, 0)
        XCTAssertEqual(grid.top, -36)
        XCTAssertEqual(grid.opened, 0)
    }

    func testRowsWidenWhenTooTall() {
        let places = Places(row: 0, first: 0, focus: 0, count: 13)
        let high = Box(left: 0, top: -300, right: 400, bottom: 300)
        let roomy = PopupGrid(count: 13, places: places, keyHeight: 40, lift: 6, outer: high, trigger: trigger)
        XCTAssertEqual(roomy.columns, 5)
        XCTAssertEqual(roomy.rowCount, 3)
        // 104 px above the key: three rows of 40 do not fit, two of 7 do
        let low = Box(left: 0, top: 10 - 6 - 104, right: 400, bottom: 300)
        let tight = PopupGrid(count: 13, places: places, keyHeight: 40, lift: 6, outer: low, trigger: trigger)
        XCTAssertEqual(tight.columns, 7)
        XCTAssertEqual(tight.rowCount, 2)
    }

    func testSlideToPick() {
        let grid = qGrid()
        // steps of 0.6 a key: 30 px across, 24 down
        var focus = grid.focus(keyWidth: 50, keyHeight: 40, trigger: trigger)
        XCTAssertEqual(focus.moveTo(20, 80), 0)
        // within the slack past the middle: still the first
        XCTAssertEqual(focus.moveTo(38, 80), 0)
        XCTAssertEqual(focus.moveTo(51, 80), 1)
        XCTAssertEqual(focus.focused, 1)
        XCTAssertEqual(focus.moveTo(20, 80), 0)
        // past the edge the finger was at when it opened (96 - 80 below): cancelled, and back again
        XCTAssertEqual(focus.moveTo(20, 97), PopupFocus.cancelled)
        XCTAssertEqual(focus.moveTo(20, 96), 0)
    }

    func testAGapPicksTheNearest() {
        var focus = PopupFocus(rows: [[0, 1, 2], [3, -1, -1]], startRow: 0, startColumn: 1, stepX: 30, stepY: 24,
                               cancelBelow: 50, cancelAt: .nan)
        XCTAssertEqual(focus.moveTo(0, 0), 1)
        XCTAssertEqual(focus.moveTo(0, -30), 3)
        XCTAssertEqual(focus.moveTo(0, 51), PopupFocus.cancelled)
    }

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
