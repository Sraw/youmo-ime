import UIKit
import XCTest

/// Android's cases of what the keyboard says to VoiceOver and keeps through its panels, on the iPhone's own keyboard.
final class KeptUatHarnessTests: UatHarnessCase {
    // @Uat("EN-61")
    func testBackFromAPanelASentenceStillStartsWithACapital() throws {
        try launch(methods: "keyboard-us,engine-pinyin")
        XCTAssertEqual(face("h")?.label, "H", "a sentence starts")
        toolbar()
        app.buttons["bar-cursor_move"].tap()
        XCTAssertTrue(app.buttons["edit-back"].waitForExistence(timeout: 5), "the panel is open")
        app.buttons["edit-back"].tap()
        app.buttons["key-h"].tap()
        wait("H")
    }

    /// A field that tells its older text takes no capital in the middle of it; one with none starts a sentence.
    func testASlipAfterOlderTextStartsSmall() throws {
        try launch()
        app.buttons["key-lang"].tap()
        // two slips: one taken back is never corrected again
        for (older, code, slip, right) in [("olderwords12", "recieve", "recieve", "receive "), ("", "teh", "Teh", "The ")] {
            h.otherField(text: older)
            // in a field's first half second nothing before the cursor is surely the keyboard's to correct
            h.advance(1)
            type(code)
            XCTAssertEqual(fieldText(), older + slip)
            app.buttons["key-space"].tap()
            wait(older + right)
            app.buttons["key-backspace"].tap()
            wait(older + slip)
        }
    }

    /// 按键音 and the toggles by their state; what opens a page has none to say.
    // @Uat("TB-452")
    func testTheMorePanelSaysOnAndOff() throws {
        for on in [true, false] {
            try launch(options: "sound_on_keypress=\(on ? "Enabled" : "Disabled")")
            h.hide()
            let moved = barMoved(stored: "", works: ToolbarWorks.names.map { $0.key }, key: "key_sound", place: "panel", at: nil, row: 390,
                                 preferred: 44, menu: true, reserved: 0)
            h.settings.set(try XCTUnwrap(moved).stored, forKey: ToolbarWorks.key)
            h.show()
            more()
            XCTAssertEqual(app.buttons["more-key_sound"].label, on ? "按键音：开" : "按键音：关")
            XCTAssertFalse(app.buttons["more-quick_input"].label.contains("："))
        }
    }

    /// The list a held key opens is said, then each the finger slides to: its keys are no elements of VoiceOver's.
    // @Uat("AX-43")
    func testAHeldKeysListIsSaid() throws {
        try launch()
        pick("Q", on: "q")
        let said = h.controller.keys.touches.said
        XCTAssertTrue(said.contains { $0.contains("Q") || $0.contains("大写") }, "\(said)")
        XCTAssertFalse(said.contains(""), "\(said)")
    }
}
