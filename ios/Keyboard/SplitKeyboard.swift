import UIKit

/// 分体 as Android's InputView with its WideSidePlacing, by Rust's shell_style: the letters stay, in two halves, any other
/// keyboard and the panels go to one side, with 宽屏时窄键盘旁边's keys beside a narrow one. It holds the keys' view and
/// gives it its place whenever that builds.
final class SplitKeyboard: UIView {
    private let keys: SceneView
    private let swap = ToolButton(type: .system)
    // there only while shown: a second scene is memory
    private(set) var side: SceneView?
    /// What covers the keys: a page over the whole width, the clipboard.
    var over: () -> (page: Bool, clipboard: Bool) = { (false, false) }
    /// The room left on each side of the keys changed.
    var moved: (() -> Void)?
    private(set) var beside: (left: CGFloat, right: CGFloat) = (0, 0) {
        didSet { if beside != oldValue { moved?() } }
    }
    /// The letters shown are in halves.
    private(set) var halves = false
    private(set) var place: SplitPlace?
    var theme = ThemeLooks() {
        didSet { if theme != oldValue { look() } }
    }
    private let ground = CALayer()
    // InputView's SIDE_BUTTON_DP
    private static let button: CGFloat = 56
    private var store: UserDefaults? { Shared.settings }

    init(_ keys: SceneView) {
        self.keys = keys
        super.init(frame: .zero)
        layer.addSublayer(ground)
        addSubview(keys)
        swap.isHidden = true
        swap.accessibilityIdentifier = "split-dock-move"
        swap.addAction(UIAction { [weak self] _ in self?.moveOver() }, for: .touchUpInside)
        addSubview(swap)
    }

    required init?(coder: NSCoder) { nil }

    override func layoutSubviews() {
        super.layoutSubviews()
        arrange()
    }

    /// As the settings and what shows say now. The keys build themselves anew at another width.
    func arrange() {
        guard bounds.width > 0, let screen = window?.screen.bounds.size else { return }
        let landscape = screen.width > screen.height
        // by whose own style the keyboard shown goes, the letters under a panel too
        let letters = UserLayouts.shared.drawn(keys.lettersBoard, im: keys.method.im)
        let splits = boardSplits(stored: SizeStyle.stored(store, landscape: landscape), landscape: landscape, width: Int32(screen.width),
                                 boards: store?.string(forKey: SizeStyle.boardsKey) ?? "",
                                 board: letters?.own.id ?? boardId(letters: keys.method.letters))
        let board = keys.shownBoard, over = over()
        let stays = UserLayouts.shared.drawn(board, im: keys.method.im)?.own.stays
        let showing = splitShowing(board: board, stays: stays, over: over.page, clipboard: over.clipboard, expanded: board.hasPrefix("Expanded"))
        let last = keys.beneath == "Text" && splitShowing(board: keys.lettersBoard, stays: letters?.own.stays, over: false, clipboard: false,
                                                          expanded: false).letters
        halves = splits && showing.letters
        place = !splits ? nil : splitPlace(dock: store?.string(forKey: SizeStyle.dockKey) ?? "", side: store?.string(forKey: SizeStyle.wideSideKey) ?? "",
                                           showing: showing, lettersLast: last, width: Int32(bounds.width))
        let frame = place.map { CGRect(x: CGFloat($0.boardX), y: 0, width: CGFloat($0.boardWidth), height: bounds.height) } ?? bounds
        if keys.frame != frame { keys.frame = frame }
        // Rust's places are whole points; the docked keys reach the edge all the same
        beside = place == nil ? (0, 0) : (frame.minX, bounds.width - frame.maxX)
        placeSide()
        look()
    }

    // MARK: beside the keys

    private func placeSide() {
        guard let place, place.areaWidth > 0 else {
            side?.letGo()
            side?.closeColumnMenu()
            side?.removeFromSuperview()
            side = nil
            return
        }
        let v = side ?? made()
        v.atOnce {
            v.board = place.areaKind == "Pad" ? SceneView.widePad : SceneView.wideColumns
            v.touches.settings = keys.touches.settings
            v.touches.password = keys.touches.password
            v.compact = keys.compact
            v.keyStyleJson = keys.keyStyleJson
            v.roomAbove = keys.roomAbove
            v.punctuation = keys.punctuation
            v.composing = keys.composing
            v.method = keys.method
            v.frame = CGRect(x: CGFloat(place.areaX), y: 0, width: CGFloat(place.areaWidth), height: bounds.height)
        }
        if side == nil {
            side = v
            // the columns go behind the keys, which cover their middle
            insertSubview(v, belowSubview: keys)
        }
    }

    private func made() -> SceneView {
        let v = SceneView()
        v.accessibilityIdentifier = "wide-side"
        v.touches.feedback = keys.touches.feedback
        v.touching = keys.touching
        v.tapped = { [weak keys] name, touch in
            keys?.otherKey()
            keys?.tapped(name, touch)
        }
        v.typed = { [weak keys] text in
            keys?.otherKey()
            keys?.typed(text)
        }
        v.gesture = keys.gesture
        v.langHeld = keys.langHeld
        v.menuPanels = keys.panels
        v.listsStored = { [weak keys] in keys?.touches.settings = KeySettings(Shared.settings) }
        // as the number board's own keys, the letters' board going where `layout:` says
        v.acts = { [weak keys] k, send, _ in keys?.act(k, send, nil) }
        return v
    }

    private func moveOver() {
        keys.closeColumnMenu()
        store?.set(place?.boardX == 0 ? "Right" : "Left", forKey: SizeStyle.dockKey)
        arrange()
    }

    /// In the colours the keys were drawn in.
    func look() {
        let colors = keys.colors
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        ground.frame = bounds
        // the keys' ground on past them
        ground.backgroundColor = place == nil ? nil : keys.groundColors.first
        ground.sublayers = nil
        if place != nil {
            for c in keys.groundColors.dropFirst() {
                let l = CALayer()
                l.frame = bounds
                l.backgroundColor = c
                ground.addSublayer(l)
            }
        }
        CATransaction.commit()
        guard let place, place.swapWidth > 0 else {
            swap.isHidden = true
            return
        }
        let left = place.boardX == 0
        let tint = (colors["altKeyText"] ?? colors["keyText"]).map { UIColor(argb: $0) } ?? .secondaryLabel
        swap.isHidden = false
        swap.tintColor = theme.shell?.sideIcon.map { UIColor(argb: $0) } ?? tint
        swap.ground = .init(fill: theme.shell?.sideFill, pressed: theme.shell?.sidePressed, radius: theme.shell?.sideRadius)
        swap.setImage(UIImage(systemName: left ? "arrow.right" : "arrow.left"), for: .normal)
        swap.accessibilityLabel = left ? "移到右边" : "移到左边"
        swap.frame = CGRect(x: CGFloat(place.swapX) + (CGFloat(place.swapWidth) - Self.button) / 2, y: (bounds.height - Self.button) / 2,
                            width: Self.button, height: Self.button)
    }
}
