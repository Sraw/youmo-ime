import CoreText
import UIKit

/// One emoji to the eye: the system's emoji font draws it as wide as one. Parts it cannot join are side by side; some it
/// joins are two glyphs in one's place (a couple's halves).
enum EmojiShows {
    // kept by the process: the font does not change under it
    private static var known: [String: Bool] = [:]
    private static let font = CTFontCreateWithName("AppleColorEmoji" as CFString, 24, nil)
    private static let one = CTLineGetTypographicBounds(line("😀"), nil, nil, nil)

    private static func line(_ text: String) -> CTLine {
        CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [.init(kCTFontAttributeName as String): font]))
    }

    static func shows(_ emoji: String) -> Bool {
        if let k = known[emoji] { return k }
        let shows = draws(emoji)
        known[emoji] = shows
        return shows
    }

    /// [shows] asked of the font anew, on any thread.
    static func draws(_ emoji: String) -> Bool {
        let line = line(emoji)
        let runs = CTLineGetGlyphRuns(line) as? [CTRun] ?? []
        let all = !runs.isEmpty && runs.allSatisfy { run in
            guard let used = (CTRunGetAttributes(run) as NSDictionary)[kCTFontAttributeName] else { return false }
            var glyphs = [CGGlyph](repeating: 0, count: CTRunGetGlyphCount(run))
            CTRunGetGlyphs(run, CFRange(), &glyphs)
            // swiftlint:disable:next force_cast
            return !glyphs.contains(0) && CTFontCopyPostScriptName(used as! CTFont) == CTFontCopyPostScriptName(font)
        }
        return all && CTLineGetTypographicBounds(line, nil, nil, nil) < one * 1.1
    }
}

/// Emoji drawn into bitmaps of their own. The system keeps every emoji drawn, 48 KB each, for as long as the font it was
/// drawn with: the whole panel scrolled through would be 90 MB. So the font is one of ours, let go of now and then; where
/// there can be none (the font's file does not open), no more than [few] are drawn in the process's life, all at one size.
enum EmojiInk {
    static let few = 250
    private static let drawnByOne = 25
    private static var font: CTFont?
    private static var size: CGFloat = 0
    private static var left = 0
    // those drawn with the system's font; nil while there is one of ours
    private static var kept: Set<String>?
    // the pixels all are drawn at with the system's font: each size of it keeps what it drew apart
    private static var keptAt: CGFloat = 0
    private static var open = own

    // made from its file: one by name is the system's, shared and kept
    private static func own(_ px: CGFloat) -> CTFont? {
        let system = CTFontCreateWithName("AppleColorEmoji" as CFString, px, nil)
        return (CTFontCopyAttribute(system, kCTFontURLAttribute) as? URL)
            .flatMap { CTFontManagerCreateFontDescriptorsFromURL($0 as CFURL) as? [CTFontDescriptor] }?.first
            .map { CTFontCreateWithFontDescriptor($0, px, nil) }
    }

    #if DEBUG
    /// The tests': as at the process's start, fonts made by [open].
    static func start(open: ((CGFloat) -> CTFont?)? = nil) {
        (font, kept, keptAt, self.open) = (nil, nil, 0, open ?? own)
    }
    #endif

    /// No more than [few] emoji may be drawn.
    static var bounded: Bool {
        if kept == nil, font == nil { _ = font(size > 0 ? size : 64) }
        return kept != nil
    }

    /// [emoji] can be drawn, if not for being one too many.
    static func draws(_ emoji: String) -> Bool {
        guard bounded, let kept else { return true }
        return kept.count < few || kept.contains(emoji)
    }

    private static func font(_ px: CGFloat) -> CTFont {
        if let font, size == px, kept != nil || left > 0 { return font }
        font = nil
        (size, left) = (px, drawnByOne)
        // asked for once: each try reads the file's name table again
        let made = kept == nil ? open(px) : nil
        if made == nil, kept == nil {
            kept = []
            NSLog("youmo emoji: the font's file does not open, %d drawn at most", few)
        }
        let f = made ?? CTFontCreateWithName("AppleColorEmoji" as CFString, px, nil)
        font = f
        return f
    }

    /// [emoji], [points] high; nil where it is one too many.
    static func image(_ emoji: String, _ points: CGFloat, scale: CGFloat) -> UIImage? {
        guard draws(emoji) else { return nil }
        return autoreleasepool {
            let asked = (points * scale).rounded()
            if kept != nil, keptAt == 0 { keptAt = asked }
            let px = kept == nil ? asked : keptAt
            let text = NSAttributedString(string: emoji, attributes: [.init(kCTFontAttributeName as String): font(px)])
            left -= 1
            kept?.insert(emoji)
            let line = CTLineCreateWithAttributedString(text)
            var up: CGFloat = 0, down: CGFloat = 0
            let width = CTLineGetTypographicBounds(line, &up, &down, nil).rounded(.up), height = (up + down).rounded(.up)
            guard let c = CGContext(data: nil, width: Int(max(1, width)), height: Int(max(1, height)), bitsPerComponent: 8,
                                    bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
                                    bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
            else { return nil }
            c.textPosition = CGPoint(x: 0, y: down)
            CTLineDraw(line, c)
            return c.makeImage().map { UIImage(cgImage: $0, scale: scale * px / asked, orientation: .up).withRenderingMode(.alwaysOriginal) }
        }
    }

    static func letGo() { font = nil }
}
