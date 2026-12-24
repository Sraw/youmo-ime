import UIKit

/// 单手模式 as Android's: the toolbar's button turns it on for the screen's turn, the keys at the side last used
/// (board's keyboard_style, ffi-ios style_door.rs); beside them ← or → moves them over, ⤢ gives back the whole width.
final class OneHanded {
    private weak var keys: SceneView?
    private let move = ToolButton(type: .system), whole = ToolButton(type: .system)
    var theme = ThemeLooks() {
        didSet { if theme != oldValue { layout() } }
    }
    // InputView's SIDE_BUTTON_DP: the least room beside the keys
    private static let button: CGFloat = 56
    private static let sideKey = "one_handed_side"
    /// Where the keys are, as the scene's env names it: full, left or right.
    private(set) var dock = "full"
    private var place: HandPlace?
    private var width: CGFloat = 0

    init(_ keys: SceneView) {
        self.keys = keys
        whole.accessibilityLabel = "退出单手模式"
        whole.accessibilityIdentifier = "one-handed-exit"
        whole.addAction(UIAction { [weak self] _ in self?.toggle() }, for: .touchUpInside)
        move.accessibilityIdentifier = "one-handed-move"
        move.addAction(UIAction { [weak self] _ in self?.moveOver() }, for: .touchUpInside)
        for b in [move, whole] {
            b.isHidden = true
            keys.addSubview(b)
        }
    }

    /// The room beside the keys, left and right.
    var moved: ((CGFloat, CGFloat) -> Void)?
    // laid out at every layout of the keys: a theme's icon is not drawn again each time
    private var drawn: (theme: ThemeLooks, icon: UIColor)?

    private var store: UserDefaults? { Shared.settings }
    private var landscape: Bool { (keys?.window?.screen).map { $0.bounds.width > $0.bounds.height } ?? false }
    private var styleKey: String { landscape ? "keyboard_style_landscape" : "keyboard_style_portrait" }

    /// As the settings say for the screen's turn now.
    func show() {
        guard let keys else { return }
        let on = oneHanded(style: store?.string(forKey: styleKey) ?? "", under: store?.string(forKey: styleKey + "_under") ?? "")
        let side = store?.string(forKey: Self.sideKey) ?? "Right"
        width = keys.bounds.width
        place = on ? oneHandedPlace(side: side, width: Int32(width)) : nil
        let left = place?.left == true
        move.setImage(UIImage(systemName: left ? "arrow.right" : "arrow.left"), for: .normal)
        move.accessibilityLabel = left ? "键盘移到右边" : "键盘移到左边"
        for b in [move, whole] { b.isHidden = place == nil }
        let free = place.map { keys.bounds.width - CGFloat($0.width) } ?? 0
        moved?(left ? 0 : free, left ? free : 0)
        layout()
        // after the buttons: the scene's build tells VoiceOver of them
        dock = place.map { $0.left ? "left" : "right" } ?? "full"
        keys.oneHanded = dock
    }

    /// The buttons beside the keys, for VoiceOver; none at the whole width.
    var shown: [UIView] { place == nil ? [] : [move, whole] }

    /// The toolbar's button, and ⤢.
    func toggle() {
        let s = oneHandedToggled(style: store?.string(forKey: styleKey) ?? "",
                                 under: store?.string(forKey: styleKey + "_under") ?? "")
        store?.set(s.style, forKey: styleKey)
        store?.set(s.under, forKey: styleKey + "_under")
        show()
    }

    private func moveOver() {
        store?.set(place?.left == true ? "Right" : "Left", forKey: Self.sideKey)
        show()
    }

    /// In the room beside the keys, one over the other about its middle, in the theme's colours; placed anew where the
    /// keys are another width.
    func layout() {
        guard let keys else { return }
        if keys.bounds.width != width { return show() }
        guard let place else { return }
        let colors = keys.colors
        let tint = (colors["altKeyText"] ?? colors["keyText"]).map { UIColor(argb: $0) } ?? .secondaryLabel
        let icon = theme.shell?.sideIcon.map { UIColor(argb: $0) } ?? tint
        if drawn?.theme != theme || drawn?.icon != icon {
            drawn = (theme, icon)
            whole.setImage(theme.icon("one-handed-exit", tint: icon), for: .normal)
        }
        for b in [move, whole] {
            b.tintColor = icon
            b.ground = .init(fill: theme.shell?.sideFill, pressed: theme.shell?.sidePressed, radius: theme.shell?.sideRadius)
        }
        let free = keys.bounds.width - CGFloat(place.width)
        let x = place.left ? CGFloat(place.width) + (free - Self.button) / 2 : (free - Self.button) / 2
        let apart = Self.button / 2 + 4
        move.frame = CGRect(x: x, y: keys.bounds.midY - apart - Self.button / 2, width: Self.button, height: Self.button)
        whole.frame = CGRect(x: x, y: keys.bounds.midY + apart - Self.button / 2, width: Self.button, height: Self.button)
    }
}
