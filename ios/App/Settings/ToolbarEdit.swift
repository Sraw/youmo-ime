import UIKit

/// 工具栏按钮's state: the stored list, what a held button would do, the undo. The places are the board crate's.
final class ToolbarEdit: ObservableObject {
    /// Where the finger holding a button is; [x] of the way along a bar.
    enum Over: Equatable {
        case bar(open: Bool, x: Double), panel, hidden, nowhere
    }

    /// [moved] nil: refused, the bar has no room there.
    struct Drop: Equatable {
        var place: String
        var moved: BarMoved?
    }

    enum Tone { case hint, said, refused }

    /// 显示展开按钮 and 按钮均匀排开.
    private struct Switches: Equatable {
        var expand: Bool
        var even: Bool
    }

    /// [switches] nil: they were not touched.
    private struct Before {
        let stored: String
        let switches: Switches?
    }

    static let button: Int32 = 44
    static let empty = "拖一个进来"

    /// Whether [words] have room on one line [width] wide on a bar; else they are not drawn at all.
    static func whole(_ words: String, _ width: CGFloat, _ traits: UITraitCollection? = nil) -> Bool {
        let font = UIFont.preferredFont(forTextStyle: .footnote, compatibleWith: traits)
        return (words as NSString).size(withAttributes: [.font: font]).width + 8 <= width
    }

    static let hint = "按住拖到想放的地方，或点一下选位置"
    static let full = "两边满了，先拿一个下来"
    static let twoFree = "展开后放不下，要空出两格"

    @Published private(set) var stored = ""
    @Published private(set) var expand = true
    @Published private(set) var even = false
    @Published private(set) var held: String?
    /// Nil over nothing, or over where it already is.
    @Published private(set) var drop: Drop?
    @Published private(set) var line = ToolbarEdit.hint
    @Published private(set) var tone = Tone.hint
    private var needsTwo = false
    /// Said on the row that has no slot for the held one.
    var noRoom: String? { held != nil && tone == .refused ? ToolbarWorks.noRoom(needsTwo) : nil }
    @Published private(set) var row: Int32 = 0
    @Published var screenReader = false
    @Published private var undos: [Before] = []

    private let settings: UserDefaults?
    private let works: [String]
    private var over: Over?
    /// Read out as it is said.
    var announce: (String) -> Void = { _ in }

    init(_ settings: UserDefaults? = Shared.settings, works: [String] = ToolbarWorks.names.map(\.key)) {
        self.settings = settings
        self.works = works
        read()
    }

    var menuKey: Bool { barMenuShown(setting: expand, screenReader: screenReader) }
    /// The closed row has no slot for the held one.
    var refusedAtRest: Bool { noRoom != nil && drop?.place != "toolbar" }
    /// The closed bar's buttons evenly over it now.
    var evenly: Bool { even && !menuKey }
    private var switches: Switches { Switches(expand: expand, even: even) }
    var canUndo: Bool { !undos.isEmpty && held == nil }

    /// As it is, or with the held button let go where it is.
    var page: BarPage { page(drop?.moved?.stored ?? stored) }
    var before: BarPage { page(stored) }

    private struct Asked: Hashable {
        let stored: String
        let row: Int32
        let menu: Bool
    }

    // each icon and label of a frame asks for the page
    private var pages: [Asked: BarPage] = [:]

    private func page(_ stored: String, row: Int32? = nil) -> BarPage {
        let asked = Asked(stored: stored, row: row ?? self.row, menu: menuKey)
        if let page = pages[asked] { return page }
        let page = barPage(stored: stored, works: works, row: asked.row, preferred: Self.button, menu: asked.menu)
        if pages.count > 8 { pages = [:] }
        pages[asked] = page
        return page
    }

    /// Those on the bar [row] wide.
    func onBar(row: Int32) -> Set<String> { Set(page(stored, row: row).toolbar.map(\.key)) }

    private func read() {
        stored = settings?.string(forKey: ToolbarWorks.key) ?? ""
        expand = settings?.object(forKey: ToolbarWorks.expandKey) as? Bool ?? true
        even = settings?.object(forKey: ToolbarWorks.evenKey) as? Bool ?? false
    }

    /// The keyboard moved a button beside the page: an undo here would put that back too.
    func refresh() {
        let was = stored
        read()
        guard stored != was else { return }
        undos = []
        letGo()
        idle()
    }

    /// Another width, the phone turned with a button held: it stays where it was.
    func laid(_ row: Int32) {
        guard row != self.row else { return }
        letGo()
        self.row = row
    }

    private func idle() {
        line = Self.hint
        tone = .hint
    }

    func say(_ words: String, _ tone: Tone = .said) {
        line = words
        self.tone = tone
        announce(words)
    }

    private func save(_ now: String, _ to: Switches? = nil) {
        guard now != stored || (to != nil && to != switches) else { return }
        undos.append(Before(stored: stored, switches: to == nil ? nil : switches))
        put(now, to)
    }

    private func put(_ now: String, _ to: Switches?) {
        if now.isEmpty { settings?.removeObject(forKey: ToolbarWorks.key) } else { settings?.set(now, forKey: ToolbarWorks.key) }
        if let to {
            settings?.set(to.expand, forKey: ToolbarWorks.expandKey)
            settings?.set(to.even, forKey: ToolbarWorks.evenKey)
        }
        read()
    }

    func undo() {
        refresh()
        guard let last = undos.popLast() else { return }
        put(last.stored, last.switches)
        say("已撤销")
    }

    func reset() {
        refresh()
        save("", Switches(expand: true, even: false))
        say("已恢复默认")
    }

    func showExpand(_ on: Bool) {
        refresh()
        put(stored, Switches(expand: on, even: even))
    }

    func spaceEvenly(_ on: Bool) {
        refresh()
        put(stored, Switches(expand: expand, even: on))
    }

    // MARK: the menu

    func menu(_ key: String) -> BarMenu? {
        barMenu(stored: stored, works: works, key: key, row: row, preferred: Self.button, menu: menuKey, reserved: 0)
    }

    func choose(_ key: String, _ place: String) {
        guard let moved = barMoved(stored: stored, works: works, key: key, place: place, at: nil, row: row, preferred: Self.button,
                                   menu: menuKey, reserved: 0) else { return say(Self.full, .refused) }
        save(moved.stored)
        say(ToolbarWorks.said(key, place, moved.displaced, onPage: true))
    }

    func step(_ key: String, right: Bool) {
        guard let moved = barStepped(stored: stored, works: works, key: key, right: right, row: row, preferred: Self.button, menu: menuKey)
        else { return }
        save(moved.stored)
        say(ToolbarWorks.stepped(key, right: right, moved.displaced))
    }

    // MARK: the drag

    func lift(_ key: String) {
        refresh()
        held = key
        over = nil
    }

    func hold(over now: Over) {
        guard let key = held, now != over else { return }
        over = now
        let page = before
        func all(_ b: [BarButton]) -> Bool { b.contains { $0.key == key } }
        var to: (place: String, at: Int32?)?
        switch now {
        case let .bar(open, x):
            to = barHeld(stored: stored, works: works, key: key, open: open, even: evenly, x: x, row: row, preferred: Self.button, menu: menuKey)
                .map { ($0.place, Int32($0.at)) }
        // let go in the panel it came out of, or ⋯ in its own, it was not moved
        case .panel: to = key == "more" || all(page.panel) ? nil : ("panel", nil)
        case .hidden: to = all(page.hidden) ? nil : ("hidden", nil)
        case .nowhere: to = nil
        }
        guard let to else {
            drop = nil
            line = "松手放回原处"
            tone = .said
            return
        }
        let moved = barMoved(stored: stored, works: works, key: key, place: to.place, at: to.at, row: row, preferred: Self.button,
                             menu: menuKey, reserved: 0)
        drop = Drop(place: to.place, moved: moved)
        tone = moved == nil ? .refused : .said
        if let moved {
            switch to.place {
            case "panel": line = "松手放回面板"
            case "hidden": line = "松手就藏起来，只在这一页看得到"
            default: line = moved.displaced.isEmpty ? "放在这里" : "放在这里，\(ToolbarWorks.joined(moved.displaced))会挪到面板"
            }
        } else {
            needsTwo = menu(key)?.places.contains { $0.place == to.place && $0.twoFree } == true
            line = needsTwo ? Self.twoFree : Self.full
        }
    }

    func dropped() {
        guard let key = held else { return }
        let drop = drop
        letGo()
        guard let drop, let moved = drop.moved, moved.stored != stored else { return }
        save(moved.stored)
        say(ToolbarWorks.said(key, drop.place, moved.displaced, onPage: true))
    }

    /// The button stays where it was.
    func letGo() {
        guard held != nil else { return }
        held = nil
        drop = nil
        over = nil
        idle()
    }

    /// 「剪贴板，展开后显示，第 4 个，共 4 个」
    func said(_ key: String) -> String {
        let p = page
        let places: [(String, [BarButton])] = [
            ("左边", p.left), ("右边", p.pinned), ("展开后显示", p.toolbar),
            ("在面板里", p.panel), ("已隐藏", p.hidden),
        ]
        for (place, all) in places {
            if let at = all.firstIndex(where: { $0.key == key }) {
                return "\(ToolbarWorks.name(key))，\(place)，第 \(at + 1) 个，共 \(all.count) 个"
            }
        }
        return ToolbarWorks.name(key)
    }
}
