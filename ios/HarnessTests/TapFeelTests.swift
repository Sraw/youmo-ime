import UIKit
import XCTest

final class TapFeelTests: XCTestCase {
    /// What a finger down on each sounds like; nothing for a shade, a label, a button turned off, a menu's.
    // @Uat("PAN-71")
    func testWhatIsTappedSoundsAsAKey() {
        let button = UIButton(), icon = UIView(), delete = UIButton(), off = UIButton(), shade = UIControl(), plain = UILabel()
        button.addSubview(icon)
        delete.accessibilityIdentifier = "edit-backspace"
        off.isEnabled = false
        let cell = UICollectionViewCell(), inCell = UILabel(), row = UITableViewCell()
        cell.contentView.addSubview(inCell)
        let sheet = UIView(), inSheet = UIButton()
        sheet.accessibilityIdentifier = "clip-sheet"
        sheet.addSubview(inSheet)
        let rows: [(why: String, view: UIView?, want: KeyFeedback.Sound?)] = [
            ("a button", button, .letter), ("its icon", icon, .letter), ("backspace", delete, .delete), ("turned off", off, nil),
            ("a shade", shade, nil), ("a label", plain, nil), ("a card", inCell, .letter), ("a row", row, .letter),
            ("a dialog's", inSheet, nil), ("nothing", nil, nil),
        ]
        for row in rows { XCTAssertEqual(TapFeel.sound(row.view), row.want, row.why) }
    }

    func testItHoldsNoTouchUp() {
        var heard = 0
        let feel = TapFeel { _ in heard += 1 }
        XCTAssertFalse(feel.cancelsTouchesInView || feel.delaysTouchesBegan || feel.delaysTouchesEnded)
        XCTAssertFalse(feel.canPrevent(UITapGestureRecognizer()) || feel.canBePrevented(by: UIPanGestureRecognizer()))
        feel.began(on: UIButton())
        feel.began(on: UIView())
        XCTAssertEqual(heard, 1)
    }
}
