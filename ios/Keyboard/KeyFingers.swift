import Foundation

/// The touch rules as [KeyFingers] calls them: the engine's KeyTouches, or a test's. Each call answers the uptime ms to
/// wake them at (-1: none), or [left] where there is something to do, for [take].
protocol TouchRules: AnyObject {
    associatedtype Live: Equatable
    associatedtype Act
    associatedtype Point
    static func point(id: Int32, x: Float, y: Float) -> Point
    func setLive(live: Live)
    func down(id: Int32, x: Float, y: Float, fingers: [Int32], time: Int64, now: Int64) -> Int64
    func moved(id: Int32, x: Float, y: Float, time: Int64, now: Int64) -> Int64
    func movedAll(fingers: [Point], past: [Point], time: Int64, now: Int64) -> Int64
    func up(id: Int32, x: Float, y: Float, time: Int64, now: Int64) -> Int64
    func lost(id: Int32, now: Int64) -> Int64
    func cancel(now: Int64) -> Int64
    func wake(now: Int64) -> Int64
    func take() -> (acts: [Act], wakeAt: Int64)
}

/// The fingers on the keys handed to the rules, what those answer done in order, and their one timer.
final class KeyFingers<Rules: TouchRules> {
    struct Place {
        var touch: ObjectIdentifier
        var x, y: Float
        /// Where it was since the last event, the older first.
        var past: [(x: Float, y: Float)] = []
    }

    let rules: Rules
    private let live: () -> Rules.Live
    private let act: (Rules.Act) -> Void
    private let touching: (Bool) -> Void
    // runs it after so many ms; what it gives stops it
    private let later: (Int64, @escaping () -> Void) -> () -> Void
    private let now: () -> Int64
    // in the order they came down
    private var held: [(touch: ObjectIdentifier, id: Int32)] = []
    private var told: Rules.Live?
    private var wakes: Int64 = -1
    private var stop: (() -> Void)?

    init(_ rules: Rules, live: @escaping () -> Rules.Live, act: @escaping (Rules.Act) -> Void,
         touching: @escaping (Bool) -> Void, later: @escaping (Int64, @escaping () -> Void) -> () -> Void = KeyFingers.timer,
         now: @escaping () -> Int64 = KeyClock.now) {
        self.rules = rules
        self.live = live
        self.act = act
        self.touching = touching
        self.later = later
        self.now = now
    }

    static func timer(_ ms: Int64, _ f: @escaping () -> Void) -> () -> Void {
        let t = KeyClock.after(Double(ms) / 1000, common: true, f)
        return { t.invalidate() }
    }

    /// Of a lift of several at once: the one that came down first is first.
    func order(_ touch: ObjectIdentifier) -> Int {
        held.firstIndex { $0.touch == touch } ?? held.count
    }

    /// [down]: every touch UIKit has down; one not among them lifted unseen.
    func down(_ touch: ObjectIdentifier, x: Float, y: Float, time: Int64, down: Set<ObjectIdentifier>) {
        let first = held.isEmpty
        held.removeAll { $0.touch == touch || !down.contains($0.touch) }
        let id = (0...Int32(held.count)).first { id in !held.contains { $0.id == id } } ?? 0
        held.append((touch, id))
        if first { touching(true) }
        call { $0.down(id: id, x: x, y: y, fingers: held.map(\.id), time: time, now: $1) }
    }

    func moved(_ touch: ObjectIdentifier, x: Float, y: Float, time: Int64) {
        guard let id = id(touch) else { return }
        call { $0.moved(id: id, x: x, y: y, time: time, now: $1) }
    }

    /// One event of several fingers, or with the places between.
    func moved(_ places: [Place], time: Int64) {
        var at: [Rules.Point] = [], past: [Rules.Point] = []
        for p in places {
            guard let id = id(p.touch) else { continue }
            at.append(Rules.point(id: id, x: p.x, y: p.y))
            past += p.past.map { Rules.point(id: id, x: $0.x, y: $0.y) }
        }
        if !at.isEmpty { call { $0.movedAll(fingers: at, past: past, time: time, now: $1) } }
    }

    func up(_ touch: ObjectIdentifier, x: Float, y: Float, time: Int64) {
        guard let id = id(touch) else { return }
        held.removeAll { $0.touch == touch }
        call { $0.up(id: id, x: x, y: y, time: time, now: $1) }
        if held.isEmpty { touching(false) }
    }

    /// The system took it: nothing typed by it.
    func lost(_ touch: ObjectIdentifier) {
        guard let id = id(touch) else { return }
        held.removeAll { $0.touch == touch }
        call { $0.lost(id: id, now: $1) }
        if held.isEmpty { touching(false) }
    }

    /// Every finger let go, nothing typed.
    func cancel() {
        guard !held.isEmpty || wakes >= 0 else { return }
        let touched = !held.isEmpty
        held = []
        call { $0.cancel(now: $1) }
        if touched { touching(false) }
    }

    private func id(_ touch: ObjectIdentifier) -> Int32? {
        held.first { $0.touch == touch }?.id
    }

    /// [f] asked of the rules with the settings told, no finger in it: a screen reader's actions.
    func asked<T>(_ f: (Rules) -> T) -> T {
        tell()
        return f(rules)
    }

    /// [f] done as a finger's call is, what it answers acted on: a screen reader's action picked.
    func run(_ f: (Rules, Int64) -> Int64) {
        call(f)
    }

    private func tell() {
        let live = live()
        if live != told {
            rules.setLive(live: live)
            told = live
        }
    }

    private func call(_ f: (Rules, Int64) -> Int64) {
        tell()
        let now = now()
        let answer = f(rules, now)
        if answer >= -1 {
            wake(at: answer, now)
            return
        }
        let left = rules.take()
        // first: an act may let every finger go, whose timer is then the last told
        wake(at: left.wakeAt, now)
        left.acts.forEach(act)
    }

    private func wake(at: Int64, _ now: Int64) {
        if at == wakes { return }
        wakes = at
        stop?()
        stop = nil
        guard at >= 0 else { return }
        stop = later(max(0, at - now)) { [weak self] in
            guard let self else { return }
            stop = nil
            wakes = -1
            call { $0.wake(now: $1) }
        }
    }
}
