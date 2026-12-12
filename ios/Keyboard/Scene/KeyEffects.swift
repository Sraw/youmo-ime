import UIKit

/// A theme's key effects (Android's KeyEffects): a ripple grown from the finger, clipped to the key's face, and particles
/// flying out, where the flights are the engine's (particleEnds). Core Animation plays them; pools never grow past
/// Android's (the oldest taken). On only with 键盘动效 on, 关闭动画 off, no Low Power Mode and no Reduce Motion.
final class KeyEffects {
    static let maxRipples = 8, maxParticles = 48
    // an effect's image is drawn as an xxhdpi drawable
    private static let pxPerDp = 3.0
    // px of a built-in theme's decoded effect image's longer side (a user's theme's are the app's copies, no larger): a
    // ripple is scaled to its radius whatever its file's size
    private static let imageSide = 256
    let layer = CALayer()
    private var ripples: [(layer: CALayer, taken: Int)] = []
    private var particles: [(layer: CALayer, taken: Int)] = []
    private var turns = 0
    // each press's particles a flight of their own
    private var presses: Int32 = 0
    // by file: the image and its file's size in px
    private var images: [String: (image: CGImage, size: CGSize)?] = [:]
    // the theme's files the images are of: the dark and light themes' differ, and one's are dropped for the other's
    private weak var imagesOf: ThemeFiles?
    /// Where the last finger came down on the keys (pt): a press of the key under it starts there.
    var touchedAt = CGPoint(x: -1, y: -1)

    init() {
        layer.zPosition = 0.5
    }

    /// Another theme, or memory short: its images let go of, nothing playing.
    func stop() {
        images = [:]
        // a hidden layer's contents would keep the images it showed
        for p in ripples + particles {
            p.layer.removeAllAnimations()
            p.layer.isHidden = true
            p.layer.contents = nil
            p.layer.sublayers?.forEach { $0.contents = nil }
        }
    }

    /// [k] pressed in a scene drawn at [scale] px a point, the theme's images in [files].
    func press(_ k: KeyNode, scale: CGFloat, files: ThemeFiles?) {
        guard let effect = k.effect, let sprite = image(effect.file, files) else { return }
        let b = k.bounds
        let s = Double(scale)
        let at = touchedAt
        let inside = b.contains(at.x * s, at.y * s)
        let x = inside ? at.x : b.centerX / s, y = inside ? at.y : b.centerY / s
        var seconds = Double(max(0, effect.ms)) / 1000
        #if DEBUG
        // the tests' screenshot comes later than a theme's 600 ms
        seconds *= Double(Shared.settings?.string(forKey: "testEffectsSlower") ?? "") ?? 1
        #endif
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        if effect.ripple {
            // the face clips a layer of its own: the ripple scales inside it
            let clip = taken(&ripples, Self.maxRipples)
            clip.frame = layer.bounds
            let face = CAShapeLayer()
            face.path = ScenePainter.path(k.shape, CGAffineTransform(scaleX: 1 / s, y: 1 / s))
            clip.mask = face
            let r = clip.sublayers?.first ?? CALayer()
            if r.superlayer == nil { clip.addSublayer(r) }
            // the file's px: the ripple's most is its radius over half the file's longer side
            let most = effect.radius / (max(sprite.size.width, sprite.size.height) / 2)
            r.bounds = CGRect(origin: .zero, size: CGSize(width: sprite.size.width / s, height: sprite.size.height / s))
            r.contents = sprite.image
            r.position = CGPoint(x: x, y: y)
            r.removeAllAnimations()
            r.add(Self.eased("transform.scale", from: 0, to: most, seconds), forKey: "grow")
            r.transform = CATransform3DMakeScale(most, most, 1)
            play(clip, seconds, [Self.eased("opacity", from: 1, to: 0, seconds, linear: true)])
        } else {
            let ends = particleEnds(count: Int32(effect.count), spread: effect.spread, seed: presses)
            let side = CGSize(width: sprite.size.width / Self.pxPerDp, height: sprite.size.height / Self.pxPerDp)
            for i in 0..<max(0, effect.count) {
                let p = taken(&particles, Self.maxParticles)
                p.bounds = CGRect(origin: .zero, size: side)
                p.contents = sprite.image
                p.mask = nil
                p.position = CGPoint(x: x, y: y)
                let dx = 2 * i < ends.count ? ends[2 * i] / s : 0, dy = 2 * i + 1 < ends.count ? ends[2 * i + 1] / s : 0
                let move = CABasicAnimation(keyPath: "position")
                move.fromValue = CGPoint(x: x, y: y)
                move.toValue = CGPoint(x: x + dx, y: y + dy)
                move.timingFunction = Self.easeOut
                play(p, seconds, [move, Self.eased("opacity", from: 1, to: 0, seconds, linear: true)])
            }
        }
        CATransaction.commit()
        presses &+= 1
    }

    private func image(_ file: String, _ files: ThemeFiles?) -> (image: CGImage, size: CGSize)? {
        if imagesOf !== files {
            images = [:]
            imagesOf = files
        }
        if let kept = images[file] { return kept }
        // a user's theme's: the app's copy, as its key images (none: nothing played); the app's own: its file, no larger
        let made = files?.copied == true ? files?.fitted(file)
            : Bitmaps.size(file).flatMap { size in Bitmaps.decoded(file, side: Self.imageSide).map { ($0, size) } }
        images[file] = .some(made)
        return made
    }

    /// The pool's free one, else a new one under [most], else the oldest.
    private func taken(_ pool: inout [(layer: CALayer, taken: Int)], _ most: Int) -> CALayer {
        turns += 1
        if let i = pool.firstIndex(where: { $0.layer.isHidden }) ?? (pool.count < most ? nil : pool.indices.min { pool[$0].taken < pool[$1].taken }) {
            pool[i].taken = turns
            pool[i].layer.removeAllAnimations()
            return pool[i].layer
        }
        let l = CALayer()
        l.isHidden = true
        layer.addSublayer(l)
        pool.append((l, turns))
        return l
    }

    private func play(_ l: CALayer, _ seconds: Double, _ animations: [CAAnimation]) {
        let group = CAAnimationGroup()
        group.animations = animations
        group.duration = seconds
        group.fillMode = .forwards
        group.isRemovedOnCompletion = false
        group.delegate = Ended(l)
        l.opacity = 0
        l.isHidden = false
        l.add(group, forKey: "effect")
    }

    private static let easeOut = CAMediaTimingFunction(controlPoints: 0, 0, 0.58, 1)

    private static func eased(_ path: String, from: Double, to: Double, _ seconds: Double, linear: Bool = false) -> CAAnimation {
        let a = CABasicAnimation(keyPath: path)
        a.fromValue = from
        a.toValue = to
        a.duration = seconds
        a.timingFunction = linear ? CAMediaTimingFunction(name: .linear) : easeOut
        return a
    }

    // the layer free again once its effect has played
    private final class Ended: NSObject, CAAnimationDelegate {
        private weak var layer: CALayer?
        init(_ l: CALayer) { layer = l }
        func animationDidStop(_ anim: CAAnimation, finished: Bool) {
            guard finished, let layer else { return }
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            layer.isHidden = true
            layer.removeAllAnimations()
            CATransaction.commit()
        }
    }
}
