import UIKit

/// 快速输入 as a list (QuickPhraseListWindow): the phrases one to a row in place of the keys, as the clipboard lists its
/// entries; a tap commits one, 返回 gives the keys back for a keyword.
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
    // fetched as it scrolls on, as Android's pages: an imported file's thousands and the 「＋添加」 after them all reached
    private var done = true
    private static let batch = 100

    init(colors: [String: UInt32]) {
        self.colors = colors
        super.init(frame: .zero)
        backgroundColor = color("keyboard", .secondarySystemBackground)
        accessibilityIdentifier = "quick-list"
        list.backgroundColor = .clear
        list.dataSource = self
        list.delegate = self
        list.rowHeight = UITableView.automaticDimension
        list.estimatedRowHeight = 52
        list.register(UITableViewCell.self, forCellReuseIdentifier: "row")
        list.addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(press(_:))))
        list.translatesAutoresizingMaskIntoConstraints = false
        addSubview(list)
        NSLayoutConstraint.activate([
            list.leadingAnchor.constraint(equalTo: leadingAnchor), list.trailingAnchor.constraint(equalTo: trailingAnchor),
            list.topAnchor.constraint(equalTo: topAnchor), list.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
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

    /// The host's candidates as they are now; [hints] the bar's notes for its first ones.
    func show(_ fetch: @escaping (_ from: Int, _ count: Int) -> [String], hints: [String]) {
        self.fetch = fetch
        items = fetch(0, Self.batch)
        done = items.count < Self.batch
        notes = hints
        list.reloadData()
    }

    func tableView(_ v: UITableView, willDisplay cell: UITableViewCell, forRowAt at: IndexPath) {
        // not inside the table's own pass; a row shown again before then asks no second batch
        DispatchQueue.main.async { [weak self] in self?.more(near: at.row) }
    }

    private func more(near row: Int) {
        guard !done, row >= items.count - 20 else { return }
        let next = fetch(items.count, Self.batch)
        done = next.count < Self.batch
        items += next
        list.reloadData()
    }

    func tableView(_ v: UITableView, numberOfRowsInSection section: Int) -> Int { items.count }

    func tableView(_ v: UITableView, cellForRowAt at: IndexPath) -> UITableViewCell {
        let cell = v.dequeueReusableCell(withIdentifier: "row", for: at)
        var c = cell.defaultContentConfiguration()
        let note = at.row < notes.count ? notes[at.row] : ""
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
        picked(at.row, items[at.row])
    }

    @objc private func press(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began, let at = list.indexPathForRow(at: g.location(in: list)) else { return }
        held(at.row, items[at.row])
    }
}
