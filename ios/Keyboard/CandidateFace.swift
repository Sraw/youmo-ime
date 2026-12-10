import UIKit

/// A candidate as the bar draws it, Android's CandidateItemUi and ReadingSpan: its characters at 候选字号, each one's
/// reading over it (拼音, the bar a line taller) or upright beside it (注音, ˊˇˋ by the last symbol, ˙ over the
/// first); with 候选词注音 off a rare character's reading is small over it, in the bar's height; the first on its block.
final class CandidateFace: UIButton {
    struct Look: Equatable {
        var size: CGFloat = 20
        var color: UIColor = .label
        var readingColor: UIColor = .secondaryLabel
        /// CandidateReading: Off, Pinyin, Zhuyin.
        var reading = "Off"
        var block: FirstBlock?
    }

    private let text: String
    private let readings: [String]
    private let look: Look
    private let blockLayer = CAShapeLayer()

    // bar_layout's READING_SCALE, READING_LINE and HINT_FLOOR_SP; ReadingSpan's columns
    private static let readingScale: CGFloat = 0.5, readingLine: CGFloat = 0.6, hintFloor: CGFloat = 7
    private static let columnGap: CGFloat = 0.25, columnRoom: CGFloat = 1.5, toneRaise: CGFloat = 0.75
    private static let tones: Set<Character> = ["ˊ", "ˇ", "ˋ"], neutral: Character = "˙"
    private static let separator: Character = "/", more: Character = "…"

    /// [readings]: one a character, or none.
    init(_ text: String, readings: [String], look: Look) {
        self.text = text
        self.readings = readings.count == text.count ? readings : []
        self.look = look
        super.init(frame: .zero)
        backgroundColor = .clear
        contentMode = .redraw
        accessibilityLabel = text
        if let b = look.block {
            blockLayer.fillColor = UIColor(argb: b.fill).cgColor
            layer.addSublayer(blockLayer)
        }
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override var isHighlighted: Bool {
        didSet { alpha = isHighlighted ? 0.4 : 1 }
    }

    private var font: UIFont { .systemFont(ofSize: look.size) }
    private var small: UIFont { .systemFont(ofSize: look.size * Self.readingScale) }
    private var zhuyin: Bool { look.reading == "Zhuyin" && !readings.isEmpty }
    // pinyin's, or a hint's over the characters
    private var over: Bool { !readings.isEmpty && !zhuyin }
    // bar_layout padding_dp: the block's room beside the words
    private var padding: CGFloat { look.block == nil ? 0 : min((0.45 * look.size).rounded(), 10) }

    private var cells: [(char: String, reading: String)] {
        text.enumerated().map { (String($0.element), readings.isEmpty ? "" : readings[$0.offset]) }
    }

    override var intrinsicContentSize: CGSize {
        CGSize(width: cells.reduce(0) { $0 + width($1.char, $1.reading) } + 2 * padding, height: UIView.noIntrinsicMetric)
    }

    private func width(_ char: String, _ reading: String) -> CGFloat {
        let w = (char as NSString).size(withAttributes: [.font: font]).width
        if reading.isEmpty { return w }
        if !zhuyin { return max(w, (reading as NSString).size(withAttributes: [.font: small]).width) }
        let (columns, more) = Self.columns(reading)
        let column = columnWidth
        return w + column * CGFloat(columns.count) + column * Self.columnGap * CGFloat(columns.count - 1)
            + (more ? ("⋮" as NSString).size(withAttributes: [.font: small]).width : 0)
    }

    private var columnWidth: CGFloat { ("ㄅ" as NSString).size(withAttributes: [.font: small]).width * Self.columnRoom }

    private static func columns(_ reading: String) -> ([Substring], Bool) {
        let more = reading.last == Self.more && reading.contains(Self.separator)
        return ((more ? reading.dropLast() : Substring(reading)).split(separator: Self.separator), more)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard let b = look.block, b.inset.count == 4, b.radius.count == 4 else { return }
        let r = CGRect(x: CGFloat(b.inset[3]), y: CGFloat(b.inset[0]), width: bounds.width - CGFloat(b.inset[1] + b.inset[3]),
                       height: bounds.height - CGFloat(b.inset[0] + b.inset[2]))
        let corner = b.half ? r.height / 2 : CGFloat(b.radius[0])
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        blockLayer.path = UIBezierPath(roundedRect: r, cornerRadius: corner).cgPath
        CATransaction.commit()
    }

    override func draw(_ rect: CGRect) {
        let f = font
        // pinyin's line over the characters is the bar's own; a hint's is in its height
        let line = look.reading == "Pinyin" ? (look.size * Self.readingLine).rounded() : 0
        let baseline = line + (bounds.height - line - f.lineHeight) / 2 + f.ascender
        let plain: [NSAttributedString.Key: Any] = [.font: f, .foregroundColor: look.color]
        var x = padding
        for (char, reading) in cells {
            let w = (char as NSString).size(withAttributes: [.font: f]).width
            let cell = width(char, reading)
            if zhuyin, !reading.isEmpty {
                (char as NSString).draw(at: CGPoint(x: x, y: baseline - f.ascender), withAttributes: plain)
                drawColumns(reading, left: x + w, faceTop: baseline - f.ascender, faceHeight: f.lineHeight)
            } else {
                (char as NSString).draw(at: CGPoint(x: x + (cell - w) / 2, y: baseline - f.ascender), withAttributes: plain)
                if !reading.isEmpty { drawOver(reading, center: x + cell / 2, charTop: baseline - f.ascender, hint: line == 0) }
            }
            x += cell
        }
    }

    private func drawOver(_ reading: String, center: CGFloat, charTop: CGFloat, hint: Bool) {
        // a hint as large as the room over the characters takes, its floor at least
        let size = hint ? min(max(charTop / Self.readingLine, Self.hintFloor), look.size * Self.readingScale)
            : look.size * Self.readingScale
        let p = UIFont.systemFont(ofSize: size)
        let w = (reading as NSString).size(withAttributes: [.font: p]).width
        // in the line over the characters, or what room a hint has
        let top = charTop - p.lineHeight
        (reading as NSString).draw(at: CGPoint(x: center - w / 2, y: hint ? max(top, 0) : top),
                                   withAttributes: [.font: p, .foregroundColor: look.readingColor])
    }

    private func drawColumns(_ reading: String, left: CGFloat, faceTop: CGFloat, faceHeight: CGFloat) {
        let (columns, more) = Self.columns(reading)
        let longest = columns.map { c in c.filter { !Self.tones.contains($0) }.count }.max() ?? 0
        guard longest > 0 else { return }
        // each symbol no larger than half the character, all of one size: that of the longest
        let p = UIFont.systemFont(ofSize: min(look.size * Self.readingScale, faceHeight / CGFloat(longest)))
        let attrs: [NSAttributedString.Key: Any] = [.font: p, .foregroundColor: look.readingColor]
        let column = columnWidth
        var x = left
        for c in columns {
            let tone = c.first { Self.tones.contains($0) }
            let neutral = c.first == Self.neutral
            let body = c.filter { !Self.tones.contains($0) && $0 != Self.neutral }
            guard !body.isEmpty else { continue }
            let step = p.lineHeight
            var y = faceTop + (faceHeight - step * CGFloat(body.count + (neutral ? 1 : 0))) / 2
            if neutral {
                (String(Self.neutral) as NSString).draw(at: CGPoint(x: x, y: y), withAttributes: attrs)
                y += step
            }
            for s in body {
                (String(s) as NSString).draw(at: CGPoint(x: x, y: y), withAttributes: attrs)
                y += step
            }
            if let tone, let last = body.last {
                let lastWidth = (String(last) as NSString).size(withAttributes: [.font: p]).width
                (String(tone) as NSString).draw(at: CGPoint(x: x + lastWidth, y: y - step * Self.toneRaise),
                                                withAttributes: attrs)
            }
            x += column * (1 + Self.columnGap)
        }
        if more {
            ("⋮" as NSString).draw(at: CGPoint(x: x - column * Self.columnGap, y: faceTop + (faceHeight - p.lineHeight) / 2),
                                   withAttributes: [.font: small, .foregroundColor: look.readingColor])
        }
    }
}
