import CoreGraphics
import Foundation
import ImageIO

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
}
