import XCTest

/// The symbol panel's 「最近」 under 用我的输入习惯 and the app's 清空学到的.
final class SymbolPanelTests: XCTestCase {
    private let suite = "SymbolPanelTests"
    private var store: UserDefaults!
    private var habits = true

    override func setUp() {
        store = UserDefaults(suiteName: suite)
        store.removePersistentDomain(forName: suite)
    }

    override func tearDown() {
        store.removePersistentDomain(forName: suite)
    }

    private func panel() -> SymbolPanel { SymbolPanel(store: store) { [unowned self] in habits } }

    func testRecentNewestFirstAndKept() {
        let p = panel()
        for s in ["@", "#", "@", "5"] { p.use(s) }
        XCTAssertEqual(p.symbols(SymbolPanel.recent), ["@", "#"])
        XCTAssertEqual(panel().symbols(SymbolPanel.recent), ["@", "#"])
        for i in 0..<20 { p.use("s\(i)") }
        XCTAssertEqual(p.symbols(SymbolPanel.recent).count, RecentSymbols.limit)
    }

    func testWithoutHabitsNeitherShownNorKept() {
        let p = panel()
        p.use("@")
        habits = false
        p.use("#")
        XCTAssertFalse(p.shows(SymbolPanel.recent))
        p.open()
        XCTAssertNotEqual(p.selected, SymbolPanel.recent)
        habits = true
        XCTAssertEqual(p.symbols(SymbolPanel.recent), ["@"], "back as it was, with nothing of the meantime")
    }

    func testClearedByTheAppWhileTheKeyboardIsUp() {
        let p = panel()
        p.use("@")
        RecentSymbols.clear(in: UserDefaults(suiteName: suite))
        XCTAssertFalse(p.shows(SymbolPanel.recent))
        p.use("#")
        XCTAssertEqual(p.symbols(SymbolPanel.recent), ["#"])
    }

    func testAListWrittenFromBeforeTheAppClearedItIsNone() {
        let p = panel()
        p.use("@")
        // what a keyboard whose settings had not caught up would write back
        let stale = store.object(forKey: "picker_recently_used.symbol")
        RecentSymbols.clear(in: UserDefaults(suiteName: suite))
        store.set(stale, forKey: "picker_recently_used.symbol")
        XCTAssertFalse(p.shows(SymbolPanel.recent))
        p.use("#")
        XCTAssertEqual(p.symbols(SymbolPanel.recent), ["#"])
    }

    func testAListKeptBeforeTheCountIsRead() {
        store.set(["@", "#"], forKey: "picker_recently_used.symbol")
        XCTAssertEqual(panel().symbols(SymbolPanel.recent), ["#", "@"])
    }
}
