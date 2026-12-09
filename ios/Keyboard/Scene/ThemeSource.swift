import Foundation

/// A theme to draw: its file's text, the directory its files are in, the version drawn, and, of a user's theme, the
/// copies of its images the app made ([copies] by name: nothing else of them is drawn).
struct ThemeSource: Equatable {
    var text: String
    var filesIn: String?
    var dark: Bool
    var user: String?
    /// The user's theme as it is now (ThemeGuard's).
    var key: String?
    var copies: [String: ThemeDrawn]?

    /// The theme the settings show in the system's light or dark; [packs]: the built-in packs' directory.
    static func shown(systemDark: Bool, packs: URL?) -> ThemeSource? {
        guard let themes = ThemeStore.themes else { return builtIn("pixel", dark: systemDark, packs: packs) }
        let s = themes.shown(slots: ThemeStore.slots(Shared.settings), systemDark: systemDark)
        return (s.user ? user(s) : builtIn(s.id, dark: s.dark, packs: packs))
            ?? builtIn("pixel", dark: systemDark, packs: packs)
    }

    static func builtIn(_ id: String, dark: Bool, packs: URL?) -> ThemeSource? {
        if let text = builtInThemeText(id: id) { return ThemeSource(text: text, dark: dark) }
        return packs.flatMap { read($0.appendingPathComponent(id, isDirectory: true), dark: dark) }
    }

    static func user(_ t: ThemeShown) -> ThemeSource? {
        guard var s = ThemeStore.dir.flatMap({ read($0.appendingPathComponent(t.id, isDirectory: true), dark: t.dark) })
        else { return nil }
        s.user = t.id
        s.key = t.key
        s.copies = t.copies
        return s
    }

    static func read(_ dir: URL, dark: Bool) -> ThemeSource? {
        (try? String(contentsOf: dir.appendingPathComponent("theme.xml"), encoding: .utf8)).map {
            // Windows Notepad's mark: the engine's reader wants `<` first
            ThemeSource(text: $0.hasPrefix("\u{FEFF}") ? String($0.dropFirst()) : $0, filesIn: dir.path + "/", dark: dark)
        }
    }
}
