import UIKit
import XCTest

/// 快速输入 from the other boards, as a list by folders, and its code row tapped.
final class QuickInputHarnessTests: HarnessCase {
    private var board: String { h.controller.keys.board }

    private func quick() {
        h.controller.panels.act("quick_input")
        h.advance(0.3)
    }

    private func phrases(_ all: [(key: String, content: String, note: String, folder: String)]) throws {
        let book = QuickPhrases(host: try XCTUnwrap(ClipStore.host))
        for p in all {
            XCTAssertTrue(try book.put(old: nil, phrase: QuickPhrase(key: p.key, content: p.content, note: p.note, folder: p.folder, variables: false),
                                       now: ClipStore.now))
        }
    }

    /// One with no keyword is listed while none is typed and typed by a tap; no keyword finds it.
    // @Uat("QU-27")
    func testAPhraseWithNoKeyword() throws {
        try launch()
        let book = QuickPhrases(host: try XCTUnwrap(ClipStore.host))
        _ = try book.importFile(bytes: Data("#wz百度 www.baidu.com\n地址 北京市海淀区\n".utf8))
        h.settings.set(true, forKey: KeyboardPanels.quickListKey)
        quick()
        XCTAssertTrue(try listed().contains("北京市海淀区"))
        try pick("北京市海淀区")
        XCTAssertEqual(h.proxy.text, "北京市海淀区")
        h.otherField()
        h.settings.set(false, forKey: KeyboardPanels.quickListKey)
        quick()
        type("dz")
        XCTAssertFalse(candidate("北京市海淀区").exists)
    }

    /// Entered from the number board, on the letters: a keyword is typed there, 123 and a digit go on with it, and left
    /// from the numbers it stays on them; left without 123, on the letters it brought.
    // @Uat("QU-33")
    func testQuickInputFromTheNumberBoardShowsTheLetters() throws {
        for (nine, letters) in [(false, "QwertyKeys"), (true, "NineKeys")] {
            try launch(nine: nine)
            if !nine { try phrases([("gh", "https://github.com/", "", "")]) }
            let own = h.controller.keys.shownBoard
            app.buttons["key-numbers"].tap()
            XCTAssertEqual(board, "Number", letters)
            app.buttons["key-symbols"].press(forDuration: 0.8)
            XCTAssertEqual(h.controller.keys.shownBoard, own, "\(letters): the letters")
            if nine { type("44") } else { type("gh") }
            XCTAssertTrue(candidate("https://github.com/").waitForExistence(timeout: 5), app.debugDescription)
            app.buttons["key-numbers"].tap()
            XCTAssertEqual(board, "Number")
            // past the one candidate, which 1 would pick (typist's a_keypad_digit_in_quick_input_is_the_keywords_or_picks)
            app.buttons["key-9"].tap()
            XCTAssertEqual(h.proxy.text, "", "9 goes to the keyword")
            XCTAssertEqual(preedit.replacingOccurrences(of: "|", with: "").suffix(3), nine ? "449" : "gh9")
            for _ in 0..<4 { app.buttons["key-backspace"].tap() }
            XCTAssertEqual(board, "Number", "\(letters): left on the board it was on")

            app.buttons["key-back"].tap()
            app.buttons["key-numbers"].tap()
            app.buttons["key-symbols"].press(forDuration: 0.8)
            if nine { type("44") } else { type("gh") }
            for _ in 0..<3 { app.buttons["key-backspace"].tap() }
            XCTAssertEqual(h.controller.keys.shownBoard, own, "\(letters): left without 123, not the numbers")
            XCTAssertEqual(h.proxy.text, "")
        }
    }

    /// From the symbol panel the letters too, and ← of the open list gives them, not the numbers.
    // @Uat("QU-33")
    func testQuickInputFromTheSymbolsAndItsListGoBackToTheLetters() throws {
        try launch()
        try phrases([("gh", "https://github.com/", "", "")])
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5), app.debugDescription)
        quick()
        XCTAssertTrue(app.buttons["key-g"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-backspace"].tap()
        XCTAssertTrue(app.buttons["key-g"].exists)

        h.settings.set(true, forKey: KeyboardPanels.quickListKey)
        app.buttons["key-numbers"].tap()
        quick()
        XCTAssertTrue(app.buttons["quick-list-back"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["quick-list-back"].tap()
        XCTAssertTrue(app.buttons["key-g"].waitForExistence(timeout: 5), "back on the letters: \(board)")
    }

    private var rows: UITableView? {
        func table(_ v: UIView) -> UITableView? { v as? UITableView ?? v.subviews.lazy.compactMap(table).first }
        return h.find("quick-list").flatMap { $0 as? UIView }.flatMap(table)
    }

    private func listed() throws -> [String] {
        let list = try XCTUnwrap(rows, app.debugDescription)
        return (0..<list.numberOfRows(inSection: 0)).map { i in
            let cell = list.dataSource?.tableView(list, cellForRowAt: IndexPath(row: i, section: 0))
            return (cell?.contentConfiguration as? UIListContentConfiguration)?.text ?? ""
        }
    }

    private func pick(_ text: String) throws {
        let list = try XCTUnwrap(rows), at = try XCTUnwrap(try listed().firstIndex(of: text))
        list.delegate?.tableView?(list, didSelectRowAt: IndexPath(row: at, section: 0))
        h.settle()
        h.advance(0.3)
    }

    private func tabs() -> [String] {
        (0..<8).map { app.buttons["quick-tab-\($0)"] }.prefix { $0.exists }.map(\.label)
    }

    private func chosen() -> [String] { (0..<8).map { app.buttons["quick-tab-\($0)"] }.filter { $0.exists && $0.isSelected }.map(\.label) }

    /// The list by its entries' folders: 全部 first, one chosen at a time, each folder its own entries; opened again on
    /// 全部. All in one folder: no row of them.
    // @Uat("QU-34")
    func testTheListIsSeenByFolders() throws {
        try launch()
        let all = [("dz", "幸福路 1 号", "家里地址", ""), ("hy", "三点开会", "会议", "工作"), ("hh", "哈哈哈哈", "哈哈", "聊天"),
                   ("kh", "您好王总", "客户", "工作")]
        try phrases(all.map { (key: $0.0, content: $0.1, note: $0.2, folder: $0.3) })
        h.settings.set(true, forKey: KeyboardPanels.quickListKey)
        quick()
        XCTAssertTrue(app.buttons["quick-tab-0"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(tabs(), ["全部", "未分类", "工作", "聊天"])
        XCTAssertEqual(chosen(), ["全部"])
        let whole = try listed()
        XCTAssertEqual(Set(whole), Set(all.map(\.1) + ["＋添加"]))
        app.buttons["quick-tab-2"].tap()
        XCTAssertEqual(chosen(), ["工作"])
        XCTAssertEqual(try listed(), ["三点开会", "您好王总", "＋添加"])
        app.buttons["quick-tab-0"].tap()
        XCTAssertEqual(chosen(), ["全部"])
        XCTAssertEqual(try listed(), whole)
        app.buttons["quick-tab-2"].tap()
        try pick("您好王总")
        XCTAssertEqual(fieldText(), "您好王总", "the entry's own place, past the one of another folder")

        quick()
        XCTAssertTrue(app.buttons["quick-tab-0"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(chosen(), ["全部"], "opened anew")
        app.buttons["quick-tab-2"].tap()
        try pick("＋添加")
        XCTAssertEqual(app.staticTexts["notice"].label, "在幽默输入法 App 的「快速输入」里添加")
    }

    // @Uat("QU-34")
    func testAListInOneFolderHasNoTabs() throws {
        try launch()
        try phrases([("hy", "三点开会", "会议", "工作"), ("kh", "您好王总", "客户", "工作")])
        h.settings.set(true, forKey: KeyboardPanels.quickListKey)
        quick()
        XCTAssertTrue(app.buttons["quick-list-back"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(tabs(), [])
    }

    /// A tap in the code row puts the cursor there and quick input goes on, its candidates the new keyword's; so does a
    /// finger held along it.
    // @Uat("QU-302")
    func testATapOnTheCodeRowMovesTheCursor() throws {
        try launch()
        try phrases([("gz", "甲甲", "", ""), ("gaz", "乙乙", "", "")])
        quick()
        type("gz")
        XCTAssertTrue(candidate("甲甲").waitForExistence(timeout: 5), app.debugDescription)
        func bar(in v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(bar).first }
        let b = try XCTUnwrap(bar(in: h.controller.view))
        let row = try XCTUnwrap(h.find("preedit") as? UILabel)
        // past what comes before the code (快速输入's name), between its two letters
        let text = try XCTUnwrap(row.text), g = try XCTUnwrap(text.range(of: "gz")).lowerBound
        let to = String(text[...g]) as NSString
        b.tapCode(atX: to.size(withAttributes: [.font: row.font as Any]).width)
        type("a")
        XCTAssertTrue(candidate("乙乙").waitForExistence(timeout: 5), "gaz: \(app.debugDescription)")
        XCTAssertEqual(preedit.replacingOccurrences(of: "|", with: "").suffix(3), "gaz")
        b.holdCode(.began, atX: 0)
        b.holdCode(.changed, atX: 1000)
        b.holdCode(.ended, atX: 1000)
        h.settle()
        XCTAssertEqual(preedit.replacingOccurrences(of: "|", with: "").suffix(3), "gaz")
        XCTAssertTrue(candidate("乙乙").exists)
        XCTAssertEqual(h.proxy.text, "", "still in quick input")
    }
}
