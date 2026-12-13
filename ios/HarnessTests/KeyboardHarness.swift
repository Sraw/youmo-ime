import UIKit
import XCTest

/// The keyboard's controller in this process, as the system would host it: a fake field ([FakeProxy]) that tells what
/// the measured table says a real one tells, a clock that moves only when told ([VirtualClock]), the real engine on the
/// real pack (YOUMO_TEST_PACK, hard-linked into a container of the test's own), and touches handed to the scene as
/// values. Gesture recognizers are not faked: what needs them stays a UI test.
final class KeyboardHarness {
    let clock = VirtualClock()
    let proxy: FakeProxy
    private(set) var controller: KeyboardViewController!
    let window: UIWindow
    let home: URL
    let settings: UserDefaults
    private let suite: String
    /// What the controller asked of the system.
    private(set) var system = SystemLog()
    var fullAccess = true
    var needsSwitchKey = false
    private var shown = false

    struct SystemLog {
        var advanced = 0
        var dismissed = 0
    }

    /// [pack]: the text pack put in its place; false for none (the gate).
    init(field: FieldNewsTable.Kind = .swiftui, text: String = "", pack: Bool = true) throws {
        let windows = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.windows.first }
        window = try XCTUnwrap(windows.first, "no window in the host")
        window.overrideUserInterfaceStyle = .light
        home = FileManager.default.temporaryDirectory.appendingPathComponent("harness-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        suite = "harness.\(UUID().uuidString)"
        settings = try XCTUnwrap(UserDefaults(suiteName: suite))
        proxy = FakeProxy(kind: field, text: text)
        Shared.testContainer = home
        Shared.testSettings = settings
        Shared.testResources = Bundle(for: KeyboardHarness.self)
        KeyClock.test = clock
        // an animation's completion waits for the real clock, which the tests do not move
        UIView.setAnimationsEnabled(false)
        UserDefaults.standard.removeObject(forKey: "stroke_page_hint_shown")
        if pack { try putPack() }
        resetProcess()
    }

    /// The pack the tests type on, linked: the engine knows a pack by its inode, size and time.
    func putPack() throws {
        let given = ProcessInfo.processInfo.environment["YOUMO_TEST_PACK"] ?? ""
        guard !given.isEmpty else { throw XCTSkip("no YOUMO_TEST_PACK: sim-test.sh gives the pack the tests type on") }
        let to = home.appendingPathComponent("text.youmopack")
        try? FileManager.default.removeItem(at: to)
        if link(given, to.path) != 0 {
            try FileManager.default.copyItem(atPath: given, toPath: to.path)
        }
    }

    func removePack() {
        try? FileManager.default.removeItem(at: home.appendingPathComponent("text.youmopack"))
    }

    // what a new keyboard process starts with
    private func resetProcess() {
        Typing.resetForTests()
        UserLayouts.resetForTests()
        KeyboardSettings.resetForTests()
        KeyboardAddresses.resetForTests()
        ThemeStore.resetForTests()
        KeyboardPanels.resetForTests()
        EmojiPanel.resetForTests()
        ClipboardPanel.unlock()
    }

    // MARK: the controller's life

    /// The keyboard shown for the field: a new controller, as iOS makes one for each showing.
    func show() {
        precondition(!shown)
        let c = KeyboardViewController()
        c.testProxy = proxy
        c.testSystem = .init(fullAccess: { [unowned self] in fullAccess }, needsSwitchKey: { [unowned self] in needsSwitchKey },
                             advance: { [unowned self] in system.advanced += 1 }, dismiss: { [unowned self] in
                                 system.dismissed += 1
                                 hide()
                             })
        proxy.controller = c
        controller = c
        c.loadViewIfNeeded()
        c.beginAppearanceTransition(true, animated: false)
        let v = c.view!
        v.translatesAutoresizingMaskIntoConstraints = false
        window.addSubview(v)
        NSLayoutConstraint.activate([
            v.leadingAnchor.constraint(equalTo: window.leadingAnchor),
            v.trailingAnchor.constraint(equalTo: window.trailingAnchor),
            v.bottomAnchor.constraint(equalTo: window.bottomAnchor),
        ])
        layout()
        c.endAppearanceTransition()
        shown = true
        settle()
    }

    /// The keyboard put away: the controller's view out of the window, its engine closed.
    func hide() {
        guard shown, let c = controller else { return }
        shown = false
        c.beginAppearanceTransition(false, animated: false)
        c.view.removeFromSuperview()
        c.endAppearanceTransition()
        // the host's news reach only the controller up (LifecycleTable.homeAndBack), not those put away
        NotificationCenter.default.removeObserver(c)
        settle()
    }

    /// The user taps another field of the app, the keyboard up: as LifecycleTable.otherField has it, the same controller
    /// told of the text alone, the field's traits [set] anew.
    func otherField(text: String = "", _ set: (FakeProxy) -> Void = { _ in }) {
        proxy.another(text: text)
        set(proxy)
        proxy.appSets(text)
        settle()
    }

    /// Another process: what this one kept in memory gone, the container as it was.
    func relaunch() {
        hide()
        controller = nil
        resetProcess()
        show()
    }

    /// The app launched again with its field holding [text]: the keyboard put away, a new process, not shown yet.
    func relaunched(text: String) {
        hide()
        controller = nil
        proxy.another(text: text)
        resetProcess()
    }

    /// The host app to the home screen: LifecycleTable.homeAndBack's first half, the keyboard put away.
    func hostLeaves() {
        NotificationCenter.default.post(name: .NSExtensionHostWillResignActive, object: nil)
        hide()
    }

    /// Back from the home screen: a new controller shown, then told the host is active.
    func hostBack() {
        show()
        NotificationCenter.default.post(name: .NSExtensionHostDidBecomeActive, object: nil)
        settle()
    }

    func tearDown() {
        hide()
        controller = nil
        Typing.resetForTests()
        KeyClock.test = nil
        UIView.setAnimationsEnabled(true)
        Shared.testContainer = nil
        Shared.testSettings = nil
        Shared.testResources = nil
        UserDefaults.standard.removePersistentDomain(forName: suite)
        try? FileManager.default.removeItem(at: home)
    }

    func layout() {
        window.setNeedsLayout()
        window.layoutIfNeeded()
    }

    // MARK: time

    /// What the main queue and the keyboard's own queues have to do, done.
    func settle() {
        for _ in 0..<4 {
            ClipStore.later.sync {}
            var ran = 0
            while ran < 200, CFRunLoopRunInMode(.defaultMode, 0, true) == .handledSource { ran += 1 }
            layout()
            // the work sent to the global queues (the clipboard's search, a slow close) gets a moment
            if ran == 0 { usleep(2000) }
        }
    }

    /// [s] of the keyboard's time, its timers run as they fall due.
    func advance(_ s: TimeInterval) {
        clock.advance(Int64((s * 1000).rounded())) { settle() }
        settle()
    }

    /// Until [done], the keyboard's time going on in 50 ms steps, [timeout] at most: whether it came.
    @discardableResult
    func until(_ timeout: TimeInterval = 5, _ done: () -> Bool) -> Bool {
        settle()
        var waited = 0.0
        while !done() {
            if waited >= timeout { return false }
            advance(0.05)
            waited += 0.05
        }
        return true
    }

    // MARK: what is on the keyboard

    /// Each element with an identifier the accessibility tree would show (a hidden view's are not there).
    func elements() -> [(id: String, object: NSObject)] {
        layout()
        var found: [(String, NSObject)] = []
        func walk(_ v: UIView) {
            if v.isHidden || v.alpha < 0.01 { return }
            if let id = v.accessibilityIdentifier, !id.isEmpty {
                found.append((id, v))
            } else if v is UILabel || v is UIButton {
                // no identifier: found by its text, as XCTest finds one
                found.append(("", v))
            }
            for e in v.accessibilityElements ?? [] {
                if let e = e as? UIAccessibilityElement, let id = e.accessibilityIdentifier, !id.isEmpty { found.append((id, e)) }
            }
            for s in v.subviews { walk(s) }
        }
        if let v = controller?.view, v.window != nil { walk(v) }
        return found
    }

    /// By identifier, else by the text of one without.
    func find(_ id: String) -> NSObject? {
        let all = elements()
        return all.first { $0.id == id }?.object ?? all.first { e in
            e.id.isEmpty && ((e.object as? UILabel)?.text == id || (e.object as? UIButton)?.currentTitle == id
                || e.object.accessibilityLabel == id)
        }?.object
    }

    /// In the window's points.
    func frame(of o: NSObject) -> CGRect {
        if let v = o as? UIView { return v.convert(v.bounds, to: nil) }
        if let e = o as? UIAccessibilityElement, let c = e.accessibilityContainer as? UIView {
            return c.convert(e.accessibilityFrameInContainerSpace, to: nil)
        }
        return .null
    }

    /// A tap as a finger makes it: down, 60 ms, up; the next comes no sooner than a test's next tap.
    func tap(_ o: NSObject) {
        if let cell = o as? UICollectionViewCell, let list = cell.superview(of: UICollectionView.self),
           let at = list.indexPath(for: cell) {
            if list.delegate?.collectionView?(list, shouldSelectItemAt: at) ?? true {
                list.delegate?.collectionView?(list, didSelectItemAt: at)
            }
            settle()
            advance(0.3)
            return
        }
        if let control = o as? UIControl {
            control.sendActions(for: .touchDown)
            advance(0.06)
            // one of the two: a UIAction answers both, and the menu's button opened and shut again
            control.sendActions(for: control.allControlEvents.contains(.primaryActionTriggered) ? .primaryActionTriggered : .touchUpInside)
            settle()
            advance(0.3)
            return
        }
        let f = frame(of: o)
        touches([[(f.midX, f.midY, 0), (f.midX, f.midY, 0.06)]])
        advance(0.3)
    }

    /// A finger down at [from], held [hold] s, moved to [to] over [move] s, held [after] s, lifted (XCUICoordinate's
    /// press(forDuration:thenDragTo:)).
    func drag(from: CGPoint, to: CGPoint, hold: TimeInterval = 0.1, move: TimeInterval? = nil, after: TimeInterval = 0) {
        let span = move ?? max(0.05, hypot(to.x - from.x, to.y - from.y) / 1000)
        var path: TimedFinger = [(from.x, from.y, 0)]
        let steps = 10
        for i in 1...steps {
            let k = CGFloat(i) / CGFloat(steps)
            path.append((from.x + (to.x - from.x) * k, from.y + (to.y - from.y) * k, hold + span * Double(k)))
        }
        path.append((to.x, to.y, hold + span + after))
        touches([path])
    }

    typealias TimedFinger = [(x: CGFloat, y: CGFloat, at: TimeInterval)]

    /// Fingers each with its places and times (s from now) in the window's points, as TimedTouches sends them: the first
    /// place where it comes down, the last where it lifts.
    func touches(_ fingers: [TimedFinger]) {
        guard let scene = controller?.keys else { return }
        let ids = fingers.map { _ in NSObject() }
        var events: [(at: TimeInterval, finger: Int, place: Int)] = []
        for (i, f) in fingers.enumerated() { for p in f.indices { events.append((f[p].at, i, p)) } }
        events.sort { ($0.at, $0.finger, $0.place) < ($1.at, $1.finger, $1.place) }
        let start = clock.now()
        var down: Set<ObjectIdentifier> = []
        for e in events {
            let wait = start + Int64((e.at * 1000).rounded()) - clock.now()
            if wait > 0 { advance(Double(wait) / 1000) }
            let p = fingers[e.finger][e.place]
            let id = ObjectIdentifier(ids[e.finger])
            let finger = SceneFinger(id: id, at: scene.convert(CGPoint(x: p.x, y: p.y), from: nil),
                                     time: Double(clock.now()) / 1000)
            if e.place == 0 {
                down.insert(id)
                scene.touches.began([finger], down: down)
            } else if e.place == fingers[e.finger].count - 1 {
                down.remove(id)
                scene.touches.ended([finger])
            } else {
                scene.touches.moved([finger], time: finger.time)
            }
            settle()
        }
    }
}

private extension UIView {
    func superview<T: UIView>(of: T.Type) -> T? {
        var v = superview
        while let s = v {
            if let t = s as? T { return t }
            v = s.superview
        }
        return nil
    }
}

/// The keyboard's time as the tests move it: nothing runs until [advance] reaches it.
final class VirtualClock: KeyClock.Source {
    private(set) var ms: Int64 = 10_000_000
    private let start = Date()
    private var tasks: [(id: Int, due: Int64, every: Int64?, f: () -> Void)] = []
    private var made = 0

    func now() -> Int64 { ms }

    func date() -> Date { start.addingTimeInterval(Double(ms - 10_000_000) / 1000) }

    func after(_ wait: Int64, repeats: Bool, _ f: @escaping () -> Void) -> () -> Void {
        made += 1
        let id = made
        tasks.append((id, ms + max(0, wait), repeats ? max(1, wait) : nil, f))
        return { [weak self] in self?.tasks.removeAll { $0.id == id } }
    }

    /// [by] ms on, each task due by then run in its turn, [settle] after each.
    func advance(_ by: Int64, settle: () -> Void) {
        let end = ms + by
        while let next = tasks.filter({ $0.due <= end }).min(by: { ($0.due, $0.id) < ($1.due, $1.id) }) {
            ms = max(ms, next.due)
            tasks.removeAll { $0.id == next.id }
            if let every = next.every { tasks.append((next.id, next.due + every, every, next.f)) }
            next.f()
            settle()
        }
        ms = end
    }
}
