import UIKit

/// What the keyboard says on the bar a while, some with 撤销 beside it.
final class Notices {
    private let bar: CandidateBar
    private let turn: ProxyTurn
    private var leave: KeyTimer?
    // what is shown was said: gone at the next reply, as Android's as keys are typed
    private var said = false
    // a notice said to stay until another is said
    private var holding = false
    // a failure the engine reports: a reply with nothing typed does not put it away
    private var steady = false
    // a change that is not kept, to be told with what is said of it; once a showing
    private var unkept: Unkept?
    private enum Unkept { case toSay, told }
    // Android's times; VoiceOver's user has it read out and then its button to reach
    private static func time(undo: Bool, steady: Bool) -> TimeInterval {
        if UIAccessibility.isVoiceOverRunning { return 30 }
        #if DEBUG
        if let s = Shared.settings?.double(forKey: Shared.testUndoSecondsKey), s > 0 { return s }
        #endif
        return TimeInterval(noticeMs(undo: undo, steady: steady)) / 1000
    }

    /// For a long sentence said once.
    static let once: TimeInterval = 8

    init(_ bar: CandidateBar, turn: ProxyTurn) {
        self.bar = bar
        self.turn = turn
        bar.noticeTapped = { [weak self] in self?.clear() }
    }

    /// Another field, engine or input method: what is shown goes.
    func forget() { clear() }

    /// The engine replied: a notice said goes, one that holds stays.
    func told() {
        // Android's stands above the code; here it covers it
        if said, !holding, !steady || !bar.shown.preedit.isEmpty { clear() }
    }

    /// Gone where it offers [id], which has nothing to do any more.
    func drop(offering id: String) {
        if bar.notice?.taps.contains(where: { $0.id == id }) == true { clear() }
    }

    /// What is shown goes, a panel's tabs coming over it.
    func hush() { clear() }

    /// [text] said a while, or till another is said where it [holds], [undo] beside it; nil: gone. [lasts]: seconds, for
    /// what takes longer to read. [steady]: a failure the engine reports, read till a code needs its place.
    func say(_ text: String?, undo: (title: String, id: String, act: () -> Void)? = nil, holds: Bool = false,
             lasts: TimeInterval? = nil, steady: Bool = false) {
        clear()
        var text = text, lasts = lasts
        if unkept == .toSay {
            unkept = .told
            // two sentences to read, said once
            lasts = max(lasts ?? 0, Self.time(undo: true, steady: false))
            text = text.map { "\($0)（\(FullAccess.unkept)）" } ?? FullAccess.unkept
        }
        guard let text else { return }
        holding = holds
        self.steady = steady
        bar.notice = (text, undo.map { u in
            [(u.title, u.id, nil, { [weak self] in
                self?.clear()
                self?.turn.run(.key, u.act)
            })]
        } ?? [])
        said = true
        if undo == nil { UIAccessibility.post(notification: .announcement, argument: text) } else { bar.focusUndo() }
        if !holds { leaveAfter(max(lasts ?? 0, Self.time(undo: undo != nil, steady: steady))) { [weak self] in self?.clear() } }
    }

    /// A setting was changed without 允许完全访问: said with the change's own notice, or alone where it has none.
    func changedUnkept() {
        guard unkept == nil else { return }
        unkept = .toSay
        _ = KeyClock.after(0.3) { [weak self] in
            if self?.unkept == .toSay { self?.say(nil) }
        }
    }

    private func leaveAfter(_ s: TimeInterval, _ f: @escaping () -> Void) {
        leave?.invalidate()
        leave = KeyClock.after(s, f)
    }

    private func clear() {
        holding = false
        steady = false
        leave?.invalidate()
        said = false
        if bar.notice != nil { bar.notice = nil }
    }
}
