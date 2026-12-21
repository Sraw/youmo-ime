import AVFoundation

/// The theme's key sounds (Android's ThemeSounds): loaded at the first press that wants them, anew when the theme
/// changes. Which sound a press plays is the engine's (keySound); one not loaded plays the keyboard's click.
final class ThemeSounds {
    // presses faster than a sound lasts each start one of their own, as Android's pool of 4 streams
    private static let streams = 4
    private var theme: ObjectIdentifier?
    private var read: () -> [ThemeSound] = { [] }
    private var sounds: [ThemeSound]?
    private var players: [String: [AVAudioPlayer]] = [:]
    private var loadedFor: ObjectIdentifier?
    private var sessionSet = false

    /// The theme drawn now: how to read its sounds, once they are wanted.
    func use(_ t: SceneTheme?) {
        let id = t.map(ObjectIdentifier.init)
        guard id != theme else { return }
        theme = id
        read = { t.map { themeSounds(theme: $0) } ?? [] }
        sounds = nil
        players = [:]
        loadedFor = nil
    }

    /// The classes the theme gives a sound, loaded or not; none where not [wanted].
    func given(_ wanted: Bool) -> [String] {
        guard wanted else { return [] }
        if sounds == nil { sounds = read() }
        return sounds?.map(\.key) ?? []
    }

    /// The classes loaded: each its file read once, the first time the theme's sounds are wanted.
    func loaded() -> [String] {
        if loadedFor != theme, let sounds {
            loadedFor = theme
            players = [:]
            if !sessionSet {
                sessionSet = true
                // mixed with what else plays, and quiet with the ring switch: a click, not media
                try? AVAudioSession.sharedInstance().setCategory(.ambient, options: [.mixWithOthers])
            }
            for s in sounds where s.ok {
                guard let p = try? AVAudioPlayer(contentsOf: URL(fileURLWithPath: s.path)) else {
                    NSLog("youmo theme sound %@: unreadable", s.key)
                    continue
                }
                p.prepareToPlay()
                players[s.key] = [p]
            }
            NSLog("youmo theme sounds: %@", players.keys.sorted().joined(separator: ","))
        }
        return Array(players.keys)
    }

    /// False where not loaded (the caller plays the click).
    func play(_ key: String, volume: Double) -> Bool {
        guard var all = players[key], let first = all.first else { return false }
        let p = all.first { !$0.isPlaying } ?? {
            // all busy: the one furthest on starts over
            guard all.count < Self.streams, let url = first.url, let made = try? AVAudioPlayer(contentsOf: url)
            else { return all.max { $0.currentTime < $1.currentTime } ?? first }
            all.append(made)
            players[key] = all
            return made
        }()
        p.volume = Float(min(1, max(0, volume)))
        p.currentTime = 0
        return p.play()
    }

    /// The players and their files let go of under memory pressure: loaded again at the next press.
    func letGo() {
        players = [:]
        loadedFor = nil
    }
}
