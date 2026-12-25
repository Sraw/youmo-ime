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

    private func panel() -> SymbolPanel { SymbolPanel(store: self.store) { [unowned self] in habits } }

    func testRecentNewestFirstAndKept() {
        let p = panel()
        for s in ["@", "#", "@", "5"] { p.use(s) }
        XCTAssertEqual(p.symbols(SymbolPanel.recent), ["@", "#"])
        XCTAssertEqual(panel().symbols(SymbolPanel.recent), ["@", "#"])
        for i in 0..<20 { p.use("s\(i)") }
        XCTAssertEqual(p.symbols(SymbolPanel.recent).count, RecentSymbols.limit)
    }

    // @Uat("PAN-61")
    func testTheAddressPiecesWholeAfterEnglishAndRemembered() {
        let ids = symbolCategories.map(\.id)
        XCTAssertEqual(ids.firstIndex(of: "url"), ids.firstIndex(of: "ascii").map { $0 + 1 })
        let pieces = symbolCategories.first { $0.id == "url" }!.symbols
        XCTAssertEqual(pieces.joined(separator: " "),
                       "www. https:// http:// .com .cn .com.cn .net .org .edu.cn .gov.cn .io .ai .app .dev .cc .top .me .tv .xyz .html "
                           + "@qq.com @163.com @gmail.com @outlook.com / . : - _ ~ ? & = # % @ +")
        XCTAssertTrue(pieces.joined().unicodeScalars.allSatisfy { ("!"..."~").contains($0) })
        let p = panel()
        let url = p.categories.firstIndex { $0.id == "url" }!
        p.select(url)
        p.use("https://")
        let again = panel()
        again.open()
        XCTAssertEqual(again.selected, url)
        XCTAssertEqual(again.symbols(SymbolPanel.recent), ["https://"])
    }

    // kept by the id: a category before it added since moves its place, not what opens
    func testACategoryKeptByAnOlderBuildIsFound() {
        store.set("arrows", forKey: "symbol_panel_category")
        let p = panel()
        p.open()
        XCTAssertEqual(p.categories[p.selected].name, "箭头")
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

    /// 清掉最近's: what was used since goes, the rest stays; an older build's, without times, is of long ago.
    func testClearedFromATimeOn() {
        store.set(["texts": ["旧"], "clearings": 0], forKey: "picker_recently_used.symbol")
        for (i, s) in ["@", "#"].enumerated() {
            RecentSymbols.use(s, at: Date(timeIntervalSince1970: Double(i + 1)), in: store, habits: true)
        }
        RecentSymbols.clear(from: 2000, in: UserDefaults(suiteName: suite))
        XCTAssertEqual(panel().symbols(SymbolPanel.recent), ["@", "旧"])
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
