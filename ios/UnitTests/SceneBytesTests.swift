import XCTest

/// The scene's and the popup's bytes as youmo-scene's wire writes them: the fixtures are HarmonyOS's (SceneBytes.test.ets).
final class SceneBytesTests: XCTestCase {
    // contract: youmo-scene's wire::popup bytes, read here as SceneBytes.test.ets holds them; that file is their one copy,
    // held to the wire by ffi-ohos's a_preview_is_a_popup_scene_once_its_sizes_are_told: a copy here would go stale unseen
    private static let ets = (try? String(contentsOf: URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("harmony/entry/src/test/SceneBytes.test.ets"), encoding: .utf8)) ?? ""

    /// A hex constant of SceneBytes.test.ets: its quoted pieces joined.
    private static func copied(_ name: String) -> String {
        guard let at = ets.range(of: "const \(name) =") else { return "" }
        let end = ets[at.upperBound...].firstIndex(of: ";") ?? ets.endIndex
        return ets[at.upperBound..<end].split(separator: "'", omittingEmptySubsequences: false).enumerated()
            .filter { $0.offset % 2 == 1 }.map { String($0.element) }.joined()
    }

    // a preview of "q" over a 100 px key in the pixel theme (env 1080 by 720 at 2.625): first the texts it lacks,
    // then, told their sizes, the scene
    private static let lackingQ = copied("LACKING_Q")
    private static let previewQ = copied("PREVIEW_Q")
    // two keys, a with a sound of its own
    private static let ownSoundA = copied("OWN_SOUND_A")

    func testTheFixturesAreRead() {
        XCTAssertFalse(Self.lackingQ.isEmpty, "SceneBytes.test.ets not read beside the sources")
        XCTAssertFalse(Self.previewQ.isEmpty)
        XCTAssertFalse(Self.ownSoundA.isEmpty)
    }

    private func bytes(_ hex: String) -> Data {
        var out = Data()
        var i = hex.startIndex
        while i < hex.endIndex {
            let j = hex.index(i, offsetBy: 2)
            out.append(UInt8(hex[i..<j], radix: 16)!)
            i = j
        }
        return out
    }

    private func thrown(_ f: () throws -> Void) -> String {
        do { try f() } catch { return String(describing: error) }
        return ""
    }

    func testAPopupLackingSizesNamesEachTextAndAnswersNothingYet() throws {
        guard case let .lacking(texts) = try SceneBytes.readPopup(bytes(Self.lackingQ)) else { return XCTFail("not lacking") }
        XCTAssertEqual(texts.count, 1)
        XCTAssertEqual(texts.first?.text, "q")
        XCTAssertEqual(texts.first?.font, "system")
        XCTAssertEqual(texts.first?.weight, 400)
        XCTAssertEqual(texts.first?.size, 60.375)
        XCTAssertEqual(texts.first?.letterSpacing, 0)
    }

    func testItsSceneOnceToldIsTheKeyWithItsLetter() throws {
        guard case let .scene(scene) = try SceneBytes.readPopup(bytes(Self.previewQ)) else { return XCTFail("no scene") }
        XCTAssertTrue(scene.width > 0 && scene.height > 0)
        let texts = (scene.keys.flatMap { $0.ops(pressed: false) } + scene.base).compactMap { op -> String? in
            if case let .text(t) = op { return t.text }
            return nil
        }
        XCTAssertTrue(texts.contains("q"), "\(texts)")
    }

    func testAKeysOwnSoundIsRead() throws {
        guard case let .scene(scene) = try SceneBytes.read(bytes(Self.ownSoundA)) else { return XCTFail("no scene") }
        XCTAssertEqual(scene.keys.map(\.ownSound), ["own.wav", nil])
    }

    /// youmo-scene's Scene::backspace_on_top.
    func testBackspaceIsOnTopOnlyInTheTopRow() throws {
        guard case let .scene(q) = try SceneBytes.readPopup(bytes(Self.previewQ)) else { return XCTFail("no scene") }
        let key = try XCTUnwrap(q.keys.first)
        func onTop(_ keys: [(role: String?, top: Double)]) -> Bool {
            var s = q
            s.keys = keys.map {
                var k = key
                k.role = $0.role
                k.bounds = Box(left: 0, top: $0.top, right: 100, bottom: $0.top + 100)
                return k
            }
            return s.backspaceOnTop
        }
        XCTAssertTrue(onTop([(nil, 4), ("backspace", 4), (nil, 304)]))
        // a row a little lower than its neighbours is the top row still
        XCTAssertTrue(onTop([(nil, 0), ("backspace", 49)]))
        XCTAssertFalse(onTop([(nil, 0), ("backspace", 50)]))
        XCTAssertFalse(onTop([(nil, 0), ("backspace", 200)]))
        XCTAssertFalse(onTop([(nil, 0)]))
        XCTAssertFalse(onTop([]))
    }

    func testAnotherFormatIsRefused() {
        var b = bytes(Self.previewQ)
        b[0] = 3
        XCTAssertEqual(thrown { _ = try SceneBytes.readPopup(b) }, "the scene's bytes are format 3, not 2")
        XCTAssertEqual(thrown { _ = try SceneBytes.read(b) }, "the scene's bytes are format 3, not 2")
    }

    func testBytesLeftOverAreRefused() {
        XCTAssertEqual(thrown { _ = try SceneBytes.readPopup(bytes(Self.previewQ + "00")) }, "1 of the scene's bytes not read")
        XCTAssertEqual(thrown { _ = try SceneBytes.read(bytes(Self.lackingQ + "0000")) }, "2 of the scene's bytes not read")
    }

    func testProblemsAndNumbersAreAnswersToo() throws {
        // tag 1: one problem, line 3, "x"
        guard case let .problems(p) = try SceneBytes.readPopup(bytes("0201" + "01000000" + "03000000" + "01000000" + "78"))
        else { return XCTFail("no problems") }
        XCTAssertEqual(p.count, 1)
        XCTAssertEqual(p.first?.line, 3)
        XCTAssertEqual(p.first?.message, "x")
        // tag 0, kind 2: the numbers 1.5 and 2
        guard case let .numbers(n) = try SceneBytes.readPopup(bytes("020002" + "02000000" + "000000000000f83f" + "0000000000000040"))
        else { return XCTFail("no numbers") }
        XCTAssertEqual(n, [1.5, 2])
    }

    func testAskedAgainWithTheSizesToldUntilAnswered() throws {
        let answers = [Self.lackingQ, Self.previewQ]
        var asked = 0
        var told: [String] = []
        _ = try SceneRounds.scene({
            defer { asked += 1 }
            switch try SceneBytes.readPopup(bytes(answers[asked])) {
            case let .scene(s): return .scene(s)
            case let .lacking(l): return .lacking(l)
            case let .problems(p): return .problems(p)
            case .numbers: throw SceneError(description: "numbers")
            }
        }, tell: { told += $0.map(\.text) })
        XCTAssertEqual(asked, 2)
        XCTAssertEqual(told, ["q"])
    }
    private func rect(_ l: Double, _ t: Double, _ r: Double, _ b: Double) -> Shape {
        .rect(Box(left: l, top: t, right: r, bottom: b), [])
    }

    private func at(_ b: Box) -> String { "\(Int(b.left)),\(Int(b.top)),\(Int(b.right)),\(Int(b.bottom))" }

    private func slot(_ ops: [Op]) -> SlotNode {
        SlotNode(kind: "nine-side", id: nil, bounds: Box(left: 0, top: 100, right: 60, bottom: 400), ops: ops, list: nil, show: 4)
    }

    private let label = Op.text(TextOp(text: "，", x: 30, baseline: 200, font: "", weight: 400, size: 20, color: 1, scaleX: 1,
                                        rotation: 0, letterSpacing: 0, stroke: nil, shadow: nil))

    // a list over a slot shows its items in the face the slot draws, not in the keys' gap around it
    func testASlotsFaceIsItsFillsNotItsShadowNorItsText() {
        // the shadow wider, the depth's fill under the face's, a label
        let shadow = Op.shadow(rect(-4, 96, 64, 410), blur: 4, 0)
        let ops = [shadow, Op.fill(rect(5, 110, 55, 395), 1, less: rect(5, 110, 55, 390)), Op.fill(rect(5, 110, 55, 390), 2, less: nil), label]
        XCTAssertEqual(at(slot(ops).face()), "5,110,55,395")
        XCTAssertEqual(at(slot([shadow]).face()), "0,100,60,400")
    }

    func testASlotsFaceIsAnyKindOfFillCutToTheSlot() {
        XCTAssertEqual(at(slot([.gradient(rect(5, 110, 55, 395), angle: 0, stops: [(1, 0), (2, 1)])]).face()), "5,110,55,395")
        XCTAssertEqual(at(slot([.nineSlice(rect(4, 108, 56, 396), file: "key.9.png", insets: [1, 1, 1, 1], pxPerDp: 3, fallback: nil)]).face()),
                       "4,108,56,396")
        // a picture past the slot's edge: the slot's edge
        XCTAssertEqual(at(slot([.picture(rect(-10, 90, 50, 390), blurDp: nil, brightness: nil, over: nil)]).face()), "0,100,50,390")
    }

    // a borderless theme fills nothing: its border line, else the keys' gap
    func testASlotWithNoFillHasItsBorderOrTheKeysGapForItsFace() {
        XCTAssertEqual(at(slot([.stroke(rect(6, 111, 54, 394), width: 2, 1), label]).face()), "6,111,54,394")
        func key(_ l: Double, _ t: Double, _ r: Double, _ b: Double, _ face: Shape) -> KeyNode {
            KeyNode(id: "k", kind: "key", role: nil, shape: face, bounds: Box(left: l, top: t, right: r, bottom: b), hit: face,
                    states: [], faces: [:], a11y: "", actions: [:], label: nil)
        }
        // a letter inset 4 by 5 (its depth below), the space bar further in
        let keys = [key(60, 100, 160, 200, rect(64, 105, 156, 193)), key(60, 200, 260, 300, rect(90, 220, 230, 280))]
        XCTAssertEqual(at(slot([label]).face(keys: keys)), "4,105,56,395")
        XCTAssertEqual(at(slot([label]).face()), "0,100,60,400")
    }
}
