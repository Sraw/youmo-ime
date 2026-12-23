import Foundation

/// The user's layouts as the settings choose them, one reading for the process: the engine keeps the last readings of
/// each layout object it is given. No file is read while none is chosen.
final class UserLayouts {
    private(set) static var shared = UserLayouts()

    #if DEBUG
    static func resetForTests() { shared = UserLayouts() }
    #endif

    // made as the process starts: a layout that ended the last ones is not drawn again
    private let chosen = Shared.container.map { ChosenLayouts(home: $0.path, own: Shared.guardDir) }
    // the scene refused these as their files are now: the app's board in their place
    private var refused: Set<String> = []
    // the input methods, 双拼 with its scheme, that have layouts to choose from, as last asked
    private var offers: [String: Bool] = [:]

    /// A field starts: the settings and the files as they are now.
    func choose() {
        offers = [:]
        chosen?.choose(stored: SettingValues.stored())
    }

    /// [ask]'s answer for [im], kept until the layouts are chosen again.
    func offered(_ im: String, _ scheme: String, _ ask: () -> Bool) -> Bool {
        let key = "\(im) \(scheme)"
        if let kept = offers[key] { return kept }
        let now = ask()
        offers[key] = now
        return now
    }

    /// Whether pinyin is typed by the nine keys, the app's or the user's.
    var nine: Bool { chosen?.nine() ?? Shared.nineKeys }

    /// The letters' keyboard [im] is typed on, by `Layout`'s name; [password]: a password's field.
    func letters(im: String, password: Bool) -> String {
        chosen?.letters(im: im, password: password) ?? (im == InputMethod.pinyin && Shared.nineKeys ? "PinyinNine" : "Text")
    }

    /// The keys of [letters]' keyboard, the user's layout's groups where it is drawn; nil for one whose keys type
    /// themselves.
    func letterBoard(im: String, password: Bool) -> LetterKeys? {
        let multiTap = Shared.settings?.string(forKey: "t9_multi_tap") ?? ""
        let kind = letters(im: im, password: password)
        let board = kind == "PinyinNine" ? "Nine" : kind
        // one refused is drawn as the app's: typed so too
        if let chosen, chosen.drawn(board: board, im: im).map({ !refused.contains($0.key) }) ?? true {
            return chosen.letterKeys(im: im, password: password, multiTap: multiTap)
        }
        let scheme = EngineOptions.set([EngineOptions.scheme], in: Shared.settings)[EngineOptions.scheme] ?? ""
        return letterKeys(kind: kind, scheme: scheme, multiTap: multiTap, nineLetters: Shared.nineLetters)
    }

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
