import UIKit

/// How a popup's layer comes and goes and the one-handed keys move (the board crate's `popup_motion`, `floating_switch`):
/// its opacity and transform alone, played by the system on the layer as drawn once.
enum LayerMotion {
    private static let key = "youmoMotion"

    /// [layer] faded in from [m]'s scale about [middle] (its superlayer's points) and its way below its place.
    static func come(_ layer: CALayer, _ m: PopupMove, about middle: CGPoint) {
        let s = CGFloat(m.scale)
        let from = CATransform3DConcat(CATransform3DMakeScale(s, s, 1), CATransform3DMakeTranslation(
            (1 - s) * (middle.x - layer.position.x), (1 - s) * (middle.y - layer.position.y) + CGFloat(m.riseDp), 0))
        play(layer, [("opacity", 0 as Float), ("transform", NSValue(caTransform3D: from))], ms: Int64(m.ms), m.curve)
    }

    /// Faded out where it is, at its scale of now; its owner takes it out after.
    static func go(_ layer: CALayer, _ m: PopupMove) {
        let from = layer.presentation()?.opacity ?? 1
        if let t = layer.presentation()?.transform { layer.transform = t }
        layer.removeAnimation(forKey: key)
        layer.opacity = 0
        play(layer, [("opacity", from)], ms: Int64(m.ms), m.curve)
    }

    /// The keys' span one-handed, across.
    struct Span: Equatable {
        var left: CGFloat
        var width: CGFloat

        func moved(by dx: CGFloat) -> Span { Span(left: left + dx, width: width) }
    }

    /// Where keys now at [span] are drawn on [layer], in the middle of a move too.
    static func drawn(_ span: Span, on layer: CALayer) -> Span {
        guard layer.animation(forKey: key) != nil, let t = layer.presentation()?.transform else { return span }
        return Span(left: t.m11 * span.left + (1 - t.m11) * layer.position.x + t.m41, width: t.m11 * span.width)
    }

    /// [layer], laid out for the keys at [now], from where they were at [was].
    static func move(_ layer: CALayer, _ m: HandMove, was: Span, now: Span) {
        let s = m.widens && now.width > 0 ? was.width / now.width : 1
        let dx = was.left - s * now.left - (1 - s) * layer.position.x
        let from = CATransform3DConcat(CATransform3DMakeScale(s, 1, 1), CATransform3DMakeTranslation(dx, 0, 0))
        play(layer, [("transform", NSValue(caTransform3D: from))], ms: m.ms, m.curve)
    }

    static func moving(_ layer: CALayer) -> Bool { layer.animation(forKey: key) != nil }

    // to the layer's own values
    private static func play(_ layer: CALayer, _ from: [(path: String, value: Any)], ms: Int64, _ c: [Float]) {
        let all = CAAnimationGroup()
        all.animations = from.map { path, value in
            let a = CABasicAnimation(keyPath: path)
            a.fromValue = value
            return a
        }
        all.duration = Double(ms) / 1000 * slower
        all.timingFunction = c.count == 4 ? CAMediaTimingFunction(controlPoints: c[0], c[1], c[2], c[3]) : nil
        layer.add(all, forKey: key)
    }

    /// The tests' screenshots come later than a move ends.
    static var slower: Double {
        #if DEBUG
        return Double(Shared.settings?.string(forKey: "testEffectsSlower") ?? "") ?? 1
        #else
        return 1
        #endif
    }
}
