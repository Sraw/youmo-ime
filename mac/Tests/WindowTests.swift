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
        let view = PictureView()
        view.scene = scene
        view.start = NSPoint(x: Self.margin, y: Self.margin)
        view.scale = 2
        let (w, h) = (Int(scene.width + 2 * Self.margin), Int(scene.height + 2 * Self.margin))
        view.frame = NSRect(x: 0, y: 0, width: Double(w) / 2, height: Double(h) / 2)
        let image = view.image()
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
        let one = WindowPainter.size("你", weight: 400, size: 28)
        XCTAssertEqual(one.advance, 28, accuracy: 2)
        XCTAssertLessThan(one.inkTop, 0)
        XCTAssertGreaterThan(one.bottom, 0)
        XCTAssertLessThan(one.top, one.inkTop)
        XCTAssertTrue(one.inkLeft >= 0 && one.inkRight <= one.advance)
        let two = WindowPainter.size("你好", weight: 400, size: 28)
        XCTAssertEqual(two.advance, 2 * one.advance, accuracy: 0.5)
    }

    func testAWindowBetweenPointsIsDrawnWhereItWasLaidOut() throws {
        let window = CandidateWindow()
        window.order = { _, _ in }
        let laid = MacWindow(scene: Data(), left: 601, top: 973, margin: 16, over: false)
        window.show(scene, laid, on: Display(area: Area(x: 0, y: 0, width: 1512, height: 982), scale: 2), over: 0)
        let panel = try XCTUnwrap(window.picture), view = try XCTUnwrap(panel.contentView as? PictureView)
        XCTAssertEqual(panel.frame, NSRect(x: 292, y: 454, width: 353, height: 50))
        XCTAssertEqual(panel.frame.minX * 2 + view.start.x, 601)
        XCTAssertEqual((982 - panel.frame.maxY) * 2 + view.start.y, 973)
    }

    func testTheMouseIsTheCardsAloneAndTheShadowsTheProgramsUnderIt() throws {
        _ = try up()
        let window = try XCTUnwrap(keep.last), panel = try XCTUnwrap(window.panel), picture = try XCTUnwrap(window.picture)
        XCTAssertTrue(picture.ignoresMouseEvents)
        XCTAssertFalse(picture.isAccessibilityElement(), "a screen reader has the card alone")
        XCTAssertTrue(panel.isAccessibilityElement())
        XCTAssertFalse(panel.ignoresMouseEvents)
        XCTAssertEqual(panel.frame, NSRect(x: 300, y: 462, width: 337, height: 34))
        XCTAssertTrue(picture.frame.contains(panel.frame))
    }

    func testAWordsWindowIsGoneAtOnceAndOffTheScreenOnlyWhereNoneFollows() throws {
        _ = try up()
        let window = try XCTUnwrap(keep.last), panel = try XCTUnwrap(window.panel), picture = try XCTUnwrap(window.picture)
        var ordered: [Bool] = [], waiting: [() -> Void] = []
        window.order = { ordered.append($1) }
        window.later = { waiting.append($0) }
        window.hide()
        XCTAssertEqual([panel.alphaValue, picture.alphaValue], [0, 0])
        XCTAssertTrue(panel.ignoresMouseEvents, "the clicks there are the program's")
        XCTAssertEqual(ordered, [], "the window server is waited for")
        _ = try up(window)
        XCTAssertEqual([panel.alphaValue, picture.alphaValue], [1, 1])
        XCTAssertFalse(panel.ignoresMouseEvents)
        window.order = { ordered.append($1) }
        waiting[0]()
        XCTAssertEqual(ordered, [], "another word is there")
        window.hide()
        waiting[0]()
        XCTAssertEqual(ordered, [], "one hidden since has its own wait")
        waiting[1]()
        XCTAssertEqual(ordered, [false, false])
    }

    func testAScreenReaderIsNotLeftInAWindowThatIsGone() throws {
        _ = try up()
        let window = try XCTUnwrap(keep.last)
        var ordered: [Bool] = []
        window.order = { ordered.append($1) }
        window.later = { _ in XCTFail("its cursor stays there till the window leaves the screen") }
        window.read = { true }
        window.hide()
        XCTAssertEqual(ordered, [false, false])
    }

    func testAScreenReaderHasTheListsWindowAlone() throws {
        _ = try up()
        let window = try XCTUnwrap(keep.last)
        XCTAssertEqual([window.picture, window.panel].map { $0?.isAccessibilityHidden() }, [true, false])
    }

    func testAppKitHasNothingToTellSpotlightOf() throws {
        _ = try up()
        let window = try XCTUnwrap(keep.last)
        for one in [window.panel, window.picture] {
            XCTAssertEqual(one?.isExcludedFromWindowsMenu, true)
            XCTAssertEqual(one?.title, "")
        }
    }

    func testThePanelTakesNoFocusAndComesOverAFullScreen() throws {
        let window = CandidateWindow()
        var ordered: [Bool] = []
        window.order = { ordered.append($1) }
        window.hide()
        let laid = MacWindow(scene: Data(), left: 10, top: 10, margin: 16, over: false)
        window.show(scene, laid, on: Display(area: Area(x: 0, y: 0, width: 800, height: 600), scale: 1), over: 3)
        let panel = try XCTUnwrap(window.panel)
        XCTAssertEqual(ordered, [true, true])
        XCTAssertFalse(panel.canBecomeKey || panel.canBecomeMain || panel.hasShadow || panel.isOpaque)
        XCTAssertTrue(panel.styleMask.contains(.nonactivatingPanel))
        XCTAssertTrue(panel.collectionBehavior.isSuperset(of: [.canJoinAllSpaces, .fullScreenAuxiliary]))
        XCTAssertFalse(panel.isReleasedWhenClosed || panel.hidesOnDeactivate)
    }

    private var said: [String] = []

    // 你好 and 拟好, the arrows after them
    private func up(page: UInt32 = 7, card: Bool = false, said: String = "1，你好", _ window: CandidateWindow? = nil) throws -> CandidateView {
        let window = window ?? CandidateWindow()
        window.order = { _, _ in }
        window.say = { self.said.append($0) }
        let part = { (left: Double, what: MacTarget) in MacPart(left: left, top: 0, right: left + 40, bottom: 60, what: what) }
        let laid = MacWindow(scene: Data(), left: 601, top: 973, margin: 16, over: false, page: page, card: card,
                             parts: [part(0, .item(at: 0)), part(60, .item(at: 1)), part(120, .previous), part(160, .next)],
                             name: "候选", items: [MacItem(name: "你好", help: "nǐ hǎo", enabled: true), MacItem(name: "拟好", help: "", enabled: !card)],
                             chosen: 0, said: said)
        window.show(scene, laid, on: Display(area: Area(x: 0, y: 0, width: 1512, height: 982), scale: 2), over: 0)
        let view = try XCTUnwrap(window.panel?.contentView as? CandidateView)
        self.keep.append(window)
        return view
    }
    private var keep: [CandidateWindow] = []

    func testAClickIsForWhatItWentDownAndCameUpOn() throws {
        let view = try up()
        var did: [MacDid] = []
        view.did = { did.append($0) }
        view.click(.item(at: 1))
        view.click(.item(at: 0), right: true)
        view.click(.item(at: 0), flags: .control)
        XCTAssertEqual(did, [.clicked(page: 7, item: 1), .held(page: 7, item: 0), .held(page: 7, item: 0)])
        did = []
        view.mouse(.leftMouseDown, .item(at: 0))
        view.mouse(.leftMouseUp, .item(at: 1))
        view.mouse(.leftMouseUp, .item(at: 1))
        view.click(nil)
        view.click(nil, right: true)
        view.click(.next, right: true)
        XCTAssertEqual(did, [], "dragged, beside them, and an arrow with the other button")
        // the page it went down on is gone
        view.mouse(.leftMouseDown, .item(at: 0))
        view.laid?.page = 8
        view.mouse(.leftMouseUp, .item(at: 0))
        XCTAssertEqual(did, [])
        // both buttons down: neither meant it
        view.mouse(.leftMouseDown, .item(at: 0))
        view.mouse(.rightMouseDown, .item(at: 0))
        view.mouse(.leftMouseUp, .item(at: 0))
        view.mouse(.rightMouseUp, .item(at: 0))
        XCTAssertEqual(did, [])
    }

    func testTheOtherButtonTwiceIsOnce() throws {
        let view = try up()
        var did: [MacDid] = []
        view.did = { did.append($0) }
        view.click(.item(at: 0), right: true)
        view.laid?.card = true
        view.click(.item(at: 0), right: true, count: 2)
        XCTAssertEqual(did, [.held(page: 7, item: 0)])
    }

    func testAWindowTakenAwayHasNothingLeftInIt() throws {
        let window = CandidateWindow()
        let view = try up(window)
        view.mouse(.leftMouseDown, .item(at: 0))
        view.roll(-39, precise: true)
        window.hide()
        XCTAssertNil((window.picture?.contentView as? PictureView)?.scene)
        XCTAssertEqual(view.accessibilityChildren()?.count, 0)
        XCTAssertNil(view.accessibilityLabel())
        var did: [MacDid] = []
        _ = try up(window)
        view.did = { did.append($0) }
        view.mouse(.leftMouseUp, .item(at: 0))
        view.roll(-1, precise: true)
        XCTAssertEqual(did, [])
    }

    func testAScreenReaderKeepsWhatItAskedForWhileTheListIsTheSame() throws {
        let window = CandidateWindow()
        var changes = 0
        window.changed = { _ in changes += 1 }
        let view = try up(window)
        // held by nobody but the view
        weak var first: CandidateItem?
        autoreleasepool { first = view.accessibilityChildren()?.first as? CandidateItem }
        XCTAssertNotNil(first)
        _ = try up(window)
        XCTAssertTrue(first != nil && first === view.accessibilityChildren()?.first as? CandidateItem)
        _ = try up(page: 8, window)
        XCTAssertFalse(first != nil && first === view.accessibilityChildren()?.first as? CandidateItem)
        XCTAssertEqual(changes, 3)
    }

    func testTheSecondClickOfTwoIsForOneMorePageAlone() throws {
        let view = try up()
        var did: [MacDid] = []
        view.did = { did.append($0) }
        view.click(.item(at: 0))
        view.click(.item(at: 0), count: 2)
        XCTAssertEqual(did.count, 1)
        did = []
        for count in 1 ... 3 { view.click(.next, count: count) }
        view.click(.item(at: 0), count: 4)
        XCTAssertEqual(did, Array(repeating: .turned(next: true), count: 3))
    }

    func testTheOtherButtonAnywhereOnACardShutsIt() throws {
        let view = try up(card: true)
        var did: [MacDid] = []
        view.did = { did.append($0) }
        view.click(nil, right: true)
        view.click(.item(at: 1), right: true)
        view.click(.item(at: 0))
        XCTAssertEqual(did, [.shut(page: 7), .shut(page: 7), .clicked(page: 7, item: 0)])
    }

    func testANotchOfTheWheelIsAPageAndOnATrackpadAWay() throws {
        let view = try up()
        var did: [Bool] = []
        view.did = { if case let .turned(next) = $0 { did.append(next) } }
        view.roll(-1)
        view.roll(3)
        XCTAssertEqual(did, [true, false])
        did = []
        view.roll(-39, precise: true)
        XCTAssertEqual(did, [])
        view.roll(-1, precise: true)
        view.roll(-39, precise: true)
        XCTAssertEqual(did, [true])
        view.roll(-90, precise: true, momentum: true)
        XCTAssertEqual(did, [true], "what goes on by itself")
        view.roll(-39, precise: true, begins: true)
        XCTAssertEqual(did, [true], "another movement")
    }

    func testAScreenReaderHasTheListAndHearsWhatIsChosen() throws {
        let window = CandidateWindow()
        let view = try up(window)
        XCTAssertEqual([view.accessibilityRole(), view.accessibilityLabel().map { NSAccessibility.Role(rawValue: $0) }], [.list, NSAccessibility.Role(rawValue: "候选")])
        let items = try XCTUnwrap(view.accessibilityChildren() as? [CandidateItem])
        XCTAssertEqual(items.map { $0.accessibilityLabel() }, ["你好", "拟好"])
        XCTAssertEqual([items[0].accessibilityHelp(), items[1].accessibilityHelp()], ["nǐ hǎo", nil])
        XCTAssertEqual((view.accessibilitySelectedChildren() as? [CandidateItem])?.map { $0.accessibilityLabel() }, ["你好"])
        XCTAssertEqual(items[1].accessibilityFrame(), NSRect(x: 330.5, y: 465.5, width: 20, height: 30))
        var did: [MacDid] = []
        view.did = { did.append($0) }
        XCTAssertTrue(items[1].accessibilityPerformPress())
        XCTAssertEqual(did, [.clicked(page: 7, item: 1)])
        _ = try up(window)
        XCTAssertEqual(said, ["1，你好"], "once")
        _ = try up(said: "2，拟好", window)
        _ = try up(said: "", window)
        window.hide()
        _ = try up(said: "2，拟好", window)
        XCTAssertEqual(said, ["1，你好", "2，拟好", "2，拟好"])
        let line = try XCTUnwrap(up(card: true).accessibilityChildren() as? [CandidateItem])[1]
        XCTAssertFalse(line.isAccessibilityEnabled() || line.accessibilityPerformPress())
        XCTAssertEqual(line.accessibilityRole(), .staticText)
    }
}
