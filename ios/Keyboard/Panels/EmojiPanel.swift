import UIKit

/// The emoji and emoticon panels, as Android's PickerWindow with its tabs in the bar: one list of headed sections, the
/// recently used first, an emoji's long press its other skin tones; and the search by pinyin over the panel's own letters.
/// The list reuses its cells.
final class EmojiPanel: NSObject, UICollectionViewDataSource, UICollectionViewDelegateFlowLayout, UIGestureRecognizerDelegate {
    /// Text to type as it is.
    var picked: (String) -> Void = { _ in }
    /// The board to show in this one's place.
    var open: (String) -> Void = { _ in }
    /// False in a field nothing of which is kept.
    var keeps: () -> Bool = { true }
    /// The tones opened, as a held key's bubble buzzes.
    var buzzes: () -> Void = {}
    /// `Emoji`, `Emoticon` or `EmojiSearch` while shown.
    private(set) var board: String?
    /// The one of the two the emoji key opens: the last opened.
    private(set) static var last: String {
        get { Shared.settings?.string(forKey: lastKey) == "Emoticon" ? "Emoticon" : "Emoji" }
        set { if newValue != last { Shared.settings?.set(newValue, forKey: lastKey) } }
    }
    private static let lastKey = "last_picker_type"
    private static let boards = ["Emoji", "Emoticon", "EmojiSearch"]

    let view = UIView()
    let tabs = UIStackView()
    // made at an opening and let go of with it, its cells' bitmaps too
    private var made: UICollectionView?
    private var list: UICollectionView { made ?? makeList() }
    private var flow = UICollectionViewFlowLayout()
    private var search: EmojiSearchLine?
    private var tones: TonePicker?
    private var book: EmojiBook?
    private let query = EmojiQuery()
    private var categories: [EmojiCategory] = []
    // as the data has them, the tone put in as one is shown; the recently used as they were picked
    private var lists: [[String]] = []
    // opened since last placed: the list is not laid out yet
    private var fresh = false
    private var tone: UInt32 = 0
    private var tab = 0
    // a tab tapped is shown as picked, though a short last section cannot scroll to the top
    private var tabPicked = false
    private var deletes = 0
    private var look = PanelLook()

    // PickerGridView.Density.Medium and Low: three rows under a header, and a sliver of the next
    private static let rows = 3.3, header: CGFloat = 24, emojiSize: CGFloat = 23.7, emoticonSize: CGFloat = 19
    // two rows of each category where no more may be drawn
    private static let few = 14
    private var columns: Int { board == "Emoticon" ? 4 : 7 }
    private var panel: RecentStore.Panel { board == "Emoticon" ? .emoticon : .emoji }

    override init() {
        super.init()
        view.clipsToBounds = true
        tabs.distribution = .fillEqually
    }

    private func makeList() -> UICollectionView {
        flow = UICollectionViewFlowLayout()
        let list = UICollectionView(frame: view.bounds, collectionViewLayout: flow)
        made = list
        flow.minimumInteritemSpacing = 0
        flow.minimumLineSpacing = 0
        list.plainInKeyboard()
        list.backgroundColor = .clear
        // the cells' bitmaps are for those in sight
        list.isPrefetchingEnabled = false
        list.accessibilityIdentifier = "emoji-list"
        list.register(EmojiCell.self, forCellWithReuseIdentifier: "cell")
        list.register(EmojiHeader.self, forSupplementaryViewOfKind: UICollectionView.elementKindSectionHeader,
                      withReuseIdentifier: "header")
        list.dataSource = self
        list.delegate = self
        let hold = UILongPressGestureRecognizer(target: self, action: #selector(held(_:)))
        hold.minimumPressDuration = 0.3
        hold.delegate = self
        list.addGestureRecognizer(hold)
        list.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(list)
        return list
    }

    /// PickerGridAdapter: one without other tones is no long press, and is typed as it is let go of.
    func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        list.indexPathForItem(at: g.location(in: list)).map { !others($0).isEmpty } ?? false
    }

    /// The board a key's send opens, nil for another's.
    static func board(_ send: String) -> String? {
        switch send {
        case "picker:": return last
        case "picker:Emoji", "emoji-search:off": return "Emoji"
        case "picker:Emoticon": return "Emoticon"
        case "emoji-search:on": return "EmojiSearch"
        default: return nil
        }
    }

    /// [next]: the board shown now, the panel's or another. What was used since is first at each opening, not as it is
    /// picked, which would move the list under the finger.
    func show(_ next: String) {
        let was = board
        guard Self.boards.contains(next) else {
            if was != nil { close() }
            return
        }
        guard next != was else { return }
        board = next
        tones?.removeFromSuperview()
        tones = nil
        query.clear()
        deletes = 0
        showSearch()
        if next == "EmojiSearch" || (next == "Emoji" && was == "EmojiSearch") { return }
        Self.last = next
        let recent = emojiCategories[0]
        if next == "Emoticon" {
            categories = [recent] + emoticons.map { EmojiCategory(id: $0.name, name: $0.name) }
            lists = [[]] + emoticons.map(\.items)
        } else {
            tone = Self.setTone
            let started = Date()
            let groups = autoreleasepool { (opened()?.groups() ?? []).compactMap { g in
                emojiCategories.first { $0.id == g.id }.map { (category: $0, emoji: g.emoji.filter(EmojiShows.shows)) }
            } }.map { EmojiInk.bounded ? (category: $0.category, emoji: Array($0.emoji.prefix(Self.few))) : $0 }
            categories = [recent] + groups.map(\.category)
            lists = [[]] + groups.map(\.emoji)
            Shared.log.notice("emoji: \(self.lists.joined().count) drawn, told in \(Int(Date().timeIntervalSince(started) * 1000)) ms")
        }
        makeTabs()
        lists[0] = RecentStore.shown(panel)
        tab = min(1, categories.count - 1)
        fresh = true
    }

    private func close() {
        board = nil
        tones?.removeFromSuperview()
        tones = nil
        search?.removeFromSuperview()
        search = nil
        (categories, lists, book) = ([], [], nil)
        made?.removeFromSuperview()
        made = nil
        tabs.arrangedSubviews.forEach { $0.removeFromSuperview() }
        view.removeFromSuperview()
        EmojiInk.letGo()
    }

    private static var setTone: UInt32 {
        let names = ["Default", "Type_1_2", "Type_3", "Type_4", "Type_5", "Type_6"]
        let set = Shared.settings?.string(forKey: "default_emoji_skin_tone") ?? ""
        return UInt32(names.firstIndex(of: set) ?? 0)
    }

    private func opened() -> EmojiBook? {
        if book == nil, let dir = Shared.resources.path(forResource: "engine", ofType: nil),
           let text = try? String(contentsOfFile: dir + "/emoji.data", encoding: .utf8) {
            book = EmojiBook(text: text)
        }
        return book
    }

    private func inTone(_ emoji: String) -> String {
        guard tone > 0 else { return emoji }
        let toned = emojiInTone(emoji: emoji, tone: tone)
        return EmojiShows.shows(toned) ? toned : emoji
    }

    /// Another tone of a cell's emoji; none of the recently used, which are as they were picked.
    private func others(_ at: IndexPath) -> [String] {
        guard board == "Emoji", at.section > 0 else { return [] }
        return emojiTones(emoji: lists[at.section][at.item], tone: tone).filter { EmojiShows.shows($0) && EmojiInk.draws($0) }
    }

    private func text(_ at: IndexPath) -> String {
        let t = lists[at.section][at.item]
        return board == "Emoticon" || at.section == 0 ? t : inTone(t)
    }

    private func pick(_ text: String) {
        if keeps() { RecentStore.use(text, panel) }
        picked(text)
    }

    /// A key of the panel's board: true where it was the search's. A hold's repeats after the first clear the query and
    /// stop short of the field.
    func key(_ name: String) -> Bool {
        guard board == "EmojiSearch" else { return false }
        var outcome = QueryOutcome.passed
        if name == "backspace" {
            outcome = query.backspace(repeat: deletes > 0)
            deletes += 1
        } else {
            deletes = 0
            if name.count == 1, name >= "a", name <= "z" { outcome = query.letters(letters: name) }
        }
        if outcome == .changed { showSearch() }
        return outcome != .passed
    }

    /// True where it was the search's.
    func command(_ name: String) -> Bool {
        guard board == "EmojiSearch" else { return false }
        let outcome = query.command(name: name)
        if outcome == .changed { showSearch() }
        return outcome != .passed
    }

    /// A finger came down on the keys: the next Backspace is no repeat.
    func fingerDown() { deletes = 0 }

    private func showSearch() {
        let on = board == "EmojiSearch"
        list.isHidden = on
        guard on else {
            search?.removeFromSuperview()
            search = nil
            return
        }
        let line = search ?? EmojiSearchLine(frame: view.bounds)
        if search == nil {
            line.autoresizingMask = [.flexibleWidth, .flexibleHeight]
            line.picked = { [weak self] e in self?.pick(e) }
            view.addSubview(line)
            search = line
        }
        let typed = query.text()
        let found = typed.isEmpty ? [] : (opened()?.search(typed: typed) ?? []).filter(EmojiShows.shows).map(inTone).filter(EmojiInk.draws)
        line.show(typed, found, look)
    }

    /// In the board's [frame], in [look].
    func place(_ frame: CGRect, _ look: PanelLook) -> UIView {
        // the same: a list made anew would let go of the finger in it
        guard fresh || view.frame != frame || self.look != look else { return view }
        self.look = look
        view.frame = frame
        list.reloadData()
        if fresh { select(tab) }
        fresh = false
        paintTabs()
        showSearch()
        return view
    }

    // MARK: tabs

    private func makeTabs() {
        tabs.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for (i, c) in categories.enumerated() {
            let b = UIButton(type: .system, primaryAction: UIAction { [weak self] _ in
                if self?.board == "EmojiSearch" { self?.open("Emoji") }
                self?.select(i)
            })
            if let d = c.icon {
                b.setImage(PanelIcon.image([d]), for: .normal)
            } else {
                b.setTitle(c.name, for: .normal)
                b.titleLabel?.font = .boldSystemFont(ofSize: 13)
                b.titleLabel?.adjustsFontSizeToFitWidth = true
            }
            b.accessibilityLabel = c.name
            b.accessibilityIdentifier = "emoji-tab-\(c.id)"
            tabs.addArrangedSubview(b)
        }
        paintTabs()
    }

    private func paintTabs() {
        for (i, v) in tabs.arrangedSubviews.enumerated() {
            // a block behind it: an accent on the icon alone is hard to see in some themes
            let own = look.theme.ownTabs
            v.backgroundColor = own.map { (i == tab ? $0.shownSide : $0.side).map { UIColor(argb: $0) } ?? .clear } ?? (i == tab ? look.accent : .clear)
            v.layer.cornerRadius = 8
            v.tintColor = own.map { UIColor(argb: i == tab ? $0.shownText : $0.text) } ?? (i == tab ? look.color("accentKeyText", .white) : look.quiet)
            v.accessibilityTraits = i == tab ? [.button, .selected] : .button
        }
    }

    private func select(_ category: Int) {
        // no finger is in the list while a tab is tapped
        if category == 0 {
            lists[0] = RecentStore.shown(panel)
            list.reloadData()
        }
        // an empty section's tab is the next one's
        guard let at = (category..<max(category, lists.count)).first(where: { !lists[$0].isEmpty })
            ?? lists.lastIndex(where: { !$0.isEmpty }) else { return }
        tabPicked = true
        tab = at
        paintTabs()
        list.layoutIfNeeded()
        let top = flow.layoutAttributesForSupplementaryView(ofKind: UICollectionView.elementKindSectionHeader,
                                                            at: IndexPath(item: 0, section: at))?.frame.minY ?? 0
        let end = max(0, flow.collectionViewContentSize.height - list.bounds.height)
        list.setContentOffset(CGPoint(x: 0, y: min(top, end)), animated: false)
    }

    func scrollViewWillBeginDragging(_ scrollView: UIScrollView) { tabPicked = false }

    func scrollViewDidScroll(_ scrollView: UIScrollView) {
        guard !tabPicked, let first = list.indexPathForItem(at: CGPoint(x: 1, y: list.contentOffset.y + Self.header + 1)),
              first.section != tab else { return }
        tab = first.section
        paintTabs()
    }

    // MARK: the list

    func numberOfSections(in collectionView: UICollectionView) -> Int { lists.count }

    func collectionView(_ collectionView: UICollectionView, numberOfItemsInSection section: Int) -> Int { lists[section].count }

    func collectionView(_ v: UICollectionView, layout: UICollectionViewLayout, sizeForItemAt at: IndexPath) -> CGSize {
        // rounded down: seven that add up to more than the row would be six
        CGSize(width: (v.bounds.width / CGFloat(columns) * 4).rounded(.down) / 4,
               height: max(1, (v.bounds.height - Self.header) / Self.rows))
    }

    func collectionView(_ v: UICollectionView, layout: UICollectionViewLayout, referenceSizeForHeaderInSection s: Int) -> CGSize {
        lists[s].isEmpty ? .zero : CGSize(width: v.bounds.width, height: Self.header)
    }

    func collectionView(_ v: UICollectionView, viewForSupplementaryElementOfKind kind: String, at: IndexPath) -> UICollectionReusableView {
        let h = v.dequeueReusableSupplementaryView(ofKind: kind, withReuseIdentifier: "header", for: at)
        (h as? EmojiHeader)?.show(categories[at.section].name, look.color("keyText", .label, fade: 0.6))
        return h
    }

    func collectionView(_ v: UICollectionView, cellForItemAt at: IndexPath) -> UICollectionViewCell {
        let cell = v.dequeueReusableCell(withReuseIdentifier: "cell", for: at)
        guard let c = cell as? EmojiCell else { return cell }
        let text = text(at)
        let drawn = board != "Emoticon"
        c.emoji.image = drawn ? EmojiInk.image(text, Self.emojiSize, scale: v.traitCollection.displayScale) : nil
        c.label.text = drawn ? nil : text
        c.label.font = .systemFont(ofSize: Self.emoticonSize)
        c.label.textColor = look.text
        c.selectedBackgroundView?.backgroundColor = look.color("keyPressHighlight", .systemFill)
        c.setNeedsLayout()
        c.accessibilityLabel = text
        c.accessibilityIdentifier = "emoji-\(at.section)-\(at.item)"
        // the long press, for VoiceOver; asked for only as it reads the cell out
        c.actions = { [weak self] in
            self?.others(at).map { e in
                UIAccessibilityCustomAction(name: e) { [weak self] _ in
                    self?.pick(e)
                    return true
                }
            }
        }
        return c
    }

    func collectionView(_ v: UICollectionView, didSelectItemAt at: IndexPath) {
        v.deselectItem(at: at, animated: false)
        pick(text(at))
    }

    // PopupKeyboardUi: held, slid to a tone and let go on it
    @objc private func held(_ g: UILongPressGestureRecognizer) {
        let p = g.location(in: view)
        switch g.state {
        case .began:
            guard let at = list.indexPathForItem(at: g.location(in: list)), let cell = list.cellForItem(at: at) else { return }
            let others = others(at)
            guard !others.isEmpty else { return }
            let t = TonePicker(others, over: cell.convert(cell.bounds, to: view), in: view.bounds, look: look, scale: view.traitCollection.displayScale)
            view.addSubview(t)
            tones = t
            buzzes()
            list.isScrollEnabled = false
        case .changed: tones?.move(to: p)
        case .ended, .cancelled, .failed:
            let chosen = g.state == .ended ? tones?.chosen : nil
            tones?.removeFromSuperview()
            tones = nil
            list.isScrollEnabled = true
            if let chosen { pick(chosen) }
        default: break
        }
    }
}

private final class EmojiCell: UICollectionViewCell {
    let label = UILabel()
    let emoji = UIImageView()
    var actions: () -> [UIAccessibilityCustomAction]? = { nil }

    override init(frame: CGRect) {
        super.init(frame: frame)
        label.textAlignment = .center
        label.adjustsFontSizeToFitWidth = true
        label.minimumScaleFactor = 0.4
        emoji.contentMode = .center
        emoji.frame = contentView.bounds
        emoji.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        contentView.addSubview(emoji)
        contentView.addSubview(label)
        selectedBackgroundView = UIView()
        isAccessibilityElement = true
        accessibilityTraits = .button
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func prepareForReuse() {
        super.prepareForReuse()
        emoji.image = nil
    }

    /// No larger than its text, as its bitmap is.
    override func layoutSubviews() {
        super.layoutSubviews()
        let b = contentView.bounds, s = label.intrinsicContentSize
        let w = min(b.width, s.width.rounded(.up)), h = min(b.height, s.height.rounded(.up))
        label.frame = CGRect(x: ((b.width - w) / 2).rounded(), y: ((b.height - h) / 2).rounded(), width: w, height: h)
    }

    override var accessibilityCustomActions: [UIAccessibilityCustomAction]? {
        get { actions() }
        set {}
    }
}

private final class EmojiHeader: UICollectionReusableView {
    private let label = UILabel()

    func show(_ text: String, _ color: UIColor) {
        if label.superview == nil {
            label.font = .systemFont(ofSize: 12)
            label.accessibilityTraits = .header
            addSubview(label)
        }
        label.frame = bounds.insetBy(dx: 12, dy: 0)
        label.text = text
        label.textColor = color
    }
}

/// An emoji's other tones over its cell, the one under the finger lit; none once the finger leaves them downwards.
private final class TonePicker: UIView {
    private static let side: CGFloat = 44
    private let items: [String]
    private var labels: [UIImageView] = []
    private let lit: UIColor
    private var focus: Int? = 0

    var chosen: String? { focus.map { items[$0] } }

    init(_ items: [String], over cell: CGRect, in room: CGRect, look: PanelLook, scale: CGFloat) {
        self.items = items
        lit = look.color("genericActiveBackground", .systemBlue)
        let width = min(Self.side, room.width / CGFloat(items.count))
        let wide = width * CGFloat(items.count)
        let x = min(max(0, cell.midX - width / 2), room.width - wide)
        super.init(frame: CGRect(x: x, y: max(0, cell.minY - Self.side), width: wide, height: Self.side))
        backgroundColor = look.color("popupBackground", .systemBackground)
        layer.cornerRadius = 8
        layer.shadowOpacity = 0.2
        layer.shadowRadius = 4
        layer.shadowOffset = .zero
        for (i, e) in items.enumerated() {
            let l = UIImageView(frame: CGRect(x: width * CGFloat(i), y: 0, width: width, height: Self.side))
            l.image = EmojiInk.image(e, 24, scale: scale)
            l.contentMode = .center
            l.layer.cornerRadius = 8
            l.clipsToBounds = true
            l.accessibilityIdentifier = "tone-\(i)"
            addSubview(l)
            labels.append(l)
        }
        // the one over the finger, as a key's popup opens
        light(Int((cell.midX - x) / width))
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    func move(to p: CGPoint) {
        let away = p.y > frame.maxY + Self.side * 2 || p.y < frame.minY - Self.side * 2
        light(away ? nil : Int(((p.x - frame.minX) / (frame.width / CGFloat(items.count))).rounded(.down)))
    }

    private func light(_ i: Int?) {
        focus = i.map { min(max(0, $0), items.count - 1) }
        for (j, l) in labels.enumerated() { l.backgroundColor = j == focus ? lit : .clear }
    }
}

/// The search's line over its letters: what is typed, and the emoji found.
private final class EmojiSearchLine: UIView {
    var picked: (String) -> Void = { _ in }
    private let typed = UILabel()
    private let scroll = ButtonScroll()
    private let row = UIStackView()

    override init(frame: CGRect) {
        super.init(frame: frame)
        typed.font = .boldSystemFont(ofSize: 16)
        typed.accessibilityIdentifier = "emoji-query"
        typed.setContentHuggingPriority(.required, for: .horizontal)
        typed.setContentCompressionResistancePriority(.required, for: .horizontal)
        scroll.plainInKeyboard()
        scroll.addSubview(row)
        let all = UIStackView(arrangedSubviews: [typed, scroll])
        all.spacing = 8
        for v in [all, row] { v.translatesAutoresizingMaskIntoConstraints = false }
        addSubview(all)
        NSLayoutConstraint.activate([
            all.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 12),
            all.trailingAnchor.constraint(equalTo: trailingAnchor),
            all.topAnchor.constraint(equalTo: topAnchor),
            all.bottomAnchor.constraint(equalTo: bottomAnchor),
            row.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            row.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
            row.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            row.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            row.heightAnchor.constraint(equalTo: scroll.frameLayoutGuide.heightAnchor),
        ])
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    func show(_ query: String, _ found: [String], _ look: PanelLook) {
        backgroundColor = look.color("bar", .secondarySystemBackground)
        typed.text = query.isEmpty ? "打拼音找表情" : query
        // faded: letters no word starts with
        typed.textColor = query.isEmpty ? look.quiet : look.color("keyText", .label, fade: found.isEmpty ? 0.5 : 1)
        row.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for (i, e) in found.enumerated() {
            let b = UIButton(type: .custom, primaryAction: UIAction { [weak self] _ in self?.picked(e) })
            b.setImage(EmojiInk.image(e, 24, scale: traitCollection.displayScale), for: .normal)
            b.accessibilityLabel = e
            b.accessibilityIdentifier = "emoji-found-\(i)"
            b.widthAnchor.constraint(equalToConstant: 48).isActive = true
            row.addArrangedSubview(b)
        }
        scroll.contentOffset = .zero
    }
}
