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

    private func column() throws -> SlotList {
        func find(_ v: UIView) -> SlotList? {
            if let l = v as? SlotList, l.fingers != nil { return l }
            return v.subviews.lazy.compactMap(find).first
        }
        return try XCTUnwrap(find(h.controller.keys))
    }

    private func labels() -> [String] {
        (0..<40).map { app.buttons["nine-side-\($0)"] }.prefix { $0.exists }.map(\.label)
    }

    private var stored: String { Shared.settings?.string(forKey: "scroll_lists") ?? "" }

    private static let own = "scroll_lists=@1\\nnine\tt|，\tt|。\tt|？\tt|！\tt|、\tt|：\tt|～\tc|copy"

    /// Held, lifted, picked: to the front, taken back; a tap beside the menu types nothing; 编辑 says where.
    // @Uat("KB-117")
    func testAHeldItemsMenu() throws {
        try launch(nine: true, options: Self.own)
        let was = labels()
        app.buttons["nine-side-2"].press(forDuration: 0.6)
        XCTAssertEqual(["front", "edit", "remove"].map { app.buttons["column-menu-\($0)"].label }, ["移到最前", "编辑这一列…", "删除「？」"])
        XCTAssertEqual(try column().held, 2, "drawn pressed")
        XCTAssertEqual(fieldText(), h.proxy.placeholder, "the hold types nothing")
        app.buttons["column-menu-front"].tap()
        XCTAssertFalse(app.buttons["column-menu-edit"].exists)
        XCTAssertEqual(labels(), ["？", "，", "。"] + was[3...])
        XCTAssertEqual(app.staticTexts["notice"].label, "已移到最前")
        app.buttons["undo-act"].tap()
        XCTAssertEqual(labels(), was)

        app.buttons["nine-side-0"].press(forDuration: 0.6)
        XCTAssertFalse(app.buttons["column-menu-front"].exists, "the first already")
        app.buttons["menu-outside"].tap()
        XCTAssertFalse(app.buttons["column-menu-edit"].exists)
        XCTAssertNil(try column().held)

        app.buttons["nine-side-1"].press(forDuration: 0.6)
        app.buttons["column-menu-edit"].tap()
        XCTAssertEqual(app.staticTexts["notice"].label, "在幽默输入法 App 的「按键字符和快捷键」里编辑")
        XCTAssertEqual(fieldText(), h.proxy.placeholder)
    }

    /// 删除 by its name, a command's too; its undo gone after 3 s, and not over a list changed since.
    // @Uat("KB-117")
    func testAnItemRemoved() throws {
        try launch(nine: true, options: Self.own)
        let was = labels()
        app.buttons["nine-side-6"].press(forDuration: 0.6)
        app.buttons["column-menu-remove"].tap()
        XCTAssertEqual(labels(), was.filter { $0 != "～" })
        XCTAssertEqual(app.staticTexts["notice"].label, "已删除「～」")
        app.buttons["undo-act"].tap()
        XCTAssertEqual(labels(), was)
        app.buttons["nine-side-7"].press(forDuration: 0.6)
        XCTAssertEqual(app.buttons["column-menu-remove"].label, "删除「复制」")
        app.buttons["column-menu-remove"].tap()
        XCTAssertEqual(app.staticTexts["notice"].label, "已删除「复制」")
        sleep(4)
        XCTAssertFalse(app.buttons["undo-act"].exists)
        XCTAssertEqual(labels(), was.dropLast())
    }

    /// An address's own list is the one changed; another field puts the menu away.
    // @Uat("KB-117")
    func testAnAddressColumnsMenu() throws {
        try launch(nine: true)
        let plain = labels()
        h.otherField { $0.keyboardType = .URL }
        let at = try XCTUnwrap(labels().firstIndex(of: ".com"))
        app.buttons["nine-side-\(at)"].press(forDuration: 0.6)
        app.buttons["column-menu-remove"].tap()
        XCTAssertFalse(labels().contains(".com"))
        XCTAssertTrue(stored.contains("url"), stored)
        app.buttons["nine-side-1"].press(forDuration: 0.6)
        XCTAssertTrue(app.buttons["column-menu-edit"].exists)
        h.otherField()
        XCTAssertFalse(app.buttons["column-menu-edit"].exists)
        XCTAssertEqual(labels(), plain)
    }

    /// Syllables are the typing's: no menu. The only item of a list has no 删除.
    // @Uat("KB-117")
    func testWhatHasNoMenu() throws {
        try launch(nine: true, options: "scroll_lists=@1\\nnine\tt|。")
        app.buttons["nine-side-0"].press(forDuration: 0.6)
        XCTAssertTrue(app.buttons["column-menu-edit"].exists)
        XCTAssertFalse(app.buttons["column-menu-remove"].exists)
        app.buttons["menu-outside"].tap()
        for k in ["6", "4"] { app.buttons["key-\(k)"].tap() }
        XCTAssertTrue(h.until { labels().contains("ni") }, "\(labels())")
        app.buttons["nine-side-0"].press(forDuration: 0.6)
        XCTAssertFalse(app.buttons["column-menu-edit"].exists)
    }

    /// The column drawn again stays where it was, at 123 and back too; from its top in another field, and once the
    /// syllables were in its place.
    // @Uat("KB-117")
    func testTheColumnStaysWhereItWas() throws {
        try launch(nine: true, options: Self.own)
        try column().row = 3
        h.controller.keys.marksChanged()
        XCTAssertEqual(try column().row, 3, accuracy: 0.05)
        let kept = try column()
        h.controller.keys.returnKey = .search
        XCTAssertTrue(try column() === kept, "a finger dragging it goes on")
        app.buttons["key-numbers"].tap()
        XCTAssertEqual(try column().row, 0, accuracy: 0.05)
        app.buttons["key-back"].tap()
        XCTAssertEqual(try column().row, 3, accuracy: 0.05)
        app.buttons["nine-side-5"].press(forDuration: 0.6)
        app.buttons["column-menu-remove"].tap()
        XCTAssertEqual(try column().row, 3, accuracy: 0.05, "edited where it was")
        h.otherField()
        XCTAssertEqual(try column().row, 0, accuracy: 0.05)
        try column().row = 2
        app.buttons["key-6"].tap()
        XCTAssertTrue(h.until { !labels().contains("，") })
        app.buttons["key-backspace"].tap()
        XCTAssertTrue(h.until { labels().contains("，") })
        XCTAssertEqual(try column().row, 0, accuracy: 0.05)
    }

    /// The keyboard hidden and shown in the same field, a controller made anew: the column where it was left; at its top
    /// in another field, and in a new process.
    // @Uat("PAN-36")
    func testTheColumnStaysInTheSameFieldShownAgain() throws {
        try launch(nine: true, options: Self.own)
        func again(_ field: () -> Void = {}) throws -> CGFloat {
            h.hide()
            field()
            h.show()
            app.buttons["key-numbers"].tap()
            return try column().row
        }
        app.buttons["key-numbers"].tap()
        try column().row = 4
        h.settle()
        XCTAssertEqual(try again(), 4, accuracy: 0.05)
        XCTAssertEqual(try again(), 4, accuracy: 0.05)
        XCTAssertEqual(try again { h.proxy.another() }, 0, accuracy: 0.05)
        try column().row = 4
        h.settle()
        h.relaunch()
        app.buttons["key-numbers"].tap()
        XCTAssertEqual(try column().row, 0, accuracy: 0.05, "a new process")
    }

    /// Two fingers on the column pick nothing; the next one alone does.
    // @Uat("KB-117")
    func testTwoFingersOnTheColumn() throws {
        try launch(nine: true, options: Self.own)
        let list = try column(), fingers = try XCTUnwrap(list.fingers)
        let ids = [NSObject(), NSObject()].map(ObjectIdentifier.init)
        let buttons = list.subviews.compactMap { $0 as? UIButton }.sorted { $0.tag < $1.tag }
        for i in 0...1 { fingers.began(ids[i], at: buttons[i].center) }
        for i in 0...1 {
            fingers.ended(ids[i])
            buttons[i].sendActions(for: .touchUpInside)
        }
        h.advance(1)
        XCTAssertEqual(fieldText(), h.proxy.placeholder)
        XCTAssertFalse(app.buttons["column-menu-edit"].exists)
        app.buttons["nine-side-0"].tap()
        XCTAssertEqual(fieldText(), "，")
    }

    /// A tap on the bar closes the menu and does no more; so does a panel opened another way.
    // @Uat("KB-117")
    func testTheMenuGoesAtTheBarAndUnderAPanel() throws {
        try launch(nine: true, options: Self.own)
        app.buttons["nine-side-1"].press(forDuration: 0.6)
        XCTAssertTrue(app.buttons["column-menu-edit"].exists)
        let keys = h.controller.keys, root = try XCTUnwrap(keys.split?.superview?.superview)
        let bar = CGPoint(x: root.bounds.midX, y: root.convert(keys.bounds, from: keys).minY - 10)
        let hit = root.hitTest(bar, with: nil) as? UIButton
        XCTAssertEqual(hit?.accessibilityIdentifier, "menu-outside", "the bar's taps are the menu's")
        hit?.sendActions(for: .touchUpInside)
        h.settle()
        XCTAssertFalse(app.buttons["column-menu-edit"].exists)
        app.buttons["nine-side-1"].press(forDuration: 0.6)
        XCTAssertTrue(app.buttons["column-menu-edit"].exists)
        keys.gesture(.command("clipboard"))
        h.settle()
        XCTAssertFalse(app.buttons["column-menu-edit"].exists)
        XCTAssertNil(try column().held)
    }

    /// A column kept has the colours of the look it is drawn in now.
    // @Uat("KB-117")
    func testAColumnKeptInAnotherLook() throws {
        try launch(nine: true, options: Self.own)
        step("column-light")
        let light = try column(), was = light.pressed
        step("column-dark")
        XCTAssertTrue(try column() === light)
        XCTAssertEqual(light.pressed, UIColor(argb: try XCTUnwrap(h.controller.keys.colors["keyPressHighlight"])))
        XCTAssertNotEqual(light.pressed, was)
        app.buttons["nine-side-2"].press(forDuration: 0.6)
        let row = light.subviews.compactMap { $0 as? UIButton }.first { $0.tag == 2 }
        XCTAssertEqual(row?.backgroundColor, light.pressed)
    }

    /// The lists changed in the app under a column not read again: the menu is of what is shown, and removes nothing else.
    // @Uat("KB-117")
    func testAMenuOverListsChangedInTheApp() throws {
        try launch(nine: true, options: Self.own)
        let now = "@1\nnine\tt|！\tt|～\tt|。"
        Shared.settings?.set(now, forKey: "scroll_lists")
        app.buttons["nine-side-1"].press(forDuration: 0.6)
        XCTAssertEqual(app.buttons["column-menu-remove"].label, "删除「。」")
        app.buttons["column-menu-remove"].tap()
        XCTAssertEqual(stored, now)
        XCTAssertEqual(labels(), ["！", "～", "。"], "read again")
    }

    /// Drawn again, a column with a command keeps the finger's press.
    // @Uat("KB-117")
    func testAPressOutlivesARedraw() throws {
        try launch(nine: true, options: Self.own)
        let row = try XCTUnwrap(try column().subviews.compactMap { $0 as? UIButton }.first { $0.tag == 1 })
        row.isHighlighted = true
        h.controller.keys.marksChanged()
        XCTAssertTrue(row.isHighlighted)
    }
}
