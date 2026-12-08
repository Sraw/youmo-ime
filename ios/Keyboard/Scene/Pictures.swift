import Accelerate
import CoreGraphics
import Foundation
import ImageIO

/// A theme's keyboard picture: its file by the screen's turn, its blur and brightness (ScenePicture).
struct PictureSource: Equatable {
    var portrait: String?
    var landscape: String?
    var blurDp: Double
    var brightness: Double
}

/// The keyboard's picture as made for one canvas (the bar's over the scene's), kept across the system's dark while that
/// shows the same: making another takes 7 MB or more for a moment, the last still on screen.
final class Pictures {
    private struct Canvas: Equatable {
        let source: PictureSource
        let file: String
        let width: Int
        let height: Int
    }

    private var canvas: Canvas?
    private var size = CGSize.zero
    // by blur and brightness; nil: unreadable, not tried again
    private var made: [String: CGImage?] = [:]

    /// The picture to make from here on; what was made is let go when this is another.
    func lay(_ source: PictureSource?, width: Int, height: Int, landscape: Bool) {
        let file = source.flatMap { landscape ? $0.landscape ?? $0.portrait : $0.portrait ?? $0.landscape }
        var next: Canvas?
        if let source, let file, width > 0, height > 0 {
            next = Canvas(source: source, file: file, width: width, height: height)
        }
        guard next != canvas else { return }
        canvas = next
        size = file.flatMap(Bitmaps.size) ?? .zero
        made = [:]
    }

    /// The picture as the theme maker's pictureOf: the window's cut scaled to cover the canvas, centred; blurred with
    /// its edges carried out; then darkened. An op's own blur and brightness stand for the theme's. Given as the cut and
    /// where it lies over the canvas (px, past its edges): the layers scale it, so it is decoded no larger than it is
    /// shown or than its file. Not Core Image: its context and buffers took the keyboard 20–35 MB over, at its peak.
    func picture(blurDp: Double?, brightness: Double?, density: Double) -> (image: CGImage, frame: CGRect)? {
        guard let canvas, size.width > 0, size.height > 0 else { return nil }
        let w = Double(canvas.width), h = Double(canvas.height)
        let cover = max(w / size.width, h / size.height)
        let frame = CGRect(x: (w - size.width * cover) / 2, y: (h - size.height * cover) / 2,
                           width: size.width * cover, height: size.height * cover)
        let b = blurDp ?? canvas.source.blurDp, l = brightness ?? canvas.source.brightness
        let key = "\(b)/\(l)"
        if made[key] == nil {
            // a blur leaves nothing finer than its sigma: made small enough that two pixels are one, the layer smooths it up
            let shrink = max(1, b * density / 2)
            let part = cover / shrink
            let side = part < 1 ? max(1, Int((max(size.width, size.height) * part).rounded(.up))) : nil
            made[key] = .some(Self.make(canvas.file, side: side, sigma: b * density / frame.width, brightness: l))
        }
        return made[key]!.map { ($0, frame) }
    }

    // [sigma] as a part of the width: the canvas's px are fewer in a cut shown larger
    private static func make(_ file: String, side: Int?, sigma: Double, brightness: Double) -> CGImage? {
        // ImageIO's own buffers let go here, not at the end of the run loop's turn
        guard let g = autoreleasepool(invoking: { () -> CGContext? in
            guard let cut = side.map({ Bitmaps.decoded(file, side: $0) }) ?? Bitmaps.whole(file), let g = Bitmaps.canvas(cut.width, cut.height) else { return nil }
            g.draw(cut, in: CGRect(x: 0, y: 0, width: cut.width, height: cut.height))
            return g
        }) else { return nil }
        Bitmaps.blur(g, sigma: sigma * Double(g.width))
        if brightness < 100 {
            g.setFillColor(CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1 - brightness / 100))
            g.fill(CGRect(x: 0, y: 0, width: g.width, height: g.height))
        }
        return g.makeImage()
    }
}

/// A theme's image files as bitmaps of the size they are shown.
enum Bitmaps {
    /// An image file's size in px, read from its header.
    static func size(_ file: String) -> CGSize? {
        if let src = CGImageSourceCreateWithURL(URL(fileURLWithPath: file) as CFURL, nil),
           let props = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [CFString: Any],
           let w = props[kCGImagePropertyPixelWidth] as? Int, let h = props[kCGImagePropertyPixelHeight] as? Int,
           w > 0, h > 0 { return CGSize(width: w, height: h) }
        NSLog("youmo theme image %@: unreadable", file)
        return nil
    }

    // the file's image, decoded as it is drawn: [decoded] has a bitmap more at its peak
    static func whole(_ file: String) -> CGImage? {
        let options = [kCGImageSourceShouldCache: false] as CFDictionary
        return CGImageSourceCreateWithURL(URL(fileURLWithPath: file) as CFURL, options)
            .flatMap { CGImageSourceCreateImageAtIndex($0, 0, options) }
    }

    // the file's image, its longer side no more than [side] px
    static func decoded(_ file: String, side: Int) -> CGImage? {
        let options = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: side,
                       kCGImageSourceShouldCacheImmediately: true] as CFDictionary
        return CGImageSourceCreateWithURL(URL(fileURLWithPath: file) as CFURL, nil)
            .flatMap { CGImageSourceCreateThumbnailAtIndex($0, 0, options) }
    }

    // a bitmap Core Animation shows as it is (premultiplied BGRA), so its layers do not hold a converted copy
    static func canvas(_ width: Int, _ height: Int) -> CGContext? {
        CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                  space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
                  bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
    }

    // a Gaussian of [sigma] px as three box blurs (W3C filter effects' sizes), edges carried out as Core Image's
    // clampedToExtent; in place over [g]'s bitmap, one bitmap's size more while it runs
    static func blur(_ g: CGContext, sigma: Double) {
        guard let data = g.data else { return }
        var a = vImage_Buffer(data: data, height: vImagePixelCount(g.height), width: vImagePixelCount(g.width),
                              rowBytes: g.bytesPerRow)
        var d = UInt32((sigma * 3 * (2 * Double.pi).squareRoot() / 4 + 0.5).rounded(.down))
        guard d > 0, let tmp = malloc(g.bytesPerRow * g.height) else { return }
        defer { free(tmp) }
        var t = vImage_Buffer(data: tmp, height: a.height, width: a.width, rowBytes: g.bytesPerRow)
        if d % 2 == 0 { d += 1 }
        for i in 0..<3 {
            let (from, to) = i % 2 == 0 ? (a, t) : (t, a)
            var f = from, o = to
            vImageBoxConvolve_ARGB8888(&f, &o, nil, 0, 0, d, d, nil, vImage_Flags(kvImageEdgeExtend))
        }
        // three passes end in tmp
        vImageCopyBuffer(&t, &a, 4, vImage_Flags(kvImageNoFlags))
    }
}
