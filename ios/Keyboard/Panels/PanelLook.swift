import UIKit

/// The theme's colours by name, for the views over the keys and the bar.
struct PanelLook: Equatable {
    var colors: [String: UInt32] = [:]
    var theme = ThemeLooks()

    func color(_ name: String, _ fallback: UIColor, fade: CGFloat = 1) -> UIColor {
        let c = colors[name].map { UIColor(argb: $0) } ?? fallback
        return fade == 1 ? c : c.withAlphaComponent(c.cgColor.alpha * fade)
    }

    var text: UIColor { color("keyText", .label) }
    var quiet: UIColor { color("altKeyText", .secondaryLabel) }
    var divider: UIColor { theme.shell?.divider.map { UIColor(argb: $0) } ?? color("divider", .separator) }
    var accent: UIColor { color("accentKey", .tintColor) }
}

/// What the theme writes for the bar and the panels besides its colours, in the scenes on, and its icons.
struct ThemeLooks: Equatable {
    var bar: SceneBarLook?
    var shell: SceneShellLook?
    /// The emoji page's categories.
    var tabs: ScenePickerLook?
    // weak: another theme's files are read once the last one's are let go
    weak var files: ThemeFiles?

    static func == (a: ThemeLooks, b: ThemeLooks) -> Bool {
        a.files === b.files && a.bar == b.bar && a.shell == b.shell && a.tabs == b.tabs
    }

    /// The categories' look where the theme writes some of it.
    var ownTabs: ScenePickerLook? { tabs.flatMap { $0.written ? $0 : nil } }

    func replaces(_ name: String) -> Bool { files.map { $0.raster(name) != nil || $0.svg(name) != nil } ?? false }

    /// The theme's icon of this [name], else the app's: tinted by the view that shows it, but where it has colours of its
    /// own, among which [tint] is drawn.
    func icon(_ name: String, side: CGFloat = PanelIcon.side, tint: UIColor) -> UIImage? {
        let square = UIGraphicsImageRenderer(size: CGSize(width: side, height: side))
        if let (image, size) = files?.raster(name).flatMap({ files?.fitted($0) }), size.width > 0, size.height > 0 {
            let s = side / max(size.width, size.height)
            let at = CGRect(x: (side - size.width * s) / 2, y: (side - size.height * s) / 2, width: size.width * s, height: size.height * s)
            return square.image { _ in UIImage(cgImage: image).draw(in: at) }
                .withRenderingMode(shell?.tintedIcons.contains(name) == true ? .alwaysTemplate : .alwaysOriginal)
        }
        guard let svg = files?.svg(name), svg.box.width > 0, svg.box.height > 0 else { return PanelIcon.named(name, side: side) }
        let s = side / max(svg.box.width, svg.box.height)
        return square.image { r in
            let c = r.cgContext
            c.translateBy(x: (side - svg.box.width * s) / 2, y: (side - svg.box.height * s) / 2)
            c.scaleBy(x: s, y: s)
            c.translateBy(x: -svg.box.minX, y: -svg.box.minY)
            for p in svg.paths {
                c.setAlpha(p.alpha)
                c.setFillColor(p.color.map(ScenePainter.color) ?? tint.cgColor)
                c.addPath(p.path)
                c.fillPath(using: p.evenOdd ? .evenOdd : .winding)
            }
        }.withRenderingMode(svg.paths.contains { $0.color != nil } ? .alwaysOriginal : .alwaysTemplate)
    }
}

/// A theme's corners in points: top left, top right, bottom right, bottom left, each half the height at most.
enum Corners {
    static func path(_ r: CGRect, _ radii: [Double]) -> CGPath {
        let most = max(0, min(r.width, r.height) / 2)
        let c = (0..<4).map { radii.indices.contains($0) ? min(CGFloat(radii[$0]), most) : 0 }
        let p = CGMutablePath()
        p.move(to: CGPoint(x: r.minX + c[0], y: r.minY))
        let round = [(CGPoint(x: r.maxX, y: r.minY), CGPoint(x: r.maxX, y: r.maxY), c[1]), (CGPoint(x: r.maxX, y: r.maxY), CGPoint(x: r.minX, y: r.maxY), c[2]),
                     (CGPoint(x: r.minX, y: r.maxY), CGPoint(x: r.minX, y: r.minY), c[3]), (CGPoint(x: r.minX, y: r.minY), CGPoint(x: r.maxX, y: r.minY), c[0])]
        for (corner, next, radius) in round { p.addArc(tangent1End: corner, tangent2End: next, radius: radius) }
        p.closeSubpath()
        return p
    }

    /// Those of a view as large as it is now; none written: [own].
    static func set(_ v: UIView, _ radii: [Double]?, own: CGFloat) {
        let most = radii?.max() ?? 0
        v.layer.cornerRadius = radii == nil ? own : max(0, min(CGFloat(most), min(v.bounds.width, v.bounds.height) / 2))
        // one radius for a layer: a square corner is left out
        let masks: [CACornerMask] = [.layerMinXMinYCorner, .layerMaxXMinYCorner, .layerMaxXMaxYCorner, .layerMinXMaxYCorner]
        v.layer.maskedCorners = CACornerMask(masks.enumerated().filter { i, _ in radii.map { $0[i] > 0 } ?? true }.map(\.element))
    }
}

extension UIFont {
    /// Words to read in a panel, as large as the system's text size asks, up to where a panel over the keys still holds them.
    /// The keys, the code row and the candidates have their own sizes.
    static func panel(_ size: CGFloat, _ weight: Weight = .regular, _ traits: UITraitCollection? = panelTraits) -> UIFont {
        .systemFont(ofSize: min(max(UIFontMetrics.default.scaledValue(for: size, compatibleWith: traits), size), size * 1.45), weight: weight)
    }

    #if DEBUG
    /// A test's text size; none: the system's.
    static var panelTraits: UITraitCollection?
    #else
    static let panelTraits: UITraitCollection? = nil
    #endif
}

/// A button of the bar or beside the keys, on the ground a theme gives it: over its room with corners, else a circle in the
/// middle (Android's ToolButton).
final class ToolButton: UIButton {
    struct Ground: Equatable {
        var fill: UInt32?
        var pressed: UInt32?
        var radius: [Double]?
        /// The toolbar over the empty code row too is taller than its buttons are drawn.
        var most = CGFloat.greatestFiniteMagnitude
    }

    var ground = Ground() {
        didSet {
            guard ground != oldValue else { return }
            paint()
            setNeedsLayout()
        }
    }
    private let under = CAShapeLayer(), over = CAShapeLayer()

    override var isHighlighted: Bool { didSet { paint() } }

    private func paint() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        if under.superlayer == nil, ground.fill != nil || ground.pressed != nil {
            layer.insertSublayer(under, at: 0)
            layer.insertSublayer(over, above: under)
        }
        under.fillColor = ground.fill.map { ScenePainter.color($0) }
        over.fillColor = isHighlighted ? ground.pressed.map { ScenePainter.color($0) } : nil
        CATransaction.commit()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard under.superlayer != nil else { return }
        var r = bounds.inset(by: contentEdgeInsets)
        r = r.insetBy(dx: 0, dy: max(0, (r.height - ground.most) / 2))
        let side = min(r.width, r.height)
        let path = ground.radius.map { Corners.path(r, $0) }
            ?? CGPath(ellipseIn: CGRect(x: r.midX - side / 2, y: r.midY - side / 2, width: side, height: side), transform: nil)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for l in [under, over] { l.path = path }
        CATransaction.commit()
    }
}

extension ToolButton.Ground {
    /// A toolbar button's, [lit] or not.
    init(_ s: SceneShellLook?, lit: Bool, most: CGFloat) {
        self.init(fill: lit ? s?.toolOnFill : s?.toolFill, pressed: s?.toolPressed, radius: s?.toolRadius, most: most)
    }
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
        let scroll = ButtonScroll()
        scroll.plainInKeyboard()
        scroll.addSubview(content)
        addSubview(scroll)
        addSubview(foot)
        for v in [scroll, content, foot] { v.translatesAutoresizingMaskIntoConstraints = false }
        // no higher than it needs, the foot right under it; gives way before the foot's own height does
        let whole = scroll.heightAnchor.constraint(equalTo: content.heightAnchor)
        whole.priority = .defaultHigh - 1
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

/// Scrolled by a finger that comes down on a button too, which UIKit leaves to the button: buttons cover these.
final class ButtonScroll: UIScrollView {
    override func touchesShouldCancel(in view: UIView) -> Bool { true }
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
