import UIKit
import XCTest

/// The nine keys' side column in its slot's face: drawn where the slot draws its face, not in the keys' gap around it
/// (hao half over the candidate bar, han into 符), the gap still its to touch, other syllables from their first.
final class NineColumnHarnessTests: HarnessCase {
    // @Uat("T9-116")
    func testNineColumnInItsFace() throws {
        try launch(nine: true)
        type("426")
        let first = try XCTUnwrap(h.find("nine-side-0") as? UIButton, app.debugDescription)
        XCTAssertEqual(first.currentTitle, "hao")
        let keys = try XCTUnwrap(h.controller.keys)
        let slot = try XCTUnwrap(keys.scene?.slots.first { $0.kind == "nine-side" })
        let s = keys.scale
        let whole = CGRect(x: slot.bounds.left / s, y: slot.bounds.top / s, width: slot.bounds.width / s,
                           height: slot.bounds.height / s)
        // the face as the painter fills it
        var face = CGRect.null
        for op in slot.ops {
            if case let .fill(shape, _, _) = op {
                let b = shape.bounds
                face = face.union(CGRect(x: b.left / s, y: b.top / s, width: b.width / s, height: b.height / s))
            }
        }
        XCTAssertFalse(face.isNull, "the theme fills the slot")
        XCTAssertLessThan(face.minY, whole.maxY)
        XCTAssertGreaterThan(face.minY, whole.minY, "no gap above the face: nothing to test")
        let list = try XCTUnwrap(first.superview as? UIScrollView)
        let shown = list.frame
        XCTAssertEqual(shown.minY, face.minY, accuracy: 0.5, "the column from the slot's top, in the gap: \(shown) \(face)")
        XCTAssertEqual(shown.maxY, face.maxY, accuracy: 0.5, "the column past the face's bottom: \(shown) \(face)")
        XCTAssertEqual(shown.minX, face.minX, accuracy: 0.5)
        XCTAssertEqual(shown.maxX, face.maxX, accuracy: 0.5)
        XCTAssertEqual(first.frame.height * 4, face.height, accuracy: 0.5, "four whole items in the face")
        // a touch in the gap above is the first in sight, as a touch anywhere in the slot was
        let gap = keys.convert(CGPoint(x: whole.midX, y: (whole.minY + face.minY) / 2), to: nil)
        XCTAssertTrue(h.window.hitTest(gap, with: nil) === first, "the gap above the face is not the column's")
        let below = keys.convert(CGPoint(x: whole.midX, y: (whole.maxY + face.maxY) / 2), to: nil)
        let last = try XCTUnwrap(h.find("nine-side-3") as? UIButton)
        XCTAssertTrue(h.window.hitTest(below, with: nil) === last, "the gap below the face is not the column's")

        // scrolled on, then other syllables: from their first
        app.buttons["key-reset"].tap()
        type("42")
        // the column is made anew where the scene changes: the one shown now
        let flung = try XCTUnwrap(h.find("nine-side-0") as? UIButton).superview as? UIScrollView
        flung?.setContentOffset(CGPoint(x: 0, y: first.frame.height * 3), animated: false)
        h.settle()
        XCTAssertEqual(flung?.contentOffset.y ?? 0, first.frame.height * 3, accuracy: 0.5, "42's column not scrolled on")
        type("6")
        let hao = try XCTUnwrap(h.find("nine-side-0") as? UIButton)
        XCTAssertEqual(hao.currentTitle, "hao")
        XCTAssertEqual((hao.superview as? UIScrollView)?.contentOffset.y ?? -1, 0, "426's syllables shown from where 42's were scrolled to")
    }

    private func column() -> [String] {
        (0..<40).map { app.buttons["nine-side-\($0)"] }.prefix { $0.exists }.map(\.label)
    }

    /// The other boards of nine keys have the column too: 双拼's the marks, then what its keys spell; English's its own.
    // @Uat("T9-117")
    func testTheOtherNinesColumns() throws {
        try launch(methods: "engine-shuangpin,engine-pinyin", options: "shuangpin_keyboard=NineKeys", key: "key-6")
        XCTAssertEqual(h.controller.keys.shownBoard, "ShuangpinNine")
        XCTAssertEqual(column().first, "，")
        app.buttons["nine-side-0"].tap()
        XCTAssertEqual(fieldText(), "，")
        // ni in 小鹤 and 自然码 both
        type("64")
        XCTAssertTrue(column().contains("ni"), "\(column())")
        step("sp9-column")
        topBackspace()
        app.buttons["key-reset"].tap()

        try launch(methods: "keyboard-us,engine-pinyin", options: "english_keyboard=NineKeys,t9_english_typing=MultiTap", key: "key-4")
        XCTAssertEqual(h.controller.keys.shownBoard, "EnglishNine")
        XCTAssertEqual(h.controller.keys.scene?.backspaceOnTop, true)
        XCTAssertTrue(column().contains("'"), "\(column())")
        XCTAssertFalse(column().contains("，"), "\(column())")
        app.buttons["nine-side-0"].tap()
        XCTAssertEqual(fieldText(), ",")
    }

    /// Come to rest on an item, the gap above the face is that item and the one below the last whole one, at every height
    /// of the keys: the scroll view rests on a whole pixel, some a little short of their item.
    // @Uat("T9-102")
    func testTheGapsAreTheWholeItemsBesideThem() throws {
        for height in stride(from: CGFloat(150), through: 190, by: 0.7) {
            let list = SlotList(frame: CGRect(x: 0, y: 6, width: 50, height: height), lanes: 1, rowHeight: height / 4,
                                slot: CGRect(x: 0, y: 0, width: 50, height: height + 12))
            list.show((0..<10).map { SlotList.Item(text: "\($0)", id: "item-\($0)", size: 16, color: .label) })
            for i in 0...6 {
                list.setContentOffset(CGPoint(x: 0, y: height / 4 * CGFloat(i)), animated: false)
                let b = list.bounds
                XCTAssertEqual(list.hitTest(CGPoint(x: 25, y: b.minY - 3), with: nil)?.tag, i, "above item \(i), \(height) pt")
                XCTAssertEqual(list.hitTest(CGPoint(x: 25, y: b.maxY + 3), with: nil)?.tag, i + 3, "below item \(i + 3), \(height) pt")
            }
        }
    }

    /// ⌄'s page has ⌫ in its first row, where these nine keys have it.
    private func topBackspace() {
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(h.controller.keys.board.hasPrefix("ExpandedTop"), h.controller.keys.board)
        app.buttons["expand"].tap()
        XCTAssertFalse(app.cells["expanded-0"].exists)
    }

    private static let onTop = ["backspace", "page-up", "page-down", "enter"]
    private static let below = ["page-up", "page-down", "backspace", "enter"]

    /// ⌄'s page opened over what is typed, its right column from the top, and closed again.
    private func side() throws -> [String] {
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        let keys = try XCTUnwrap(h.controller.keys.scene?.keys)
        app.buttons["expand"].tap()
        XCTAssertFalse(app.cells["expanded-0"].exists)
        // the bar of filters under the page is the same scene's
        return keys.filter { Self.onTop.contains($0.id) }.sorted { $0.bounds.top < $1.bounds.top }.map(\.id)
    }

    /// ⌫ first in the right column over the boards that have it in their top row, and third as before over the others.
    // @Uat("KB-132", "KB-133", "KB-137")
    func testTheSideFollowsTheKeyboardsBackspace() throws {
        for (board, first, column) in [("NineKeys", "6", Self.onTop), ("ZhuyinNine", "r3c2", Self.onTop), ("Full", "n", Self.below),
                                       ("Keys14", "r3c3", Self.below), ("Keys18", "r3c4", Self.below),
                                       ("ZhuyinFull", "u", Self.below)] {
            try launch(options: "pinyin_keyboard=\(board)", key: "key-\(first)")
            app.buttons["key-\(first)"].tap()
            XCTAssertEqual(try side(), column, board)
        }
        try launch(methods: "engine-stroke,keyboard-us", key: "key-h")
        app.buttons["key-h"].tap()
        XCTAssertEqual(try side(), Self.onTop, "strokes")
        try launch(methods: "engine-shuangpin,keyboard-us", options: "ShuangpinProfile=Luan17", key: "key-h")
        type("h")
        XCTAssertEqual(try side(), Self.below, "Luan17")
    }

    /// One-handed, the same.
    // @Uat("KB-134")
    func testTheSideOneHanded() throws {
        for (nine, column) in [(true, Self.onTop), (false, Self.below)] {
            try launch(nine: nine)
            h.controller.keys.oneHanded = "right"
            h.settle()
            type(nine ? "64" : "ni")
            XCTAssertEqual(try side(), column, "nine \(nine)")
        }
    }

    /// A layout of the user's own by where its ⌫ is: the nine keys' moved to 0's place, the 26 keys' to q's.
    // @Uat("KB-135")
    func testTheSideFollowsAnOwnLayout() throws {
        let backspace = "<key id=\"backspace\"[^>]*/>"
        try own("nine", backspace, "<key id=\"0\"[^>]*/>")
        type("64")
        XCTAssertEqual(try order("backspace", "0"), ["0", "backspace"], "the own board's ⌫ is not below its 0")
        XCTAssertEqual(try side(), Self.below)

        // the widths swapped too: each row as wide as before
        try own("qwerty", backspace, "<key id=\"q\"(?s:.*?)</key>") {
            $0.replacingOccurrences(of: "kind=\"function\" width=\"1.5\" icon=\"backspace\"", with: "kind=\"function\" icon=\"backspace\"")
                .replacingOccurrences(of: "<key id=\"q\" label", with: "<key id=\"q\" width=\"1.5\" label")
        }
        type("ni")
        XCTAssertEqual(try order("backspace", "q"), ["backspace", "q"], "the own board's ⌫ is not above its q")
        XCTAssertEqual(try side(), Self.onTop)
    }

    private func order(_ a: String, _ b: String) throws -> [String] {
        try XCTUnwrap(h.controller.keys.scene).keys.filter { [a, b].contains($0.id) }.sorted { $0.bounds.top < $1.bounds.top }.map(\.id)
    }

    /// Pinyin on the app's [board] made the user's own as my-[board], [a] and [b] (whole elements) swapped.
    private func own(_ board: String, _ a: String, _ b: String, widths: (String) -> String = { $0 }) throws {
        let file = try XCTUnwrap(Bundle(for: KeyboardHarness.self).url(forResource: board, withExtension: "xml"))
        let text = try String(contentsOf: file, encoding: .utf8)
        let first = String(text[try XCTUnwrap(text.range(of: a, options: .regularExpression))])
        let second = String(text[try XCTUnwrap(text.range(of: b, options: .regularExpression))])
        var moved = widths(text.replacingOccurrences(of: first, with: "@A@").replacingOccurrences(of: second, with: first)
            .replacingOccurrences(of: "@A@", with: second))
        let head = try XCTUnwrap(moved.range(of: "id=\"\(board)\" name=\"[^\"]*\"", options: .regularExpression))
        moved.replaceSubrange(head, with: "id=\"my-\(board)\" name=\"我的\" based-on=\"\(board)\"")
        if h == nil { try harness() }
        let dir = h.home.appendingPathComponent("layouts", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try moved.write(to: dir.appendingPathComponent("my-\(board).xml"), atomically: true, encoding: .utf8)
        try launch(options: "pinyin_keyboard=Custom,pinyin_keyboard_layout=my-\(board)", key: board == "nine" ? "key-6" : "key-n")
    }
}
