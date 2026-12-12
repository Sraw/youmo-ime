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

    func testTheFixturesAreRead() {
        XCTAssertFalse(Self.lackingQ.isEmpty, "SceneBytes.test.ets not read beside the sources")
        XCTAssertFalse(Self.previewQ.isEmpty)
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

    func testAnotherFormatIsRefused() {
        var b = bytes(Self.previewQ)
        b[0] = 2
        XCTAssertEqual(thrown { _ = try SceneBytes.readPopup(b) }, "the scene's bytes are format 2, not 1")
        XCTAssertEqual(thrown { _ = try SceneBytes.read(b) }, "the scene's bytes are format 2, not 1")
    }

    func testBytesLeftOverAreRefused() {
        XCTAssertEqual(thrown { _ = try SceneBytes.readPopup(bytes(Self.previewQ + "00")) }, "1 of the scene's bytes not read")
        XCTAssertEqual(thrown { _ = try SceneBytes.read(bytes(Self.lackingQ + "0000")) }, "2 of the scene's bytes not read")
    }

    func testProblemsAndNumbersAreAnswersToo() throws {
        // tag 1: one problem, line 3, "x"
        guard case let .problems(p) = try SceneBytes.readPopup(bytes("0101" + "01000000" + "03000000" + "01000000" + "78"))
        else { return XCTFail("no problems") }
        XCTAssertEqual(p.count, 1)
        XCTAssertEqual(p.first?.line, 3)
        XCTAssertEqual(p.first?.message, "x")
        // tag 0, kind 2: the numbers 1.5 and 2
        guard case let .numbers(n) = try SceneBytes.readPopup(bytes("010002" + "02000000" + "000000000000f83f" + "0000000000000040"))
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
}
