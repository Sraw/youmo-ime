import CoreText
#if os(macOS)
import AppKit
typealias SystemFont = NSFont
#else
import UIKit
typealias SystemFont = UIFont
#endif

/// The scene's shapes, colours and text for Core Graphics and Core Text, which the Mac's candidate window draws with too.
extension ScenePainter {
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

    /// The system font at a CSS weight (100–900): the theme's `system`, and a text's whose font the theme lacks.
    static func font(weight: Int32, size: Double) -> CTFont {
        let w: SystemFont.Weight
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
        return SystemFont.systemFont(ofSize: size, weight: w) as CTFont
    }

    /// One line of [text] in the theme's [face], else the system font.
    static func line(_ text: String, weight: Int32, size: Double, letterSpacing: Double, face: CTFont?) -> CTLine {
        var attrs: [NSAttributedString.Key: Any] = [.font: face ?? font(weight: weight, size: size)]
        if letterSpacing != 0 { attrs[.kern] = letterSpacing * size }
        return CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attrs))
    }
}
