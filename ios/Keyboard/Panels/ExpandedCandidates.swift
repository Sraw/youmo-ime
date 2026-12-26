import UIKit
import UIKit.UIGestureRecognizerSubclass

/// The whole list behind the bar's ⌄ (GridExpandedCandidateWindow): the candidates after the bar's, in rows as high as the
/// bar, fetched as it scrolls on. The keys beside it are the scene's board.
final class ExpandedCandidates: NSObject, UICollectionViewDataSource, UICollectionViewDelegate {
    var picked: (_ index: Int, _ text: String) -> Void = { _, _ in }
    var held: (_ index: Int, _ text: String) -> Void = { _, _ in }
    /// Where the grid can page to changed: the keys beside it are faded by [states].
    var moved: () -> Void = {}
    var fetch: (_ from: Int, _ count: Int) -> [CandidateRead] = { _, _ in [] }
    private(set) var open = false
    /// What keeps candidates of variables current, and what the [index]th of the list says now.
    var live: (variables: LiveVariables, now: (_ index: Int) -> String?)?

    /// The page split (`expandedSplit`): a line drawn on its left part past 筛选灵敏度's [lift] (its name) filters,
    /// given to [drawn] as the bar's key of its filter (`stroke-p`, `tone-4`); [tones] the page's 筛选方式 as shown.
    struct Zones {
        let lift: String
        let tones: () -> Bool
        let drawn: (String) -> Void
    }

    var zones: Zones? {
        didSet {
            lines.isEnabled = zones != nil
            showLine()
            border.isHidden = zones == nil
        }
    }

    /// Once, after the list is next placed on the page: where the mask goes is known then.
    var placed: (() -> Void)?

    private let lines = LineRecognizer()
    private let trail = CAShapeLayer()
    private let border = CAShapeLayer()
    private var mask: ZonesMask?

    private let layout = SpanLayout()
    private let list: UICollectionView
    // filtered all away, the page stays for the bar or ⌫ to take the filter back: said so, not a blank page
    private let nothing = UILabel()
    private var items: [CandidateRead] = []
    // 候选字号 and 候选词注音, the colours the page's
    private var face = CandidateFace.Look()
    // each item's width, measured once: a batch more measures its own alone
    private var ems: [Float] = []
    private var from = 0
    private var done = false
    private var look = PanelLook()
    private var ends = (top: true, bottom: false)
    // the list told anew under a finger: its tap picks nothing, the cell under it may be another candidate's now
    private var generation = 0, downGeneration = 0
    private static let batch = 60, standard: CGFloat = 20

    override init() {
        let zoned = ZonedList(frame: .zero, collectionViewLayout: layout)
        list = zoned
        super.init()
        zoned.holds = { [weak self] p in self?.draws(p) ?? false }
        lines.starts = { [weak self] p in self?.draws(p) ?? false }
        lines.addTarget(self, action: #selector(lined(_:)))
        lines.delaysTouchesEnded = false
        lines.isEnabled = false
        list.addGestureRecognizer(lines)
        trail.fillColor = nil
        trail.lineWidth = 6
        trail.lineCap = .round
        trail.lineJoin = .round
        list.layer.addSublayer(trail)
        border.lineWidth = 1
        border.lineDashPattern = [4, 4]
        border.isHidden = true
        border.fillColor = nil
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

    /// The candidates' size and readings and the rows' height as [bar] has them.
    func looks(like bar: CandidateBar) {
        let now = bar.wordLook()
        guard now != face || bar.lineHeight != layout.row else { return }
        face = now
        layout.row = bar.lineHeight
        ems = []
        showLine()
        if open { span() }
    }

    private func showLine() {
        lines.line = zones.map { CGFloat(expandedLine(lift: $0.lift, row: Float(layout.row))) } ?? .greatestFiniteMagnitude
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
        mask?.leave(touched: false)
        border.removeFromSuperlayer()
        generation += 1
        ends = (true, false)
        items = []
        ems = []
        layout.spans = []
        list.reloadData()
        list.removeFromSuperview()
        tellLive()
    }

    func place(_ frame: CGRect, _ look: PanelLook, landscape: Bool) -> UIView {
        let columns = Int(expandedColumns(landscape: landscape))
        guard list.frame != frame || self.look != look || columns != layout.columns else { return list }
        self.look = look
        list.backgroundColor = look.theme.bar?.panel.map { UIColor(argb: $0) } ?? look.color("bar", .secondarySystemBackground)
        nothing.textColor = look.color("text", .secondaryLabel)
        list.frame = frame
        layout.columns = columns
        trail.strokeColor = look.accent.withAlphaComponent(0.7).cgColor
        border.strokeColor = look.color("divider", .separator, fade: 0.4).cgColor
        span()
        // not now: what is told builds the board this is placed on
        DispatchQueue.main.async { [weak self] in
            self?.checkEnds()
            self?.showBorder()
            self?.placed?()
            self?.placed = nil
        }
        return list
    }

    /// The page key's: a screen less the row cut by its edge.
    func page(down: Bool) {
        let row = layout.row
        let rows = max(1, (list.bounds.height / row).rounded(.down))
        let y = list.contentOffset.y + (down ? rows : -rows) * row
        let end = max(0, list.contentSize.height - list.bounds.height)
        list.setContentOffset(CGPoint(x: 0, y: min(max(0, (y / row).rounded() * row), end)), animated: !UIAccessibility.isReduceMotionEnabled)
    }

    // where the left part ends, in the page's (the list's superview's) points
    private func draws(_ p: CGPoint) -> Bool {
        guard zones != nil, let page = list.superview?.bounds.width, page > 0 else { return false }
        return expandedDraws(x: Float(p.x), width: Float(page))
    }

    /// The faint line where the two parts meet, over the list: once it is placed.
    func showBorder() {
        guard zones != nil, let page = list.superview else { return }
        let x = page.bounds.width * CGFloat(expandedZones().share)
        border.path = UIBezierPath(rect: CGRect(x: x, y: list.frame.minY, width: 0, height: list.frame.height)).cgPath
        border.frame = page.bounds
        if border.superlayer !== page.layer { page.layer.addSublayer(border) }
    }

    @objc private func lined(_ g: LineRecognizer) {
        switch g.state {
        case .began, .changed:
            let path = UIBezierPath()
            path.move(to: g.path[0])
            g.path.dropFirst().forEach(path.addLine)
            trail.strokeColor = (zones?.tones() == true ? look.text : look.accent).withAlphaComponent(0.7).cgColor
            trail.path = path.cgPath
        case .ended:
            trail.path = nil
            guard let zones else { return }
            let flat = g.path.flatMap { [Float($0.x), Float($0.y)] }
            if let key = expandedDrawn(tones: zones.tones(), path: flat) { zones.drawn(key) }
        default:
            trail.path = nil
        }
    }

    /// The first time the page opens split: its two parts named over it, gone by itself or at any touch (which still does
    /// what it does); [gone] told how many ms after it came a touch took it, none where it went by itself.
    func showMask(tones: Bool, colors: [UInt32], gone: @escaping (Int64?) -> Void) {
        guard let page = list.superview, colors.count == 4 else { return }
        let m = ZonesMask(tones: tones, colors: colors, share: CGFloat(expandedZones().share)) { [weak self] after in
            self?.mask = nil
            gone(after)
        }
        m.frame = CGRect(x: 0, y: list.frame.minY, width: page.bounds.width, height: list.frame.height)
        page.addSubview(m)
        mask = m
        m.show()
    }

    private func more() {
        guard !done else { return }
        let next = fetch(from + items.count, Self.batch)
        done = next.count < Self.batch
        items += next
        span()
    }

    private func span() {
        let font = UIFont.systemFont(ofSize: face.size)
        // in the standard size's, as Android's: larger candidates take more columns
        ems += items[ems.count...].map { c in
            let width = c.readings.isEmpty ? (c.text as NSString).size(withAttributes: [.font: font]).width
                : CandidateWords(c.text, readings: c.readings, look: face).width
            return Float((width + ExpandedCell.beside(c.hint)) / Self.standard)
        }
        layout.spans = expandedSpans(columns: UInt32(layout.columns), ems: ems).map(Int.init)
        list.reloadData()
        guard items.contains(where: { $0.live != nil }) else { return }
        // its cells are made at the next layout
        DispatchQueue.main.async { [weak self] in
            self?.list.layoutIfNeeded()
            self?.tellLive()
        }
    }

    // the cells in sight said as they are now, each in its place
    private func tellLive() {
        guard let live else { return }
        let clock = LiveVariables.clock()
        let cells = open ? list.indexPathsForVisibleItems.sorted().filter { items.indices.contains($0.item) && items[$0.item].live != nil } : []
        for at in cells {
            guard let cell = list.cellForItem(at: at) as? ExpandedCell, let text = live.now(from + at.item) else { continue }
            cell.turn(text)
        }
        live.variables.show("expanded", cells.compactMap { items[$0.item].live?.template }, clock: clock) { [weak self] in self?.tellLive() }
    }

    private func checkEnds() {
        guard open else { return }
        tellLive()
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
        let text = items[at.item].text, index = from + at.item
        c.show(CandidateFace(text, readings: items[at.item].readings, look: face), hint: items[at.item].hint, look)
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
        picked(from + at.item, items[at.item].text)
    }

    @objc private func press(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began, let at = list.indexPathForItem(at: g.location(in: list)) else { return }
        held(from + at.item, items[at.item].text)
    }
}

/// Cells one after another by their [spans] of [columns], the px left over in the last.
private final class SpanLayout: UICollectionViewLayout {
    var row: CGFloat = 40 {
        didSet { invalidateLayout() }
    }
    var columns = 6
    var spans: [Int] = [] {
        didSet { invalidateLayout() }
    }
    private var frames: [UICollectionViewLayoutAttributes] = []

    override func prepare() {
        super.prepare()
        let width = collectionView?.bounds.width ?? 0
        var at = 0, line = 0
        frames = spans.enumerated().map { i, span in
            if at + span > columns { (at, line) = (0, line + 1) }
            let x = { (c: Int) in (width * CGFloat(c) / CGFloat(self.columns)).rounded() }
            let a = UICollectionViewLayoutAttributes(forCellWith: IndexPath(item: i, section: 0))
            a.frame = CGRect(x: x(at), y: CGFloat(line) * row, width: x(at + span) - x(at), height: row)
            at += span
            if at == columns { (at, line) = (0, line + 1) }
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

/// The list whose own drag gives way on the page's left part, where a finger draws.
private final class ZonedList: UICollectionView {
    var holds: (CGPoint) -> Bool = { _ in false }

    override func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        if g === panGestureRecognizer, holds(g.location(in: superview)) { return false }
        return super.gestureRecognizerShouldBegin(g)
    }
}

/// One finger down on the left part going [line] points or more: a line, its [path] in the list's points. Till then
/// the cell under it has the touch; once it begins the cell's is cancelled, so a line picks nothing.
private final class LineRecognizer: UIGestureRecognizer {
    var line: CGFloat = .greatestFiniteMagnitude
    var starts: (CGPoint) -> Bool = { _ in false }
    private(set) var path: [CGPoint] = []

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        guard path.isEmpty, touches.count == 1, let t = touches.first, starts(t.location(in: view?.superview)) else {
            state = state == .possible ? .failed : .cancelled
            return
        }
        path = [t.location(in: view)]
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let t = touches.first, let from = path.first else { return }
        let p = t.location(in: view)
        path.append(p)
        if state == .possible {
            if hypot(p.x - from.x, p.y - from.y) >= line { state = .began }
        } else {
            state = .changed
        }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
        state = state == .possible ? .failed : .ended
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
        state = state == .possible ? .failed : .cancelled
    }

    override func reset() {
        path = []
    }
}

/// Tells of any finger down on the page and takes nothing from it.
private final class TouchSeen: UIGestureRecognizer {
    var seen: () -> Void = {}

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        seen()
        state = .failed
    }
}

/// The mask over the page's two parts: no touch its own (isUserInteractionEnabled off), each part's words on its colour.
private final class ZonesMask: UIView {
    private let gone: (Int64?) -> Void
    private let seen = TouchSeen()
    private var shownAt = Date()
    private var going = false
    private let times = expandedZones()

    init(tones: Bool, colors: [UInt32], share: CGFloat, gone: @escaping (Int64?) -> Void) {
        self.gone = gone
        self.share = share
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        accessibilityElementsHidden = true
        let left = tones ? "✎ 划声调筛选\n（ˋ → 只剩四声）" : "✎ 划笔画筛选\n（丿 → 只剩首笔撇的字）"
        for (i, text) in [left, "↕ 滑动\n翻页"].enumerated() {
            let label = UILabel()
            label.text = text
            label.numberOfLines = 0
            label.textAlignment = .center
            label.adjustsFontSizeToFitWidth = true
            label.minimumScaleFactor = 0.6
            label.font = .preferredFont(forTextStyle: .body)
            label.adjustsFontForContentSizeCategory = true
            label.backgroundColor = UIColor(argb: colors[2 * i])
            label.textColor = UIColor(argb: colors[2 * i + 1])
            label.tag = i
            addSubview(label)
        }
        seen.cancelsTouchesInView = false
        seen.delaysTouchesEnded = false
        seen.seen = { [weak self] in self?.leave(touched: true) }
    }

    private let share: CGFloat

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func layoutSubviews() {
        super.layoutSubviews()
        let split = (bounds.width * share).rounded()
        for v in subviews {
            v.frame = v.tag == 0 ? CGRect(x: 0, y: 0, width: split, height: bounds.height)
                : CGRect(x: split, y: 0, width: bounds.width - split, height: bounds.height)
        }
    }

    private var animates: Bool { !UIAccessibility.isReduceMotionEnabled }

    func show() {
        shownAt = Date()
        superview?.addGestureRecognizer(seen)
        alpha = animates ? 0 : 1
        if animates { UIView.animate(withDuration: Double(times.fadeInMs) / 1000) { self.alpha = 1 } }
        DispatchQueue.main.asyncAfter(deadline: .now() + Double(times.fadeInMs + times.stayMs) / 1000) { [weak self] in
            self?.leave(touched: false)
        }
    }

    func leave(touched: Bool) {
        guard !going else { return }
        going = true
        seen.view?.removeGestureRecognizer(seen)
        gone(touched ? Int64(Date().timeIntervalSince(shownAt) * 1000) : nil)
        guard animates else { return removeFromSuperview() }
        UIView.animate(withDuration: Double(times.fadeOutMs) / 1000, animations: { self.alpha = 0 }) { _ in self.removeFromSuperview() }
    }
}

private final class ExpandedCell: UICollectionViewCell {
    private var face: CandidateFace?
    // the keys still to press, beside the word as in the bar
    private let hint = UILabel()
    private static let gap: CGFloat = 4, hintFont = UIFont.systemFont(ofSize: 13)
    private let right = UIView(), under = UIView()

    override init(frame: CGRect) {
        super.init(frame: frame)
        hint.font = Self.hintFont
        [hint, right, under].forEach(contentView.addSubview)
        selectedBackgroundView = UIView()
        isAccessibilityElement = true
        accessibilityTraits = .button
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    /// What a [hint] takes past its word.
    static func beside(_ hint: String) -> CGFloat {
        hint.isEmpty ? 0 : gap + (hint as NSString).size(withAttributes: [.font: hintFont]).width.rounded(.up)
    }

    func show(_ face: CandidateFace, hint: String, _ look: PanelLook) {
        (self.hint.text, self.hint.textColor) = (hint, face.look.readingColor)
        self.face?.removeFromSuperview()
        self.face = face
        // the cell's, the tap and what VoiceOver reads
        face.isUserInteractionEnabled = false
        face.isAccessibilityElement = false
        contentView.insertSubview(face, at: 0)
        setNeedsLayout()
        for v in [right, under] { v.backgroundColor = look.divider }
        selectedBackgroundView?.backgroundColor = look.color("keyPressHighlight", .systemFill)
        accessibilityLabel = face.accessibilityLabel
        accessibilityValue = hint.isEmpty ? nil : hint
    }

    /// Its text now, in the room it was listed with.
    func turn(_ text: String) {
        guard let face, text != face.accessibilityLabel else { return }
        face.turn(CandidateWords(text, readings: [], look: face.look), said: text)
        accessibilityLabel = text
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let b = contentView.bounds
        if let face {
            // one longer than a row is drawn smaller, whole
            let width = face.intrinsicContentSize.width, beside = Self.beside(hint.text ?? "")
            let fit = min(1, (b.width - 4) / max(1, width + beside)), left = b.midX - (width + beside) * fit / 2
            for (v, x, w) in [(face, 0, width), (hint, width + Self.gap, max(0, beside - Self.gap))] as [(UIView, CGFloat, CGFloat)] {
                v.transform = .identity
                v.bounds = CGRect(x: 0, y: 0, width: w, height: b.height)
                v.center = CGPoint(x: left + (x + w / 2) * fit, y: b.midY)
                v.transform = CGAffineTransform(scaleX: fit, y: fit)
            }
        }
        right.frame = CGRect(x: b.maxX - 0.5, y: 0, width: 0.5, height: b.height)
        under.frame = CGRect(x: 0, y: b.maxY - 0.5, width: b.width, height: 0.5)
    }
}
