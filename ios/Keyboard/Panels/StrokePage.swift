import UIKit

/// While [draws] says so at its touch, a finger draws 笔画筛选's strokes on 展开候选's list (Android's
/// StrokePageRecyclerView): no drag scrolling then, a tap still picks, a long press still opens the menu. The touch is
/// the Rust page's ([PageStroke]); other fingers are swallowed.
final class StrokePage: UIGestureRecognizer {
    var draws: () -> Bool = { false }
    /// Points: 笔画筛选灵敏度.
    var lift: () -> Float = { 24 }
    var longPressMs: () -> Int64 = { 300 }
    /// `h s p n z`.
    var stroked: (String) -> Void = { _ in }
    /// A touch came down at a point of the list, and a tap lifted there.
    var pressed: (CGPoint) -> Void = { _ in }
    var tapped: (CGPoint) -> Void = { _ in }
    var trailColor = UIColor.tintColor

    private let page = PageStroke()
    private weak var finger: UITouch?
    private var scrolled = true
    private let trail = CAShapeLayer()
    private var list: UIScrollView? { view as? UIScrollView }
    // StrokePageRecyclerView's
    private static let trailWidth: CGFloat = 6, trailAlpha: Float = 0xB0 / 0xFF

    init() {
        super.init(target: nil, action: nil)
        delaysTouchesBegan = false
        trail.fillColor = nil
        trail.lineWidth = Self.trailWidth
        trail.lineCap = .round
        trail.lineJoin = .round
        trail.opacity = Self.trailAlpha
    }

    private func ms(_ t: UITouch) -> Int64 { Int64(t.timestamp * 1000) }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        if let finger {
            for t in touches where t !== finger { ignore(t, for: event) }
            return
        }
        // a list still moving is the list's, as a touch where it was not to draw
        guard let list, let t = touches.first, !list.isDecelerating, draws() else {
            state = .failed
            return
        }
        finger = t
        scrolled = list.isScrollEnabled
        list.isScrollEnabled = false
        let at = t.location(in: list)
        pressed(at)
        route(page.down(x: Float(at.x), y: Float(at.y), time: ms(t), lift: lift(), longPressMs: longPressMs()))
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let list, let f = finger, touches.contains(f) else { return }
        for c in (event.coalescedTouches(for: f) ?? []).dropLast() {
            let p = c.location(in: list)
            page.add(x: Float(p.x), y: Float(p.y))
        }
        let at = f.location(in: list)
        route(page.moved(x: Float(at.x), y: Float(at.y), time: ms(f)))
        drawTrail()
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let list, let f = finger, touches.contains(f) else { return }
        let at = f.location(in: list)
        let r = page.up(x: Float(at.x), y: Float(at.y), time: ms(f))
        route(r)
        // a tap, a stroke or nothing is this one's alone: the list gets a cancel, and picks nothing of its own
        if case .list = r { state = .failed } else { state = .ended }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let f = finger, touches.contains(f) else { return }
        state = state == .possible ? .failed : .cancelled
    }

    override func reset() {
        super.reset()
        page.cancel()
        finger = nil
        trail.path = nil
        trail.removeFromSuperlayer()
        list?.isScrollEnabled = scrolled
        scrolled = true
    }

    private func route(_ r: PageRoute) {
        switch r {
        // the list's touch cancelled, its long press kept from firing
        case .cancelList: if state == .possible { state = .began }
        case .tap:
            let at = page.downAt()
            tapped(CGPoint(x: CGFloat(at[0]), y: CGFloat(at[1])))
        case let .stroke(s): stroked(s)
        case .list, .hold, .none: break
        }
    }

    private func drawTrail() {
        guard let list, page.shown() else { return }
        let p = page.points()
        guard p.count >= 4 else { return }
        let path = CGMutablePath()
        path.move(to: CGPoint(x: CGFloat(p[0]), y: CGFloat(p[1])))
        for k in stride(from: 2, to: p.count - 1, by: 2) { path.addLine(to: CGPoint(x: CGFloat(p[k]), y: CGFloat(p[k + 1]))) }
        if trail.superlayer == nil { list.layer.addSublayer(trail) }
        trail.strokeColor = trailColor.cgColor
        trail.path = path
    }
}
