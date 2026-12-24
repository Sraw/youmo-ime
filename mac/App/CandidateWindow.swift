import AppKit

/// The candidate window: one panel for as long as the process lives, never the key one, so the program keeps the focus.
final class CandidateWindow {
    private(set) var panel: NSPanel?
    private let view = CandidateView()
    /// Tests have no desktop to put it on.
    var order: (NSPanel, Bool) -> Void = { $1 ? $0.orderFrontRegardless() : $0.orderOut(nil) }
    private(set) var shown = false
    var did: (MacDid) -> Void = { _ in }
    /// To a screen reader, which hears nothing of a window that takes no focus.
    var say: (String) -> Void = {
        guard NSWorkspace.shared.isVoiceOverEnabled else { return }
        NSAccessibility.post(element: NSApplication.shared, notification: .announcementRequested,
                             userInfo: [.announcement: $0, .priority: NSAccessibilityPriorityLevel.high.rawValue])
    }

    /// The list is another one, for a screen reader that keeps it.
    var changed: (CandidateView) -> Void = {
        guard NSWorkspace.shared.isVoiceOverEnabled else { return }
        NSAccessibility.post(element: $0, notification: .layoutChanged)
        NSAccessibility.post(element: $0, notification: .selectedChildrenChanged)
    }

    func show(_ scene: Scene, _ laid: MacWindow, on display: Display, over level: Int) {
        let panel = self.panel ?? make()
        self.panel = panel
        let m = laid.margin, height = scene.height + 2 * m
        let corner = macCorner(left: laid.left - m, top: laid.top - m, height: height, display: display)
        let news = !laid.said.isEmpty && (!shown || laid.said != view.laid?.said)
        view.scene = scene
        view.laid = laid
        view.scale = display.scale
        let exact = NSRect(x: corner.x, y: corner.y, width: (scene.width + 2 * m) / display.scale, height: height / display.scale)
        // AppKit rounds a window's frame, and the drawing would move with it by half a point
        let frame = exact.integral
        view.start = NSPoint(x: (exact.minX - frame.minX) * display.scale + m, y: (frame.maxY - exact.maxY) * display.scale + m)
        panel.setFrame(frame, display: false)
        view.needsDisplay = true
        // over the program's own, a menu's or the search field's of the system too
        panel.level = NSWindow.Level(rawValue: level + 1)
        order(panel, true)
        shown = true
        changed(view)
        if news { say(laid.said) }
    }

    func hide() {
        guard shown, let panel else { return }
        order(panel, false)
        shown = false
        view.clear()
    }

    private func make() -> NSPanel {
        let p = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        p.isOpaque = false
        p.backgroundColor = .clear
        // the theme's own is in the scene
        p.hasShadow = false
        p.hidesOnDeactivate = false
        p.isReleasedWhenClosed = false
        p.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        view.did = { [weak self] in self?.did($0) }
        p.contentView = view
        return p
    }
}

final class CandidateView: NSView {
    var scene: Scene?
    var laid: MacWindow? {
        didSet { if laid?.items != oldValue?.items || laid?.page != oldValue?.page { items = nil } }
    }
    var did: (MacDid) -> Void = { _ in }
    /// Where the scene's upper left corner is, in px.
    var start = NSPoint.zero
    var scale = 1.0

    override var isFlipped: Bool { true }

    override func draw(_: NSRect) {
        guard let scene, let g = NSGraphicsContext.current?.cgContext else { return }
        g.scaleBy(x: 1 / scale, y: 1 / scale)
        g.translateBy(x: start.x, y: start.y)
        WindowPainter.draw(scene.base, in: g)
    }

    // MARK: the mouse

    private struct Press: Equatable {
        // the button itself, and what it stands for
        var left: Bool
        var right: Bool
        var page: UInt32
        var what: MacTarget?
    }
    private var pressed: Press?
    // the last click turned a page
    private var turned = false
    private var rolled = 0.0
    // of a trackpad, a page: about a row of candidates
    private static let page = 40.0

    // the program's window is the active one, always
    override func acceptsFirstMouse(for _: NSEvent?) -> Bool { true }

    /// Another window is another matter.
    func clear() {
        (scene, laid, pressed, rolled) = (nil, nil, nil, 0)
    }

    private func press(_ event: NSEvent, left: Bool, right: Bool) -> Press? {
        guard let laid else { return nil }
        let at = convert(event.locationInWindow, from: nil)
        let x = at.x * scale - start.x, y = at.y * scale - start.y
        let part = laid.parts.first { ($0.left ..< $0.right).contains(x) && ($0.top ..< $0.bottom).contains(y) }
        return Press(left: left, right: right, page: laid.page, what: part?.what)
    }

    override func mouseDown(with event: NSEvent) {
        let one = press(event, left: true, right: event.modifierFlags.contains(.control))
        // what came up under the mouse as the first click acted is not meant, but for one more page
        let turns = one?.what == .previous || one?.what == .next
        pressed = event.clickCount % 2 == 1 || turned && turns ? one : nil
    }

    override func rightMouseDown(with event: NSEvent) {
        pressed = event.clickCount % 2 == 1 ? press(event, left: false, right: true) : nil
    }
    override func mouseUp(with event: NSEvent) { release(event, left: true) }
    override func rightMouseUp(with event: NSEvent) { release(event, left: false) }

    private func release(_ event: NSEvent, left: Bool) {
        guard let down = pressed else { return }
        pressed = nil
        guard down == press(event, left: left, right: down.right) else { return }
        turned = false
        switch (down.right, down.what) {
        case let (false, .item(at)): did(.clicked(page: down.page, item: at))
        case (false, .previous), (false, .next):
            turned = true
            did(.turned(next: down.what == .next))
        case (true, _) where laid?.card == true: did(.shut(page: down.page))
        case let (true, .item(at)): did(.held(page: down.page, item: at))
        default: break
        }
    }

    override func scrollWheel(with event: NSEvent) {
        guard event.hasPreciseScrollingDeltas else {
            // each notch comes by itself, however little it says to go
            if event.scrollingDeltaY != 0 { did(.turned(next: event.scrollingDeltaY < 0)) }
            return
        }
        // the fingers are off by then
        guard event.momentumPhase.isEmpty else { return }
        if event.phase == .began { rolled = 0 }
        rolled += event.scrollingDeltaY
        guard abs(rolled) >= Self.page else { return }
        let next = rolled < 0
        rolled = rolled.truncatingRemainder(dividingBy: Self.page)
        did(.turned(next: next))
    }

    // MARK: a screen reader

    override func isAccessibilityElement() -> Bool { true }
    override func accessibilityRole() -> NSAccessibility.Role? { .list }
    override func accessibilityLabel() -> String? { laid?.name }
    override func accessibilityChildren() -> [Any]? { all() }
    override func accessibilitySelectedChildren() -> [Any]? {
        laid?.chosen.map { at in all().filter { $0.at == at } }
    }

    // a screen reader holds none of what it was given
    private var items: [CandidateItem]?

    private func all() -> [CandidateItem] {
        let all = items ?? laid.map { l in l.items.enumerated().map { CandidateItem(self, l.page, UInt32($0.offset), $0.element) } } ?? []
        items = all
        return all
    }

    fileprivate func frame(of item: UInt32) -> NSRect {
        guard let window, let part = laid?.parts.first(where: { $0.what == .item(at: item) }) else { return .zero }
        let r = NSRect(x: (part.left + start.x) / scale, y: (part.top + start.y) / scale,
                       width: (part.right - part.left) / scale, height: (part.bottom - part.top) / scale)
        return window.convertToScreen(convert(r, to: nil))
    }
}

/// A candidate or a row of a card, for a screen reader; of the page it was on.
final class CandidateItem: NSAccessibilityElement {
    fileprivate let at: UInt32
    private let page: UInt32, item: MacItem
    private weak var view: CandidateView?

    fileprivate init(_ view: CandidateView, _ page: UInt32, _ at: UInt32, _ item: MacItem) {
        (self.view, self.page, self.at, self.item) = (view, page, at, item)
        super.init()
    }

    override func accessibilityRole() -> NSAccessibility.Role? { item.enabled ? .button : .staticText }
    override func accessibilityLabel() -> String? { item.name }
    // what a text that is no button is read by
    override func accessibilityValue() -> Any? { item.enabled ? nil : item.name }
    override func accessibilityHelp() -> String? { item.help.isEmpty ? nil : item.help }
    override func accessibilityIndex() -> Int { Int(at) }
    override func accessibilityParent() -> Any? { view }
    override func accessibilityFrame() -> NSRect { view?.frame(of: at) ?? .zero }
    override func isAccessibilityEnabled() -> Bool { item.enabled }
    override func accessibilityPerformPress() -> Bool {
        guard item.enabled, let view else { return false }
        view.did(.clicked(page: page, item: at))
        return true
    }
}
