import UIKit

/// The keyboard's place when it cannot type ([KeyboardGate]): what is missing, how to fix it, and a way to another
/// keyboard, as Android's PackGateView.
final class GateView: UIView {
    private let title = UILabel()
    private let hint = UILabel()
    let switchButton = UIButton(type: .system)

    var gate: KeyboardGate? {
        didSet {
            isHidden = gate == nil
            title.text = gate?.title
            hint.text = gate?.hint
        }
    }

    #if DEBUG
    /// The tests' engine count ([CandidateBar.opened]), on the title while the bar is hidden.
    var opened: String? {
        didSet { title.accessibilityValue = opened }
    }
    #endif

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = .secondarySystemBackground
        title.font = .boldSystemFont(ofSize: 18)
        hint.font = .systemFont(ofSize: 14)
        hint.textColor = .secondaryLabel
        for l in [title, hint] {
            l.numberOfLines = 0
            l.textAlignment = .center
        }
        title.accessibilityIdentifier = "gateTitle"
        hint.accessibilityIdentifier = "gateHint"
        var c = UIButton.Configuration.filled()
        c.title = KeyboardGate.switchLabel
        c.cornerStyle = .medium
        switchButton.configuration = c
        switchButton.accessibilityIdentifier = "gateSwitch"
        let column = UIStackView(arrangedSubviews: [title, hint, switchButton])
        column.axis = .vertical
        column.alignment = .center
        column.spacing = 12
        column.setCustomSpacing(20, after: hint)
        column.translatesAutoresizingMaskIntoConstraints = false
        addSubview(column)
        NSLayoutConstraint.activate([
            column.centerYAnchor.constraint(equalTo: centerYAnchor),
            column.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 24),
            column.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -24),
            switchButton.heightAnchor.constraint(greaterThanOrEqualToConstant: 44),
        ])
        isHidden = true
    }

    required init?(coder: NSCoder) { fatalError("made in code") }
}
