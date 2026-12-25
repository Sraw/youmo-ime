import XCTest
@testable import Youmo

/// 实时日志: our own lines, and of an error its number alone.
final class JournalTests: XCTestCase {
    private var dir: URL!

    override func setUpWithError() throws {
        dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    }

    override func tearDown() {
        // the app's own again
        Journal.open(keyboard: false)
        try? FileManager.default.removeItem(at: dir)
    }

    // @Uat("ST-29")
    func testAnErrorsWordsStayOut() {
        journalOpen(dir: dir.path, keyboard: true, verbose: true)
        Journal.note("engine opened", ["ms": 12])
        Journal.error("words not copied", NSError(domain: "x", code: 513, userInfo: [NSLocalizedDescriptionKey: "你好世界"]))
        let text = journalRead(dir: dir.path)
        XCTAssertTrue(text.contains("engine opened") && text.contains("12"), text)
        XCTAssertTrue(text.contains("words not copied") && text.contains("513"), text)
        XCTAssertFalse(text.contains("你好"), text)
        journalClear(dir: dir.path)
        XCTAssertFalse(journalRead(dir: dir.path).contains("engine opened"))
    }

    /// An export says what it is of and nothing of the user's.
    func testTheHeaderOfAnExport() {
        let h = LogsView.header()
        for part in ["Device Info", "Build Info", AboutView.version, AboutView.data, "Engine panics: "] { XCTAssertTrue(h.contains(part), "\(part)\n\(h)") }
        XCTAssertFalse(h.contains(UIDevice.current.name), h)
    }
}
