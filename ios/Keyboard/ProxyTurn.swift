import Foundation

/// UIKit puts what the app tells into the document proxy on a thread of its own, without a lock, after textWillChange
/// and before textDidChange: the proxy asked for anything then may use the state just freed (a crash). What asks it
/// waits for textDidChange, in order.
final class ProxyTurn {
    /// What waits: the controller's own work, or the user's key.
    enum Kind {
        case upkeep, key, backspace
    }

    private(set) var changing = false
    /// [changing] is [next]'s wait for the app, not UIKit between textWillChange and textDidChange.
    private var ownWait = false
    private var waiting: [(kind: Kind, act: () -> Void)] = []
    private var late: Timer?
    private let patience: TimeInterval
    /// Run where the change never ended, before what waited: textDidChange, which would have checked for another field, did
    /// not come.
    var lateChange: (() -> Void)?

    /// [patience]: a change that never ends does not keep the keys longer. UIKit's thread is late only where it gets no
    /// CPU, and asking then is what crashes: no shorter than a user would bear.
    init(patience: TimeInterval = 1) {
        self.patience = patience
    }

    func willChange() {
        // inside next's short wait the app's change still has to end before the proxy is asked
        guard !changing || ownWait else { return }
        changing = true
        ownWait = false
        late?.invalidate()
        let timer = Timer(timeInterval: patience, repeats: false) { [weak self] _ in
            self?.didChange()
            self?.lateChange?()
            self?.goOn()
        }
        // also while the candidates are scrolled
        RunLoop.main.add(timer, forMode: .common)
        late = timer
    }

    func didChange() {
        changing = false
        ownWait = false
        late?.invalidate()
        late = nil
    }

    /// What waited, once what the app told is taken in.
    func goOn() {
        while !changing, !waiting.isEmpty { waiting.removeFirst().act() }
    }

    /// [f] next, once the app has told what the keyboard just wrote, or after [patience] where it tells nothing; what
    /// waits stays after it. A step of ⌫'s or the space's run on the field's text: another field drops it as it does ⌫.
    func next(within patience: TimeInterval, _ f: @escaping () -> Void) {
        waiting.insert((.backspace, f), at: 0)
        guard !changing else { return }
        changing = true
        ownWait = true
        late?.invalidate()
        let timer = Timer(timeInterval: patience, repeats: false) { [weak self] _ in
            self?.didChange()
            self?.goOn()
        }
        RunLoop.main.add(timer, forMode: .common)
        late = timer
    }

    /// [f] as [run], unless the field, [now] by then, is no longer [field]: a whole text is not for the next one.
    func run<Field: Equatable>(in field: Field, now: @escaping () -> Field, gone: @escaping () -> Void, _ f: @escaping () -> Void) {
        run { now() == field ? f() : gone() }
    }

    func run(_ kind: Kind = .upkeep, _ f: @escaping () -> Void) {
        if changing || !waiting.isEmpty { waiting.append((kind, f)) } else { f() }
    }

    /// What waits of [kinds] is not done: it was for a field or host now gone.
    func drop(_ kinds: Set<Kind>) {
        waiting.removeAll { kinds.contains($0.kind) }
    }
}
