import UIKit

/// 快速输入 as a list (QuickPhraseListWindow): the phrases one to a row in place of the keys, as the clipboard lists its
/// entries; a tap commits one, 返回 gives the keys back for a keyword. Where they are in more than one folder, a row of
/// tabs over them shows one folder's at a time (全部 all of them), as the engine tells them.
final class QuickListPanel: UIView, UITableViewDataSource, UITableViewDelegate {
    var picked: (_ index: Int, _ text: String) -> Void = { _, _ in }
    var held: (_ index: Int, _ text: String) -> Void = { _, _ in }
    var back: () -> Void = {}
    /// The bar's: what is in its place while the list is open.
    let header = UIStackView()

    private let list = UITableView(frame: .zero, style: .plain)
    private var items: [String] = []
    private var notes: [String] = []
    private let colors: [String: UInt32]
    private var fetch: (_ from: Int, _ count: Int) -> [String] = { _, _ in [] }
    private var engine: QuickFolders = .none
    private let tabs = UIStackView()
    private let tabRow = UIScrollView()
    private var folders: [String] = []
    // nil: 全部; the candidates (of the whole list) of the one chosen
    private var folder: String?
    private var rows: [Int]?
    // fetched as it scrolls on, as Android's pages: an imported file's thousands and the 「＋添加」 after them all reached
    private var done = true
    private static let batch = 100

    init(colors: [String: UInt32]) {
        self.colors = colors
        super.init(frame: .zero)
        backgroundColor = color("keyboard", .secondarySystemBackground)
        accessibilityIdentifier = "quick-list"
        list.backgroundColor = .clear
        list.plainInKeyboard()
        list.dataSource = self
        list.delegate = self
        list.rowHeight = UITableView.automaticDimension
        list.estimatedRowHeight = 52
        list.register(UITableViewCell.self, forCellReuseIdentifier: "row")
        list.addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(press(_:))))
        list.translatesAutoresizingMaskIntoConstraints = false
        tabs.spacing = 4
        // the row as a whole is the tab bar; each tab says it is selected by isSelected
        tabs.accessibilityTraits = .tabBar
        tabs.translatesAutoresizingMaskIntoConstraints = false
        tabRow.plainInKeyboard()
        tabRow.translatesAutoresizingMaskIntoConstraints = false
        tabRow.addSubview(tabs)
        let column = UIStackView(arrangedSubviews: [tabRow, list])
        column.axis = .vertical
        column.translatesAutoresizingMaskIntoConstraints = false
        addSubview(column)
        NSLayoutConstraint.activate([
            column.leadingAnchor.constraint(equalTo: leadingAnchor), column.trailingAnchor.constraint(equalTo: trailingAnchor),
            column.topAnchor.constraint(equalTo: topAnchor), column.bottomAnchor.constraint(equalTo: bottomAnchor),
            tabRow.heightAnchor.constraint(equalToConstant: 36),
            tabs.leadingAnchor.constraint(equalTo: tabRow.contentLayoutGuide.leadingAnchor, constant: 4),
            tabs.trailingAnchor.constraint(equalTo: tabRow.contentLayoutGuide.trailingAnchor, constant: -4),
            tabs.topAnchor.constraint(equalTo: tabRow.contentLayoutGuide.topAnchor),
            tabs.bottomAnchor.constraint(equalTo: tabRow.contentLayoutGuide.bottomAnchor),
            tabs.heightAnchor.constraint(equalTo: tabRow.frameLayoutGuide.heightAnchor),
        ])
        tabRow.isHidden = true
        let back = UIButton(type: .system, primaryAction: UIAction { [weak self] _ in self?.back() })
        back.setTitle("返回", for: .normal)
        back.titleLabel?.font = .systemFont(ofSize: 15)
        back.setTitleColor(color("altKeyText", .label), for: .normal)
        back.accessibilityIdentifier = "quick-list-back"
        let title = UILabel()
        title.text = "快速输入"
        title.font = .boldSystemFont(ofSize: 15)
        title.textColor = color("keyText", .label)
        header.spacing = 12
        header.alignment = .center
        [back, title, UIView()].forEach(header.addArrangedSubview)
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    private func color(_ name: String, _ system: UIColor) -> UIColor { colors[name].map { UIColor(argb: $0) } ?? system }

    /// The host's candidates as they are now; [hints] the bar's notes for its first ones; [engine] the folders they are
    /// in. A folder chosen stays while it has any.
    func show(_ fetch: @escaping (_ from: Int, _ count: Int) -> [String], hints: [String], engine: QuickFolders) {
        self.fetch = fetch
        self.engine = engine
        notes = hints
        let now = engine.folders()
        if let f = folder, !now.contains(f) { folder = nil }
        if now != folders {
            folders = now
            makeTabs()
        }
        rows = folder.map(engine.rows)
        items = []
        done = false
        more(near: -1)
        list.reloadData()
        paintTabs()
    }

    private func makeTabs() {
        tabs.arrangedSubviews.forEach { $0.removeFromSuperview() }
        tabRow.isHidden = folders.isEmpty
        for (i, name) in ([nil] + folders.map(Optional.some)).enumerated() {
            var look = UIButton.Configuration.plain()
            look.title = name.map { $0.isEmpty ? "未分类" : $0 } ?? "全部"
            look.titleLineBreakMode = .byTruncatingTail
            look.contentInsets = NSDirectionalEdgeInsets(top: 0, leading: 10, bottom: 0, trailing: 10)
            look.background.cornerRadius = 6
            let tab = UIButton(configuration: look, primaryAction: UIAction { [weak self] _ in self?.choose(name) })
            // the look paintTabs gives, not UIKit's own for selected and pressed
            tab.automaticallyUpdatesConfiguration = false
            tab.widthAnchor.constraint(lessThanOrEqualToConstant: 140).isActive = true
            tab.accessibilityIdentifier = "quick-tab-\(i)"
            tabs.addArrangedSubview(tab)
        }
    }

    private func paintTabs() {
        for (i, v) in tabs.arrangedSubviews.enumerated() {
            guard let tab = v as? UIButton, var look = tab.configuration else { continue }
            let on = i == 0 ? folder == nil : folder == folders[i - 1]
            let font: UIFont = on ? .boldSystemFont(ofSize: 15) : .systemFont(ofSize: 15)
            look.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer { a in
                var a = a
                a.font = font
                return a
            }
            look.baseForegroundColor = color(on ? "keyText" : "altKeyText", on ? .label : .secondaryLabel)
            look.background.backgroundColor = on ? color("clipboardEntry", .systemBackground) : .clear
            tab.configuration = look
            tab.isSelected = on
        }
    }

    private func choose(_ name: String?) {
        guard name != folder else { return }
        folder = name
        rows = name.map(engine.rows)
        items = []
        done = false
        more(near: -1)
        list.reloadData()
        list.setContentOffset(.zero, animated: false)
        paintTabs()
    }

    // the whole list's [count] from the [from]th row shown: a folder's by their places in it
    private func page(_ from: Int, _ count: Int) -> [String] {
        guard let rows else { return fetch(from, count) }
        return rows.dropFirst(from).prefix(count).map { fetch($0, 1).first ?? "" }
    }

    // a row's place in the whole list, which a tap and the notes go by
    private func index(_ row: Int) -> Int { rows?[row] ?? row }

    func tableView(_ v: UITableView, willDisplay cell: UITableViewCell, forRowAt at: IndexPath) {
        // not inside the table's own pass; a row shown again before then asks no second batch
        DispatchQueue.main.async { [weak self] in self?.more(near: at.row) }
    }

    private func more(near row: Int) {
        guard !done, row >= items.count - 20 else { return }
        let next = page(items.count, Self.batch)
        done = next.count < Self.batch
        items += next
        if row >= 0 { list.reloadData() }
    }

    func tableView(_ v: UITableView, numberOfRowsInSection section: Int) -> Int { items.count }

    func tableView(_ v: UITableView, cellForRowAt at: IndexPath) -> UITableViewCell {
        let cell = v.dequeueReusableCell(withIdentifier: "row", for: at)
        var c = cell.defaultContentConfiguration()
        let i = index(at.row)
        let note = i < notes.count ? notes[i] : ""
        c.text = items[at.row]
        c.textProperties.numberOfLines = 4
        c.textProperties.color = color("keyText", .label)
        c.secondaryText = note.isEmpty ? nil : note
        c.secondaryTextProperties.color = color("keyText", .label).withAlphaComponent(0.6)
        c.prefersSideBySideTextAndSecondaryText = false
        cell.contentConfiguration = c
        cell.backgroundColor = color("clipboardEntry", .systemBackground)
        cell.accessibilityIdentifier = "quick-list-\(at.row)"
        return cell
    }

    func tableView(_ v: UITableView, didSelectRowAt at: IndexPath) {
        v.deselectRow(at: at, animated: false)
        picked(index(at.row), items[at.row])
    }

    @objc private func press(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began, let at = list.indexPathForRow(at: g.location(in: list)) else { return }
        held(index(at.row), items[at.row])
    }
}

/// The engine's folders of 快速输入's open list ("" 未分类; none where its entries are all in one) and the candidates of
/// one; none without an engine.
struct QuickFolders {
    let folders: () -> [String]
    let rows: (String) -> [Int]

    static let none = QuickFolders(folders: { [] }, rows: { _ in [] })
}
