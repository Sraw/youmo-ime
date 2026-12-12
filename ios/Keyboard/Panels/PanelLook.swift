import UIKit

/// The theme's colours by name, for the views over the keys and the bar.
struct PanelLook: Equatable {
    var colors: [String: UInt32] = [:]

    func color(_ name: String, _ fallback: UIColor, fade: CGFloat = 1) -> UIColor {
        let c = colors[name].map { UIColor(argb: $0) } ?? fallback
        return fade == 1 ? c : c.withAlphaComponent(c.cgColor.alpha * fade)
    }

    var text: UIColor { color("keyText", .label) }
    var quiet: UIColor { color("altKeyText", .secondaryLabel) }
    var accent: UIColor { color("accentKey", .tintColor) }
}

enum PanelIcon {
    static let side: CGFloat = 24

    /// One of the engine's icons, tinted by the view that shows it.
    // each drawn once: the toolbar asks again at each layout, ⋯'s panel at each opening (template images, a few KB each)
    private static var made: [String: UIImage] = [:]

    static func named(_ name: String) -> UIImage? {
        if let kept = made[name] { return kept }
        let out = SceneSources.shared.icons[name].map { image($0.paths.map(\.d), width: $0.vw, height: $0.vh) }
        made[name] = out
        return out
    }

    static func image(_ paths: [String], width: CGFloat = side, height: CGFloat = side) -> UIImage {
        let scale = side / max(width, height)
        return UIGraphicsImageRenderer(size: CGSize(width: side, height: side)).image { c in
            c.cgContext.translateBy(x: (side - width * scale) / 2, y: (side - height * scale) / 2)
            c.cgContext.scaleBy(x: scale, y: scale)
            for d in paths {
                let p = CGMutablePath()
                SvgPath.add(d, to: p)
                c.cgContext.addPath(p)
                c.cgContext.fillPath()
            }
        }.withRenderingMode(.alwaysTemplate)
    }
}

extension UIScrollView {
    /// As the keys: no delay, no system shade at its edges.
    func plainInKeyboard() {
        showsHorizontalScrollIndicator = false
        delaysContentTouches = false
        if #available(iOS 26, *) {
            for edge in [topEdgeEffect, bottomEdgeEffect, leftEdgeEffect, rightEdgeEffect] { edge.isHidden = true }
        }
    }
}
