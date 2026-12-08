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
    let picture: PictureSource?
    private var images: [String: CGImage?] = [:]
    private var sizes: [String: CGSize?] = [:]
    private var faces: [String: CTFontDescriptor?] = [:]
    private var svgs: [String: Svg?] = [:]
    private var tinted: [String: CGImage] = [:]

    init(_ theme: SceneTheme) {
        fonts = theme.fonts()
        icons = theme.icons()
        picture = theme.picture().map {
            PictureSource(portrait: $0.portrait, landscape: $0.landscape, blurDp: $0.blurDp, brightness: $0.brightness)
        }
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

    func image(_ file: String) -> CGImage? {
        if let kept = images[file] { return kept }
        let options = [kCGImageSourceShouldCacheImmediately: true] as CFDictionary
        let made = CGImageSourceCreateWithURL(URL(fileURLWithPath: file) as CFURL, nil)
            .flatMap { CGImageSourceCreateImageAtIndex($0, 0, options) }
        if made == nil { NSLog("youmo theme image %@: unreadable", file) }
        images[file] = .some(made)
        return made
    }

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

    /// A sticker or raster icon, decoded at the px it is drawn (as Android's) and kept by them; [size]: its file's.
    func fitted(_ file: String, side: Double) -> (image: CGImage, size: CGSize)? {
        guard let size = size(file) else { return nil }
        let px = max(1, Int(min(side, max(size.width, size.height)).rounded(.up)))
        let key = "\(file)/\(px)"
        if images[key] == nil { images[key] = .some(Bitmaps.decoded(file, side: px)) }
        return images[key]!.map { ($0, size) }
    }

    func size(_ file: String) -> CGSize? {
        if let kept = sizes[file] { return kept }
        let out = Bitmaps.size(file)
        sizes[file] = .some(out)
        return out
    }
}
