import AVFoundation

/// The theme's key sounds (Android's ThemeSounds): loaded as the keyboard draws a theme whose sounds are wanted, off the
/// main thread, each file once. Which sound a press plays is the engine's (keySound); one not loaded plays the
/// keyboard's click.
final class ThemeSounds {
    // presses faster than a sound lasts each start one of their own, as Android's pool of 4 streams
    private static let streams = 4
    // a player that has played keeps about 0.25 MB, one never prepared next to none: past these the least recent is made anew
    private static let warm = 16
    private static let loader = DispatchQueue(label: "youmo.theme-sounds", qos: .userInitiated)
    private var theme: SceneTheme?
    // the theme whose files are loaded, or loading
    private var asked: SceneTheme?
    private var classes: [String: String] = [:]
    private var own: Set<String> = []
    private var players: [String: [AVAudioPlayer]] = [:]
    private var recent: [String] = []
    private var sessionSet = false

    /// The theme drawn now, its sounds loaded by [load].
    func use(_ t: SceneTheme?) {
        guard t !== theme else { return }
        theme = t
        letGo()
    }

    func load() {
        guard let t = theme, asked !== t else { return }
        asked = t
        let sounds = themeSounds(theme: t)
        for s in sounds { if s.key == "keys" { own.insert(s.path) } else { classes[s.key] = s.path } }
        guard !sounds.isEmpty else { return }
        if !sessionSet {
            sessionSet = true
            // mixed with what else plays, and quiet with the ring switch: a click, not media
            try? AVAudioSession.sharedInstance().setCategory(.ambient, options: [.mixWithOthers])
        }
        let files = Set(sounds.filter(\.ok).map(\.path))
        let first = Set(classes.values)
        Self.loader.async { [weak self] in
            var made: [String: [AVAudioPlayer]] = [:]
            for f in files {
                guard let p = try? AVAudioPlayer(contentsOf: URL(fileURLWithPath: f)) else {
                    NSLog("youmo theme sound %@: unreadable", (f as NSString).lastPathComponent)
                    continue
                }
                if first.contains(f) { p.prepareToPlay() }
                made[f] = [p]
            }
            DispatchQueue.main.async {
                // another theme's, or let go of meanwhile
                guard let self, self.asked === t else { return }
                self.players = made
                let single = self.own.filter { made[$0] != nil }.count
                NSLog("youmo theme sounds: %@%@", self.loaded.sorted().joined(separator: ","), single > 0 ? " keys=\(single)" : "")
            }
        }
    }

    /// The classes the theme gives a sound, loaded or not.
    var given: [String] { Array(classes.keys) }

    var loaded: [String] { classes.filter { players[$0.value] != nil }.map(\.key) }

    /// Whether [file], a key's own, is loaded; nil where the theme gives none such.
    func has(_ file: String) -> Bool? { own.contains(file) ? players[file] != nil : nil }

    func file(_ key: String) -> String? { classes[key] }

    /// False where not loaded (the caller plays the click).
    func play(_ file: String?, volume: Double) -> Bool {
        guard let file, var all = players[file], let first = all.first else { return false }
        let p = all.first { !$0.isPlaying } ?? {
            // all busy: the one furthest on starts over
            guard all.count < Self.streams, let url = first.url, let made = try? AVAudioPlayer(contentsOf: url)
            else { return all.max { $0.currentTime < $1.currentTime } ?? first }
            all.append(made)
            players[file] = all
            return made
        }()
        p.volume = Float(min(1, max(0, volume)))
        p.currentTime = 0
        keepWarm(file)
        return p.play()
    }

    private func keepWarm(_ file: String) {
        recent.removeAll { $0 == file }
        recent.append(file)
        guard recent.count > Self.warm, let old = players[recent[0]], !old.contains(where: \.isPlaying) else { return }
        let gone = recent.removeFirst()
        players[gone] = old.first?.url.flatMap { try? AVAudioPlayer(contentsOf: $0) }.map { [$0] }
    }

    /// The players and their files let go of, as under memory pressure: loaded again at the next press.
    func letGo() {
        asked = nil
        classes = [:]
        own = []
        players = [:]
        recent = []
    }
}
