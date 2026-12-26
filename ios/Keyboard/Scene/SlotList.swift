import UIKit

/// What the scene leaves a slot empty for and the host fills (Android's PickerLayout, ScrollColumn): items in lanes of
/// one height, scrolled up and down (or a row of them left and right), a tap telling [picked] the item's index.
final class SlotList: UIScrollView {
    struct Item: Equatable {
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
        /// Its text is another as time goes on.
        var live = false

        func same(as item: Item) -> Bool {
            var now = item
            if live { now.text = text }
            return self == now
        }
    }

    var picked: (Int) -> Void = { _ in }
    /// A scroll column's fingers; nil: a list whose items are only tapped.
    var fingers: ColumnFingers? {
        didSet { if let fingers { addGestureRecognizer(fingers) } }
    }
    /// The item whose menu is open: drawn pressed, though its finger lifted.
    var held: Int? {
        didSet {
            guard held != oldValue else { return }
            for i in [oldValue, held] { i.flatMap { shown[$0] }?.menuOpen = i == held }
        }
    }
    /// What a screen reader may do with an item besides a tap.
    var actions: (Int) -> [UIAccessibilityCustomAction] = { _ in [] }
    /// An item's ground while pressed (none: unchanged).
    var pressed: UIColor? {
        didSet { if pressed != oldValue { for b in shown.values { b.pressed = pressed ?? b.normal } } }
    }
    private let lanes: Int
    // the way it scrolls: an item's width where the items go across
    private let rowHeight: CGFloat
    private let across: Bool
    private var items: [Item] = []
    // each item's lane, and the first item of each row
    private var laneOf: [Int] = []
    private var rowStarts: [Int] = []
    // the buttons by their item, and which items have one
    private var shown: [Int: ItemButton] = [:]
    private var placed = 0..<0

    // how far past its frame its slot goes: the keys' gap around the face it shows its items in, still its to touch
    private let reach: UIEdgeInsets
    private let places: [CGRect]

    /// [frame]: where it shows its items; [slot]: where a touch is its (none: the frame). [across]: one lane, its items side
    /// by side.
    init(frame: CGRect, lanes: Int, rowHeight: CGFloat, slot: CGRect? = nil, across: Bool = false) {
        self.across = across
        self.lanes = lanes
        self.rowHeight = rowHeight
        let o = slot ?? frame
        places = [frame, o]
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

    /// It is where one made of these would be.
    func sits(_ frame: CGRect, slot: CGRect, across: Bool) -> Bool { places == [frame, slot] && self.across == across }

    /// How far it is scrolled, the way it scrolls.
    var scrolledBy: CGFloat { across ? contentOffset.x : contentOffset.y }
    private var length: CGFloat { across ? bounds.width : bounds.height }

    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        bounds.inset(by: reach).contains(point)
    }

    // a touch in the gap is the item in sight beside it, not one scrolled out of sight there: a point in from either end,
    // since a scroll view rests on a whole pixel, a little short of its item
    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        guard self.point(inside: point, with: event) else { return nil }
        let b = bounds
        let inset = CGPoint(x: across ? 1 : 0, y: across ? 0 : 1)
        return super.hitTest(CGPoint(x: min(max(point.x, b.minX + inset.x), b.maxX - 1), y: min(max(point.y, b.minY + inset.y), b.maxY - 1)),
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
        get { rowHeight > 0 ? scrolledBy / rowHeight : 0 }
        set {
            scroll(to: newValue * rowHeight)
            place(anew: false)
        }
    }

    // not `contentOffset =`, which a fling goes on from
    private func scroll(to d: CGFloat) {
        let to = min(max(0, d), max(0, CGFloat(rowStarts.count) * rowHeight - length))
        setContentOffset(across ? CGPoint(x: to, y: 0) : CGPoint(x: 0, y: to), animated: false)
    }

    func show(_ items: [Item], keepOffset: Bool = false) {
        // the same items keep a finger's press
        if keepOffset, items.count == self.items.count, zip(items, self.items).allSatisfy({ $0.same(as: $1) }) {
            for (i, item) in items.enumerated() where item.live { retitle(i, item.text) }
            return
        }
        let offset = scrolledBy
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
        let all = CGFloat(rowStarts.count) * rowHeight
        contentSize = across ? CGSize(width: all, height: bounds.height) : CGSize(width: bounds.width, height: all)
        scroll(to: keepOffset ? offset : 0)
        place(anew: true)
    }

    /// The [i]th says [text]: nothing moves, and a finger on it stays.
    func retitle(_ i: Int, _ text: String) {
        guard items.indices.contains(i), items[i].text != text else { return }
        items[i].text = text
        guard let b = shown[i] else { return }
        UIView.performWithoutAnimation {
            b.setTitle(text, for: .normal)
            b.layoutIfNeeded()
        }
    }

    /// The rows in sight changed.
    var scrolled: () -> Void = {}
    private var told = 0..<0
    /// A column's items in sight.
    var inSight: Range<Int> {
        guard rowHeight > 0 else { return 0..<0 }
        let first = min(items.count, max(0, Int(((scrolledBy + 1) / rowHeight).rounded(.down))))
        return first..<min(items.count, max(first, Int(((scrolledBy + length - 1) / rowHeight).rounded(.up))))
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        place(anew: false)
        if lanes == 1, inSight != told {
            told = inSight
            scrolled()
        }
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
        b.frame = across ? frame(item: i) : CGRect(x: CGFloat(laneOf[i]) * w, y: CGFloat(row) * rowHeight, width: w * CGFloat(item.span), height: rowHeight)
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
        b.menuOpen = i == held
        b.actions = { [weak self] in self?.actions(i) ?? [] }
        b.tag = i
        b.accessibilityIdentifier = item.id
        b.accessibilityLabel = item.said
        b.accessibilityTraits = item.selected ? [.button, .selected] : .button
    }

    @objc private func tap(_ b: UIButton) {
        if fingers?.muted != true { picked(b.tag) }
    }

    /// The item at [p] in sight, as a touch there takes it; nil: past the last.
    func item(at p: CGPoint) -> Int? {
        let at = across ? min(max(p.x, bounds.minX + 1), bounds.maxX - 1) : min(max(p.y, bounds.minY + 1), bounds.maxY - 1)
        let i = rowHeight > 0 ? Int(at / rowHeight) : -1
        return items.indices.contains(i) ? i : nil
    }

    /// A grid's item in sight at [p], and its cell.
    func cell(at p: CGPoint) -> (item: Int, frame: CGRect)? {
        shown.first { $0.value.frame.contains(p) }.map { ($0.key, $0.value.frame) }
    }

    func frame(item i: Int) -> CGRect {
        across ? CGRect(x: CGFloat(i) * rowHeight, y: 0, width: rowHeight, height: bounds.height)
            : CGRect(x: 0, y: CGFloat(i) * rowHeight, width: bounds.width, height: rowHeight)
    }

    /// The press on an item gone, and a drag not begun: nothing is picked by it.
    func cancelPress() {
        for b in shown.values {
            b.cancelTracking(with: nil)
            b.isHighlighted = false
        }
        panGestureRecognizer.isEnabled = false
        panGestureRecognizer.isEnabled = true
    }

    private final class ItemButton: UIButton {
        var normal: UIColor = .clear
        var pressed: UIColor = .clear {
            didSet { colour() }
        }
        var menuOpen = false {
            didSet { colour() }
        }
        var actions: () -> [UIAccessibilityCustomAction] = { [] }
        override var isHighlighted: Bool {
            didSet { colour() }
        }

        private func colour() { backgroundColor = isHighlighted || menuOpen ? pressed : normal }

        // read as the screen reader asks, not at each refresh
        override var accessibilityCustomActions: [UIAccessibilityCustomAction]? {
            get { actions() }
            set {}
        }
    }
}

extension SlotList: UIScrollViewDelegate {
    // stopped between two items, an end showed half of one: the drag or fling ends on the nearest whole one
    func scrollViewWillEndDragging(_ scrollView: UIScrollView, withVelocity velocity: CGPoint,
                                   targetContentOffset: UnsafeMutablePointer<CGPoint>) {
        guard let shown = resting, rowHeight > 0 else { return }
        let item = scrollRestItem(scrolled: Float(across ? targetContentOffset.pointee.x : targetContentOffset.pointee.y), itemSize: Float(rowHeight),
                                  count: UInt32(rowStarts.count), show: UInt32(shown))
        let to = min(CGFloat(item) * rowHeight, max(0, CGFloat(rowStarts.count) * rowHeight - length))
        targetContentOffset.pointee = across ? CGPoint(x: to, y: 0) : CGPoint(x: 0, y: to)
    }
}

/// The fingers on a scroll column by the board crate's rule: held still, an item's menu; two on it pick nothing. It only
/// watches: the scroll view and its buttons have the touches still.
final class ColumnFingers: UIGestureRecognizer {
    private var rule: ColumnTouch
    private let longPressMs: () -> Int64
    // the items as the lists have them, none where they are not to be held (syllables)
    private let items: () -> [String]
    // whether it did
    private let open: (Int) -> Bool
    private var down: [ObjectIdentifier] = []
    private var stop: (() -> Void)?
    /// The touches there now pick nothing.
    private(set) var muted = false
    // Android's touch slop
    private static let slop: Int32 = 8

    init(longPressMs: @escaping () -> Int64, items: @escaping () -> [String], open: @escaping (Int) -> Bool) {
        rule = ColumnTouch(slop: Self.slop)
        self.longPressMs = longPressMs
        self.items = items
        self.open = open
        super.init(target: nil, action: nil)
        cancelsTouchesInView = false
        delaysTouchesEnded = false
    }

    private var list: SlotList? { view as? SlotList }
    private var scrolled: Int32 { Int32(list?.scrolledBy ?? 0) }

    func began(_ id: ObjectIdentifier, at p: CGPoint) {
        guard let list else { return }
        down.append(id)
        if down.count > 1 {
            muted = true
            if rule.crowded(scrolled: scrolled) { list.cancelPress() }
            wait(nil)
            return
        }
        muted = false
        rule = ColumnTouch(slop: Self.slop)
        let i = list.item(at: p), now = KeyClock.now(), items = items()
        let item = i.flatMap { items.indices.contains($0) ? items[$0] : nil }
        let at = place(p, list)
        let due = rule.down(now: now, x: at.x, y: at.y, scrolled: scrolled, index: UInt32(i ?? 0), item: item, longPressMs: longPressMs())
        wait(due < 0 ? nil : max(0, due - now))
    }

    func moved(_ id: ObjectIdentifier, at p: CGPoint) {
        guard let list, stop != nil, id == down.first else { return }
        let at = place(p, list)
        if !rule.moved(x: at.x, y: at.y, scrolled: scrolled) { wait(nil) }
    }

    func ended(_ id: ObjectIdentifier) {
        if id == down.first { rule.up() }
        down.removeAll { $0 == id }
        wait(nil)
    }

    // where the finger is on the column, whatever is scrolled under it
    private func place(_ p: CGPoint, _ list: SlotList) -> (x: Float, y: Float) {
        (Float(p.x - list.bounds.minX), Float(p.y - list.bounds.minY))
    }

    private func wait(_ ms: Int64?) {
        stop?()
        stop = ms.map { ms in
            let t = KeyClock.after(Double(ms) / 1000, common: true) { [weak self] in self?.due() }
            return { t.invalidate() }
        }
    }

    private func due() {
        stop = nil
        guard let list, let i = rule.wake(now: KeyClock.now(), items: items()), open(Int(i)) else { return }
        muted = true
        list.cancelPress()
        rule.menuOpened()
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        for t in touches { began(ObjectIdentifier(t), at: t.location(in: view)) }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) {
        for t in touches { moved(ObjectIdentifier(t), at: t.location(in: view)) }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) { gone(touches) }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) { gone(touches) }

    private func gone(_ touches: Set<UITouch>) {
        for t in touches { ended(ObjectIdentifier(t)) }
        // done with these, and never recognized
        if down.isEmpty { state = .failed }
    }

    // the column's drag goes on beside it
    override func canBePrevented(by other: UIGestureRecognizer) -> Bool { false }
    override func canPrevent(_ other: UIGestureRecognizer) -> Bool { false }

    override func reset() {
        down = []
        wait(nil)
    }
}
