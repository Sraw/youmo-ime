import Accelerate
import CommonCrypto
import Foundation
import ImageIO

/// What an import in Rust asks of the system, as Android's AndroidSkinCodec.
final class SkinCodec: ThemeCodec {
    func imageOpens(path: String) -> Bool { Bitmaps.size(path) != nil }

    func fontReads(path: String) -> Bool { autoreleasepool { ThemePrep.reads(font: URL(fileURLWithPath: path)) } }

    // Rust's thread has no pool of its own: a skin's images would all stay till its end
    func image(bytes: Data, most: UInt64) -> ThemePixels? { autoreleasepool { decoded(bytes, most: most) } }

    private func decoded(_ bytes: Data, most: UInt64) -> ThemePixels? {
        guard let src = CGImageSourceCreateWithData(bytes as CFData, nil),
              let props = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [CFString: Any],
              let w = props[kCGImagePropertyPixelWidth] as? Int, let h = props[kCGImagePropertyPixelHeight] as? Int,
              w > 0, h > 0, w <= Int(most), h <= Int(most), UInt64(w) * UInt64(h) <= most,
              let image = CGImageSourceCreateImageAtIndex(src, 0, [kCGImageSourceShouldCache: false] as CFDictionary),
              let g = Self.canvas(image.width, image.height) else { return nil }
        g.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        guard let data = g.data else { return nil }
        var b = vImage_Buffer(data: data, height: vImagePixelCount(g.height), width: vImagePixelCount(g.width), rowBytes: 4 * g.width)
        vImageUnpremultiplyData_RGBA8888(&b, &b, vImage_Flags(kvImageNoFlags))
        return ThemePixels(width: UInt32(g.width), height: UInt32(g.height), rgba: Data(bytes: data, count: 4 * g.width * g.height))
    }

    func unseal(sealed: Data, key: Data, iv: Data) -> Data? {
        guard key.count == kCCKeySizeAES256, iv.count == kCCBlockSizeAES128, !sealed.isEmpty,
              sealed.count % kCCBlockSizeAES128 == 0 else { return nil }
        var out = Data(count: sealed.count)
        var n = 0
        let room = out.count
        let status = out.withUnsafeMutableBytes { o in
            sealed.withUnsafeBytes { s in
                key.withUnsafeBytes { k in
                    iv.withUnsafeBytes { i in
                        CCCrypt(CCOperation(kCCDecrypt), CCAlgorithm(kCCAlgorithmAES), CCOptions(0),
                                k.baseAddress, k.count, i.baseAddress, s.baseAddress, s.count, o.baseAddress, room, &n)
                    }
                }
            }
        }
        // the padding checked here: CommonCrypto takes a wrong one, which is how a file that is no skin is told
        guard status == kCCSuccess, n == room, let pad = out.last, 1...kCCBlockSizeAES128 ~= Int(pad),
              out.suffix(Int(pad)).allSatisfy({ $0 == pad }) else { return nil }
        return out.prefix(n - Int(pad))
    }

    private static func canvas(_ w: Int, _ h: Int) -> CGContext? {
        CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 4 * w,
                  space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    }
}
