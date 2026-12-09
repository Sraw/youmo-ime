import UIKit

/// The tests' count of what UIKit tells the keyboard of its field, on a label they read (`will 1 did 1 selection 0`):
/// whether a field tells of the keyboard's writes and of the app's own changes decides what English may trust.
final class FieldNewsProbe {
    enum News {
        case will, did, selection
    }

    #if DEBUG
    private var counts: [News: Int] = [:]
    private let label = UILabel()
    #endif

    func attach(to view: UIView) {
        #if DEBUG
        // nearly transparent, not hidden: hidden views leave the accessibility tree
        label.alpha = 0.02
        label.font = .systemFont(ofSize: 2)
        label.frame = CGRect(x: 0, y: 0, width: 4, height: 4)
        label.accessibilityIdentifier = "fieldNews"
        view.addSubview(label)
        show()
        #endif
    }

    func count(_ news: News) {
        #if DEBUG
        counts[news, default: 0] += 1
        show()
        #endif
    }

    #if DEBUG
    private func show() {
        label.text = "will \(counts[.will, default: 0]) did \(counts[.did, default: 0]) selection \(counts[.selection, default: 0])"
        label.accessibilityLabel = label.text
    }
    #endif
}
