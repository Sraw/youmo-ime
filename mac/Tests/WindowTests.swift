import AppKit
import XCTest

/// `board`'s candidate window for 你好 拟好 👋 你 尼 at 2x, the first highlighted, drawn off screen.
final class WindowTests: XCTestCase {
    private static let margin = 16.0
    private var scene: Scene!

    override func setUpWithError() throws {
        let file = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "window", withExtension: "scene"))
        guard case let .scene(s) = try SceneBytes.read(Data(contentsOf: file)) else { return XCTFail("no scene") }
        scene = s
    }

    /// The view's own drawing, as its window would have it.
    private func drawn() -> NSBitmapImageRep {
        let view = CandidateView()
        view.scene = scene
        view.start = NSPoint(x: Self.margin, y: Self.margin)
        view.scale = 2
        let (w, h) = (Int(scene.width + 2 * Self.margin), Int(scene.height + 2 * Self.margin))
        view.frame = NSRect(x: 0, y: 0, width: Double(w) / 2, height: Double(h) / 2)
        let image = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: h, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true,
                                     isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
            .retagging(with: .sRGB)!
        image.size = view.frame.size
        view.cacheDisplay(in: view.bounds, to: image)
        if let to = ProcessInfo.processInfo.environment["YOUMO_SHOTS"] {
            try? image.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: to).appendingPathComponent("window.png"))
        }
        return image
    }

    private func color(_ image: NSBitmapImageRep, _ x: Double, _ y: Double) -> [Int] {
        var c = [Int](repeating: 0, count: 4)
        image.getPixel(&c, atX: Int(x + Self.margin), y: Int(y + Self.margin))
        return c
    }

    func testTheHighlightThePaperAndTheShadowAreInTheirPlaces() throws {
        let image = drawn()
        var fills: [(Box, Argb)] = []
        for case let .fill(shape, color, _) in scene.base { fills.append((shape.bounds, color)) }
        let highlight = try XCTUnwrap(fills.first { $0.1 == 0xFFDB_EBFC }).0
        for (got, want) in zip(color(image, highlight.left + 3, highlight.centerY), [0xDB, 0xEB, 0xFC, 0xFF]) { XCTAssertEqual(got, want, accuracy: 1) }
        XCTAssertEqual(color(image, scene.width / 2, 5), [255, 255, 255, 255])
        let below = color(image, scene.width / 2, scene.height + 4)
        XCTAssertGreaterThan(below[3], 4, "the shadow")
        XCTAssertLessThan(below[3], 80)
        XCTAssertEqual(below[0], 0, "of its colour, premultiplied")
        XCTAssertEqual(image.colorAt(x: 0, y: 0)?.alphaComponent ?? 1, 0, accuracy: 0.03)
    }

    func testAnEmojiHasItsColours() throws {
        let image = drawn()
        var at: TextOp?
        for case let .text(t) in scene.base where t.text == "👋" { at = t }
        let wave = try XCTUnwrap(at)
        var yellow = 0
        for x in 0..<Int(wave.size) {
            for y in 0..<Int(wave.size) {
                let c = color(image, wave.x + Double(x), wave.baseline - Double(y))
                if c[0] > 200, c[1] > 120, c[2] < 120 { yellow += 1 }
            }
        }
        XCTAssertGreaterThan(yellow, 100)
    }

    func testATextIsMeasuredAsItIsDrawn() {
        let one = WindowPainter.size(Lacking(text: "你", font: "system", weight: 400, size: 28, letterSpacing: 0))
        XCTAssertEqual(one.advance, 28, accuracy: 2)
        XCTAssertLessThan(one.inkTop, 0)
        XCTAssertGreaterThan(one.bottom, 0)
        XCTAssertLessThan(one.top, one.inkTop)
        XCTAssertTrue(one.inkLeft >= 0 && one.inkRight <= one.advance)
        let two = WindowPainter.size(Lacking(text: "你好", font: "system", weight: 400, size: 28, letterSpacing: 0))
        XCTAssertEqual(two.advance, 2 * one.advance, accuracy: 0.5)
    }

    func testAWindowBetweenPointsIsDrawnWhereItWasLaidOut() throws {
        let window = CandidateWindow()
        window.order = { _, _ in }
        let laid = Laid(scene: Data(), left: 601, top: 973, margin: 16)
        window.show(scene, laid, on: Display(area: Area(x: 0, y: 0, width: 1512, height: 982), scale: 2), over: 0)
        let panel = try XCTUnwrap(window.panel), view = try XCTUnwrap(panel.contentView as? CandidateView)
        XCTAssertEqual(panel.frame, NSRect(x: 292, y: 454, width: 353, height: 50))
        XCTAssertEqual(panel.frame.minX * 2 + view.start.x, 601)
        XCTAssertEqual((982 - panel.frame.maxY) * 2 + view.start.y, 973)
    }

    func testThePanelTakesNoFocusAndComesOverAFullScreen() throws {
        let window = CandidateWindow()
        var ordered: [Bool] = []
        window.order = { ordered.append($1) }
        window.hide()
        let laid = Laid(scene: Data(), left: 10, top: 10, margin: 16)
        window.show(scene, laid, on: Display(area: Area(x: 0, y: 0, width: 800, height: 600), scale: 1), over: 3)
        let panel = try XCTUnwrap(window.panel)
        XCTAssertEqual(ordered, [true])
        XCTAssertFalse(panel.canBecomeKey || panel.canBecomeMain || panel.hasShadow || panel.isOpaque)
        XCTAssertTrue(panel.styleMask.contains(.nonactivatingPanel))
        XCTAssertTrue(panel.collectionBehavior.isSuperset(of: [.canJoinAllSpaces, .fullScreenAuxiliary]))
        XCTAssertFalse(panel.isReleasedWhenClosed || panel.hidesOnDeactivate)
    }
}
