import UIKit

/// What the scene leaves a slot empty for and the host fills (Android's PickerLayout, ScrollColumn): items in lanes of
/// one height, scrolled up and down, a tap telling [picked] the item's index.
final class SlotList: UIScrollView {
    struct Item {
        var text: String
        var id: String
        var size: CGFloat
        var bold = false
        var color: UIColor
        var background: UIColor = .clear
        /// Lanes it takes; one that does not fit in what is left of its row starts the next.
        var span = 1
        /// The one shown of a panel's categories, said so.
        var selected = false
        /// What VoiceOver says where it is not the text.
        var said: String?
        /// Drawn in the text's place.
        var icon: UIImage?
    }

    var picked: (Int) -> Void = { _ in }
    /// An item's ground while pressed (none: unchanged).
    var pressed: UIColor?
    private let lanes: Int
    private let rowHeight: CGFloat
    private var items: [Item] = []
    // each item's lane, and the first item of each row
    private var laneOf: [Int] = []
    private var rowStarts: [Int] = []
    // the buttons by their item, and which items have one
    private var shown: [Int: ItemButton] = [:]
    private var placed = 0..<0

    // how far past its frame its slot goes: the keys' gap around the face it shows its items in, still its to touch
    private let reach: UIEdgeInsets

    /// [frame]: where it shows its items; [slot]: where a touch is its (none: the frame).
    init(frame: CGRect, lanes: Int, rowHeight: CGFloat, slot: CGRect? = nil) {
        self.lanes = lanes
        self.rowHeight = rowHeight
        let o = slot ?? frame
        reach = UIEdgeInsets(top: o.minY - frame.minY, left: o.minX - frame.minX, bottom: frame.maxY - o.maxY,
                             right: frame.maxX - o.maxX)
        super.init(frame: frame)
        showsVerticalScrollIndicator = false
        showsHorizontalScrollIndicator = false
        alwaysBounceVertical = false
        // the keyboard's own keys are not delayed; nor are these
        delaysContentTouches = false
        if #available(iOS 26, *) {
            // the system's scroll edge shade, made for content under bars, darkened the scene's face after a tap
            for edge in [topEdgeEffect, bottomEdgeEffect, leftEdgeEffect, rightEdgeEffect] { edge.isHidden = true }
        }
    }

    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        bounds.inset(by: reach).contains(point)
    }

    // a touch in the gap is the item in sight beside it, not one scrolled out of sight there: a point in from either end,
    // since a scroll view rests on a whole pixel, a little short of its item
    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        guard self.point(inside: point, with: event) else { return nil }
        let b = bounds
        return super.hitTest(CGPoint(x: min(max(point.x, b.minX), b.maxX - 1), y: min(max(point.y, b.minY + 1), b.maxY - 1)),
                             with: event)
    }

    // a drag begun on a button scrolls: a scroll view leaves a control its touch, and the grid is all buttons
    override func touchesShouldCancel(in view: UIView) -> Bool { true }

    required init?(coder: NSCoder) { fatalError("made in code") }

    /// Items in view at once, for a column that comes to rest on a whole item; nil: it stops where a fling does.
    var resting: Int? {
        didSet { delegate = resting == nil ? nil : self }
    }

    /// How far it is scrolled, in rows.
    var row: CGFloat {
        get { rowHeight > 0 ? contentOffset.y / rowHeight : 0 }
        set {
            scroll(to: newValue * rowHeight)
            place(anew: false)
        }
    }

    // not `contentOffset =`, which a fling goes on from
    private func scroll(to y: CGFloat) {
        setContentOffset(CGPoint(x: 0, y: min(max(0, y), max(0, contentSize.height - bounds.height))), animated: false)
    }

    func show(_ items: [Item], keepOffset: Bool = false) {
        let offset = contentOffset
        self.items = items
        (laneOf, rowStarts) = ([], [])
        var lane = lanes
        for (i, item) in items.enumerated() {
            if lane + item.span > lanes {
                rowStarts.append(i)
                lane = 0
            }
            laneOf.append(lane)
            lane += item.span
        }
        contentSize = CGSize(width: bounds.width, height: CGFloat(rowStarts.count) * rowHeight)
        scroll(to: keepOffset ? offset.y : 0)
        place(anew: true)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        place(anew: false)
    }

    // a column is short: all of it. A grid (a hundred symbols and more) has buttons for the rows in sight and one
    // either side (VoiceOver goes on to it, which scrolls): each label holds a bitmap, in sight or not
    private var wanted: Range<Int> {
        if lanes == 1 || rowHeight <= 0 { return items.indices }
        let first = max(0, Int((contentOffset.y / rowHeight).rounded(.down)) - 1)
        let end = max(first, Int(((contentOffset.y + bounds.height) / rowHeight).rounded(.up)) + 1)
        func start(_ row: Int) -> Int { row < rowStarts.count ? rowStarts[row] : items.count }
        return start(first)..<start(end)
    }

    /// The wanted items' buttons, those of items gone out of sight used again; [anew]: the items are others, each
    /// place's button kept (VoiceOver's focus is the button's) and a finger on it let go of.
    private func place(anew: Bool) {
        let wanted = wanted
        if !anew && wanted == placed { return }
        placed = wanted
        var free: [ItemButton] = []
        for (i, b) in shown where !wanted.contains(i) {
            shown[i] = nil
            free.append(b)
        }
        if anew {
            for (i, b) in shown {
                b.cancelTracking(with: nil)
                set(b, i)
            }
        }
        for i in wanted where shown[i] == nil {
            let b = free.popLast() ?? made()
            set(b, i)
            shown[i] = b
        }
        free.forEach { $0.removeFromSuperview() }
    }

    private func made() -> ItemButton {
        let b = ItemButton(type: .custom)
        b.addTarget(self, action: #selector(tap(_:)), for: .touchUpInside)
        addSubview(b)
        return b
    }

    private func set(_ b: ItemButton, _ i: Int) {
        let item = items[i], w = bounds.width / CGFloat(lanes)
        let row = (rowStarts.firstIndex { $0 > i } ?? rowStarts.count) - 1
        b.frame = CGRect(x: CGFloat(laneOf[i]) * w, y: CGFloat(row) * rowHeight, width: w * CGFloat(item.span), height: rowHeight)
        b.setTitle(item.text, for: .normal)
        b.setImage(item.icon, for: .normal)
        b.setTitleColor(item.color, for: .normal)
        b.titleLabel?.font = .systemFont(ofSize: item.size, weight: item.bold ? .bold : .regular)
        b.titleLabel?.lineBreakMode = .byClipping
        // a grid's words whole in a narrow cell (a floating keyboard's)
        b.titleLabel?.adjustsFontSizeToFitWidth = lanes > 1
        b.normal = item.background
        b.pressed = pressed ?? item.background
        b.isHighlighted = false
        b.tag = i
        b.accessibilityIdentifier = item.id
        b.accessibilityLabel = item.said
        b.accessibilityTraits = item.selected ? [.button, .selected] : .button
    }

    @objc private func tap(_ b: UIButton) { picked(b.tag) }

    private final class ItemButton: UIButton {
        var normal: UIColor = .clear
        var pressed: UIColor = .clear
        override var isHighlighted: Bool {
            didSet { backgroundColor = isHighlighted ? pressed : normal }
        }
    }
}

extension SlotList: UIScrollViewDelegate {
    // stopped between two items, an end showed half of one: the drag or fling ends on the nearest whole one
    func scrollViewWillEndDragging(_ scrollView: UIScrollView, withVelocity velocity: CGPoint,
                                   targetContentOffset: UnsafeMutablePointer<CGPoint>) {
        guard let shown = resting, rowHeight > 0 else { return }
        let item = scrollRestItem(scrolled: Float(targetContentOffset.pointee.y), itemSize: Float(rowHeight),
                                  count: UInt32(rowStarts.count), show: UInt32(shown))
        targetContentOffset.pointee.y = min(CGFloat(item) * rowHeight, max(0, contentSize.height - bounds.height))
    }
}
