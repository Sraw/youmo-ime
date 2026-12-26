import UIKit
import UIKit.UIGestureRecognizerSubclass

/// What is tapped past the scene's keys feels as a key as the finger comes down (Android's CustomGestureView): the bar, the
/// panels, the lists of a board. It takes no touch and holds none up; the scene's keys feel by their own ([SceneTouches]).
final class TapFeel: UIGestureRecognizer {
    private let pressed: (KeyFeedback.Sound) -> Void
    /// Each finger down (true) or up, on the view it came down on, and the views of those down now.
    var finger: (UIView?, Bool, [UIView?]) -> Void = { _, _, _ in }

    private func down(_ event: UIEvent) -> [UIView?] {
        (event.touches(for: self) ?? []).filter { $0.phase != .ended && $0.phase != .cancelled }.map(\.view)
    }

    init(_ pressed: @escaping (KeyFeedback.Sound) -> Void) {
        self.pressed = pressed
        super.init(target: nil, action: nil)
        cancelsTouchesInView = false
        delaysTouchesBegan = false
        delaysTouchesEnded = false
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        for t in touches {
            began(on: t.view)
            finger(t.view, true, down(event))
        }
    }

    // left possible while any finger is down: once failed, the next finger's coming down would not be told
    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) { ended(touches, event) }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) { ended(touches, event) }

    private func ended(_ touches: Set<UITouch>, _ event: UIEvent) {
        for t in touches { finger(t.view, false, down(event)) }
        if event.touches(for: self)?.allSatisfy({ $0.phase == .ended || $0.phase == .cancelled }) != false { state = .failed }
    }

    override func canPrevent(_ other: UIGestureRecognizer) -> Bool { false }

    override func canBePrevented(by other: UIGestureRecognizer) -> Bool { false }

    /// A finger down on [view], the hit test's.
    func began(on view: UIView?) {
        if let sound = Self.sound(view) { pressed(sound) }
    }

    // delete as on the keys
    private static let deletes: Set = ["edit-backspace", "clip-key-back"]
    // questions and lists asked for, dialogs on Android: silent there too
    private static func quiet(_ v: UIView) -> Bool {
        v is CandidateMenu || v is ColumnMenuView || v is ToolbarMenuPanel || v is ClearRecentPanel || v is KeyboardPicker || v is MethodPicker
            || v is FieldInfoPanel || v is GateView || v.accessibilityIdentifier == "clip-sheet"
    }

    /// What a finger down on [hit] sounds like; nil where nothing is tapped, or nothing is to be heard.
    static func sound(_ hit: UIView?) -> KeyFeedback.Sound? {
        var found: UIView?
        var v = hit
        while let at = v {
            if quiet(at) { return nil }
            if found == nil {
                if let c = at as? UIControl {
                    // a shade behind a panel is no button
                    guard c.isEnabled, c is UIButton else { return nil }
                    found = c
                } else if at is UICollectionViewCell || at is UITableViewCell {
                    found = at
                }
            }
            v = at.superview
        }
        return found.map { deletes.contains($0.accessibilityIdentifier ?? "") ? .delete : .letter }
    }
}
