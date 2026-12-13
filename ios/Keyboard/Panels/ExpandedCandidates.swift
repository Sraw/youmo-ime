import UIKit

/// The whole list behind the bar's ⌄ (GridExpandedCandidateWindow): the candidates after the bar's, in rows as high as the
/// bar, fetched as it scrolls on. The keys beside it are the scene's board.
final class ExpandedCandidates: NSObject, UICollectionViewDataSource, UICollectionViewDelegate {
    var picked: (_ index: Int, _ text: String) -> Void = { _, _ in }
    var held: (_ index: Int, _ text: String) -> Void = { _, _ in }
    /// Where the grid can page to changed: the keys beside it are faded by [states].
    var moved: () -> Void = {}
    var fetch: (_ from: Int, _ count: Int) -> [String] = { _, _ in [] }
    private(set) var open = false

    private let layout = SpanLayout()
    private let list: UICollectionView
    // filtered all away, the page stays for the bar or ⌫ to take the filter back: said so, not a blank page
    private let nothing = UILabel()
    private var items: [String] = []
    // each item's width, measured once: a batch more measures its own alone
    private var ems: [Float] = []
    private var from = 0
    private var done = false
    private var look = PanelLook()
    private var ends = (top: true, bottom: false)
    // the list told anew under a finger: its tap picks nothing, the cell under it may be another candidate's now
    private var generation = 0, downGeneration = 0
    private static let batch = 60, size: CGFloat = 20

    override init() {
        list = UICollectionView(frame: .zero, collectionViewLayout: layout)
        super.init()
        list.plainInKeyboard()
        list.showsVerticalScrollIndicator = false
        list.isPrefetchingEnabled = false
        list.accessibilityIdentifier = "expanded"
        list.register(ExpandedCell.self, forCellWithReuseIdentifier: "cell")
        list.dataSource = self
        list.delegate = self
        list.addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(press(_:))))
        nothing.text = "没有符合的候选"
        nothing.textAlignment = .center
        nothing.isHidden = true
        list.backgroundView = nothing
    }

    func nothingLeft(_ shown: Bool) {
        nothing.isHidden = !shown
    }

    var states: [String: [String]] {
        guard open else { return [:] }
        return (ends.top ? ["page-up": ["disabled"]] : [:]).merging(ends.bottom ? ["page-down": ["disabled"]] : [:]) { a, _ in a }
    }

    /// The list's candidates from the [from]th.
    func show(from: Int) {
        open = true
        generation += 1
        (self.from, items, ems, done) = (from, [], [], false)
        more()
        list.setContentOffset(.zero, animated: false)
        if list.superview != nil { checkEnds() }
    }

    func close() {
        guard open else { return }
        open = false
        generation += 1
        ends = (true, false)
        items = []
        ems = []
        layout.spans = []
        list.reloadData()
        list.removeFromSuperview()
    }

    func place(_ frame: CGRect, _ look: PanelLook, landscape: Bool) -> UIView {
        let columns = Int(expandedColumns(landscape: landscape))
        guard list.frame != frame || self.look != look || columns != layout.columns else { return list }
        self.look = look
        list.backgroundColor = look.color("bar", .secondarySystemBackground)
        nothing.textColor = look.color("text", .secondaryLabel)
        list.frame = frame
        layout.columns = columns
        span()
        // not now: what is told builds the board this is placed on
        DispatchQueue.main.async { [weak self] in self?.checkEnds() }
        return list
    }

    /// The page key's: a screen less the row cut by its edge.
    func page(down: Bool) {
        let rows = max(1, (list.bounds.height / SpanLayout.row).rounded(.down))
        let y = list.contentOffset.y + (down ? rows : -rows) * SpanLayout.row
        let end = max(0, list.contentSize.height - list.bounds.height)
        list.setContentOffset(CGPoint(x: 0, y: min(max(0, (y / SpanLayout.row).rounded() * SpanLayout.row), end)), animated: true)
    }

    private func more() {
        guard !done else { return }
        let next = fetch(from + items.count, Self.batch)
        done = next.count < Self.batch
        items += next
        span()
    }

    private func span() {
        let font = UIFont.systemFont(ofSize: Self.size)
        ems += items[ems.count...].map { Float(($0 as NSString).size(withAttributes: [.font: font]).width / Self.size) }
        layout.spans = expandedSpans(columns: UInt32(layout.columns), ems: ems).map(Int.init)
        list.reloadData()
    }

    private func checkEnds() {
        guard open else { return }
        let bottom = list.contentOffset.y + list.bounds.height >= layout.collectionViewContentSize.height - 1
        let now = (top: list.contentOffset.y <= 0, bottom: bottom && done)
        guard now != ends else { return }
        ends = now
        moved()
    }

    func scrollViewDidScroll(_ scrollView: UIScrollView) {
        guard open else { return }
        if !done, list.contentOffset.y + list.bounds.height * 2 > layout.collectionViewContentSize.height { more() }
        checkEnds()
    }

    func collectionView(_ v: UICollectionView, numberOfItemsInSection section: Int) -> Int { layout.spans.count }

    func collectionView(_ v: UICollectionView, cellForItemAt at: IndexPath) -> UICollectionViewCell {
        let cell = v.dequeueReusableCell(withReuseIdentifier: "cell", for: at)
        guard let c = cell as? ExpandedCell else { return cell }
        let text = items[at.item], index = from + at.item
        c.show(text, look, size: Self.size)
        c.accessibilityIdentifier = "expanded-\(at.item)"
        c.accessibilityCustomActions = [UIAccessibilityCustomAction(name: CandidateMenu.action) { [weak self] _ in
            self?.held(index, text)
            return true
        }]
        return c
    }

    // asked as the finger comes down
    func collectionView(_ v: UICollectionView, shouldHighlightItemAt at: IndexPath) -> Bool {
        downGeneration = generation
        return true
    }

    func collectionView(_ v: UICollectionView, didSelectItemAt at: IndexPath) {
        v.deselectItem(at: at, animated: false)
        guard generation == downGeneration else { return }
        picked(from + at.item, items[at.item])
    }

    @objc private func press(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began, let at = list.indexPathForItem(at: g.location(in: list)) else { return }
        held(from + at.item, items[at.item])
    }
}

/// Cells one after another by their [spans] of [columns], the px left over in the last.
private final class SpanLayout: UICollectionViewLayout {
    static let row: CGFloat = 44
    var columns = 6
    var spans: [Int] = [] {
        didSet { invalidateLayout() }
    }
    private var frames: [UICollectionViewLayoutAttributes] = []

    override func prepare() {
        super.prepare()
        let width = collectionView?.bounds.width ?? 0
        var at = 0, row = 0
        frames = spans.enumerated().map { i, span in
            if at + span > columns { (at, row) = (0, row + 1) }
            let x = { (c: Int) in (width * CGFloat(c) / CGFloat(self.columns)).rounded() }
            let a = UICollectionViewLayoutAttributes(forCellWith: IndexPath(item: i, section: 0))
            a.frame = CGRect(x: x(at), y: CGFloat(row) * Self.row, width: x(at + span) - x(at), height: Self.row)
            at += span
            if at == columns { (at, row) = (0, row + 1) }
            return a
        }
    }

    override var collectionViewContentSize: CGSize {
        CGSize(width: collectionView?.bounds.width ?? 0, height: frames.last?.frame.maxY ?? 0)
    }

    override func layoutAttributesForElements(in rect: CGRect) -> [UICollectionViewLayoutAttributes]? {
        frames.filter { $0.frame.intersects(rect) }
    }

    override func layoutAttributesForItem(at: IndexPath) -> UICollectionViewLayoutAttributes? {
        frames.indices.contains(at.item) ? frames[at.item] : nil
    }

    override func shouldInvalidateLayout(forBoundsChange new: CGRect) -> Bool { new.width != collectionView?.bounds.width }
}

private final class ExpandedCell: UICollectionViewCell {
    private let label = UILabel()
    private let right = UIView(), under = UIView()

    override init(frame: CGRect) {
        super.init(frame: frame)
        label.textAlignment = .center
        [label, right, under].forEach(contentView.addSubview)
        selectedBackgroundView = UIView()
        isAccessibilityElement = true
        accessibilityTraits = .button
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    func show(_ text: String, _ look: PanelLook, size: CGFloat) {
        label.text = text
        label.font = .systemFont(ofSize: size)
        label.textColor = look.color("candidateText", .label)
        for v in [right, under] { v.backgroundColor = look.color("divider", .separator) }
        selectedBackgroundView?.backgroundColor = look.color("keyPressHighlight", .systemFill)
        accessibilityLabel = text
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let b = contentView.bounds
        label.frame = b.insetBy(dx: 2, dy: 0)
        right.frame = CGRect(x: b.maxX - 0.5, y: 0, width: 0.5, height: b.height)
        under.frame = CGRect(x: 0, y: b.maxY - 0.5, width: b.width, height: 0.5)
    }
}
