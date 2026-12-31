import AppKit
import CoreText

/// The iPhone's painter's shapes, colours and fonts, without its layers.
enum ScenePainter {}

/// The candidate window's ops straight into a context whose y goes down. Text is Core Text's, as an emoji has no
/// outline to fill.
enum WindowPainter {
    static func draw(_ ops: [Op], in g: CGContext) {
        for op in ops {
            switch op {
            case let .fill(shape, color, less):
                g.addPath(ScenePainter.path(shape))
                if let less { g.addPath(ScenePainter.path(less)) }
                g.setFillColor(ScenePainter.color(color))
                g.fillPath(using: less == nil ? .winding : .evenOdd)
            case let .stroke(shape, width, color):
                g.addPath(ScenePainter.path(shape))
                g.setStrokeColor(ScenePainter.color(color))
                g.setLineWidth(width)
                g.strokePath()
            case let .shadow(shape, blur, color):
                shadow(ScenePainter.path(shape), blur, color, in: g)
            case let .text(t):
                g.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
                g.textPosition = CGPoint(x: t.x, y: t.baseline)
                CTLineDraw(line(t.text, weight: t.weight, size: t.size, letterSpacing: t.letterSpacing, color: t.color), g)
            // a keyboard theme's: `board`'s candidate window makes none
            case .gradient, .nineSlice, .picture, .innerShadow, .ripple, .icon, .sticker: assertionFailure("\(op)")
            }
        }
    }

    static func size(_ text: String, weight: Int32, size: Double) -> MacSize {
        let l = line(text, weight: weight, size: size, letterSpacing: 0, color: 0xFF00_0000)
        var up: CGFloat = 0, down: CGFloat = 0
        let advance = CTLineGetTypographicBounds(l, &up, &down, nil)
        let ink = CTLineGetBoundsWithOptions(l, .useGlyphPathBounds)
        return MacSize(advance: advance, inkLeft: ink.minX, inkTop: -ink.maxY, inkRight: ink.maxX, inkBottom: -ink.minY, top: -up, bottom: down)
    }

    private static func line(_ text: String, weight: Int32, size: Double, letterSpacing: Double, color: Argb) -> CTLine {
        var with: [NSAttributedString.Key: Any] = [
            .font: ScenePainter.font(weight: weight, size: size),
            NSAttributedString.Key(kCTForegroundColorAttributeName as String): ScenePainter.color(color),
        ]
        if letterSpacing != 0 { with[.kern] = letterSpacing * size }
        return CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: with))
    }

    // around the shape alone: Core Graphics casts it from something drawn, which a see-through paper would show
    private static func shadow(_ path: CGPath, _ blur: Double, _ color: Argb, in g: CGContext) {
        g.saveGState()
        g.addRect(g.boundingBoxOfClipPath)
        g.addPath(path)
        g.clip(using: .evenOdd)
        // in the context's own units, which no transform of it changes
        g.setShadow(offset: .zero, blur: 2 * ScenePainter.sigma(blur) * hypot(g.ctm.a, g.ctm.b), color: ScenePainter.color(color))
        g.setFillColor(ScenePainter.color(0xFF00_0000))
        g.addPath(path)
        g.fillPath()
        g.restoreGState()
    }
}

/// The painter's own measures, for the engine's layout.
final class PainterMeasure: MacMeasure, @unchecked Sendable {
    private struct Key: Hashable {
        let text: String, weight: Int32, size: Double
    }
    // most of a window is on the next one too
    private var known: [Key: MacSize] = [:]
    // some thirty windows' worth
    private static let most = 1000

    /// On the main thread, as the shell alone asks for a layout.
    func size(text: String, font _: String, weight: Int32, size: Double) -> MacSize {
        let key = Key(text: text, weight: weight, size: size)
        if let known = known[key] { return known }
        if known.count >= Self.most { known.removeAll(keepingCapacity: true) }
        let one = WindowPainter.size(text, weight: weight, size: size)
        known[key] = one
        return one
    }
}
