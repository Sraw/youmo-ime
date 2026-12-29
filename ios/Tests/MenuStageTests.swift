import XCTest
@testable import Youmo

/// A key's long press in its editor, over the key.
final class MenuStageTests: XCTestCase {
    private var was: [String: Any?] = [:]

    override func setUp() {
        for key in ["key_lists", "key_swipes", "scroll_lists"] {
            was[key] = Shared.settings?.object(forKey: key)
            Shared.settings?.removeObject(forKey: key)
        }
    }

    override func tearDown() {
        for (key, value) in was { Shared.settings?.set(value ?? nil, forKey: key) }
    }

    /// The view as laid out, kept as a picture of [name], and the words on the key under the popup.
    private func shown(_ editor: ListEditor, _ slotKey: String, _ name: String) -> String {
        let view = MenuStageView(editor: editor, slotKey: slotKey)
        view.show(dark: false)
        view.frame = CGRect(x: 0, y: 0, width: 340, height: view.height(for: 340))
        view.layoutIfNeeded()
        let png = UIGraphicsImageRenderer(bounds: view.bounds).image { view.layer.render(in: $0.cgContext) }
        let kept = XCTAttachment(image: png)
        (kept.name, kept.lifetime) = (name, .keepAlways)
        add(kept)
        return view.key?.label ?? ""
    }

    // @Uat("KB-497")
    func testTheNineKeysOneReadsAsItsListIsEdited() throws {
        let editor = SwipeEditor(now: SwipeKeysView.read(), undo: nil, boards: [], layouts: [])
        let one = try XCTUnwrap(editor.keyEditor(slotKey: "t9/1"))
        XCTAssertEqual(shown(one, "t9/1", "one"), "：；～")
        one.tap(index: UInt32(try XCTUnwrap(one.items().firstIndex { $0.text == ":" })))
        one.delete()
        XCTAssertEqual(shown(one, "t9/1", "one-deleted"), "；～……")
        XCTAssertEqual(one.add(text: "${year}", mark: "v"), .added)
        one.tap(index: UInt32(one.items().count - 1))
        _ = shown(one, "t9/1", "one-marked")
    }

    func testAnEmptiedListIsNotSaidToHaveAFirst() {
        XCTAssertEqual(MenuStage.line(empty: true, selected: nil, opens: nil, refused: false), "长按这个键不弹出字符。")
        XCTAssertEqual(MenuStage.line(empty: false, selected: nil, opens: nil, refused: false), "和键盘上弹出的一样排，手指下的是首选")
    }
}
