import Foundation

/// The user's layouts as the settings choose them, one reading for the process: the engine keeps the last readings of
/// each layout object it is given. No file is read while none is chosen.
final class UserLayouts {
    static let shared = UserLayouts()

    // made as the process starts: a layout that ended the last ones is not drawn again
    private let chosen = Shared.container.map { ChosenLayouts(home: $0.path) }
    // the scene refused these as their files are now: the app's board in their place
    private var refused: Set<String> = []

    /// A field starts: the settings and the files as they are now.
    func choose() { chosen?.choose(stored: SettingValues.stored()) }

    /// Whether pinyin is typed by the nine keys, the app's or the user's.
    var nine: Bool { chosen?.nine() ?? Shared.nineKeys }

    /// What is drawn in place of the app's [board]; nil: the app's.
    func drawn(_ board: String, im: String) -> DrawnLayout? {
        chosen?.drawn(board: board, im: im).flatMap { refused.contains($0.key) ? nil : $0 }
    }

    /// Whether [layout]'s first frame is to be waited for ([drew]).
    func begin(_ layout: DrawnLayout?) -> Bool {
        guard let layout else {
            _ = chosen?.hidden()
            return false
        }
        #if DEBUG
        defer { if Shared.settings?.bool(forKey: Shared.testLayoutEndsKey) == true { _exit(1) } }
        #endif
        return chosen?.begin(key: layout.key) ?? false
    }

    func drew() { chosen?.drew() }

    func hidden() -> Bool { chosen?.hidden() ?? false }

    func refuse(_ layout: DrawnLayout) { refused.insert(layout.key) }

    /// What was refused may have been the theme's doing.
    func tryAgain() { refused = [] }
}
