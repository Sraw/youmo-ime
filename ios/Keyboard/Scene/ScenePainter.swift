import CoreGraphics
import CoreText
import UIKit

// The scene's ops as Core Animation layers (shapes, shadows, gradients; text as glyph outlines), as the web's
// CanvasPainter draws them: the render server rasterizes them, so the keyboard's process holds no bitmap of its
// own. A theme's images are CGImages made once (ThemeFiles) and laid in layers' contents.

/// An app icon's view box and SVG paths (youmo-engine-icons.json), stretched to the op's box as Android's are.
struct SceneIcon: Decodable {
    struct Path: Decodable { let d: String }
    let vw: Double
    let vh: Double
    let paths: [Path]
}

final class ScenePainter {
    private let icons: [String: SceneIcon]
    private var parsed: [String: CGPath] = [:]
    private static let miterLimit = 4.0

    /// The theme's images, fonts and icons; nil for the built-in theme, which has none.
    var files: ThemeFiles?
    /// Drawn where the theme has a picture: a keyboard here has no memory for one (the user's decision, 12-08).
    var background: Argb = 0

    init(icons: [String: SceneIcon]) { self.icons = icons }

    /// [ops] as layers added to [parent], their pixel coordinates divided by [scale] into the parent's points.
    func add(_ ops: [Op], to parent: CALayer, scale: Double) {
        let toPoints = CGAffineTransform(scaleX: 1 / scale, y: 1 / scale)
        for op in ops { add(op, to: parent, toPoints, scale) }
    }

    private func add(_ op: Op, to parent: CALayer, _ t: CGAffineTransform, _ scale: Double) {
        switch op {
        case let .fill(shape, color, less):
            let p = CGMutablePath()
            p.addPath(Self.path(shape), transform: t)
            if let less { p.addPath(Self.path(less), transform: t) }
            parent.addSublayer(Self.shape(p, fill: color, evenOdd: less != nil))
        case let .ripple(shape, color):
            parent.addSublayer(Self.shape(Self.path(shape, t), fill: color))
        case let .shadow(shape, blur, color):
            parent.addSublayer(Self.blurred(Self.path(shape, t), Self.sigma(blur) / scale, color))
        case let .innerShadow(shape, hole, ring, blur, color):
            let box = CALayer()
            box.frame = parent.bounds
            let mask = CAShapeLayer()
            mask.path = Self.path(shape, t)
            box.mask = mask
            box.addSublayer(Self.blurred(Self.ring(Self.rect(ring).applying(t), Self.path(hole, t)), Self.sigma(blur) / scale, color))
            parent.addSublayer(box)
        case let .stroke(shape, width, color):
            let l = CAShapeLayer()
            l.path = Self.path(shape, t)
            l.fillColor = nil
            l.strokeColor = Self.color(color)
            l.lineWidth = width / scale
            l.miterLimit = Self.miterLimit
            l.lineJoin = .miter
            parent.addSublayer(l)
        case let .gradient(shape, angle, stops):
            if let g = Self.gradient(Self.path(shape, t), angle, stops) { parent.addSublayer(g) }
        case let .nineSlice(shape, file, insets, pxPerDp, fallback):
            if let image = files?.image(file), let size = files?.size(file) {
                nineSlice(image, size, Self.path(shape, t), shape.bounds, insets, pxPerDp, to: parent, t, scale)
            } else if let fallback {
                parent.addSublayer(Self.shape(Self.path(shape, t), fill: fallback))
            }
        case let .picture(shape, _, _, over):
            parent.addSublayer(Self.shape(Self.path(shape, t), fill: background))
            if let over { parent.addSublayer(Self.shape(Self.path(shape, t), fill: over)) }
        case let .text(op):
            text(op, to: parent, t, scale)
        case let .icon(name, box, tint, rotation, raster, tintMask):
            if raster, let file = files?.raster(name), let (image, size) = files?.fitted(file) {
                if tint >> 24 != 0 { self.raster(name, image, size, box, tint, rotation, tintMask, to: parent, t, scale) }
            } else if let svg = files?.svg(name) {
                themeSvg(svg, box, tint, rotation, to: parent, t)
            } else if let p = icon(name, box, tint, rotation, t) {
                parent.addSublayer(Self.shape(p, fill: tint))
            }
        case let .sticker(file, box, alpha, standIn):
            if let (image, size) = files?.fitted(file) {
                guard alpha > 0 else { return }
                let l = Self.image(image, Self.fitted(size, box).applying(t))
                l.opacity = Float(min(alpha, 1))
                parent.addSublayer(l)
            } else {
                for o in standIn { add(o, to: parent, t, scale) }
            }
        }
    }

    /// [outer] less [hole], which lies in it.
    private static func ring(_ outer: CGRect, _ hole: CGPath) -> CGPath {
        if #available(iOS 16, *) { return CGPath(rect: outer, transform: nil).subtracting(hole) }
        // a hole for a shadow, which fills by winding, only where the rectangle goes round the other way
        let b = hole.boundingBoxOfPath
        func round(_ corners: [CGPoint]) -> CGPath {
            let p = CGMutablePath()
            p.addLines(between: corners)
            p.closeSubpath()
            p.addPath(hole)
            return p
        }
        let corners = [CGPoint(x: outer.minX, y: outer.minY), CGPoint(x: outer.maxX, y: outer.minY),
                       CGPoint(x: outer.maxX, y: outer.maxY), CGPoint(x: outer.minX, y: outer.maxY)]
        let p = round(corners)
        return p.contains(CGPoint(x: b.midX, y: b.midY), using: .winding) ? round(corners.reversed()) : p
    }

    private static func both(_ a: CGPath, _ b: CGPath) -> CGPath {
        if #available(iOS 16, *) { return a.union(b) }
        let p = CGMutablePath()
        p.addPath(a)
        p.addPath(b)
        return p
    }

    /// A text of a scene measured in the theme's fonts.
    func measured(_ t: Lacking) -> SceneSize {
        let whole = Self.whole(t.size), k = t.size / whole
        let line = Self.line(t.text, weight: t.weight, size: whole, letterSpacing: t.letterSpacing,
                                     face: files?.font(t.font, size: whole))
        var ascent: CGFloat = 0, descent: CGFloat = 0, leading: CGFloat = 0
        let advance = CTLineGetTypographicBounds(line, &ascent, &descent, &leading) * k
        var ink = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
        if ink.isNull || ink.isInfinite { ink = .zero }
        ink = ink.applying(CGAffineTransform(scaleX: k, y: k))
        // Core Text's y is up from the baseline; the scene's is down
        return SceneSize(
            text: t.text, font: t.font, weight: t.weight, size: t.size, letterSpacing: t.letterSpacing, advance: advance,
            inkLeft: ink.minX, inkTop: -ink.maxY, inkRight: ink.maxX, inkBottom: -ink.minY, top: -ascent * k, bottom: descent * k)
    }

    // MARK: images

    private static let maxUpscale = 3.0

    private static func image(_ image: CGImage, _ frame: CGRect, mipmapped: Bool = true) -> CALayer {
        let l = CALayer()
        l.contents = image
        l.frame = frame
        // a sticker's one bitmap is shown at half its size and less; not a nine-slice's piece, whose mipmaps would take in
        // its neighbours' colours
        if mipmapped { l.minificationFilter = .trilinear }
        return l
    }

    /// An image scaled alike to sit in [box], centred, never past 3 times its own size (a raster icon, a sticker).
    private static func fitted(_ size: CGSize, _ box: Box) -> CGRect {
        let w = size.width, h = size.height
        let cx = (box.left + box.right) / 2, cy = (box.top + box.bottom) / 2
        guard w > 0, h > 0 else { return CGRect(x: cx, y: cy, width: 0, height: 0) }
        let k = min(box.width / w, box.height / h, maxUpscale)
        return CGRect(x: cx - w * k / 2, y: cy - h * k / 2, width: w * k, height: h * k)
    }

    // web/theme-maker's nineSliceCut: the image's nine pieces, each a layer showing its part, clipped to the shape
    // ([size]: what the insets are in, the image itself may be a smaller copy)
    private func nineSlice(_ image: CGImage, _ size: CGSize, _ clip: CGPath, _ target: Box, _ insets: [Int32], _ pxPerDp: Int32,
                           to parent: CALayer, _ t: CGAffineTransform, _ scale: Double) {
        let box = CALayer()
        box.frame = parent.bounds
        let mask = CAShapeLayer()
        mask.path = clip
        box.mask = mask
        let srcW = size.width, srcH = size.height
        let i = insets.count == 4 ? insets.map(Double.init) : [0, 0, 0, 0]
        var pieces: [(src: CGRect, dst: CGRect)] = []
        let whole = CGRect(x: target.left, y: target.top, width: target.width, height: target.height)
        if i.allSatisfy({ $0 == 0 }) {
            pieces = [(CGRect(x: 0, y: 0, width: srcW, height: srcH), whole)]
        } else {
            func fit(_ a: Double, _ b: Double, _ room: Double) -> (Double, Double) {
                a + b <= room ? (a, b) : (a * room / (a + b), b * room / (a + b))
            }
            // the edges between pieces on whole pixels, as the app's: two pieces meeting mid-pixel leave a seam
            func inner(_ near: Double, _ far: Double, _ lo: Double, _ hi: Double) -> (Double, Double) {
                let x1 = near == 0 ? lo : min(max((lo + near).rounded(), lo), hi)
                return (x1, far == 0 ? hi : min(max((hi - far).rounded(), x1), hi))
            }
            let k = scale / Double(max(pxPerDp, 1))
            let dh = fit(i[0] * k, i[2] * k, target.width), dv = fit(i[1] * k, i[3] * k, target.height)
            let sh = fit(i[0], i[2], srcW), sv = fit(i[1], i[3], srcH)
            let sx = [0, sh.0, srcW - sh.1, srcW], sy = [0, sv.0, srcH - sv.1, srcH]
            let ix = inner(dh.0, dh.1, target.left, target.right), iy = inner(dv.0, dv.1, target.top, target.bottom)
            let dx = [target.left, ix.0, ix.1, target.right], dy = [target.top, iy.0, iy.1, target.bottom]
            for r in 0..<3 {
                for c in 0..<3 {
                    let src = CGRect(x: sx[c], y: sy[r], width: sx[c + 1] - sx[c], height: sy[r + 1] - sy[r])
                    let dst = CGRect(x: dx[c], y: dy[r], width: dx[c + 1] - dx[c], height: dy[r + 1] - dy[r])
                    if src.width > 0, src.height > 0, dst.width > 0, dst.height > 0 { pieces.append((src, dst)) }
                }
            }
        }
        for p in pieces {
            let l = Self.image(image, p.dst.applying(t), mipmapped: false)
            l.contentsRect = CGRect(x: p.src.minX / srcW, y: p.src.minY / srcH, width: p.src.width / srcW,
                                    height: p.src.height / srcH)
            box.addSublayer(l)
        }
        parent.addSublayer(box)
    }

    private func raster(_ name: String, _ image: CGImage, _ size: CGSize, _ b: Box, _ tint: Argb, _ rotation: Double,
                        _ tintMask: Bool, to parent: CALayer, _ t: CGAffineTransform, _ scale: Double) {
        let at = Self.fitted(size, b).applying(t)
        var shown = image
        if tintMask {
            // made at the layer's pixels, not the picture's nor the points: either is scaled again and comes out
            // blurred, or (HarmonyOS's vp) the wrong size
            let w = max(1, Int((at.width * scale).rounded(.up))), h = max(1, Int((at.height * scale).rounded(.up)))
            guard let made = files?.tinted(name, image, rgb: tint & 0xFF_FFFF, w: w, h: h) else { return }
            shown = made
        }
        let l = Self.image(shown, at)
        l.opacity = Float(tint >> 24) / 255
        if rotation != 0 { l.setAffineTransform(CGAffineTransform(rotationAngle: rotation * .pi / 180)) }
        parent.addSublayer(l)
    }

    // a theme's SVG scaled alike and centred in the box, as SvgSubset.Icon.fit; each path its own colour or the tint
    private func themeSvg(_ svg: ThemeFiles.Svg, _ box: Box, _ tint: Argb, _ rotation: Double, to parent: CALayer,
                          _ t: CGAffineTransform) {
        guard tint >> 24 != 0, svg.box.width > 0, svg.box.height > 0 else { return }
        let left = box.left.rounded(), top = box.top.rounded()
        let w = box.right.rounded() - left, h = box.bottom.rounded() - top
        let s = min(w / svg.box.width, h / svg.box.height)
        var m = CGAffineTransform(translationX: -svg.box.minX, y: -svg.box.minY)
            .concatenating(CGAffineTransform(scaleX: s, y: s))
            .concatenating(CGAffineTransform(translationX: (w - svg.box.width * s) / 2, y: (h - svg.box.height * s) / 2))
        if rotation != 0 {
            m = m.concatenating(CGAffineTransform(translationX: -w / 2, y: -h / 2))
                .concatenating(CGAffineTransform(rotationAngle: rotation * .pi / 180))
                .concatenating(CGAffineTransform(translationX: w / 2, y: h / 2))
        }
        m = m.concatenating(CGAffineTransform(translationX: left, y: top)).concatenating(t)
        for p in svg.paths {
            guard let path = p.path.copy(using: &m) else { continue }
            let l = Self.shape(path, fill: p.color ?? tint, evenOdd: p.evenOdd)
            l.opacity = Float(p.alpha)
            parent.addSublayer(l)
        }
    }

    private static func shape(_ path: CGPath, fill: Argb, evenOdd: Bool = false) -> CAShapeLayer {
        let l = CAShapeLayer()
        l.path = path
        l.fillColor = color(fill)
        if evenOdd { l.fillRule = .evenOdd }
        return l
    }

    /// [path] blurred with a Gaussian of [sigma] points in [color], the path itself not drawn; unblurred when 0.
    private static func blurred(_ path: CGPath, _ sigma: Double, _ color: Argb) -> CALayer {
        if sigma <= 0 { return shape(path, fill: color) }
        let l = CALayer()
        l.shadowPath = path
        l.shadowColor = Self.color(color)
        l.shadowOpacity = 1
        l.shadowOffset = .zero
        // taken as the Gaussian's sigma; not yet held to Android's (the built-in theme's shadows are not blurred)
        l.shadowRadius = sigma
        return l
    }

    private static func gradient(_ path: CGPath, _ angle: Double, _ stops: [(Argb, Double)]) -> CALayer? {
        let b = path.boundingBoxOfPath
        guard !stops.isEmpty, b.width > 0, b.height > 0 else { return nil }
        let a = angle * .pi / 180
        let dx = sin(a), dy = -cos(a)
        let half = abs(b.width / 2 * dx) + abs(b.height / 2 * dy)
        let g = CAGradientLayer()
        g.frame = b
        g.colors = stops.map { color($0.0) }
        g.locations = stops.map { NSNumber(value: min(max($0.1, 0), 1)) }
        // in the layer's unit square; Core Animation carries the end colours on past both ends
        g.startPoint = CGPoint(x: 0.5 - dx * half / b.width, y: 0.5 - dy * half / b.height)
        g.endPoint = CGPoint(x: 0.5 + dx * half / b.width, y: 0.5 + dy * half / b.height)
        let mask = CAShapeLayer()
        var back = CGAffineTransform(translationX: -b.minX, y: -b.minY)
        mask.path = path.copy(using: &back)
        g.mask = mask
        return g
    }

    // Glyph outlines as shapes rather than a bitmap: a keyboard's worth of drawn text is megabytes a keyboard
    // extension (77 MB on an iPhone 11) cannot spare.
    private func text(_ op: TextOp, to parent: CALayer, _ t: CGAffineTransform, _ scale: Double) {
        var at = CGAffineTransform.identity
        if op.rotation != 0 {
            at = CGAffineTransform(translationX: -op.x, y: -op.baseline)
                .concatenating(CGAffineTransform(rotationAngle: op.rotation * .pi / 180))
                .concatenating(CGAffineTransform(translationX: op.x, y: op.baseline))
        }
        at = at.concatenating(t)
        func outline(dx: Double, dy: Double) -> CGPath {
            let spacing = op.letterSpacing * op.size
            let origin = CGAffineTransform(scaleX: op.scaleX, y: -1)
                .concatenating(CGAffineTransform(translationX: op.x + dx + spacing * op.scaleX / 2, y: op.baseline + dy))
                .concatenating(at)
            return glyphs(op, origin)
        }
        func stroked(_ p: CGPath, _ width: Double) -> CGPath {
            p.copy(strokingWithWidth: 2 * width / scale, lineCap: .butt, lineJoin: .round, miterLimit: Self.miterLimit)
        }
        if let s = op.shadow {
            var p = outline(dx: s.dx, dy: s.dy)
            if let stroke = op.stroke { p = Self.both(p, stroked(p, stroke.width)) }
            parent.addSublayer(Self.blurred(p, Self.sigma(s.blur) / scale, s.color))
        }
        let p = outline(dx: 0, dy: 0)
        if let s = op.stroke {
            let l = Self.shape(p, fill: s.color)
            l.strokeColor = Self.color(s.color)
            l.lineWidth = 2 * s.width / scale
            l.lineJoin = .round
            parent.addSublayer(l)
        }
        if op.color >> 24 != 0 { parent.addSublayer(Self.shape(p, fill: op.color)) }
    }

    /// [op]'s glyphs as one path (y up from the baseline, as Core Text's), through [transform].
    private func glyphs(_ op: TextOp, _ transform: CGAffineTransform) -> CGPath {
        let whole = Self.whole(op.size), k = op.size / whole
        let placed = CGAffineTransform(scaleX: k, y: k).concatenating(transform)
        let line = Self.line(op.text, weight: op.weight, size: whole, letterSpacing: op.letterSpacing,
                             face: files?.font(op.font, size: whole))
        let out = CGMutablePath()
        for run in CTLineGetGlyphRuns(line) as? [CTRun] ?? [] {
            let n = CTRunGetGlyphCount(run)
            guard n > 0 else { continue }
            let attrs = CTRunGetAttributes(run) as NSDictionary
            // a fallback font for what the system font lacks (Chinese) is the run's own
            guard let font = attrs[kCTFontAttributeName as String] as! CTFont? else { continue }
            var glyphs = [CGGlyph](repeating: 0, count: n)
            var positions = [CGPoint](repeating: .zero, count: n)
            CTRunGetGlyphs(run, CFRange(location: 0, length: n), &glyphs)
            CTRunGetPositions(run, CFRange(location: 0, length: n), &positions)
            for i in 0..<n {
                guard let g = CTFontCreatePathForGlyph(font, glyphs[i], nil) else { continue }
                out.addPath(g, transform: CGAffineTransform(translationX: positions[i].x, y: positions[i].y).concatenating(placed))
            }
        }
        return out
    }

    /// The app's icon [name] alone, [side] points each way.
    func image(_ name: String, side: CGFloat, color: UIColor) -> UIImage? {
        guard let path = icon(name, Box(left: 0, top: 0, right: side, bottom: side), 0xFF00_0000, 0, .identity) else { return nil }
        return UIGraphicsImageRenderer(size: CGSize(width: side, height: side)).image { c in
            c.cgContext.addPath(path)
            c.cgContext.setFillColor(color.cgColor)
            c.cgContext.fillPath()
        }.withRenderingMode(.alwaysOriginal)
    }

    private func icon(_ name: String, _ box: Box, _ tint: Argb, _ rotation: Double, _ t: CGAffineTransform) -> CGPath? {
        guard tint >> 24 != 0, let icon = icons[name] else { return nil }
        let path: CGPath
        if let p = parsed[name] {
            path = p
        } else {
            let p = CGMutablePath()
            for each in icon.paths { SvgPath.add(each.d, to: p) }
            parsed[name] = p
            path = p
        }
        let left = box.left.rounded(), top = box.top.rounded()
        let w = box.right.rounded() - left, h = box.bottom.rounded() - top
        var m = CGAffineTransform(scaleX: w / icon.vw, y: h / icon.vh)
        if rotation != 0 {
            m = m.concatenating(CGAffineTransform(translationX: -w / 2, y: -h / 2))
                .concatenating(CGAffineTransform(rotationAngle: rotation * .pi / 180))
                .concatenating(CGAffineTransform(translationX: w / 2, y: h / 2))
        }
        m = m.concatenating(CGAffineTransform(translationX: left, y: top)).concatenating(t)
        return path.copy(using: &m)
    }

    // MARK: shapes, colours, text

    static func color(_ argb: Argb) -> CGColor {
        CGColor(srgbRed: CGFloat((argb >> 16) & 0xFF) / 255, green: CGFloat((argb >> 8) & 0xFF) / 255,
                blue: CGFloat(argb & 0xFF) / 255, alpha: CGFloat(argb >> 24) / 255)
    }

    static func sigma(_ radius: Double) -> Double { radius > 0 ? 0.57735 * radius + 0.5 : 0 }

    static func rect(_ b: Box) -> CGRect { CGRect(x: b.left, y: b.top, width: b.width, height: b.height) }

    static func path(_ shape: Shape, _ t: CGAffineTransform) -> CGPath {
        var t = t
        let p = path(shape)
        return p.copy(using: &t) ?? p
    }

    static func path(_ shape: Shape) -> CGPath {
        let p = CGMutablePath()
        switch shape {
        case let .rect(b, radii):
            if radii.allSatisfy({ $0 <= 0 }) { p.addRect(rect(b)) } else { roundRect(p, b, radii) }
        case let .path(ops):
            for o in ops {
                switch o {
                case let .move(x, y): p.move(to: CGPoint(x: x, y: y))
                case let .line(x, y): p.addLine(to: CGPoint(x: x, y: y))
                case .close: p.closeSubpath()
                }
            }
        }
        return p
    }

    // radii scaled down alike where two would overlap, as the canvas does
    private static func roundRect(_ p: CGMutablePath, _ b: Box, _ radii: [Double]) {
        let k = [1, b.width / (radii[0] + radii[1]), b.width / (radii[2] + radii[3]), b.height / (radii[0] + radii[3]),
                 b.height / (radii[1] + radii[2])].filter { $0.isFinite && $0 > 0 }.reduce(1.0, min)
        let r = radii.map { max(0, $0) * k }
        let (tl, tr, br, bl) = (r[0], r[1], r[2], r[3])
        p.move(to: CGPoint(x: b.left + tl, y: b.top))
        p.addLine(to: CGPoint(x: b.right - tr, y: b.top))
        if tr > 0 { p.addArc(center: CGPoint(x: b.right - tr, y: b.top + tr), radius: tr, startAngle: -.pi / 2, endAngle: 0, clockwise: false) }
        p.addLine(to: CGPoint(x: b.right, y: b.bottom - br))
        if br > 0 { p.addArc(center: CGPoint(x: b.right - br, y: b.bottom - br), radius: br, startAngle: 0, endAngle: .pi / 2, clockwise: false) }
        p.addLine(to: CGPoint(x: b.left + bl, y: b.bottom))
        if bl > 0 { p.addArc(center: CGPoint(x: b.left + bl, y: b.bottom - bl), radius: bl, startAngle: .pi / 2, endAngle: .pi, clockwise: false) }
        p.addLine(to: CGPoint(x: b.left, y: b.top + tl))
        if tl > 0 { p.addArc(center: CGPoint(x: b.left + tl, y: b.top + tl), radius: tl, startAngle: .pi, endAngle: .pi * 3 / 2, clockwise: false) }
        p.closeSubpath()
    }

    /// The pixel size a text of [size] is set at, then scaled to it: the system keeps a font for each size asked (over
    /// 20 KB), and a label fitted to its key has a size of its own, so 300 keys came to 250 MB.
    private static func whole(_ size: Double) -> Double { max(1, size.rounded()) }

    /// The system font at a CSS weight (100–900): the theme's `system`, and a text's whose font the theme lacks.
    static func font(weight: Int32, size: Double) -> CTFont {
        let w: UIFont.Weight
        switch weight {
        case ..<150: w = .ultraLight
        case ..<250: w = .thin
        case ..<350: w = .light
        case ..<450: w = .regular
        case ..<550: w = .medium
        case ..<650: w = .semibold
        case ..<750: w = .bold
        case ..<850: w = .heavy
        default: w = .black
        }
        return UIFont.systemFont(ofSize: size, weight: w) as CTFont
    }

    /// One line of [text] in the theme's [face], else the system font.
    static func line(_ text: String, weight: Int32, size: Double, letterSpacing: Double, face: CTFont?) -> CTLine {
        var attrs: [NSAttributedString.Key: Any] = [.font: face ?? font(weight: weight, size: size)]
        if letterSpacing != 0 { attrs[.kern] = letterSpacing * size }
        return CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attrs))
    }
}

/// SVG path data (the icons' `d`) added to a CGPath: M L H V C S Q T A Z, absolute and relative.
enum SvgPath {
    static func add(_ d: String, to p: CGMutablePath) {
        var s = Scanner(Array(d.utf8))
        // the last curve's control point, kept apart by kind: s reflects a c's or s's alone, t a q's or t's
        var cur = CGPoint.zero, start = CGPoint.zero, cubic: CGPoint?, quad: CGPoint?
        var cmd: UInt8 = 0
        while true {
            s.skip()
            guard let ch = s.peek() else { return }
            if (ch | 0x20) >= UInt8(ascii: "a") && (ch | 0x20) <= UInt8(ascii: "z") {
                cmd = ch
                s.i += 1
            } else if cmd == 0 {
                return
            }
            let rel = cmd >= UInt8(ascii: "a")
            let base = rel ? cur : .zero
            func pt() -> CGPoint? {
                guard let x = s.number(), let y = s.number() else { return nil }
                return CGPoint(x: base.x + x, y: base.y + y)
            }
            var lastCubic: CGPoint?, lastQuad: CGPoint?
            switch cmd | 0x20 {
            case UInt8(ascii: "z"):
                p.closeSubpath()
                cur = start
                // a number after it has no command to take it: read on, it would loop
                cmd = 0
            case UInt8(ascii: "m"):
                guard let q = pt() else { return }
                p.move(to: q)
                cur = q
                start = q
                // more pairs after a move are lines
                cmd = rel ? UInt8(ascii: "l") : UInt8(ascii: "L")
            case UInt8(ascii: "l"):
                guard let q = pt() else { return }
                p.addLine(to: q)
                cur = q
            case UInt8(ascii: "h"):
                guard let x = s.number() else { return }
                cur = CGPoint(x: (rel ? cur.x : 0) + x, y: cur.y)
                p.addLine(to: cur)
            case UInt8(ascii: "v"):
                guard let y = s.number() else { return }
                cur = CGPoint(x: cur.x, y: (rel ? cur.y : 0) + y)
                p.addLine(to: cur)
            case UInt8(ascii: "c"):
                guard let c1 = pt(), let c2 = pt(), let q = pt() else { return }
                p.addCurve(to: q, control1: c1, control2: c2)
                cur = q
                lastCubic = c2
            case UInt8(ascii: "s"):
                let c1 = cubic.map { CGPoint(x: 2 * cur.x - $0.x, y: 2 * cur.y - $0.y) } ?? cur
                guard let c2 = pt(), let q = pt() else { return }
                p.addCurve(to: q, control1: c1, control2: c2)
                cur = q
                lastCubic = c2
            case UInt8(ascii: "q"):
                guard let c1 = pt(), let q = pt() else { return }
                p.addQuadCurve(to: q, control: c1)
                cur = q
                lastQuad = c1
            case UInt8(ascii: "t"):
                let c1 = quad.map { CGPoint(x: 2 * cur.x - $0.x, y: 2 * cur.y - $0.y) } ?? cur
                guard let q = pt() else { return }
                p.addQuadCurve(to: q, control: c1)
                cur = q
                lastQuad = c1
            case UInt8(ascii: "a"):
                guard let rx = s.number(), let ry = s.number(), let rot = s.number(), let large = s.flag(),
                      let sweep = s.flag(), let q = pt() else { return }
                arc(p, from: cur, to: q, rx: abs(rx), ry: abs(ry), degrees: rot, large: large, sweep: sweep)
                cur = q
            default:
                return
            }
            (cubic, quad) = (lastCubic, lastQuad)
        }
    }

    // SVG's endpoint arc as its centre form (SVG 1.1 F.6.5), drawn as a unit circle's arc under the ellipse's transform
    private static func arc(_ p: CGMutablePath, from a: CGPoint, to b: CGPoint, rx: Double, ry: Double, degrees: Double,
                            large: Bool, sweep: Bool) {
        if a == b { return }
        var rx = rx, ry = ry
        if rx == 0 || ry == 0 { p.addLine(to: b); return }
        let phi = degrees * .pi / 180
        let (cs, sn) = (cos(phi), sin(phi))
        let dx = (a.x - b.x) / 2, dy = (a.y - b.y) / 2
        let x1 = cs * dx + sn * dy, y1 = -sn * dx + cs * dy
        let l = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry)
        if l > 1 { rx *= l.squareRoot(); ry *= l.squareRoot() }
        let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1
        let den = rx * rx * y1 * y1 + ry * ry * x1 * x1
        var k = (max(0, num / den)).squareRoot()
        if large == sweep { k = -k }
        let cx1 = k * rx * y1 / ry, cy1 = -k * ry * x1 / rx
        let cx = cs * cx1 - sn * cy1 + (a.x + b.x) / 2, cy = sn * cx1 + cs * cy1 + (a.y + b.y) / 2
        func angle(_ ux: Double, _ uy: Double, _ vx: Double, _ vy: Double) -> Double { atan2(ux * vy - uy * vx, ux * vx + uy * vy) }
        let t1 = angle(1, 0, (x1 - cx1) / rx, (y1 - cy1) / ry)
        var dt = angle((x1 - cx1) / rx, (y1 - cy1) / ry, (-x1 - cx1) / rx, (-y1 - cy1) / ry)
        if !sweep && dt > 0 { dt -= 2 * .pi }
        if sweep && dt < 0 { dt += 2 * .pi }
        let m = CGAffineTransform(translationX: cx, y: cy).rotated(by: phi).scaledBy(x: rx, y: ry)
        p.addRelativeArc(center: .zero, radius: 1, startAngle: t1, delta: dt, transform: m)
    }

    private struct Scanner {
        let b: [UInt8]
        var i = 0
        init(_ b: [UInt8]) { self.b = b }

        func peek() -> UInt8? { i < b.count ? b[i] : nil }

        mutating func skip() {
            while i < b.count, b[i] == 0x20 || b[i] == 0x2C || b[i] == 0x0A || b[i] == 0x09 || b[i] == 0x0D { i += 1 }
        }

        // an arc's flag is one digit, maybe with no separator after it
        mutating func flag() -> Bool? {
            skip()
            guard let c = peek(), c == UInt8(ascii: "0") || c == UInt8(ascii: "1") else { return nil }
            i += 1
            return c == UInt8(ascii: "1")
        }

        mutating func number() -> Double? {
            skip()
            let from = i
            if i < b.count, b[i] == UInt8(ascii: "-") || b[i] == UInt8(ascii: "+") { i += 1 }
            var dot = false
            while i < b.count {
                let c = b[i]
                if c >= UInt8(ascii: "0") && c <= UInt8(ascii: "9") {
                    i += 1
                } else if c == UInt8(ascii: "."), !dot {
                    dot = true
                    i += 1
                } else if c == UInt8(ascii: "e") || c == UInt8(ascii: "E") {
                    i += 1
                    if i < b.count, b[i] == UInt8(ascii: "-") || b[i] == UInt8(ascii: "+") { i += 1 }
                } else {
                    break
                }
            }
            guard i > from else { return nil }
            return Double(String(decoding: b[from..<i], as: UTF8.self))
        }
    }
}
