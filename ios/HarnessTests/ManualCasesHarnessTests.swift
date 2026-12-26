import UIKit
import XCTest

/// uat cases whose iOS line was done by hand, where the harness reaches all they ask.
final class ManualCasesHarnessTests: HarnessCase {
    private func until(_ what: String, _ done: @escaping () -> Bool) {
        let e = Expect(predicate: NSPredicate { _, _ in done() }, object: nil)
        XCTAssertEqual(waiter([e], timeout: 5), .completed, "\(what): \(fieldText())\n\(app.debugDescription)")
    }

    private func pick(_ word: String) {
        XCTAssertTrue(candidate(word).waitForExistence(timeout: 5), app.debugDescription)
        candidate(word).tap()
        until("\(word) typed") { self.fieldText().hasSuffix(word) }
    }

    /// 拼音 18 键: n i h a o on the keys holding them offers 你好 among the first five; 双拼九键 (小鹤 n i h c) too.
    // @Uat("KB-345")
    func testPinyin18AndShuangpinNineType() throws {
        try launch(options: "pinyin_keyboard=Keys18", key: "key-space")
        XCTAssertEqual(h.controller.keys.shownBoard, "Pinyin18")
        // a key's letters are its label; a short one, not a word such as shift's
        for c in "nihao" {
            app.buttons.matching(NSPredicate { o, _ in
                guard let e = o as? HElement, e.identifier.hasPrefix("key-") else { return false }
                return e.label.count <= 4 && e.label.lowercased().contains(c)
            }).firstMatch.tap()
        }
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        let first = (0..<5).map { app.buttons["cand-\($0)"] }.map { $0.exists ? $0.label : "" }
        XCTAssertTrue(first.contains("你好"), "\(first)")
        pick("你好")

        try launch(methods: "engine-shuangpin,engine-pinyin", options: "shuangpin_keyboard=NineKeys", key: "key-6")
        XCTAssertEqual(h.controller.keys.shownBoard, "ShuangpinNine")
        // n i h c: 6 4 4 2
        type("6442")
        pick("你好")
    }

    /// 英文标点 from ⋯: the comma key's face and what it types turn to `,` at once, and back to `，`.
    // @Uat("TB-346")
    func testTheCommaKeyFollowsThePunctuationToggle() throws {
        try launch()
        let comma = app.buttons["key-comma"]
        XCTAssertEqual(comma.label, "，")
        toggle(chinese: false)
        XCTAssertEqual(comma.label, ",")
        comma.tap()
        until("an English comma") { self.fieldText() == "," }
        toggle(chinese: true)
        XCTAssertEqual(comma.label, "，")
        comma.tap()
        until("a Chinese comma") { self.fieldText() == ",，" }
    }

    private func toggle(chinese: Bool) {
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-more"].tap()
        XCTAssertTrue(app.buttons["more-punctuation"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["more-punctuation"].tap()
        XCTAssertEqual(app.buttons["more-punctuation"].value as? String, chinese ? "已开" : "已关")
        app.buttons["more-close"].tap()
        XCTAssertTrue(app.buttons["key-comma"].waitForExistence(timeout: 5), app.debugDescription)
    }

    private func openPanel(_ name: String) {
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-\(name)"].tap()
    }

    private func any(_ id: String) -> HElement { app.descendants(matching: 0).matching(identifier: id).firstMatch }

    private func symbols() {
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5), app.debugDescription)
    }

    /// 清空学到的 in the App while the keyboard is up: no 最近 after, and # alone in it once tapped (@ not written back).
    // @Uat("WD-77")
    func testClearingLearnedClearsTheRecentSymbols() throws {
        try launch()
        symbols()
        app.buttons["category-ascii"].tap()
        app.buttons["symbol-@"].tap()
        until("@ typed") { self.fieldText() == "@" }
        // what 全部清空 does to the settings the keyboard shares
        RecentSymbols.clear(in: h.settings)
        symbols()
        XCTAssertFalse(app.buttons["category-recent"].exists, "最近 after the clear")
        app.buttons["category-ascii"].tap()
        app.buttons["symbol-#"].tap()
        until("# typed") { self.fieldText() == "@#" }
        symbols()
        XCTAssertTrue(app.buttons["category-recent"].exists, app.debugDescription)
        app.buttons["category-recent"].tap()
        XCTAssertTrue(app.buttons["symbol-#"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(app.buttons["symbol-@"].exists, "@ written back to 最近")
    }

    /// A copy with HTML alone: 粘贴 types its text without the tags and keeps it in 最近; of two items, the first with
    /// no text, the second's.
    // @Uat("TB-345")
    func testHtmlOnlyCopiesPasteTheirText() throws {
        try launch(["-testPanels", "YES", "-fillClips", "0"])
        // bytes, as another app's copy arrives
        UIPasteboard.general.items = [["public.html": Data("<b>粗体</b>字".utf8)]]
        openPanel("clipboard")
        XCTAssertTrue(app.buttons["clip-paste"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["clip-paste"].tap()
        until("the text of the HTML") { self.fieldText() == "粗体字" }
        // the panel goes with the paste
        openPanel("clipboard")
        XCTAssertTrue(any("clip-0").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(any("clip-0").label, "粗体字")
        app.buttons["clip-back"].tap()
        UIPasteboard.general.items = [["public.html": Data("<img src=\"a.png\">".utf8)], ["public.html": Data("<b>第二项</b>".utf8)]]
        openPanel("clipboard")
        XCTAssertTrue(app.buttons["clip-paste"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["clip-paste"].tap()
        until("the second item's text") { self.fieldText() == "粗体字第二项" }
    }

    /// HTML alone is read in the charset it is in, whatever the phone's language: its own reading where it is UTF-8 or
    /// UTF-16, else the system's, which goes by the charset the page names.
    func testHtmlIsReadInItsOwnCharset() throws {
        try launch()
        let gbk = String.Encoding(rawValue: CFStringConvertEncodingToNSStringEncoding(CFStringEncoding(CFStringEncodings.GB_18030_2000.rawValue)))
        let page = { (charset: String) in "<html><head><meta charset=\"\(charset)\"></head><body><p>联通的汉字</p></body></html>" }
        let rows: [(why: String, bytes: Data?)] = [
            ("GBK, as it says", page("gbk").data(using: gbk)),
            ("UTF-8, as it says", page("utf-8").data(using: .utf8)),
            ("UTF-8 unsaid", "<p>联通的汉字</p>".data(using: .utf8)),
            ("UTF-16 by its mark", "<p>联通的汉字</p>".data(using: .utf16)),
        ]
        for row in rows {
            let copy = pasted(try XCTUnwrap(row.bytes, row.why))
            guard case let .text(text) = copy else { XCTFail("\(row.why): \(copy)"); continue }
            XCTAssertEqual(text.trimmingCharacters(in: .whitespacesAndNewlines), "联通的汉字", row.why)
        }
    }

    /// HTML too long to be read here gives the system's text of it, unless that may be read in the wrong charset.
    // @Uat("TB-345")
    func testHtmlTooLongPastesItsPlainText() throws {
        try launch()
        let long = "<!--" + String(repeating: "a style ", count: 50_000) + "-->"
        XCTAssertGreaterThan(long.utf8.count, ClipTake.mostBytes)
        let copy = pasted(Data("<html><head><meta charset=\"utf-8\">\(long)</head><body><p>联通的汉字</p></body></html>".utf8))
        guard case let .text(text) = copy else { return XCTFail("\(copy)") }
        XCTAssertEqual(text.trimmingCharacters(in: .whitespacesAndNewlines), "联通的汉字")
        XCTAssertEqual(pasted(Data("<html><head>\(long)</head><body><p>联通的汉字</p></body></html>".utf8)), .long)
    }

    private func pasted(_ html: Data) -> ClipTake.Copy {
        UIPasteboard.general.items = [["public.html": html]]
        let read = expectation(description: "read")
        var copy = ClipTake.Copy.none
        DispatchQueue.global().async {
            copy = SystemPasteboard().text(most: ClipTake.pasteBytes)
            read.fulfill()
        }
        wait(for: [read], timeout: 15)
        return copy
    }

    /// HTML copied with its own plain text pastes that.
    func testACopyWithItsOwnPlainTextPastesIt() throws {
        try launch(["-testPanels", "YES", "-fillClips", "0"])
        let p = NSItemProvider()
        for (type, text) in [("public.html", "<b>粗体</b>字"), ("public.utf8-plain-text", "原来的字")] {
            p.registerDataRepresentation(forTypeIdentifier: type, visibility: .all) { $0(Data(text.utf8), nil); return nil }
        }
        UIPasteboard.general.setItemProviders([p], localOnly: false, expirationDate: nil)
        openPanel("clipboard")
        XCTAssertTrue(app.buttons["clip-paste"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["clip-paste"].tap()
        until("the plain text") { self.fieldText() == "原来的字" }
    }

    /// A copied link loses its trackers in 最近, not on the pasteboard; the setting off, it is kept as it was copied.
    // @Uat("TB-13")
    func testACopiedLinkLosesItsTrackers() throws {
        try launch(["-testPanels", "YES", "-fillClips", "0"])
        for (path, on) in [("a", true), ("b", false)] {
            h.settings.asTheApp { h.settings.set(on, forKey: ClipSettings.cleansKey) }
            let link = "https://example.com/\(path)?id=1&utm_source=x"
            UIPasteboard.general.string = link
            openPanel("clipboard")
            XCTAssertTrue(any("clip-0").waitForExistence(timeout: 5), app.debugDescription)
            XCTAssertEqual(any("clip-0").label, on ? "https://example.com/\(path)?id=1" : link)
            XCTAssertEqual(UIPasteboard.general.string, link)
            app.buttons["clip-back"].tap()
        }
    }

    /// Brackets on the clipboard go in as they are: a pair with the cursor after both, a lone one not paired.
    // @Uat("TB-351")
    func testTheClipboardPastesBracketsAsTheyAre() throws {
        try launch(["-testPanels", "YES", "-fillClips", "0"])
        for (copy, typed) in [("（）", "（）"), ("（", "（）（")] {
            UIPasteboard.general.string = copy
            openPanel("clipboard")
            XCTAssertTrue(app.buttons["clip-paste"].waitForExistence(timeout: 5), app.debugDescription)
            app.buttons["clip-paste"].tap()
            until("\(copy) pasted") { self.fieldText() == typed }
            XCTAssertEqual(h.proxy.selection, NSRange(location: typed.utf16.count, length: 0), "the cursor after \(copy)")
            if app.buttons["clip-back"].exists { app.buttons["clip-back"].tap() }
        }
    }

    /// 按键字母 with capitals and repeats: each letter once on the key, and 2 3 spell ni by them.
    // @Uat("T9-97")
    func testNineKeysTypeByTheUsersLetters() throws {
        try launch(["-nineLetters", "ABCN,dDeEfI,ghi,jkl,mno,pqrs,tuv,wxyz"], nine: true)
        XCTAssertTrue(app.buttons["key-2"].label.uppercased().contains("ABCN"), app.buttons["key-2"].label)
        let three = app.buttons["key-3"].label.uppercased()
        XCTAssertTrue(three.contains("DEFI") && !three.contains("DD"), three)
        type("23")
        XCTAssertTrue(candidate("你").waitForExistence(timeout: 5), app.debugDescription)
    }
}
