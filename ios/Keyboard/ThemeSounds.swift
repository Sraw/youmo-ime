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
    // the loader's own
    private static var sessionSet = false
    private var theme: AnyObject?
    private var list: () -> () -> [File] = { { [] } }
    // the theme's files are loaded, or loading
    private var asked = false
    // counted per ask and letting go: a load begun before the last of them is dropped
    private var turn = 0
    // the memory ran short in this field: the kinds alone, a few files, until the next one
    private var short = false
    private var classes: [String: String] = [:]
    private var own: Set<String> = []
    private var players: [String: [AVAudioPlayer]] = [:]
    private var recent: [String] = []

    /// A file of the theme: [key] its class, `keys` for single keys' (ThemeSound).
    struct File {
        let key: String
        let path: String
        let ok: Bool
    }

    /// The theme drawn now, its sounds loaded by [load], which calls [list] where it is called itself, and what it
    /// answers, the reading of the files, on another thread.
    func use(_ t: AnyObject?, list: @escaping () -> () -> [File]) {
        guard t !== theme else { return }
        theme = t
        self.list = list
        letGo()
    }

    func load() {
        guard theme != nil, !asked else { return }
        asked = true
        turn += 1
        let (now, short, read) = (turn, short, list())
        Self.loader.async { [weak self] in
            let sounds = read().filter { !short || $0.key != "keys" }
            let made = Self.players(sounds)
            DispatchQueue.main.async {
                guard let self, self.turn == now else { return }
                self.classes = Dictionary(sounds.filter { $0.key != "keys" }.map { ($0.key, $0.path) }) { $1 }
                self.own = Set(sounds.filter { $0.key == "keys" }.map(\.path))
                self.players = made
                self.recent = []
                guard !sounds.isEmpty else { return }
                let single = self.own.filter { made[$0] != nil }.count
                NSLog("youmo theme sounds: %@%@", self.loaded.sorted().joined(separator: ","), single > 0 ? " keys=\(single)" : "")
            }
        }
    }

    private static func players(_ sounds: [File]) -> [String: [AVAudioPlayer]] {
        if !sounds.isEmpty, !sessionSet {
            sessionSet = true
            // mixed with what else plays, and quiet with the ring switch: a click, not media
            try? AVAudioSession.sharedInstance().setCategory(.ambient, options: [.mixWithOthers])
        }
        let first = Set(sounds.filter { $0.key != "keys" }.map(\.path))
        var made: [String: [AVAudioPlayer]] = [:]
        for f in Set(sounds.filter(\.ok).map(\.path)) {
            guard let p = try? AVAudioPlayer(contentsOf: URL(fileURLWithPath: f)) else {
                NSLog("youmo theme sound %@: unreadable", (f as NSString).lastPathComponent)
                continue
            }
            if first.contains(f) { p.prepareToPlay() }
            made[f] = [p]
        }
        return made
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
        let played = p.play()
        keepWarm(file)
        return played
    }

    private func keepWarm(_ file: String) {
        recent.removeAll { $0 == file }
        recent.append(file)
        while recent.count > Self.warm, let old = players[recent[0]], !old.contains(where: \.isPlaying) {
            unprepare(recent.removeFirst(), old[0])
        }
    }

    // [old], which stays where the file is gone, made anew off the main thread
    private func unprepare(_ file: String, _ old: AVAudioPlayer) {
        players[file] = [old]
        let now = turn
        Self.loader.async { [weak self] in
            guard let made = old.url.flatMap({ try? AVAudioPlayer(contentsOf: $0) }) else { return }
            DispatchQueue.main.async {
                // played again meanwhile, it is warm
                guard let self, self.turn == now, !self.recent.contains(file) else { return }
                self.players[file] = [made]
            }
        }
    }

    /// The players and their files let go of: loaded again at the next press.
    private func letGo() {
        asked = false
        turn += 1
        classes = [:]
        own = []
        players = [:]
        recent = []
    }

    func memoryShort() {
        letGo()
        short = true
    }

    /// Those of single keys again after [memoryShort], what is loaded playing until they are.
    func fieldStarted() {
        guard short else { return }
        short = false
        asked = false
    }
}
