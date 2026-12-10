import CoreText
import ImageIO
import UIKit

/// A theme's images, fonts and SVG icons from its directory for the painter: each decoded, read or made once and kept
/// as long as the theme, so a key press lays the same CGImages in its layers again and draws nothing.
final class ThemeFiles {
    /// A theme's SVG icon: its view box and paths, each with its own colour (else the op's tint), rule and alpha.
    struct Svg {
        let box: CGRect
        let paths: [(path: CGPath, color: Argb?, evenOdd: Bool, alpha: Double)]
    }

    private let fonts: [String: String]
    private let icons: [String: String]
    // a user's theme's images as the app copied them, by name; nil: the theme's own files
    private let copies: [String: ThemeDrawn]?
    private var images: [String: CGImage?] = [:]
    private var sizes: [String: CGSize?] = [:]
    private var faces: [String: CTFontDescriptor?] = [:]
    private var svgs: [String: Svg?] = [:]
    private var tinted: [String: CGImage] = [:]
    // px of a built-in theme's sticker or icon; a user's are small copies already
    private static let fittedSide = 192

    init(_ theme: SceneTheme, copies: [String: ThemeDrawn]?) {
        fonts = theme.fonts()
        icons = theme.icons()
        self.copies = copies
    }

    // the file drawn for [file]: its copy, or itself where the theme is the app's own
    private func drawn(_ file: String) -> String? {
        guard let copies else { return file }
        let at = file as NSString
        return copies[at.lastPathComponent].map { at.deletingLastPathComponent + "/" + $0.path }
    }

    /// The theme's font of this name at [size]; nil for one it does not give (`system`), drawn in the system font.
    func font(_ name: String, size: Double) -> CTFont? {
        if faces[name] == nil {
            faces[name] = .some(fonts[name].flatMap { file in
                let d = (CTFontManagerCreateFontDescriptorsFromURL(URL(fileURLWithPath: file) as CFURL) as? [CTFontDescriptor])?.first
                if d == nil { NSLog("youmo theme font %@: unreadable", file) }
                return d
            })
        }
        return faces[name]!.map { CTFontCreateWithFontDescriptor($0, size, nil) }
    }

    /// A key's image; its size is [size]'s, which a copy may be smaller than.
    func image(_ file: String) -> CGImage? {
        if let kept = images[file] { return kept }
        let options = [kCGImageSourceShouldCacheImmediately: true] as CFDictionary
        let made = drawn(file).flatMap { CGImageSourceCreateWithURL(URL(fileURLWithPath: $0) as CFURL, nil) }
            .flatMap { CGImageSourceCreateImageAtIndex($0, 0, options) }
        if made == nil { NSLog("youmo theme image %@: unreadable", file) }
        images[file] = .some(made)
        return made
    }

    #if DEBUG
    /// The tests' proof that a theme's images are in the memory they measure.
    var imagesDrawn: Int { images.values.filter { $0 != nil }.count }
    #endif

    /// The theme's raster icon's file of this name.
    func raster(_ name: String) -> String? {
        icons[name].flatMap { $0.lowercased().hasSuffix(".svg") ? nil : $0 }
    }

    /// [image] as its alpha alone in [rgb], made at [w]×[h] pixels (the layer's points times the screen's scale, so
    /// it is not stretched or shrunk again) and kept by [key].
    func tinted(_ key: String, _ image: CGImage, rgb: Argb, w: Int, h: Int) -> CGImage? {
        let k = "\(key)/\(rgb)/\(w)x\(h)"
        if let kept = tinted[k] { return kept }
        guard let g = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
                                space: CGColorSpaceCreateDeviceRGB(),
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        let r = CGRect(x: 0, y: 0, width: w, height: h)
        g.clip(to: r, mask: Self.alpha(image) ?? image)
        g.setFillColor(ScenePainter.color(rgb | 0xFF00_0000))
        g.fill(r)
        let out = g.makeImage()
        tinted[k] = out
        return out
    }

    // an image's alpha as a mask: clip(to:mask:) reads an image with colour as its grey, not its alpha
    private static func alpha(_ image: CGImage) -> CGImage? {
        guard let g = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0,
                                space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.alphaOnly.rawValue)
        else { return nil }
        g.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        return g.makeImage()
    }

    /// The theme's SVG icon of this name; nil when it gives none or one SvgSubset refuses (the app's is drawn).
    func svg(_ name: String) -> Svg? {
        if let kept = svgs[name] { return kept }
        var out: Svg?
        if let file = icons[name], file.lowercased().hasSuffix(".svg") {
            if let text = try? String(contentsOfFile: file, encoding: .utf8), let s = sceneSvg(text: text) {
                out = Svg(box: CGRect(x: s.x, y: s.y, width: s.width, height: s.height), paths: s.paths.map { p in
                    let path = CGMutablePath()
                    SvgPath.add(p.d, to: path)
                    return (path, p.color, p.evenOdd, p.alpha)
                })
            } else {
                NSLog("youmo theme icon %@: not an icon a theme may give", file)
            }
        }
        svgs[name] = .some(out)
        return out
    }

    /// A user's theme's, drawn from the app's copies.
    var copied: Bool { copies != nil }

    /// A sticker or raster icon, one bitmap for every size it is drawn; [size]: its file's.
    func fitted(_ file: String) -> (image: CGImage, size: CGSize)? {
        guard let size = size(file) else { return nil }
        if copies != nil { return image(file).map { ($0, size) } }
        if images[file] == nil { images[file] = .some(Bitmaps.decoded(file, side: Self.fittedSide)) }
        return images[file]!.map { ($0, size) }
    }

    /// Another board or size comes: the icons tinted at the last one's.
    func letGoOfTinted() { tinted = [:] }

    /// Memory is short: all but the images some layer shows.
    func letGoOfUnshown() {
        tinted = [:]
        let shown = images.compactMapValues { $0.map(Weak.init) }
        images = [:]
        images = shown.compactMapValues { $0.image.map(Optional.some) }
    }

    private struct Weak {
        weak var image: CGImage?
        init(_ image: CGImage) { self.image = image }
    }

    /// The theme's own image's, in px: what its insets are in.
    func size(_ file: String) -> CGSize? {
        if let kept = sizes[file] { return kept }
        let out = copies.map { $0[(file as NSString).lastPathComponent].map { CGSize(width: Int($0.width), height: Int($0.height)) } }
            ?? Bitmaps.size(file)
        sizes[file] = .some(out)
        return out
    }
}
