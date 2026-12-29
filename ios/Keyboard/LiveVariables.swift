import Foundation

/// What is on screen filled in from variables, kept current (Android's LiveVariables): one timer, set only while some are
/// in sight and for when they may next change, and then only those that did are drawn again.
final class LiveVariables {
    // the timer runs by another clock than the wall's: a hair early, it would find nothing changed and be set again
    private static let late: Int64 = 4

    private let texts = LiveTexts()
    private var redraws: [String: () -> Void] = [:]
    private var timer: KeyTimer?
    // when it goes off, by the wall clock (ms)
    private var at: Int64?
    /// How often the timer went off, for the tests.
    private(set) var wakeups = 0
    var waits: Bool { at != nil }

    static func clock() -> Int64 { clockNow(KeyClock.date()) }

    static func filled(_ template: String) -> String { fillIn(template: template, clock: clock()) }

    /// [by] shows [templates] from now on; [redraw] as one of them says another. [clock] as read before they were filled in.
    func show(_ by: String, _ templates: [String], clock: Int64, redraw: @escaping () -> Void) {
        guard !templates.isEmpty || redraws[by] != nil else { return }
        redraws[by] = templates.isEmpty ? nil : redraw
        texts.show(by: by, templates: templates, clock: clock)
        startTimer()
    }

    func none(_ by: String) { show(by, [], clock: 0) {} }

    /// Whether the keyboard is on screen.
    func seen(_ on: Bool) {
        texts.seen(seen: on)
        if on { redrawn() }
        startTimer()
    }

    private func redrawn() {
        for by in texts.turn(clock: Self.clock()) { redraws[by]?() }
    }

    private func startTimer() {
        let now = Int64(KeyClock.date().timeIntervalSince1970 * 1000)
        let wait = texts.wait(ms: now)
        let then = wait.map { now + $0 }
        guard then != at else { return }
        timer?.invalidate()
        at = then
        // also while a list scrolls
        timer = wait.map { ms in
            KeyClock.after(Double(ms + Self.late) / 1000, common: true) { [weak self] in
                guard let self else { return }
                wakeups += 1
                (at, timer) = (nil, nil)
                redrawn()
                startTimer()
            }
        }
    }

    deinit { timer?.invalidate() }
}
