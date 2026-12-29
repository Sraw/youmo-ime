import UIKit

/// A candidate as the bar draws it, Android's CandidateItemUi and ReadingSpan: its characters at 候选字号, the word's
/// pinyin over them as one line (ReadingLine; 拼音, the bar a line taller) or upright beside it (注音, ˊˇˋ by the last symbol, ˙ over the
/// first); with 候选词注音 off a rare character's reading is small over it, in the bar's height; the first on its block.
final class CandidateFace: UIButton {
    struct Look: Equatable {
        var size: CGFloat = 20
        var color: UIColor = .label
        var readingColor: UIColor = .secondaryLabel
        /// CandidateReading: Off, Pinyin, Zhuyin.
        var reading = "Off"
        /// The theme's font at [size], weight and all; nil: the system's.
        var font: UIFont?
        var fill: UIColor?
        /// Over the fill while pressed; nil: the word dims.
        var pressed: UIColor?
        var radius: [Double] = []
        /// Of the fill: top, right, bottom, left.
        var inset: [Double] = []
        /// Beside the words: left, right.
        var padding: [CGFloat] = [0, 0]
        /// Before the word: its number or a dot.
        var label = ""
        var labelColor: UIColor = .secondaryLabel
    }

    private var words: CandidateWords
    var look: Look { words.look }
    private lazy var ownWidth = words.width
    // of its words now; as laid out for but where they changed with time
    private lazy var drawnWidth = words.width
    private let blockLayer = CAShapeLayer(), pressLayer = CAShapeLayer()
    /// The fill goes on this far past the word, under the hint beside it.
    var reach: CGFloat = 0

    /// [readings]: one a character, or none. [words] narrower than drawn are drawn smaller.
    init(_ words: CandidateWords, said: String) {
        self.words = words
        super.init(frame: .zero)
        backgroundColor = .clear
        contentMode = .redraw
        accessibilityLabel = said
        showBlock()
    }

    convenience init(_ text: String, readings: [String], look: Look) {
        self.init(CandidateWords(text, readings: readings, look: look), said: text)
    }

    /// The same word as [look] has it.
    func relook(_ look: Look) {
        words = words.looking(look)
        (ownWidth, drawnWidth) = (words.width, words.width)
        showBlock()
        invalidateIntrinsicContentSize()
        setNeedsLayout()
        setNeedsDisplay()
    }

    /// Its text is another, in the same room: drawn smaller where it has not enough.
    func turn(_ words: CandidateWords, said: String) {
        // the room is what it was listed with
        _ = ownWidth
        self.words = words
        drawnWidth = words.width
        accessibilityLabel = said
        setNeedsDisplay()
    }

    private func showBlock() {
        [blockLayer, pressLayer].forEach { $0.removeFromSuperlayer() }
        guard look.fill != nil || look.pressed != nil else { return }
        blockLayer.fillColor = look.fill?.cgColor
        pressLayer.fillColor = look.pressed?.cgColor
        pressLayer.isHidden = true
        layer.addSublayer(blockLayer)
        layer.addSublayer(pressLayer)
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override var isHighlighted: Bool {
        didSet {
            guard look.pressed != nil else { return alpha = isHighlighted ? 0.4 : 1 }
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            pressLayer.isHidden = !isHighlighted
            CATransaction.commit()
        }
    }

    override var intrinsicContentSize: CGSize { CGSize(width: ownWidth, height: UIView.noIntrinsicMetric) }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard blockLayer.superlayer != nil, look.inset.count == 4 else { return }
        let inset = look.inset.map { CGFloat($0) }
        let r = CGRect(x: inset[3], y: inset[0], width: bounds.width + reach - inset[1] - inset[3], height: bounds.height - inset[0] - inset[2])
        let path = Corners.path(r, look.radius)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for l in [blockLayer, pressLayer] { l.path = path }
        CATransaction.commit()
    }

    override func draw(_ rect: CGRect) {
        guard bounds.width < drawnWidth - 0.5, let c = UIGraphicsGetCurrentContext() else { return words.draw(in: bounds) }
        let fit = bounds.width / drawnWidth
        c.translateBy(x: 0, y: bounds.midY)
        c.scaleBy(x: fit, y: fit)
        words.draw(in: CGRect(x: 0, y: -bounds.height / 2, width: drawnWidth, height: bounds.height))
    }
}

/// A [CandidateFace]'s characters and readings, measured without a view.
struct CandidateWords {
    let look: CandidateFace.Look
    private let text: String
    private let readings: [String]

    // bar_layout's READING_SCALE, READING_LINE and HINT_FLOOR_SP; ReadingSpan's columns
    private static let readingScale: CGFloat = 0.5, readingLine: CGFloat = 0.6, hintFloor: CGFloat = 7
    private static let columnGap: CGFloat = 0.25, columnRoom: CGFloat = 1.5, toneRaise: CGFloat = 0.75
    private static let tones: Set<Character> = ["ˊ", "ˇ", "ˋ"], neutral: Character = "˙"
    private static let separator: Character = "/", more: Character = "…"

    init(_ text: String, readings: [String], look: CandidateFace.Look) {
        self.text = text
        self.readings = readings.count == text.count ? readings : []
        self.look = look
    }

    func looking(_ look: CandidateFace.Look) -> CandidateWords { CandidateWords(text, readings: readings, look: look) }

    /// Of [width], its label.
    var labelWidth: CGFloat { leadWidth }

    /// The word alone, its readings counted, without its label and padding.
    var wordWidth: CGFloat { width - leadWidth - sides }

    /// Its first [units] (UTF-16) and "…".
    func cut(_ units: Int) -> CandidateWords {
        let kept = String(text.utf16.prefix(units)) ?? text
        return CandidateWords(kept + "…", readings: readings.isEmpty ? [] : readings.prefix(kept.count) + [""], look: look)
    }

    /// The word's width up to each UTF-16 unit, a character's inner ones as its end.
    var starts: [Double] {
        var plain = look
        (plain.label, plain.padding) = ("", [0, 0])
        var out = [0.0]
        var kept = ""
        for (i, c) in text.enumerated() {
            kept.append(c)
            let w = CandidateWords(kept, readings: Array(readings.prefix(i + 1)), look: plain).width
            out += Array(repeating: Double(w), count: c.utf16.count)
        }
        return out
    }

    private var font: UIFont { look.font ?? .systemFont(ofSize: look.size) }
    private var small: UIFont { .systemFont(ofSize: look.size * Self.readingScale) }
    private var zhuyin: Bool { look.reading == "Zhuyin" && !readings.isEmpty }
    // pinyin's, or a hint's over the characters
    private var over: Bool { !readings.isEmpty && !zhuyin }
    private var sides: CGFloat { look.padding[0] + look.padding[1] }
    private var lead: String { look.label.isEmpty ? "" : look.label + " " }
    private var leadWidth: CGFloat { lead.isEmpty ? 0 : (lead as NSString).size(withAttributes: [.font: font]).width }

    private var cells: [(char: String, reading: String)] {
        text.enumerated().map { (String($0.element), readings.isEmpty ? "" : readings[$0.offset]) }
    }

    var width: CGFloat {
        (over ? pinyinLine(look.size * Self.readingScale).width : cells.reduce(0) { $0 + width($1.char, $1.reading) }) + leadWidth + sides
    }

    /// The word laid out under its pinyin at [size] (ReadingLine): its width, each character's left and each reading's.
    private func pinyinLine(_ size: CGFloat) -> (width: CGFloat, chars: [CGFloat], readings: [CGFloat?]) {
        let f = font, p = UIFont.systemFont(ofSize: size)
        let advances = cells.map { ($0.char as NSString).size(withAttributes: [.font: f]).width }
        let widths = cells.map { $0.reading.isEmpty ? 0 : ($0.reading as NSString).size(withAttributes: [.font: p]).width }
        let placed = ReadingLine.place(advances, widths, gap: ReadingLine.gap * size)
        var x = placed.textLeft
        let chars = advances.map { a -> CGFloat in
            defer { x += a }
            return x
        }
        return (placed.width, chars, placed.lefts)
    }

    private func width(_ char: String, _ reading: String) -> CGFloat {
        let w = (char as NSString).size(withAttributes: [.font: font]).width
        if reading.isEmpty { return w }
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

    func draw(in bounds: CGRect) {
        let f = font
        // pinyin's line over the characters is the bar's own; a hint's is in its height
        let line = look.reading == "Pinyin" ? (look.size * Self.readingLine).rounded() : 0
        let baseline = bounds.minY + line + (bounds.height - line - f.lineHeight) / 2 + f.ascender
        let plain: [NSAttributedString.Key: Any] = [.font: f, .foregroundColor: look.color]
        let charTop = baseline - f.ascender
        let from = look.padding[0] + leadWidth
        let label = { (x: CGFloat) in
            (lead as NSString).draw(at: CGPoint(x: x - leadWidth, y: charTop), withAttributes: [.font: f, .foregroundColor: look.labelColor])
        }
        if over {
            // a hint as large as the room over the characters takes, its floor at least
            let hint = line == 0
            let size = hint ? min(max((charTop - bounds.minY) / Self.readingLine, Self.hintFloor), look.size * Self.readingScale)
                : look.size * Self.readingScale
            let laid = pinyinLine(size)
            let left = from + max(0, (bounds.width - leadWidth - sides - laid.width) / 2)
            label(left)
            let p = UIFont.systemFont(ofSize: size)
            // in the line over the characters, or what room a hint has
            let top = hint ? max(charTop - p.lineHeight, bounds.minY) : charTop - p.lineHeight
            for (i, (char, reading)) in cells.enumerated() {
                (char as NSString).draw(at: CGPoint(x: left + laid.chars[i], y: charTop), withAttributes: plain)
                if let r = laid.readings[i] {
                    (reading as NSString).draw(at: CGPoint(x: left + r, y: top), withAttributes: [.font: p, .foregroundColor: look.readingColor])
                }
            }
            return
        }
        // in the middle of a place wider than it
        var x = from + max(0, (bounds.width - width) / 2)
        label(x)
        for (char, reading) in cells {
            let w = (char as NSString).size(withAttributes: [.font: f]).width
            (char as NSString).draw(at: CGPoint(x: x, y: charTop), withAttributes: plain)
            if zhuyin, !reading.isEmpty { drawColumns(reading, left: x + w, faceTop: charTop, faceHeight: f.lineHeight) }
            x += width(char, reading)
        }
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
