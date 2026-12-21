import Foundation

/// The character edge of [text] nearest [x], the one before on a tie, as a UTF-16 offset. [width] measures a start of the
/// text, which only grows wider: searched by halves, as each measure lays the line out.
func codeEdge(_ text: String, at x: CGFloat, width: (String) -> CGFloat) -> Int {
    let edges = Array(text.indices) + [text.endIndex]
    let offset = { (i: Int) in edges[i].utf16Offset(in: text) }
    var (low, high) = (0, edges.count - 1)
    var (before, after): (CGFloat, CGFloat) = (0, width(text))
    if x >= after { return offset(high) }
    while high - low > 1 {
        let middle = (low + high) / 2
        let w = width(String(text[..<edges[middle]]))
        if w <= x { (low, before) = (middle, w) } else { (high, after) = (middle, w) }
    }
    return offset(after - x < x - before ? high : low)
}
