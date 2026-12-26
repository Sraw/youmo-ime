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
    let settings: WatchedDefaults
    private let suite: String
    /// What the controller asked of the system.
    private(set) var system = SystemLog()
    var fullAccess = true {
        didSet { settings.watching = !fullAccess }
    }
    var needsSwitchKey = false
    private var shown = false
    // the controller put away, still told the host's news as on a device, until the next one is up
    private var gone: KeyboardViewController?

    struct SystemLog {
        var advanced = 0
        var dismissed = 0
    }

    /// [pack]: the text pack put in its place; false for none (the gate).
    init(field: FieldNewsTable.Kind = .swiftui, text: String = "", pack: Bool = true) throws {
        // before anything of the process's is changed: a throw here leaves no harness to put it back
        if pack && Self.givenPack.isEmpty { throw Self.missing("no YOUMO_TEST_PACK: sim-test.sh gives the pack the tests type on") }
        let windows = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.windows.first }
        window = try XCTUnwrap(windows.first, "no window in the host")
        window.overrideUserInterfaceStyle = .light
        home = FileManager.default.temporaryDirectory.appendingPathComponent("harness-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        suite = "harness.\(UUID().uuidString)"
        settings = try XCTUnwrap(WatchedDefaults(suiteName: suite))
        proxy = FakeProxy(kind: field, text: text)
        if pack { try putPack() }
        Shared.testContainer = home
        Shared.testSettings = settings
        Shared.testResources = Bundle(for: KeyboardHarness.self)
        // an earlier test's copy is not offered on this one's bar
        PasteMarks.seen = UIPasteboard.general.changeCount
        KeyClock.test = clock
        OffMain.test = offMain
        // an animation's completion waits for the real clock, which the tests do not move
        UIView.setAnimationsEnabled(false)
        // the keyboard's keys in the process's own defaults, not in the settings' suite
        for key in ["expanded_filter_kind", "kept_aside_unsaid", "zhuyin_traditional_told"] { UserDefaults.standard.removeObject(forKey: key) }
        resetProcess()
    }

    private static var givenPack: String { ProcessInfo.processInfo.environment["YOUMO_TEST_PACK"] ?? "" }

    /// What the run lacks: under sim-test.sh (YOUMO_HARNESS_STRICT) a failure, so a wrong setup is never all green;
    /// else a skip (a run from Xcode without the pack).
    static func missing(_ what: String) -> Error {
        ProcessInfo.processInfo.environment["YOUMO_HARNESS_STRICT"] == "1" ? Missing(what: what) : XCTSkip(what)
    }

    struct Missing: Error, CustomStringConvertible {
        let what: String
        var description: String { what }
    }

    /// The pack the tests type on, linked: the engine knows a pack by its inode, size and time.
    func putPack() throws {
        let given = Self.givenPack
        guard !given.isEmpty else { throw Self.missing("no YOUMO_TEST_PACK: sim-test.sh gives the pack the tests type on") }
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
    func resetProcess() {
        Shared.resetForTests()
        FullAccess.resetForTests()
        Typing.resetForTests()
        UserLayouts.resetForTests()
        KeyboardSettings.resetForTests()
        KeyboardAddresses.resetForTests()
        ThemeStore.resetForTests()
        SceneSources.resetForTests()
        letGone()
        KeyboardPanels.resetForTests()
        ClipboardPanel.unlock()
    }

    // MARK: the controller's life

    /// The keyboard shown for the field: a new controller, as iOS makes one for each showing. [activeFirst]: told the
    /// host is active between its viewDidLoad and viewWillAppear, the one put away told too (LifecycleTable.shape).
    func show(activeFirst: Bool = false) {
        guard !shown else { return XCTFail("shown already") }
        let c = KeyboardViewController()
        c.testProxy = proxy
        c.testSystem = .init(fullAccess: { [unowned self] in fullAccess }, needsSwitchKey: { [unowned self] in needsSwitchKey },
                             advance: { [unowned self] in system.advanced += 1 }, dismiss: { [unowned self, weak c] in
                                 system.dismissed += 1
                                 // dismissKeyboard returns at once: the controller goes in a later turn of the run loop
                                 DispatchQueue.main.async { if let c, self.controller === c { self.putAway() } }
                             })
        proxy.controller = c
        controller = c
        c.loadViewIfNeeded()
        if activeFirst { NotificationCenter.default.post(name: .NSExtensionHostDidBecomeActive, object: nil) }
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
        letGone()
    }

    // a controller let go is told nothing more; one still held here (autoreleased, say) would be
    private func letGone() {
        if let gone { NotificationCenter.default.removeObserver(gone) }
        gone = nil
    }

    /// The keyboard put away: the controller's view out of the window, its engine closed.
    func hide() {
        putAway()
        settle()
    }

    private func putAway() {
        guard shown, let c = controller else { return }
        shown = false
        c.beginAppearanceTransition(false, animated: false)
        c.view.removeFromSuperview()
        c.endAppearanceTransition()
        letGone()
        gone = c
    }

    /// The host app ended with the keyboard up: its controller let go of, told nothing. Its root view, which UIKit keeps
    /// for as long as the process lives (the controller's deinit), returned still in the window: taken out of it here, the
    /// controller would be told viewWillDisappear.
    func hostEnded() -> UIView? {
        guard shown, let root = controller?.view else { return nil }
        shown = false
        controller = nil
        letGone()
        return root
    }

    /// The process killed with the keyboard up (SIGKILL, jetsam): nothing told, nothing closed, the container's files as
    /// they were at that moment; a new process, not shown yet. In one process the engine has to be closed to let its
    /// store go: what that close wrote is put back as it was.
    func killed() throws {
        let left = try containerFiles()
        var root = hostEnded()
        for _ in 0..<20 { autoreleasepool { settle() } }
        root?.removeFromSuperview()
        root = nil
        resetProcess()
        settle()
        let now = try containerFiles()
        for gone in Set(now.keys).subtracting(left.keys) { try FileManager.default.removeItem(at: home.appendingPathComponent(gone)) }
        for (name, bytes) in left where now[name] != bytes {
            let to = home.appendingPathComponent(name)
            try FileManager.default.createDirectory(at: to.deletingLastPathComponent(), withIntermediateDirectories: true)
            try bytes.write(to: to)
        }
    }

    // each file in the container but the pack, by its path in it
    private func containerFiles() throws -> [String: Data] {
        var all: [String: Data] = [:]
        for case let name as String in FileManager.default.enumerator(atPath: home.path)?.allObjects ?? [] where name != "text.youmopack" {
            let at = home.appendingPathComponent(name)
            if (try at.resourceValues(forKeys: [.isRegularFileKey])).isRegularFile == true { all[name] = try Data(contentsOf: at) }
        }
        return all
    }

    /// The user taps another field of the app, the keyboard up: as LifecycleTable.otherField has it, the same controller
    /// told of the text alone, the field's traits [set] anew.
    func otherField(text: String = "", _ set: (FakeProxy) -> Void = { _ in }) {
        proxy.another(text: text)
        set(proxy)
        proxy.tell(.otherField)
        settle()
    }

    /// Another process: what this one kept in memory gone, the container as it was.
    func relaunch() {
        hide()
        controller = nil
        letGone()
        resetProcess()
        show()
    }

    /// The app launched again with its field holding [text]: the keyboard put away, a new process, not shown yet.
    func relaunched(text: String) {
        hide()
        controller = nil
        letGone()
        proxy.another(text: text)
        resetProcess()
    }

    /// Something of the system's over the host app, the keyboard staying: LifecycleTable.overAndBack's first half.
    func covered() {
        NotificationCenter.default.post(name: .NSExtensionHostWillResignActive, object: nil)
        settle()
    }

    /// And gone again.
    func uncovered() {
        NotificationCenter.default.post(name: .NSExtensionHostDidBecomeActive, object: nil)
        settle()
    }

    /// The host app to the home screen: LifecycleTable.homeAndBack's first half, the keyboard put away.
    func hostLeaves() {
        NotificationCenter.default.post(name: .NSExtensionHostWillResignActive, object: nil)
        hide()
    }

    /// Back from the home screen: a new controller shown, then told the host is active; [activeFirst]: told before it
    /// appears, the one put away too, as under load.
    func hostBack(activeFirst: Bool = false) {
        show(activeFirst: activeFirst)
        if !activeFirst { NotificationCenter.default.post(name: .NSExtensionHostDidBecomeActive, object: nil) }
        settle()
    }

    func tearDown() {
        if !settings.writtenWithout.isEmpty {
            XCTFail("written to the App Group's settings without full access: \(settings.writtenWithout)")
        }
        hide()
        controller = nil
        letGone()
        Typing.resetForTests()
        settle()
        KeyFeedback.told = nil
        KeyClock.test = nil
        OffMain.test = nil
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

    private let offMain = DispatchQueue(label: "harness.off-main")

    /// What the main queue and the keyboard's own queues have to do, done.
    func settle() {
        for _ in 0..<4 {
            ClipStore.later.sync {}
            offMain.sync {}
            PetView.queue.sync {}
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

    /// Until [done], the keyboard's time going on in 50 ms steps, [timeout] at most: whether it came. Real time too, up
    /// to 3 s of it: what the system's queues and the engine's own clock do is not on ours.
    @discardableResult
    func until(_ timeout: TimeInterval = 5, _ done: () -> Bool) -> Bool {
        settle()
        var waited = 0.0
        let began = Date(), least = min(timeout, 3)
        while !done() {
            if waited >= timeout {
                if Date().timeIntervalSince(began) >= least { return false }
                usleep(10000)
                settle()
                continue
            }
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

    /// By identifier, else by the text of one without; of those, one that is [kind].
    func find(_ id: String, _ kind: ElementKind = .any) -> NSObject? {
        let all = elements().filter { kind.has($0.object) }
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

    /// Whether a touch at [o]'s middle reaches it: on the screen, not under another view (a hit test at its middle).
    func reaches(_ o: NSObject) -> Bool {
        let f = frame(of: o), p = CGPoint(x: f.midX, y: f.midY)
        let target = (o as? UIView) ?? ((o as? UIAccessibilityElement)?.accessibilityContainer as? UIView)
        guard let target, !f.isNull, window.bounds.contains(p), let hit = window.hitTest(p, with: nil) else { return false }
        // a label takes no touches: the view under it answers for it; a control turned off so is reached by none
        return hit === target || hit.isDescendant(of: target)
            || (!target.isUserInteractionEnabled && !(target is UIControl) && target.isDescendant(of: hit))
    }

    /// A tap as a finger makes it: down, 60 ms (or [held]), up; the next comes no sooner than a test's next tap. Only
    /// where a finger would reach: an element under a panel, or a button turned off, fails the test.
    func tap(_ o: NSObject, held: TimeInterval? = nil) {
        if !(o is UIAccessibilityElement) {
            // XCUIElement's tap scrolls a list's element into sight first
            if !reaches(o), let v = o as? UIView {
                var list = v.superview(of: UIScrollView.self)
                while let l = list {
                    l.scrollRectToVisible(v.convert(v.bounds, to: l), animated: false)
                    list = l.superview(of: UIScrollView.self)
                }
                settle()
            }
            guard reaches(o) else {
                let f = frame(of: o), hit = window.hitTest(CGPoint(x: f.midX, y: f.midY), with: nil)
                return XCTFail("\(o) at \(f) is not where a finger reaches it: \(hit.map { "\($0)" } ?? "nothing") is")
            }
            if let control = o as? UIControl, !control.isEnabled { return XCTFail("\(o) is not enabled") }
        }
        // the touch a gesture recognizer sees
        let middle = frame(of: o)
        controller?.tapFeel.began(on: window.hitTest(CGPoint(x: middle.midX, y: middle.midY), with: nil))
        if let cell = o as? UICollectionViewCell, let list = cell.superview(of: UICollectionView.self),
           let at = list.indexPath(for: cell) {
            if held != nil { return XCTFail("a cell's long press is a gesture recognizer's: a UI test's") }
            // as UIKit asks them: highlighted as the finger comes down, selected as it lifts
            let d = list.delegate
            let lit = d?.collectionView?(list, shouldHighlightItemAt: at) ?? true
            if lit { d?.collectionView?(list, didHighlightItemAt: at) }
            advance(0.06)
            if lit {
                d?.collectionView?(list, didUnhighlightItemAt: at)
                if d?.collectionView?(list, shouldSelectItemAt: at) ?? true {
                    list.selectItem(at: at, animated: false, scrollPosition: [])
                    d?.collectionView?(list, didSelectItemAt: at)
                }
            }
            settle()
            advance(0.3)
            return
        }
        if let control = o as? UIControl {
            // a scroll column's recognizer has the touch before its button, as UIKit gives it
            let column = control.superview as? SlotList, finger = ObjectIdentifier(control)
            column?.fingers?.began(finger, at: control.center)
            control.sendActions(for: .touchDown)
            advance(held ?? 0.06)
            column?.fingers?.ended(finger)
            // one of the two: a UIAction answers both, and the menu's button opened and shut again
            control.sendActions(for: control.allControlEvents.contains(.primaryActionTriggered) ? .primaryActionTriggered : .touchUpInside)
            settle()
            advance(0.3)
            return
        }
        let f = frame(of: o)
        touches([[(f.midX, f.midY, 0), (f.midX, f.midY, held ?? 0.06)]])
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
        guard shown, let keys = controller?.keys else { return XCTFail("no keyboard shown to touch") }
        // the bar's number row is keys too
        let first = fingers.first?.first.map { window.hitTest(CGPoint(x: $0.x, y: $0.y), with: nil) } ?? nil
        let scene = first as? SceneView ?? keys
        let ids = fingers.map { _ in NSObject() }
        var events: [(at: TimeInterval, finger: Int, place: Int)] = []
        for (i, f) in fingers.enumerated() { for p in f.indices { events.append((f[p].at, i, p)) } }
        events.sort { ($0.at, $0.finger, $0.place) < ($1.at, $1.finger, $1.place) }
        for f in fingers {
            guard let first = f.first else { continue }
            let p = CGPoint(x: first.x, y: first.y)
            let hit = window.hitTest(p, with: nil)
            guard let hit, hit === scene || hit.isDescendant(of: scene) else {
                return XCTFail("a finger down at \(p) lands on \(hit.map { "\($0)" } ?? "nothing"), not the keys")
            }
        }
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

/// The settings' suite: a write there while the keyboard has no full access is noted, as iOS would not let it through
/// (the keyboard's own go to ReadOnlySettings, in memory).
final class WatchedDefaults: UserDefaults {
    var watching = false
    private(set) var writtenWithout: [String] = []

    /// [write] as the app's, which may.
    func asTheApp(_ write: () throws -> Void) rethrows {
        let was = watching
        watching = false
        defer { watching = was }
        try write()
    }

    private func note(_ key: String) { if watching { writtenWithout.append(key) } }

    override func set(_ value: Any?, forKey key: String) { note(key); super.set(value, forKey: key) }
    override func set(_ value: Bool, forKey key: String) { note(key); super.set(value, forKey: key) }
    override func set(_ value: Int, forKey key: String) { note(key); super.set(value, forKey: key) }
    override func set(_ value: Double, forKey key: String) { note(key); super.set(value, forKey: key) }
    override func set(_ value: Float, forKey key: String) { note(key); super.set(value, forKey: key) }
    override func set(_ url: URL?, forKey key: String) { note(key); super.set(url, forKey: key) }
    override func removeObject(forKey key: String) { note(key); super.removeObject(forKey: key) }
    override func setValue(_ value: Any?, forKey key: String) { note(key); super.setValue(value, forKey: key) }
}

/// XCUIElementQuery's kinds, as XCTest tells them by class and trait.
enum ElementKind {
    case any, button, staticText, cell, collectionView, scrollView, image

    func has(_ o: NSObject) -> Bool {
        let t = o.accessibilityTraits, cell = o is UICollectionViewCell || o is UITableViewCell
        let button = !cell && (o is UIControl || !t.isDisjoint(with: [.button, .keyboardKey]))
        switch self {
        case .any: return true
        case .button: return button
        case .staticText: return !button && !cell && (o is UILabel || t.contains(.staticText))
        case .cell: return cell
        case .collectionView: return o is UICollectionView
        case .scrollView: return o is UIScrollView && !(o is UICollectionView) && !(o is UITableView)
        case .image: return o is UIImageView || t.contains(.image)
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
