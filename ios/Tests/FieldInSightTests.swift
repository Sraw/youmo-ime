import UIKit
import XCTest
@testable import Youmo

/// A field under a keyboard that grew is scrolled to, as far as needed.
final class FieldInSightTests: XCTestCase {
    private var window: UIWindow!
    private var scroll: UIScrollView!
    private var screen: CGRect { window.screen.bounds }

    override func setUpWithError() throws {
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        window = UIWindow(windowScene: scene)
        window.frame = window.screen.bounds
        window.rootViewController = UIViewController()
        window.isHidden = false
        scroll = UIScrollView(frame: window.bounds)
        scroll.contentInsetAdjustmentBehavior = .never
        scroll.contentSize = CGSize(width: 300, height: 3000)
        window.addSubview(scroll)
    }

    override func tearDown() { window.isHidden = true }

    /// How far it scrolled for [field] at [y], [height] tall, with the keyboard [keyboard] tall.
    private func scrolled(_ field: UIView, y: CGFloat, height: CGFloat = 40, keyboard: CGFloat, lift: CGFloat = 0) -> CGFloat {
        field.frame = CGRect(x: 0, y: y, width: 300, height: height)
        scroll.addSubview(field)
        scroll.contentOffset = .zero
        FieldInSight.show(field, above: CGRect(x: 0, y: screen.maxY - keyboard - lift, width: screen.width, height: keyboard))
        let until = Date().addingTimeInterval(1)
        while Date() < until { RunLoop.current.run(until: Date().addingTimeInterval(0.05)) }
        return scroll.contentOffset.y
    }

    func testScrolledOnlyWhereCovered() {
        let top = screen.maxY - 400
        XCTAssertEqual(scrolled(UITextField(), y: top - 60, keyboard: 400), 0, "in sight: not moved")
        XCTAssertEqual(scrolled(UITextField(), y: top + 50, keyboard: 400), 98, accuracy: 1)
        XCTAssertEqual(scrolled(UITextField(), y: top - 20, keyboard: 400), 28, accuracy: 1, "half covered")
        XCTAssertEqual(scrolled(UITextField(), y: top + 50, keyboard: 0), 0, "none")
        XCTAssertEqual(scrolled(UITextField(), y: top + 50, keyboard: 400, lift: 60), 0, "a floating one")
    }

    /// One taller than the room: the line typed in.
    func testATallFieldByItsCaret() {
        let text = UITextView()
        text.isScrollEnabled = false
        text.text = "一\n二\n三"
        XCTAssertEqual(scrolled(text, y: 100, height: screen.height, keyboard: 400), 0, "its third line is in sight")
    }
}
