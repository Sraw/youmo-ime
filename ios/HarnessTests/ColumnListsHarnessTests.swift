import UIKit
import XCTest

/// 滑动列's items beside the keys: commands, texts of several characters and those kept as they are.
final class ColumnListsHarnessTests: HarnessCase {
    // @Uat("KB-482")
    func testTheNumbersColumnHasCommands() throws {
        try launch(options: "scroll_lists=@1\\nnumber\tt|%\tc|paste\tt|https://")
        UIPasteboard.general.string = "贴的"
        app.buttons["key-numbers"].tap()
        for id in ["scroll-%", "scroll-paste", "scroll-https://"] { XCTAssertTrue(app.buttons[id].exists, id) }
        XCTAssertEqual(app.buttons["scroll-paste"].label, "粘贴")
        for id in ["scroll-%", "scroll-paste", "scroll-https://"] { app.buttons[id].tap() }
        XCTAssertEqual(fieldText(), "%贴的https://")
    }

    // @Uat("KB-482")
    func testThePanelsCommandInAColumn() throws {
        try launch(options: "scroll_lists=@1\\nnumber\tc|panel\tt|%")
        app.buttons["key-numbers"].tap()
        app.buttons["scroll-panel"].tap()
        XCTAssertTrue(app.buttons["more-close"].waitForExistence(timeout: 3), app.debugDescription)
    }

    // @Uat("KB-482")
    func testTheNineKeysColumn() throws {
        try launch(nine: true, options: "scroll_lists=@1\\nnine\tt|.\tr|!\tt|https://\tc|paste")
        UIPasteboard.general.string = "贴的"
        XCTAssertEqual(app.buttons["nine-side-1"].label, "!", "kept as it is")
        XCTAssertEqual(app.buttons["nine-side-3"].label, "粘贴")
        for (i, text) in ["。", "!", "https://", "贴的"].enumerated() {
            let had = fieldText() == h.proxy.placeholder ? "" : fieldText()
            app.buttons["nine-side-\(i)"].tap()
            XCTAssertEqual(fieldText(), had + text)
        }
    }

    /// 复制 reads the field: not a password's.
    // @Uat("KB-482")
    func testACommandThatReadsTheFieldInAPassword() throws {
        try launch(["-text", "abc"], options: "scroll_lists=@1\\nnumber\tc|cut\tt|%")
        h.otherField(text: "abc") { $0.isSecureTextEntry = true }
        h.proxy.select(NSRange(location: 0, length: 3))
        app.buttons["key-numbers"].tap()
        XCTAssertTrue(app.buttons["scroll-cut"].exists, app.debugDescription)
        app.buttons["scroll-cut"].tap()
        XCTAssertEqual(fieldText(), "abc")
    }
}
