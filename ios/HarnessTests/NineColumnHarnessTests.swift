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
}
