import QuartzCore

/// A theme's press motion on a key's layer, as Android's KeyboardCanvasView moves its pressed face: shown whole at once,
/// only its scale (about the key's centre) and sink grow in over the press's time; let go, the pressed face fades out
/// over the normal one and goes back over the fade's. A press soon after the last (within the fade's time) moves at
/// once. Off with 键盘动效 off, 关闭动画, Low Power Mode or Reduce Motion: no scale nor sink at all.
enum KeyPressMotion {
    private static var lastDown = -Double.infinity
    private static let fastKey = "youmoFast"
    private static let leavingKey = "youmoLeaving"

    /// [layer] (the whole scene's size) just drew [k]'s face for [pressed]; [was] the face it showed till now.
    static func drawn(_ layer: CALayer, _ k: KeyNode, pressed: Bool, was: [CALayer]?, scale: CGFloat, moving: Bool) {
        guard let m = k.press else { return }
        guard moving else {
            layer.removeAnimation(forKey: "press")
            layer.transform = CATransform3DIdentity
            return
        }
        let from = layer.presentation()?.transform ?? layer.transform
        if pressed {
            let now = CACurrentMediaTime()
            layer.setValue((now - lastDown) * 1000 < Double(m.fade?.ms ?? 0), forKey: fastKey)
            lastDown = now
            let to = moved(layer, k, m, scale)
            // interrupted (a release still going back): from where it is, at once
            let still = CATransform3DIsIdentity(from)
            if let t = m.press, t.ms > 0, still, !fast(layer) { animate(layer, "transform", from: from, to: to, t) }
            layer.transform = to
            return
        }
        layer.removeAnimation(forKey: "press")
        layer.transform = CATransform3DIdentity
        guard let t = m.fade, t.ms > 0, !fast(layer), let was, let parent = layer.superlayer else { return }
        let leaving = CALayer()
        leaving.frame = layer.frame
        leaving.sublayers = was
        leaving.transform = from
        leaving.setValue(true, forKey: leavingKey)
        parent.insertSublayer(leaving, above: layer)
        CATransaction.begin()
        CATransaction.setCompletionBlock { leaving.removeFromSuperlayer() }
        animate(leaving, "opacity", from: 1, to: 0, t)
        animate(leaving, "transform", from: from, to: CATransform3DIdentity, t)
        leaving.opacity = 0
        leaving.transform = CATransform3DIdentity
        CATransaction.commit()
    }

    private static func fast(_ layer: CALayer) -> Bool { layer.value(forKey: fastKey) as? Bool ?? false }

    // scaled about the key's centre, the layer's anchor being its own; sunk the theme's px in points
    private static func moved(_ layer: CALayer, _ k: KeyNode, _ m: PressMotion, _ scale: CGFloat) -> CATransform3D {
        let s = CGFloat(m.scale)
        let key = CGPoint(x: CGFloat(k.bounds.centerX) / scale, y: CGFloat(k.bounds.centerY) / scale)
        let anchor = CGPoint(x: layer.bounds.midX, y: layer.bounds.midY)
        let dx = (1 - s) * (key.x - anchor.x), dy = (1 - s) * (key.y - anchor.y) + CGFloat(m.sink) / scale
        return CATransform3DConcat(CATransform3DMakeScale(s, s, 1), CATransform3DMakeTranslation(dx, dy, 0))
    }

    private static func animate(_ layer: CALayer, _ path: String, from: Any, to: Any, _ t: KeyTime) {
        let a = CABasicAnimation(keyPath: path)
        a.fromValue = from is CATransform3D ? NSValue(caTransform3D: from as! CATransform3D) : from
        a.toValue = to is CATransform3D ? NSValue(caTransform3D: to as! CATransform3D) : to
        a.duration = Double(t.ms) / 1000
        #if DEBUG
        // the tests' screenshot comes later than a theme's 600 ms fade (a press's 80 ms is over before a tap's end)
        if layer.superlayer != nil, path == "opacity" || layer.value(forKey: leavingKey) != nil {
            a.duration *= Double(Shared.settings?.string(forKey: "testEffectsSlower") ?? "") ?? 1
        }
        #endif
        a.timingFunction = curve(t.easing)
        layer.add(a, forKey: path == "transform" ? "press" : path)
    }

    // Android's interpolators of these names
    private static func curve(_ easing: String) -> CAMediaTimingFunction {
        switch easing {
        case "ease": CAMediaTimingFunction(controlPoints: 0.25, 0.1, 0.25, 1)
        case "ease-in": CAMediaTimingFunction(controlPoints: 0.42, 0, 1, 1)
        case "ease-out": CAMediaTimingFunction(controlPoints: 0, 0, 0.58, 1)
        case "ease-in-out": CAMediaTimingFunction(controlPoints: 0.42, 0, 0.58, 1)
        default: CAMediaTimingFunction(name: .linear)
        }
    }
}
