/// The theme as read for light and for dark, both kept: the engine keeps each theme object's reading (half a
/// megabyte), so a new one per switch of the system's dark piled up readings of the same theme. Its files (the
/// decoded pictures, megabytes each) are the shown one's alone, made anew on a switch: the keyboard's memory is
/// tight enough that two sets of them would get it killed.
struct ThemeCache<Theme, Files: AnyObject> {
    private var read: [Bool: Theme] = [:]
    private(set) var shown: (dark: Bool, theme: Theme, files: Files?)?

    /// The theme for [dark] shown: read once by [reading], its files made by [files] after the last shown's are let go.
    mutating func show(dark: Bool, reading: (Bool) -> Theme, files: (Theme) -> Files?) {
        guard shown?.dark != dark else { return }
        shown = nil
        let theme = read[dark] ?? reading(dark)
        read[dark] = theme
        shown = (dark, theme, files(theme))
    }
}
