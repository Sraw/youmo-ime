import XCTest

/// What a screenshot looks like, measured: the dark look is asserted, not only shot for a person to look at.
enum ScreenLooks {
    /// Mean relative luminance (0 black, 1 white) of [shot], sampled down to 32 × 32.
    static func luminance(_ shot: XCUIScreenshot) -> Double {
        guard let image = shot.image.cgImage else {
            XCTFail("no image in the screenshot")
            return 0
        }
        let side = 32
        var pixels = [UInt8](repeating: 0, count: side * side * 4)
        let drawn: Bool = pixels.withUnsafeMutableBytes { raw in
            guard let g = CGContext(data: raw.baseAddress, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side * 4,
                                    space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
            else { return false }
            g.interpolationQuality = .medium
            g.draw(image, in: CGRect(x: 0, y: 0, width: side, height: side))
            return true
        }
        XCTAssertTrue(drawn)
        var sum = 0.0
        for i in stride(from: 0, to: pixels.count, by: 4) {
            sum += 0.2126 * Double(pixels[i]) + 0.7152 * Double(pixels[i + 1]) + 0.0722 * Double(pixels[i + 2])
        }
        return sum / 255 / Double(side * side)
    }
}
