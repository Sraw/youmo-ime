import AppKit

/// The candidate window: one panel for as long as the process lives, never the key one, so the program keeps the focus.
final class CandidateWindow {
    private(set) var panel: NSPanel?
    private let view = CandidateView()
    /// Tests have no desktop to put it on.
    var order: (NSPanel, Bool) -> Void = { $1 ? $0.orderFrontRegardless() : $0.orderOut(nil) }
    private(set) var shown = false

    func show(_ scene: Scene, _ laid: MacWindow, on display: Display, over level: Int) {
        let panel = self.panel ?? make()
        self.panel = panel
        let m = laid.margin, height = scene.height + 2 * m
        let corner = macCorner(left: laid.left - m, top: laid.top - m, height: height, display: display)
        view.scene = scene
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
    }

    func hide() {
        guard shown, let panel else { return }
        order(panel, false)
        shown = false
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
        p.contentView = view
        return p
    }
}

final class CandidateView: NSView {
    var scene: Scene?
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
}
