import Foundation

/// The bundle's layouts and icons and the theme's readings, one of each for the process: every showing makes a view
/// anew, and the engine keeps the last readings of each layout and theme object it is given (16 and 4), so objects
/// made per showing came to 3 MB of the same readings after sixteen.
final class SceneSources {
    private(set) static var shared = SceneSources()

    #if DEBUG
    /// A new process's, for the harness: the guard on this test's container, no theme read before.
    static func resetForTests() { shared = SceneSources() }
    #endif

    let layouts: [String: SceneLayout]
    let icons: [String: SceneIcon]
    /// Made before a theme is chosen: one that ended the last processes is not drawn again.
    let drawGuard = Shared.container.map { ThemeGuard.keyboard(home: $0.path, own: Shared.guardDir) }
    private var kept = KeptFiles<ThemeFiles>()
    private var boards: (theme: String, layouts: [String: SceneLayout?])?
    private var themes: (text: String, filesIn: String?, read: [Bool: SceneTheme])?

    private init() {
        let bundle = Bundle(for: SceneSources.self)
        func text(_ name: String) -> String? {
            bundle.url(forResource: name, withExtension: "xml").flatMap { try? String(contentsOf: $0, encoding: .utf8) }
        }
        var layouts: [String: SceneLayout] = [:]
        // the letter keyboards past the full one by `Layout`'s names, pinyin's nine keys as `Nine`
        let files = [("Text", "qwerty"), ("Symbol", "symbols"), ("Number", "number"), ("Nine", "nine"), ("Stroke", "stroke"),
                     ("Luan17", "luan17"), ("Pinyin14", "k14"), ("Shuangpin14", "k14"), ("Pinyin18", "k18"),
                     ("Shuangpin18", "k18"), ("ShuangpinNine", "nine"), ("EnglishNine", "nine"), ("ZhuyinNine", "zhuyin-nine"),
                     ("Table14", "k14"), ("Table18", "k18"), ("TableNine", "nine"),
                     ("ZhuyinFull", "zhuyin"), (SceneView.numberRow, "number-row"),
                     (SceneView.widePad, "wide-pad"), (SceneView.wideColumns, "wide-columns")]
        let fragments = text("grouped-bottom").map { ["grouped-bottom": $0] } ?? [:]
        var read: [String: String] = [:]
        for (board, file) in files {
            if read[file] == nil { read[file] = text(file) }
            layouts[board] = read[file].map { SceneLayout(layout: $0, fragments: fragments) }
        }
        // the expanded page with its bar of filters under it, and `Plain` where the input method has none (English)
        for name in ["Emoji", "Emoticon", "EmojiSearch", "Expanded", "ExpandedTop", "ExpandedPlain", "ExpandedTopPlain"] { layouts[name] = panelLayout(name: name) }
        self.layouts = layouts
        icons = bundle.url(forResource: "youmo-engine-icons", withExtension: "json")
            .flatMap { try? Data(contentsOf: $0) }
            .flatMap { try? JSONDecoder().decode([String: SceneIcon].self, from: $0) } ?? [:]
    }

    /// The app changed the theme: its files may be new under the same names.
    func dropThemes() {
        themes = nil
        boards = nil
        kept.drop()
    }

    #if DEBUG
    /// Told each board as its theme's file is about to be read, for the harness.
    static var reading: ((_ board: String) -> Void)?
    #endif

    /// The layout [source]'s theme brings of [board], its file read once, after [drawGuard]'s `begin`; nil where the
    /// app's is drawn.
    func layout(_ board: String, of source: ThemeSource) -> SceneLayout? {
        guard let dir = source.filesIn else { return nil }
        let theme = Self.theme(source, dir)
        if boards?.theme != theme { boards = (theme, [:]) }
        if let read = boards?.layouts[board] { return read }
        #if DEBUG
        Self.reading?(board)
        #endif
        let read = themeBoardLayout(dir: dir, name: board)
        boards?.layouts[board] = .some(read)
        return read
    }

    // one imported again under its name is another by its key, though this process was not told
    private static func theme(_ source: ThemeSource, _ dir: String) -> String { "\(source.key ?? "") \(dir)" }

    /// The files of [source], read as [theme]; nil for a built-in theme without any.
    func files(_ source: ThemeSource, _ theme: SceneTheme) -> ThemeFiles? {
        guard let dir = source.filesIn else {
            kept.drop()
            return nil
        }
        return kept.files(Self.theme(source, dir), dark: source.dark) { ThemeFiles(theme, copies: source.copies) }
    }

    /// [text] read for [dark]; another theme's readings are let go.
    func theme(_ text: String, dark: Bool, filesIn: String?) -> SceneTheme {
        if themes?.text != text || themes?.filesIn != filesIn { themes = (text, filesIn, [:]) }
        if let t = themes?.read[dark] { return t }
        // no system colours: only Android's Material You theme names any
        let t = SceneTheme(text: text, dark: dark, systemLight: [:], systemDark: [:], filesIn: filesIn)
        themes?.read[dark] = t
        return t
    }
}
