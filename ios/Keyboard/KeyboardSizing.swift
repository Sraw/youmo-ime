import UIKit

/// The keyboard's height, its side and bottom paddings and the bar's height by 大小与样式 over the theme's, laid on the
/// controller's views; placed again as the screen turns or the theme is another.
final class KeyboardSizing {
    /// The margin over the bar, which a long press's keys reach over too.
    static let barTop: CGFloat = 4
    private let height, barHeight, leading, trailing, bottom: NSLayoutConstraint
    private weak var view: UIView?
    private weak var bar: CandidateBar?
    private weak var keys: SceneView?
    private(set) var style = SizeStyle()
    private var placed: (screen: CGSize, room: KeyboardRoom)?
    // the code row grown for editing: the keyboard as much taller
    private var codeGrown = false
    // the first candidate's block as last read: of this theme, turned or not, 首选词加底色 or not
    private var blocked: (theme: SceneTheme, scenes: [String], block: Bool)?

    /// [rows]: the bar over the keys, held to [view]'s edges here.
    init(view: UIView, rows: UIView, bar: CandidateBar, keys: SceneView) {
        self.view = view
        self.bar = bar
        self.keys = keys
        leading = rows.leadingAnchor.constraint(equalTo: view.leadingAnchor)
        trailing = rows.trailingAnchor.constraint(equalTo: view.trailingAnchor)
        bottom = rows.bottomAnchor.constraint(equalTo: view.bottomAnchor)
        barHeight = bar.heightAnchor.constraint(equalToConstant: 44)
        height = view.heightAnchor.constraint(equalToConstant: 280)
        // the system's own height where it will not take this one
        height.priority = .defaultHigh
        NSLayoutConstraint.activate([leading, trailing, bottom, barHeight, height,
                                     rows.topAnchor.constraint(equalTo: view.topAnchor, constant: Self.barTop)])
        bar.magnifierHost = view
        // over the keys, wherever 单手 or 分体 puts them
        let moved = { [weak bar, weak keys] in
            guard let hands = keys?.hands.beside, let split = keys?.split?.beside else { return }
            bar?.beside = (hands.left + split.left, hands.right + split.right)
        }
        keys.hands.moved = moved
        keys.split?.moved = moved
        keys.hands.slid = { [weak bar] m, was, now in bar?.slide(m, was: was, now: now) }
        bar.codeGrown = { [weak self] on in
            self?.codeGrown = on
            self?.heights()
        }
    }

    /// The settings anew, as a field starts.
    func read() {
        let read = SizeStyle(Shared.settings)
        guard read != style || placed == nil else { return }
        style = read
        placed = nil
        bar?.style = read
        showBlock()
        keys?.keyStyleJson = read.keyStyleJson
        place()
    }

    /// The room on the screen as it is now; nothing where it is as placed.
    func place() {
        guard let view, let keys else { return }
        // out of a window the screen is not known: placed once in one
        guard let screen = view.window?.screen.bounds.size, screen.width > 0, screen.height > 0 else { return }
        let r = style.room(screen: screen, below: view.window?.safeAreaInsets.bottom ?? 0, theme: keys.sceneTheme?.theme,
                           syllables: keys.rowSyllables)
        if let placed, placed.screen == screen, placed.room == r { return }
        placed = (screen, r)
        let side = CGFloat(r.side)
        leading.constant = side
        trailing.constant = -side
        bottom.constant = -CGFloat(r.bottom)
        if keys.compact != r.compact {
            keys.compact = r.compact
            // a table's keys may show something else at another height
            if keys.method.table != nil { keys.method.table = keys.tableShown(letters: keys.method.letters) }
        }
        showBlock()
        bar?.syllablesInWords = r.syllablesInWords
        heights()
    }

    private func heights() {
        guard let r = placed?.room else { return }
        let code = codeGrown ? max(CGFloat(r.code), CGFloat(codeRowEnlargedSize()[0])) : CGFloat(r.code)
        let bar = CGFloat(r.bar) + code - CGFloat(r.code)
        barHeight.constant = bar
        height.constant = Self.barTop + bar + CGFloat(r.keys + r.bottom)
        self.bar?.codeHeight = code
        self.bar?.lineHeight = CGFloat(r.line)
        self.bar?.rowHeight = CGFloat(r.bar - r.code)
        keys?.roomAbove = bar + Self.barTop
    }

    /// A scene was shown in the theme's [colors]: its sizes may be others.
    func shown(colors: [String: UInt32]) {
        // the paddings in the keyboard's ground, as Android's are
        view?.backgroundColor = colors["background"].map { UIColor(argb: $0) }
        showBlock()
        // not in the build that told it: placing may build again
        DispatchQueue.main.async { [weak self] in self?.place() }
    }

    private func showBlock() {
        guard let keys, let theme = keys.sceneTheme?.theme, let screen = view?.window?.screen.bounds.size else { return }
        let turned = screen.width > screen.height
        let scenes = windowScenes(landscape: turned, compact: keys.compact, keyStyle: keys.keyStyleJson)
        let block = style.firstBlock
        if let blocked, blocked.theme === theme, (blocked.scenes, blocked.block) == (scenes, block) { return }
        blocked = (theme, scenes, block)
        let looks = ThemeLooks(bar: sceneBarLook(theme: theme, scenes: scenes, block: block),
                               shell: sceneShellLook(theme: theme, scenes: scenes),
                               tabs: scenePickerLook(theme: theme, scenes: scenes, side: false), files: keys.painter.files)
        bar?.theme = looks
        keys.hands.theme = looks
        keys.split?.theme = looks
        bar?.iconSizes = barIconSizes(theme: theme, scenes: scenes)
    }
}
