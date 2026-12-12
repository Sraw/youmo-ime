import UIKit

/// The words offered to be remembered after a pause in the typing, and the one just remembered with 撤销, on the bar.
final class WordNotices {
    private let bar: CandidateBar
    private let turn: ProxyTurn
    // what the field has before the cursor, nil where it is not read
    private let before: () -> String?
    private let reply: (Typing.Shown?) -> Void
    private var offers = WordOffers()
    private var pause: Timer?
    private var leave: Timer?
    // what is shown was said, no offer: gone at the next reply, as Android's as keys are typed
    private var said = false
    // a notice said to stay until another is said: none of the engine's goes over it
    private var holding = false
    // Android's notice with 撤销; VoiceOver's user has it read out and then its button to reach
    private static var undoFor: TimeInterval {
        if UIAccessibility.isVoiceOverRunning { return 30 }
        #if DEBUG
        if let s = Shared.settings?.double(forKey: Shared.testUndoSecondsKey), s > 0 { return s }
        #endif
        return 3
    }

    init(_ bar: CandidateBar, turn: ProxyTurn, before: @escaping () -> String?, reply: @escaping (Typing.Shown?) -> Void) {
        self.bar = bar
        self.turn = turn
        self.before = before
        self.reply = reply
    }

    /// Another field, engine or input method, whose offers may be numbered from the same one again.
    func forget() {
        offers = WordOffers()
        clear()
    }

    func told(_ r: Typing.Shown) {
        if said, !holding { clear() }
        if offers.changes(offer: r.offer), !holding { clear() }
        if offers.told(offer: r.offer) { wait() }
        guard let word = r.remembered, !holding else { return }
        if Typing.shared.keeps {
            let im = Typing.shared.im
            let said = isTable(im: im) ? "记住了『\(word.text)』：\(InputMethod.name(im)) \(word.code)" : "记住了『\(word.text)』，成了你的词"
            bar.notice = (said, [("撤销", "unremember", { [weak self] in
                self?.clear()
                self?.turn.run { self?.reply(Typing.shared.unremember(word)) }
            })])
            self.said = true
            bar.focusUndo()
        } else {
            bar.notice = ("没存下，过一会儿再试一次", [])
        }
        leaveAfter(Self.undoFor) { [weak self] in self?.clear() }
    }

    /// What is shown goes, a panel's tabs coming over it.
    func hush() { clear() }

    /// [text] said a while, or till another is said where it [holds], [undo] beside it; nil: gone.
    func say(_ text: String?, undo: (title: String, id: String, act: () -> Void)? = nil, holds: Bool = false) {
        clear()
        guard let text else { return }
        holding = holds
        bar.notice = (text, undo.map { u in
            [(u.title, u.id, { [weak self] in
                self?.clear()
                self?.turn.run(.key, u.act)
            })]
        } ?? [])
        said = true
        if undo == nil { UIAccessibility.post(notification: .announcement, argument: text) } else { bar.focusUndo() }
        if !holds { leaveAfter(Self.undoFor) { [weak self] in self?.clear() } }
    }

    func touched(_ down: Bool) {
        if down { pause?.invalidate() }
        if offers.touched(down: down) { wait() }
    }

    private func wait() {
        pause?.invalidate()
        pause = Timer.scheduledTimer(withTimeInterval: Double(offerPauseMs()) / 1000, repeats: false) { [weak self] _ in
            self?.turn.run { self?.due() }
        }
    }

    private func due() {
        // under a panel's tabs; asked again as a finger leaves the keys
        guard !bar.alone, !holding, let text = before() else { return }
        let lines = offers.due(before: text, said: bar.notice != nil, voiceOver: UIAccessibility.isVoiceOverRunning)
        guard !lines.isEmpty else { return }
        let table = isTable(im: Typing.shared.im)
        bar.notice = ("记住：", lines.map { l in
            (table ? "\(l.word.text) \(l.word.code)" : l.word.text, "offer-\(l.index)", { [weak self] in
                self?.clear()
                self?.turn.run {
                    guard let self else { return }
                    self.reply(Typing.shared.remember(l, before: self.before() ?? ""))
                }
            })
        })
        leaveAfter(Double(offerSeenMs()) / 1000) { [weak self] in
            guard let id = self?.offers.seen() else { return }
            self?.turn.run { self?.reply(Typing.shared.offerShown(id)) }
        }
    }

    private func leaveAfter(_ s: TimeInterval, _ f: @escaping () -> Void) {
        leave?.invalidate()
        leave = Timer.scheduledTimer(withTimeInterval: s, repeats: false) { _ in f() }
    }

    private func clear() {
        holding = false
        pause?.invalidate()
        leave?.invalidate()
        said = false
        if bar.notice != nil { bar.notice = nil }
    }
}
