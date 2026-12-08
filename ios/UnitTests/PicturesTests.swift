import CoreGraphics
import ImageIO
import UniformTypeIdentifiers
import XCTest

/// A theme's picture as made for the keyboard (Pictures.swift): where it lies, its size, blur and brightness, and which
/// canvases and sources keep it.
final class PicturesTests: XCTestCase {
    private var file = ""

    /// 400×200, the left half black, the right white.
    override func setUpWithError() throws {
        let g = try XCTUnwrap(Bitmaps.canvas(400, 200))
        g.setFillColor(CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1))
        g.fill(CGRect(x: 0, y: 0, width: 200, height: 200))
        g.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
        g.fill(CGRect(x: 200, y: 0, width: 200, height: 200))
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("\(UUID().uuidString).png")
        let out = try XCTUnwrap(CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(out, try XCTUnwrap(g.makeImage()), nil)
        XCTAssertTrue(CGImageDestinationFinalize(out))
        file = url.path
    }

    override func tearDown() {
        try? FileManager.default.removeItem(atPath: file)
    }

    private func source(blur: Double = 0, brightness: Double = 100) -> PictureSource {
        PictureSource(portrait: file, landscape: nil, blurDp: blur, brightness: brightness)
    }

    private func made(_ s: PictureSource, width: Int = 400, height: Int = 200) throws -> (image: CGImage, frame: CGRect) {
        let p = Pictures()
        p.lay(s, width: width, height: height, landscape: false)
        return try XCTUnwrap(p.picture(blurDp: nil, brightness: nil, density: 1))
    }

    /// The middle row's green at [x], a part of the width.
    private func level(_ image: CGImage, _ x: Double) throws -> Int {
        let g = try XCTUnwrap(Bitmaps.canvas(image.width, image.height))
        g.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        let at = g.bytesPerRow * (image.height / 2) + 4 * min(image.width - 1, Int(x * Double(image.width)))
        return Int(try XCTUnwrap(g.data).load(fromByteOffset: at + 1, as: UInt8.self))
    }

    func testItCoversTheCanvasCentredNoLargerThanItsFile() throws {
        let (image, frame) = try made(source(), width: 300, height: 600)
        XCTAssertEqual(frame, CGRect(x: -450, y: 0, width: 1200, height: 600))
        XCTAssertEqual([image.width, image.height], [400, 200])
        let (small, at) = try made(source(), width: 100, height: 50)
        XCTAssertEqual(at, CGRect(x: 0, y: 0, width: 100, height: 50))
        XCTAssertEqual([small.width, small.height], [100, 50])
    }

    func testBrightnessDarkensIt() throws {
        let (image, _) = try made(source(brightness: 50))
        XCTAssertEqual(Double(try level(image, 0.9)), 127.5, accuracy: 2)
        XCTAssertEqual(try level(image, 0.1), 0)
    }

    func testABlurMixesTheMiddleAndCarriesTheEdgesOut() throws {
        let (sharp, _) = try made(source())
        XCTAssertEqual(try [level(sharp, 0.45), level(sharp, 0.55)], [0, 255])
        // made 40 wide, sigma 2: pixels 18 and 21 are 1.5 off the middle, 23 % and 77 % (the boxes blur a little more)
        let (image, _) = try made(source(blur: 20))
        XCTAssertEqual(image.width, 40, "made as small as its blur lets it")
        XCTAssertEqual(Double(try level(image, 0.46)), 255 * 0.23, accuracy: 20)
        XCTAssertEqual(Double(try level(image, 0.54)), 255 * 0.77, accuracy: 20)
        XCTAssertLessThan(try level(image, 0), 5)
        XCTAssertGreaterThan(try level(image, 1), 250, "no dark edge")
    }

    func testTheSamePictureIsKeptAndAnotherLetsItGo() throws {
        let p = Pictures()
        func image(_ s: PictureSource?, width: Int = 400) -> CGImage? {
            p.lay(s, width: width, height: 200, landscape: false)
            return p.picture(blurDp: nil, brightness: nil, density: 1)?.image
        }
        let first = try XCTUnwrap(image(source()))
        XCTAssertTrue(image(source()) === first)
        let dim = try XCTUnwrap(image(source(brightness: 60)))
        XCTAssertEqual(Double(try level(dim, 0.9)), 255 * 0.6, accuracy: 2)
        XCTAssertFalse(image(source(brightness: 60), width: 800) === dim)
        XCTAssertNil(image(nil))
        XCTAssertFalse(try XCTUnwrap(image(source())) === first)
    }
}
