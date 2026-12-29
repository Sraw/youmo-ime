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
    private(set) var beside: (left: CGFloat, right: CGFloat) = (0, 0) {
        didSet { if beside != oldValue { moved?() } }
    }
    var moved: (() -> Void)?
    // laid out at every layout of the keys: a theme's icon is not drawn again each time
    private var drawn: (theme: ThemeLooks, icon: UIColor)?

    private var store: UserDefaults? { Shared.settings }
    private var landscape: Bool { (keys?.window?.screen).map { $0.bounds.width > $0.bounds.height } ?? false }
    private var styleKey: String { SizeStyle.styleKey(landscape: landscape) }

    /// The keys moved: the bar's line with them.
    var slid: ((HandMove, _ was: LayerMotion.Span, _ now: LayerMotion.Span) -> Void)?

    private var span: LayerMotion.Span {
        guard let place else { return LayerMotion.Span(left: 0, width: width) }
        return LayerMotion.Span(left: place.left ? 0 : width - CGFloat(place.width), width: CGFloat(place.width))
    }

    /// Turned on or off, or to the other side: the keys come from where they were, a screen turned or a field are there
    /// at once.
    private func change() {
        guard let keys else { return }
        // over the whole keyboard: a split docks the keys' own view
        let (from, was) = (side, keys.drawn(span).moved(by: keys.frame.minX))
        show()
        guard let m = handMove(was: from, now: side, still: keys.touches.feedback.fx.still) else { return }
        let x = keys.frame.minX
        keys.slide(m, was: was.moved(by: -x), now: span)
        slid?(m, was, span.moved(by: x))
    }

    // where the keys are, one-handed or docked by a split
    private var side: String {
        guard dock == "full", let keys, let b = keys.split?.beside, b.left != b.right else { return dock }
        return b.left < b.right ? "left" : "right"
    }

    /// As the settings say for the screen's turn now.
    func show() {
        guard let keys else { return }
        // docked by a split till now, or after this
        keys.split?.arrange()
        width = keys.bounds.width
        place = SizeStyle.hand(store, landscape: landscape, width: width)
        let left = place?.left == true
        move.setImage(UIImage(systemName: left ? "arrow.right" : "arrow.left"), for: .normal)
        move.accessibilityLabel = left ? "键盘移到右边" : "键盘移到左边"
        for b in [move, whole] { b.isHidden = place == nil }
        let free = place.map { keys.bounds.width - CGFloat($0.width) } ?? 0
        beside = left ? (0, free) : (free, 0)
        layout()
        // after the buttons: the scene's build tells VoiceOver of them
        dock = place.map { $0.left ? "left" : "right" } ?? "full"
        keys.oneHanded = dock
    }

    /// The buttons beside the keys, for VoiceOver; none at the whole width.
    var shown: [UIView] { place == nil ? [] : [move, whole] }

    /// The toolbar's button, and ⤢.
    func toggle() {
        let s = oneHandedToggled(stored: SizeStyle.stored(store, landscape: landscape), landscape: landscape,
                                 width: Int32(keys?.window?.screen.bounds.width ?? 0))
        store?.set(s.style, forKey: styleKey)
        store?.set(s.under, forKey: styleKey + "_under")
        change()
    }

    private func moveOver() {
        store?.set(place?.left == true ? "Right" : "Left", forKey: SizeStyle.sideKey)
        change()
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
