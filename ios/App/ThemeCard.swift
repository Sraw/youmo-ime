import SwiftUI

/// A theme's letters as the keyboard draws them, shown small.
struct ThemeCard: UIViewRepresentable {
    let source: ThemeSource?

    func makeUIView(context: Context) -> ThemeCardView { ThemeCardView(drawGuard: ThemeCardView.drawGuard) }

    func updateUIView(_ view: ThemeCardView, context: Context) { view.show(source) }
}

final class ThemeCardView: UIView {
    /// A theme that ended the app as its card was drawn is not drawn again, so that the page is there to delete it.
    static let drawGuard: ThemeGuard? = {
        let dir = try? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
        return dir.map { ThemeGuard.cards(home: $0.path) }
    }()

    private let drawGuard: ThemeGuard?
    private let keys = CALayer()
    private var shown: ThemeSource?

    init(drawGuard: ThemeGuard?) {
        self.drawGuard = drawGuard
        super.init(frame: .zero)
        keys.anchorPoint = .zero
        keys.bounds = CGRect(origin: .zero, size: ThemeDrawing.size)
        layer.addSublayer(keys)
        isUserInteractionEnabled = false
        clipsToBounds = true
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func layoutSubviews() {
        super.layoutSubviews()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        keys.position = .zero
        let k = bounds.width / ThemeDrawing.size.width
        keys.setAffineTransform(CGAffineTransform(scaleX: k, y: k))
        CATransaction.commit()
    }

    /// Whether the card has its keys.
    var isDrawn: Bool { keys.sublayers?.isEmpty == false }

    func show(_ source: ThemeSource?) {
        guard source != shown else { return }
        shown = source
        keys.sublayers = nil
        keys.backgroundColor = nil
        guard let source else { return }
        if let key = source.key {
            if drawGuard?.stopped(key: key) == true { return }
            _ = drawGuard?.begin(key: key, landscape: false)
        }
        // fonts and images are read here, none of them later
        do {
            try ThemeDrawing(source).draw("qwerty", to: keys)
        } catch {
            Shared.log.error("theme card: \(String(describing: error), privacy: .private)")
            Journal.error("theme card not drawn", error)
        }
        if source.key != nil { drawGuard?.drew() }
    }
}
