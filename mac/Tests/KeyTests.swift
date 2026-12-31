import AppKit
import XCTest

final class KeyTests: XCTestCase {
    private func press(_ code: UInt16, _ typed: String, _ flags: NSEvent.ModifierFlags = [], type: NSEvent.EventType = .keyDown,
                       at: TimeInterval = 1, again: Bool = false) -> Press {
        Press(NSEvent.keyEvent(with: type, location: .zero, modifierFlags: flags, timestamp: at, windowNumber: 0, context: nil,
                               characters: typed, charactersIgnoringModifiers: typed, isARepeat: again, keyCode: code)!)
    }

    func testAnEventsValues() {
        let p = press(0, "a", type: .keyUp, at: 12.345, again: true)
        XCTAssertEqual([p.up, p.modifier, p.repeat], [true, false, true])
        XCTAssertEqual(p.timeMs, 12345)
        let shift = press(56, "", .shift, type: .flagsChanged)
        XCTAssertEqual([shift.modifier, shift.up], [true, false])
        XCTAssertEqual(macKey(press: shift, held: 0)?.sym, 0xFFE1)
    }

    func testWhatIsTypedIsTheLayoutsWithoutCtrlAndCommand() throws {
        // over ssh the layout is this account's; on another than a US one the places type others
        try XCTSkipUnless(press(12, "q").plain == "q", "not a US layout")
        let command = try XCTUnwrap(macKey(press: press(8, "c", .command), held: 0))
        XCTAssertEqual([command.sym, command.states], [0x63, 64])
        let ctrl = try XCTUnwrap(macKey(press: press(8, "\u{3}", .control), held: 0))
        XCTAssertEqual([ctrl.sym, ctrl.states], [0x63, 4], "not the control character")
        XCTAssertEqual(ctrl.vk, 0x43)
        let mark = try XCTUnwrap(macKey(press: press(39, "\"", [.control, .shift]), held: 0))
        XCTAssertEqual([mark.sym, mark.states], [0x22, 5])
        XCTAssertEqual(mark.vk, 0xDE)
        let option = try XCTUnwrap(macKey(press: press(0, "å", .option), held: 0))
        XCTAssertEqual(option.sym, 0xE5)
        XCTAssertTrue(option.altGr)
    }
}
