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

    static func named(_ name: String, side: CGFloat = side) -> UIImage? {
        let key = "\(name) \(side)"
        if let kept = made[key] { return kept }
        let out = SceneSources.shared.icons[name].map { image($0.paths.map(\.d), width: $0.vw, height: $0.vh, side: side) }
        made[key] = out
        return out
    }

    static func image(_ paths: [String], width: CGFloat = side, height: CGFloat = side, side: CGFloat = side) -> UIImage {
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

extension UIView {
    /// [content] from the top, scrolled where the keyboard is too low for it (an iPhone SE, on its side), over [foot],
    /// always in sight.
    func lay(_ content: UIView, over foot: UIView, insets: UIEdgeInsets, spacing: CGFloat) {
        let scroll = UIScrollView()
        scroll.plainInKeyboard()
        scroll.addSubview(content)
        addSubview(scroll)
        addSubview(foot)
        for v in [scroll, content, foot] { v.translatesAutoresizingMaskIntoConstraints = false }
        // no higher than it needs, the foot right under it
        let whole = scroll.heightAnchor.constraint(equalTo: content.heightAnchor)
        whole.priority = .defaultHigh
        NSLayoutConstraint.activate([
            scroll.leadingAnchor.constraint(equalTo: leadingAnchor, constant: insets.left),
            scroll.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -insets.right),
            scroll.topAnchor.constraint(equalTo: topAnchor, constant: insets.top),
            content.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            content.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
            content.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            content.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            content.widthAnchor.constraint(equalTo: scroll.frameLayoutGuide.widthAnchor),
            whole,
            foot.leadingAnchor.constraint(equalTo: leadingAnchor, constant: insets.left),
            foot.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -insets.right),
            foot.topAnchor.constraint(equalTo: scroll.bottomAnchor, constant: spacing),
            foot.bottomAnchor.constraint(lessThanOrEqualTo: bottomAnchor, constant: -insets.bottom),
        ])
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
