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

    /// In a password, shown by its content's kind or by its eye, it works as anywhere, and nothing of its use is kept.
    // @Uat("QU-13", "QU-32")
    func testQuickInputAndUnicodeInAPassword() throws {
        for eye in [false, true] {
            try launch()
            if !eye { try phrases([("gh", "https://github.com/", "", ""), ("gg", "https://google.com/", "", "")]) }
            let host = try XCTUnwrap(ClipStore.host)
            let kept = { try? FileManager.default.subpathsOfDirectory(atPath: host).sorted()
                .map { ($0, FileManager.default.contents(atPath: host + "/" + $0)) } }
            h.otherField { if eye { $0.isSecureTextEntry = true } else { $0.textContentType = .password } }
            if eye {
                XCTAssertFalse(h.controller.learning)
                h.proxy.isSecureTextEntry = false
            }
            let before = try XCTUnwrap(kept())
            quick()
            type("gg")
            candidate("https://google.com/").tap()
            XCTAssertEqual(h.proxy.text, "https://google.com/")
            ClipStore.later.sync {}
            let after = try XCTUnwrap(kept())
            XCTAssertEqual(before.map(\.0), after.map(\.0))
            XCTAssertEqual(before.map(\.1), after.map(\.1), "its use written")

            app.buttons["key-numbers"].press(forDuration: 0.8)
            XCTAssertTrue(h.until { preedit.hasPrefix("Unicode") }, app.debugDescription)
            type("smile")
            let found = app.buttons["cand-0"]
            XCTAssertTrue(found.waitForExistence(timeout: 5), app.debugDescription)
            found.tap()
            XCTAssertTrue(h.proxy.text.hasPrefix("https://google.com/") && h.proxy.text != "https://google.com/", h.proxy.text)
            XCTAssertEqual(KeyboardViewController.lastCommit.repeat(password: false, typing: false), "", "重复上屏 has nothing of it")
        }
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

    /// Its keywords are typed on letters: opened on 注音, 笔画 or 乱序17 the 26 keys show, their own again after.
    // @Uat("QU-342")
    func testQuickInputOnKeysWithNoLettersShowsTheTwentySix() throws {
        let rows = [("engine-pinyin", "pinyin_keyboard=ZhuyinNine", "key-space"), ("engine-pinyin", "pinyin_keyboard=ZhuyinFull", "key-lang"),
                    ("engine-stroke", "", "key-reset"), ("engine-shuangpin", "ShuangpinProfile=Luan17", "key-lang")]
        try eachRow(rows, { "\($0.0) \($0.1)" }) { im, options, key in
            try launch(methods: "\(im),keyboard-us", options: options, key: key)
            func ids() -> [String] { h.controller.keys.scene?.keys.map(\.id) ?? [] }
            let own = ids()
            quick()
            XCTAssertTrue("qwertyuiopasdfghjklzxcvbnm".allSatisfy { ids().contains(String($0)) }, "\(ids())")
            type("gh")
            XCTAssertTrue(preedit.contains("gh"), preedit)
            for _ in 0..<3 { app.buttons["key-backspace"].tap() }
            XCTAssertEqual(ids(), own, "its own again")
            // left by hiding the keyboard, the next field has them too
            quick()
            h.otherField()
            XCTAssertEqual(ids(), own, "another field")
        }
    }

    /// Something over a password shown by its eye takes what is typed away, quick input with it: its own keys then.
    // @Uat("QU-342")
    func testQuickInputPutAwayOverAShownPasswordGivesTheKeysBack() throws {
        try launch(methods: "engine-stroke,keyboard-us", key: "key-reset")
        h.otherField { $0.isSecureTextEntry = true }
        h.proxy.isSecureTextEntry = false
        let ids = { self.h.controller.keys.scene?.keys.map(\.id) ?? [] }
        // a password starts in English
        app.buttons["key-lang"].tap()
        let own = ids()
        XCTAssertFalse(own.contains("g"), "\(own)")
        quick()
        type("gh")
        h.covered()
        h.uncovered()
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(ids(), own)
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
    // @Uat("QU-34", "TB-488")
    func testTheListIsSeenByFolders() throws {
        try launch()
        let all = [("dz", "幸福路 1 号", "家里地址", ""), ("hy", "三点开会", "会议", "工作"), ("hh", "哈哈哈哈", "哈哈", "聊天"),
                   ("kh", "您好王总", "客户", "工作")]
        try phrases(all.map { (key: $0.0, content: $0.1, note: $0.2, folder: $0.3) })
        h.settings.set(true, forKey: KeyboardPanels.quickListKey)
        quick()
        XCTAssertTrue(app.buttons["quick-tab-0"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(tabs(), ["全部", "未分类", "工作", "聊天"])
        let tab = try XCTUnwrap(h.find("quick-tab-1") as? UIButton)
        let row = try XCTUnwrap(sequence(first: tab as UIView, next: \.superview).first { $0 is UIScrollView } as? UIScrollView)
        XCTAssertTrue(row.touchesShouldCancel(in: tab), "a finger on a tab does not scroll them")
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
        UIPasteboard.general.string = "周报模板"
        try pick("＋添加")
        XCTAssertTrue(h.until { self.notice == "已存为快速输入：周报模板" }, notice)
        XCTAssertEqual(try saved("周报模板")?.folder, "工作", "the folder shown")
    }

    private var notice: String { app.staticTexts["notice"].exists ? app.staticTexts["notice"].label : "" }

    private func saved(_ content: String) throws -> QuickPhrase? {
        try QuickPhrases(host: XCTUnwrap(ClipStore.host)).list().entries.first { $0.content == content }
    }

    /// ＋添加 opens no page from here: the text selected is saved, else what was last copied, said with its start and its
    /// undo; what is there, a password manager's and a selection not told whole are not.
    // @Uat("QU-331")
    func testAddSavesTheSelectionOrTheCopy() throws {
        try launch()
        func add(_ said: String, line: UInt = #line) {
            quick()
            candidate("＋添加").tap()
            XCTAssertTrue(h.until { self.notice == said }, notice, line: line)
        }
        h.otherField(text: "寄到幸福路一号\n三单元三零三室")
        h.proxy.select(NSRange(location: 2, length: 13))
        UIPasteboard.general.string = "别处复制的"
        add("已存为快速输入：幸福路一号 三单元三零三…")
        XCTAssertEqual(try saved("幸福路一号\n三单元三零三室")?.note, "键盘上存的")
        XCTAssertNil(try saved("别处复制的"))
        XCTAssertEqual(h.proxy.text, "寄到幸福路一号\n三单元三零三室", "the field as it was")
        app.buttons["undo"].tap()
        XCTAssertNil(try saved("幸福路一号\n三单元三零三室"))

        h.otherField()
        add("已存为快速输入：别处复制的")
        quick()
        XCTAssertTrue(candidate("别处复制的").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-backspace"].tap()
        add("快速输入里已经有这一条")
        UIPasteboard.general.items = [["public.utf8-plain-text": "hunter2", "org.nspasteboard.ConcealedType": ""]]
        add("敏感内容不存成快速输入")
        XCTAssertNil(try saved("hunter2"))
        UIPasteboard.general.items = []
        add(PhraseActs.nothing)

        h.otherField(text: String(repeating: "很长的一段字", count: 200))
        h.proxy.select(NSRange(location: 0, length: 1200))
        add(PhraseActs.cut)
        XCTAssertEqual(try QuickPhrases(host: XCTUnwrap(ClipStore.host)).list().entries.count, 1)
    }

    /// Nothing to save is said as such, the rest as a paste says it but for its advice to paste; a clip history not written is no matter
    /// of the phrase's. The list open shows the save and its 撤销.
    // @Uat("QU-331")
    func testAddSaysWhatAPasteSays() throws {
        try launch()
        func add(_ copied: String, _ said: String, line: UInt = #line) {
            UIPasteboard.general.string = copied
            quick()
            candidate("＋添加").tap()
            XCTAssertTrue(h.until { self.notice == said }, notice, line: line)
        }
        add("", "没读到：系统没允许，或里面没有文字")
        add(String(repeating: "字", count: 400_000), "内容太长，键盘不读，没存")
        // the paste allowed only once 快速输入 is open again
        quick()
        PhraseActs.save("上门取件", sensitive: false, shows: true, KeyboardViewController.clipboardHost(h.controller))
        XCTAssertTrue(candidate("上门取件").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["undo"].tap()
        XCTAssertFalse(candidate("上门取件").exists)
        XCTAssertNil(try saved("上门取件"))
        app.buttons["key-backspace"].tap()
        // a directory in the clips' place: neither read nor written
        let clips = h.home.appendingPathComponent("clipboard/clips.json")
        try? FileManager.default.removeItem(at: clips)
        try FileManager.default.createDirectory(at: clips.appendingPathComponent("x"), withIntermediateDirectories: true)
        add("下楼取件", "已存为快速输入：下楼取件")
        XCTAssertTrue(app.buttons["undo"].exists)
        XCTAssertNotNil(try saved("下楼取件"))
    }

    /// A web page's password shown by its eye is no secure field any more: still not saved, nor shown.
    // @Uat("QU-331")
    func testAPasswordShownIsNotSaved() throws {
        try launch()
        h.otherField(text: "hunter2")
        h.proxy.isSecureTextEntry = true
        XCTAssertFalse(h.controller.learning)
        h.settle()
        h.proxy.isSecureTextEntry = false
        h.proxy.select(NSRange(location: 0, length: 7))
        h.settle()
        quick()
        candidate("＋添加").tap()
        XCTAssertEqual(notice, "敏感内容不存成快速输入")
        XCTAssertNil(try saved("hunter2"))
    }

    /// An entry of the user's held: 上屏, 复制, 编辑 (the app's) and 删除, which goes from the open list and the file at once and
    /// is back by 撤销; ＋添加 has no menu.
    // @Uat("QU-332")
    func testAnEntryHeldIsDeletedAndPutBack() throws {
        try launch()
        try phrases([("yi", "甲甲", "第一", ""), ("er", "乙乙", "", "")])
        for list in [false, true] {
            h.settings.set(list, forKey: KeyboardPanels.quickListKey)
            quick()
            func held(_ text: String) throws {
                if list {
                    let row = try XCTUnwrap(try listed().firstIndex(of: text)), v = try XCTUnwrap(rows)
                    // a row past the list's end has no cell
                    v.scrollToRow(at: IndexPath(row: row, section: 0), at: .none, animated: false)
                    v.layoutIfNeeded()
                    hold(app.descendants(matching: 0)["quick-list-\(row)"].firstMatch)
                } else {
                    hold(candidate(text))
                }
            }
            try held("＋添加")
            XCTAssertFalse(app.buttons["menu-删除"].exists)
            try held("甲甲")
            XCTAssertTrue(app.buttons["menu-删除"].waitForExistence(timeout: 5), app.debugDescription)
            XCTAssertTrue(app.buttons["menu-上屏"].exists && app.buttons["menu-复制"].exists)
            app.buttons["menu-编辑"].tap()
            XCTAssertEqual(notice, PhraseActs.edit)
            // the app adds one while the keyboard is up
            try phrases([("san\(list)", "丙\(list)", "", "")])
            try held("甲甲")
            app.buttons["menu-删除"].tap()
            XCTAssertEqual(notice, "已删除")
            XCTAssertNil(try saved("甲甲"))
            XCTAssertNotNil(try saved("丙\(list)"), "the app's stays")
            if list { XCTAssertFalse(try listed().contains("甲甲")) } else { XCTAssertFalse(candidate("甲甲").exists) }
            app.buttons["undo-act"].tap()
            XCTAssertEqual(try saved("甲甲")?.note, "第一")
            if list { XCTAssertTrue(try listed().contains("甲甲")) } else { XCTAssertTrue(candidate("甲甲").waitForExistence(timeout: 5)) }
            try held("甲甲")
            app.buttons["menu-上屏"].tap()
            XCTAssertEqual(h.proxy.text, "甲甲")
            h.otherField()
        }
    }

    /// Every entry of the list has its note, or its keyword, those far down too; so in a folder.
    // @Uat("QU-330")
    func testNotesAllTheWayDown() throws {
        try launch()
        try phrases((0..<130).map { ("k\($0)", "内容\($0)", $0 % 2 == 0 ? "注\($0)" : "", $0 % 3 == 0 ? "甲" : "乙") })
        h.settings.set(true, forKey: KeyboardPanels.quickListKey)
        quick()
        func notes() throws {
            let v = try XCTUnwrap(rows)
            for _ in 0..<3 {
                v.scrollToRow(at: IndexPath(row: v.numberOfRows(inSection: 0) - 1, section: 0), at: .bottom, animated: false)
                v.layoutIfNeeded()
                h.advance(0.1)
            }
            var seen = 0
            for i in 0..<v.numberOfRows(inSection: 0) {
                let c = v.dataSource?.tableView(v, cellForRowAt: IndexPath(row: i, section: 0)).contentConfiguration as? UIListContentConfiguration
                guard let n = c?.text.flatMap({ Int($0.dropFirst(2)) }) else { continue }
                XCTAssertEqual(c?.secondaryText, n % 2 == 0 ? "注\(n)" : "k\(n)", "\(i)")
                seen += 1
            }
            XCTAssertGreaterThan(seen, 40)
        }
        try notes()
        app.buttons["quick-tab-1"].tap()
        try notes()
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
