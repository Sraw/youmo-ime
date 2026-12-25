import Foundation

/// The emoji and characters the system's fonts lack, which are then no candidates. All are tested once for a system and
/// an app's version, away from the keys, and kept for the engines opened after.
enum FontGaps {
    private static let key = "fonts_lack"
    private(set) static var asking = false
    #if DEBUG
    /// The tests' fonts.
    static var drawn: ((String) -> Bool)?
    #endif

    // the fonts come with the system, the data with the app
    private static var version: String {
        "\(ProcessInfo.processInfo.operatingSystemVersionString) \(Bundle.main.infoDictionary?["CFBundleVersion"] ?? "")"
    }

    /// Tells [engine], just opened, or once they are tested the [current] one.
    static func tell(_ engine: Keyboard, current: @escaping () -> Keyboard?) {
        if let kept = UserDefaults.standard.dictionary(forKey: key) as? [String: [String]], kept["of"] == [version] {
            return tell(engine, FontTexts(emoji: kept["emoji"] ?? [], text: kept["text"] ?? []))
        }
        guard !asking else { return }
        asking = true
        DispatchQueue.global(qos: .utility).async {
            let asks = engine.fontAsks()
            let lacking = FontTexts(emoji: pieces(asks.emoji) { $0.filter { !drawsEmoji($0) } },
                                    text: pieces(asks.text) { p in lackingText(p).map { p[$0] } })
            DispatchQueue.main.async {
                asking = false
                // none read: nothing is known of the fonts
                guard !asks.emoji.isEmpty else { return }
                UserDefaults.standard.set(["of": [version], "emoji": lacking.emoji, "text": lacking.text], forKey: key)
                Shared.log.notice("fonts lack \(lacking.emoji.count) of \(asks.emoji.count) emoji, \(lacking.text.count) of \(asks.text.count) characters")
                current().map { tell($0, lacking) }
            }
        }
    }

    private static func tell(_ engine: Keyboard, _ lacking: FontTexts) {
        do { try engine.fontsLack(lacking: lacking) } catch {
            Shared.log.error("fonts: \(String(describing: error), privacy: .private)")
        }
    }

    // a few hundred at a time: what the fonts hand out is let go of between
    private static func pieces(_ all: [String], _ lacking: ([String]) -> [String]) -> [String] {
        stride(from: 0, to: all.count, by: 250).flatMap { i in
            autoreleasepool { lacking(Array(all[i..<min(i + 250, all.count)])) }
        }
    }

    private static func drawsEmoji(_ e: String) -> Bool {
        #if DEBUG
        if let drawn { return drawn(e) }
        #endif
        return EmojiShows.draws(e)
    }

    private static func lackingText(_ chars: [String]) -> [Int] {
        #if DEBUG
        if let drawn { return chars.indices.filter { !drawn(chars[$0]) } }
        #endif
        return SystemFonts.lacking(chars)
    }

    #if DEBUG
    static func forget() { UserDefaults.standard.removeObject(forKey: key) }
    #endif
}
