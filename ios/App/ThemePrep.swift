import CoreText
import Foundation
import ImageIO
import UniformTypeIdentifiers

/// Why a theme cannot be drawn by the keyboard, in the user's words.
struct ThemeRefused: Error, CustomStringConvertible {
    let description: String
    init(_ s: String) { description = s }
}

/// A theme made ready for the keyboard before it is stored: its images copied no larger than the keyboard's memory has
/// room for, then all of it drawn as the keyboard draws it, here in the app, where a crafted file ends no typing.
enum ThemePrep {
    /// The images of a theme's light or dark version decoded at once, dirty memory of the keyboard's (the gate:
    /// test5LevelsHeavy, testShowingsHeavy).
    static let budget = 4.0 * 1024 * 1024
    // px of a copy's longer side: a key's width, a sticker on a key, an icon, a key effect's image (a ripple is scaled to
    // its radius whatever its size), at the screen's 3 px a point
    private static let imageSide = 600.0, stickerSide = 192.0, iconSide = 128.0, effectSide = 256.0
    /// Copies made smaller than this of those sides are too blurred to keep.
    static let leastScale = 0.4
    // TrueType, OpenType, Apple's, a collection. Not WOFF: it is unpacked into memory whole, not mapped
    private static let fontKinds: Set<[UInt8]> = [[0, 1, 0, 0], Array("OTTO".utf8), Array("true".utf8), Array("ttcf".utf8)]

    /// The theme in [dir], not yet stored, or restored from a backup; its versions as drawn.
    @discardableResult
    static func run(_ dir: URL) throws -> [ThemeSource] {
        guard let d = themeToDraw(dir: dir.path) else { throw ThemeRefused("主题的 theme.xml 读不了") }
        for f in d.fonts {
            guard reads(font: dir.appendingPathComponent(f)) else { throw ThemeRefused("字体文件读不了：\(f)") }
        }
        var files: [(name: String, size: CGSize, scale: Double)] = []
        for (names, side) in [(d.images, imageSide), (d.stickers, stickerSide), (d.icons, iconSide), (d.effects, effectSide)] {
            for name in names where !files.contains(where: { $0.name == name }) {
                guard let size = Bitmaps.size(dir.appendingPathComponent(name).path) else {
                    throw ThemeRefused("主题里的图片读不了：\(name)")
                }
                files.append((name, size, min(1, side / max(size.width, size.height))))
            }
        }
        // only one version's are in memory at a time
        func bytes(without other: [String], _ own: [String]) -> [Double] {
            let other = Set(other).subtracting(own)
            return files.filter { !other.contains($0.name) }.map { $0.size.width * $0.size.height * $0.scale * $0.scale * 4 }
        }
        let scale = min(try fit(bytes(without: d.darkImages, d.lightImages)), try fit(bytes(without: d.lightImages, d.darkImages)))
        let out = dir.appendingPathComponent(themeCopyName(i: 0)).deletingLastPathComponent()
        try? FileManager.default.removeItem(at: out)
        try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
        for (i, f) in files.enumerated() {
            try autoreleasepool {
                let side = max(1, Int((max(f.size.width, f.size.height) * f.scale * scale).rounded(.up)))
                guard let png = Bitmaps.decoded(dir.appendingPathComponent(f.name).path, side: side).flatMap(png) else {
                    throw ThemeRefused("主题里的图片读不了：\(f.name)")
                }
                try png.write(to: dir.appendingPathComponent(themeCopyName(i: UInt32(i))))
            }
        }
        let copies = Dictionary(uniqueKeysWithValues: files.enumerated().map { i, f in
            (f.name, ThemeDrawn(path: themeCopyName(i: UInt32(i)), width: UInt32(f.size.width), height: UInt32(f.size.height)))
        })
        var drawn: [ThemeSource] = []
        for dark in [false, true] where dark ? d.dark : d.light {
            guard var source = ThemeSource.read(dir, dark: dark) else { throw ThemeRefused("主题的 theme.xml 读不了") }
            source.copies = copies
            do { try ThemeDrawing(source).tryAll() } catch {
                Shared.log.error("theme not drawn: \(String(describing: error), privacy: .private)")
                Journal.error("theme not drawn", error)
                throw ThemeRefused("这个主题画不出来")
            }
            drawn.append(source)
        }
        try themeReady(dir: dir.path, light: d.light, dark: d.dark, copies: files.map {
            ThemeCopy(file: $0.name, width: UInt32($0.size.width), height: UInt32($0.size.height))
        })
        return drawn
    }

    /// How much smaller each side has to be for [bytes] together to fit.
    static func fit(_ bytes: [Double]) throws -> Double {
        let total = bytes.reduce(0, +)
        let scale = total > budget ? (budget / total).squareRoot() : 1
        if scale < leastScale { throw ThemeRefused("主题的按键图片太多太大，iPhone 键盘的内存放不下") }
        return scale
    }

    /// Redrawn as the keyboard shows it (8 bits a channel, sRGB), whatever the file was.
    static func png(_ image: CGImage) -> Data? {
        guard let g = Bitmaps.canvas(image.width, image.height) else { return nil }
        g.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        return g.makeImage().flatMap(encoded)
    }

    static func encoded(_ image: CGImage) -> Data? {
        let data = NSMutableData()
        guard let out = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(out, image, nil)
        return CGImageDestinationFinalize(out) ? data as Data : nil
    }

    /// Opened, and some glyphs' outlines read.
    static func reads(font file: URL) -> Bool {
        guard let h = try? FileHandle(forReadingFrom: file), let head = try? h.read(upToCount: 4),
              fontKinds.contains(Array(head)),
              let d = (CTFontManagerCreateFontDescriptorsFromURL(file as CFURL) as? [CTFontDescriptor])?.first
        else { return false }
        let font = CTFontCreateWithFontDescriptor(d, 60, nil)
        var chars = Array("QWERTYqwerty1234567890，。拼音换行".utf16), glyphs = [CGGlyph](repeating: 0, count: 40)
        CTFontGetGlyphsForCharacters(font, &chars, &glyphs, chars.count)
        for g in glyphs where g != 0 { _ = CTFontCreatePathForGlyph(font, g, nil) }
        return CTFontGetUnitsPerEm(font) > 0
    }
}
