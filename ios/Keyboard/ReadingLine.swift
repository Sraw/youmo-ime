import CoreGraphics

/// ime-core's ReadingLine: a word's pinyin over its characters as one line, the characters side by side as the font
/// sets them, the syllables one gap apart all along, each as near the middle of its character as that allows; a line
/// wider than the characters widens the word on both sides alike and stands centred over them.
enum ReadingLine {
    /// The least gap between two syllables, of the readings' size: about a space.
    static let gap: CGFloat = 0.3

    /// [advances] of the characters, [widths] of their readings (0: none): the word's width, its characters' start and
    /// each reading's left (nil: none), from the word's left.
    static func place(_ advances: [CGFloat], _ widths: [CGFloat], gap: CGFloat) -> (width: CGFloat, textLeft: CGFloat, lefts: [CGFloat?]) {
        let text = advances.reduce(0, +)
        var lefts = [CGFloat?](repeating: nil, count: advances.count)
        let read = widths.indices.filter { widths[$0] > 0 }
        if read.isEmpty { return (text, 0, lefts) }
        // how far each would have to start from the first's start to stand over its character: a line through those,
        // its slope the gap, fitted by least squares
        var before: CGFloat = 0, at: CGFloat = 0
        var wanted: [CGFloat] = []
        for i in advances.indices {
            if widths[i] > 0 {
                wanted.append(before + advances[i] / 2 - at - widths[i] / 2)
                at += widths[i]
            }
            before += advances[i]
        }
        let n = wanted.count
        let mid = CGFloat(n - 1) / 2
        let mean = wanted.reduce(0, +) / CGFloat(n)
        var spread: CGFloat = 0, along: CGFloat = 0
        for k in 0..<n {
            spread += (CGFloat(k) - mid) * (CGFloat(k) - mid)
            along += (CGFloat(k) - mid) * (wanted[k] - mean)
        }
        let g = n < 2 ? 0 : max(along / spread, gap)
        let line = at + g * CGFloat(n - 1)
        let width = max(text, line)
        let textLeft = (width - text) / 2
        // kept over the word, so a line wider than the characters stands centred
        let start = min(max(mean - g * mid, -textLeft), text + textLeft - line)
        var x = textLeft + start
        for i in read {
            lefts[i] = x
            x += widths[i] + g
        }
        return (width, textLeft, lefts)
    }
}
