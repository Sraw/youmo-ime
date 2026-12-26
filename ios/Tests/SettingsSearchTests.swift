import SwiftUI
import XCTest
@testable import Youmo

/// Every result of settings search opens a page here and lights its row on it.
final class SettingsSearchTests: XCTestCase {
    private var window: UIWindow!

    override func setUpWithError() throws {
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        window = UIWindow(windowScene: scene)
        window.frame = window.screen.bounds
        window.isHidden = false
    }

    override func tearDown() {
        window.isHidden = true
        window.rootViewController = nil
    }

    private func wait(_ seconds: Double, until done: () -> Bool) {
        let end = Date().addingTimeInterval(seconds)
        while !done() && Date() < end { RunLoop.current.run(until: Date().addingTimeInterval(0.02)) }
    }

    /// The row lit on [f]'s page; nil for none.
    private func lit(_ f: FoundSetting) -> String? {
        let aim = SearchAim(rows: SearchOpened.rows(f))
        window.rootViewController = UIHostingController(rootView: Pages { SearchOpened(found: f, aim: aim) })
        wait(12) { aim.last != nil }
        aim.stop()
        return aim.last
    }

    /// [puts] as the app stores them, till the test ends.
    private func store(_ puts: [String: SettingValue]) {
        let before = puts.keys.map { ($0, Shared.settings?.object(forKey: $0)) }
        addTeardownBlock { for (k, v) in before { Shared.settings?.set(v, forKey: k) } }
        for (k, v) in puts { SettingValues.put(k, v) }
    }

    /// What shows every row there is, a layout for code tables with it.
    private func showAll() throws {
        let fixture = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("uat/fixtures/layouts/uat-split-1.0.layout")
        let bytes = try Data(contentsOf: fixture), taken = try LayoutModel.page()
        let id = taken.open(bytes: bytes, theme: nil).id
        _ = try taken.save(bytes: bytes)
        addTeardownBlock { _ = try? LayoutModel.page().delete(id: id) }
        // read anew, the layout among them
        let puts = try LayoutModel.page().ticked(id: id, asked: ["table"], ticked: ["table"], imported: true)
        store(Dictionary(uniqueKeysWithValues: puts.map { ($0.key, .text(text: $0.value)) }))
        XCTAssertNotNil(try LayoutModel.page().keyboards(im: InputMethod.wubi), "not taken for tables: \(id) \(puts)")
        let nine = SettingValue.text(text: "NineKeys")
        store(["pinyin_keyboard": nine, "shuangpin_keyboard": nine, "english_keyboard": nine, "key_drawing": .text(text: "StrokeFilter"),
               "AuxCode": .text(text: "Imported"), "Fuzzy/IN_ING": .bool(on: true)])
    }

    // @Uat("ST-168")
    func testEveryResultHasAPageAndARow() throws {
        try showAll()
        let all = SettingsFinder(english: false, tableLayouts: true).all()
        XCTAssertGreaterThan(all.count, 150)
        var seen = Set<String>(), wrong: [String] = []
        for f in all {
            guard SearchOpened.page(f) != nil else {
                XCTAssertEqual(f.page, "Packs", "\(f.id): no page")
                continue
            }
            guard !f.row.isEmpty, seen.insert(f.page + " " + f.row).inserted else { continue }
            let row = lit(f)
            // the switch is of the text pack's table, which these tests go without: testSettingsSearch
            if f.row == "rare/switch" && row == nil { continue }
            if row != f.row { wrong.append("\(f.page) \(f.row): \(row ?? "none") lit, via \(f.via)") }
        }
        XCTAssertGreaterThan(seen.count, 100)
        XCTAssertEqual(wrong, [], wrong.joined(separator: "\n"))
    }

    // @Uat("ST-47")
    func testAHiddenRowIsShownByWhatShowsIt() {
        store(["pinyin_keyboard": .text(text: "Full"), "key_drawing": .text(text: "Off")])
        let all = SettingsFinder(english: false, tableLayouts: false).all()
        for (row, by) in ["t9_multi_tap": "pinyin_keyboard", "stroke_lift": "key_drawing", "AuxCodeMode": "AuxCode", "AuxCodeButton": "AuxCode",
                         "AuxCodeDirect": "AuxCode", "FuzzyEven": "Fuzzy"] {
            XCTAssertEqual(all.first { $0.row == row }.flatMap(lit), by)
        }
    }

    // @Uat("ST-681")
    func testTheTwoWaysIntoTheAuxCodeAreFoundAndLit() {
        store(["AuxCode": .text(text: "Hexing")])
        for (words, row) in ["候选栏显示": "AuxCodeButton", "双拼直接接着打": "AuxCodeDirect", "直接辅助码": "AuxCodeDirect"] {
            let f = find(words).first
            XCTAssertEqual(f?.row, row, words)
            XCTAssertEqual(f.flatMap(lit), row, words)
        }
    }

    /// The generic pages' rows by the very names they show.
    func testResultsAreNamedAsTheirRows() {
        var shown: [String: String] = [:]
        for s in [SettingTexts.shared, SettingTexts.keys, SettingTexts.sound, SettingTexts.clipboard, SettingTexts.look] {
            for i in s.flatMap(\.items) { shown[i.searchedAs ?? i.id] = i.title }
        }
        let all = SettingsFinder(english: false, tableLayouts: true).all().filter { shown[$0.row] != nil && $0.id == "pref:\($0.row)" && $0.page != "Gestures" }
        XCTAssertGreaterThan(all.count, 40)
        for f in all { XCTAssertEqual(f.title, shown[f.row], f.id) }
    }

    private func find(_ words: String, tableLayouts: Bool = false) -> [FoundSetting] {
        SettingsFinder(english: false, tableLayouts: tableLayouts).find(query: words, added: ["engine-pinyin", "keyboard-us"])
    }

    // @Uat("ST-158")
    func testOtherNames() {
        XCTAssertEqual(find("震动").first?.row, "haptic_on_keypress")
        XCTAssertEqual(find("震动").first?.said.contains("也叫 震动"), true)
        XCTAssertEqual(find("罕见字").first?.page, "RareChars")
        XCTAssertEqual(find("夜间模式").first?.row, "follow_system_dark_mode")
        XCTAssertEqual(find("键盘高度").first?.row, "keyboard_height_level")
        // 全部字根's own words name it
        XCTAssertFalse(find("键盘高度").contains { $0.id.hasPrefix("value:") && !$0.id.contains("/KeyLabels=Roots") })
    }

    /// What is in a title bar has no row to light: where it is, is said.
    // @Uat("ST-167")
    func testWhatIsInATitleBarSaysWhere() {
        let all = find("全部恢复默认").filter { $0.title == "全部恢复默认" }
        XCTAssertFalse(all.isEmpty)
        for f in all {
            XCTAssertTrue(f.row.isEmpty, f.id)
            XCTAssertTrue(f.said.hasSuffix("右上角 ⋯ 里") || f.said.hasSuffix("右上角"), f.said)
        }
    }

    // @Uat("ST-194")
    func testTheTablesKeyboardWithALayoutForItAlone() {
        XCTAssertFalse(find("键盘").contains { $0.row == "table_keyboard_layout" })
        XCTAssertEqual(find("键盘", tableLayouts: true).filter { $0.row == "table_keyboard_layout" }.count, 5)
    }

    func testFindingAsTyped() {
        let model = SettingsSearch()
        model.query = "模糊音"
        wait(10) { !model.found.isEmpty }
        XCTAssertEqual(model.found.first?.row, "Fuzzy")
        XCTAssertFalse(model.none)
        model.query = "没有这样的设置"
        XCTAssertTrue(model.found.isEmpty && model.none)
        model.query = " "
        XCTAssertTrue(model.found.isEmpty && !model.none, "nothing typed is not nothing found")
    }

    /// A letter's results within a frame, the slowest of the queries typed.
    func testTypingDoesNotWait() {
        let finder = SettingsFinder(english: false, tableLayouts: true)
        var slowest = 0.0
        for q in ["按", "按键", "按键声", "a", "an", "anj", "anjian", "长按", "滑动", "主题"] {
            let from = Date()
            _ = finder.find(query: q, added: nil)
            slowest = max(slowest, Date().timeIntervalSince(from))
        }
        print("settings search: slowest query \(Int(slowest * 1000)) ms")
        XCTAssertLessThan(slowest, 0.1)
    }

    /// 滑动列 is a card of its own there: chosen as the page appears, before anything is pointed at.
    func testThePageKnowsItsRowsFromTheStart() {
        let f = SettingsFinder(english: false, tableLayouts: false).all().first { $0.row == "keys/board/scroll" }!
        XCTAssertEqual(SearchAim(rows: SearchOpened.rows(f)).rows, ["keys/board/scroll"])
    }

    func testARowNotThereIsGivenUpAndStopped() {
        let aim = SearchAim()
        var asked: [String] = []
        aim.came("by")
        aim.point(at: ["gone", "", "by"]) { asked.append($0) }
        wait(4) { aim.last != nil }
        XCTAssertEqual(aim.last, "by")
        XCTAssertEqual(Set(asked), ["gone", "by"])
        XCTAssertEqual(aim.lit, "by")
        wait(2) { aim.lit == nil }
        XCTAssertNil(aim.lit)
        aim.point(at: ["by"]) { _ in }
        aim.stop()
        wait(0.6) { aim.lit != nil }
        XCTAssertNil(aim.lit, "left before it was lit")
    }
}
