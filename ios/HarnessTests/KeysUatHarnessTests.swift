import UIKit
import XCTest

/// Android's cases of what each key shows and puts in the field, on the iPhone's own keyboard.
final class KeysUatHarnessTests: UatHarnessCase {
    private func swipeUp(_ key: String) { swipe(key, 0, -50) }

    // MARK: letters

    /// 句首自动大写: at the field's start and after a full stop.
    // @Uat("EN-09")
    func testASentencesFirstLetterIsACapital() throws {
        try launch(["-fieldCaps", "sentences"], methods: "keyboard-us,engine-pinyin")
        type("hi")
        app.buttons["key-space"].tap()
        app.buttons["key-period"].tap()
        type("ok")
        first("Ok")
        wait("Hi. Ok")
    }

    /// A letter swiped up types its corner's digit, nothing left typed.
    // @Uat("KB-03")
    func testALetterSwipedUpTypesItsCorner() throws {
        try launch()
        swipeUp("w")
        wait("2")
        XCTAssertTrue(idle)
    }

    // @Uat("KB-09")
    func testBackspaceTakesACharacter() throws {
        try launch(["-text", "你好"])
        app.buttons["key-backspace"].tap()
        wait("你")
    }

    /// A finger that shifts a little on ⌫ goes on deleting, the field emptied as long as it is held; lifted, it stops.
    // @Uat("KB-11")
    func testBackspaceHeldRepeatsThoughTheFingerShifts() throws {
        let long = String(repeating: "长文本", count: 60)
        try launch(["-text", long])
        var left: [Int] = []
        for t in [1.0, 2.0] { _ = KeyClock.after(t) { left.append(self.h.proxy.text.count) } }
        app.buttons["key-backspace"].press(forDuration: 2.05)
        XCTAssertEqual(left.count, 2)
        XCTAssertGreaterThan(long.count - left[0], 1, "one after another")
        XCTAssertGreaterThan(left[0] - left[1], long.count - left[0], "faster the longer it is held")
        var before = h.proxy.text.count
        h.advance(1)
        XCTAssertEqual(h.proxy.text.count, before, "stopped as the finger lifted")
        let c = at("backspace"), some = app.buttons["key-backspace"].frame.width * 0.12
        let shifts: [CGFloat] = [0] + (0..<10).flatMap { _ in [-some, some] }
        h.touches([shifts.enumerated().map { i, dx in (c.x + dx, c.y, Double(i) * 0.1) }])
        XCTAssertLessThan(h.proxy.text.count, before - 3, "a small shift is no swipe")
        XCTAssertEqual(h.proxy.selection.length, 0)
        before = h.proxy.text.count
        h.advance(1)
        XCTAssertEqual(h.proxy.text.count, before)
    }

    // MARK: typed whole

    /// The keys, the bar and the field with each input method's plainest word.
    // @Uat("PY-01", "KB-01")
    func testASentenceOfPinyin() throws {
        try launch()
        taps(["n", "i"])
        XCTAssertEqual(fieldText(), empty)
        XCTAssertEqual(preedit, "ni")
        XCTAssertTrue(candidate("你").exists)
        XCTAssertFalse(app.buttons["bar-menu"].exists, "the candidates in the toolbar's place")
        taps(["h", "a", "o"])
        app.buttons["key-space"].tap()
        wait("你好")
    }

    // @Uat("TBL-01")
    func testWubisShortCodes() throws {
        try launch(methods: "engine-wubi,keyboard-us", key: "key-q")
        for (code, text) in [("q", "我"), ("w", "我人")] {
            type(code)
            app.buttons["key-space"].tap()
            wait(text)
        }
    }

    /// English among pinyin on the nine keys: letters in the code, not digits.
    // @Uat("T9-70")
    func testEnglishAmongPinyinOnTheNineKeys() throws {
        try launch(nine: true)
        taps("9633474663".map { String($0) })
        first("我的iPhone")
        XCTAssertEqual(preedit, "wo de iphone")
        app.buttons["cand-0"].tap()
        wait("我的iPhone")
        h.otherField()
        taps("474663".map { String($0) })
        XCTAssertEqual(preedit, "iphone")
        app.buttons["key-enter"].tap()
        wait("iphone")
        h.otherField()
        taps("96636546842678244326".map { String($0) })
        first("我们今天去吃饭")
    }

    /// Where on the key the finger came down reaches the engine: s by a's side is read as a, in its middle it is s.
    // @Uat("PY-137")
    func testAKeyTappedNearItsNeighbour() throws {
        try launch()
        type("nih")
        let s = app.buttons["key-s"].frame
        h.touches([[(s.minX + s.width * 0.2, s.midY, 0), (s.minX + s.width * 0.2, s.midY, 0.06)]])
        h.advance(0.3)
        type("o")
        first("你好")
        XCTAssertEqual(preedit, "ni hao")
        h.otherField()
        type("nihso")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertNotEqual(app.buttons["cand-0"].label, "你好")
        XCTAssertFalse(preedit.contains("hao"), preedit)
    }

    /// 98 版: its codes, and its names on the keys.
    // @Uat("TBL-80")
    func testWubi98() throws {
        func face(_ key: String) -> String { h.controller.keys.scene?.keys.first { $0.id == key }?.label ?? "" }
        try launch(methods: "engine-wubi,keyboard-us", options: "WubiVersion=98,Wubi/KeyLabels=Names", key: "key-x")
        XCTAssertEqual(face("x"), "幺")
        XCTAssertEqual(face("g"), "王")
        type("trny")
        first("我")
        app.buttons["key-space"].tap()
        wait("我")
        type("tgj")
        XCTAssertTrue(candidate("年").waitForExistence(timeout: 5))
        try launch(methods: "engine-wubi,keyboard-us", options: "WubiVersion=86,Wubi/KeyLabels=Names", key: "key-x")
        XCTAssertEqual(face("x"), "纟")
        type("trny")
        h.advance(0.5)
        XCTAssertNotEqual(app.buttons["cand-0"].exists ? app.buttons["cand-0"].label : "", "我")
    }

    /// 滑行输入 in English: the trail follows the finger; what is typed goes in first, each word with its space; another
    /// candidate takes the word's place, ⌫ the word whole, a mark the space.
    // @Uat("KB-33")
    func testGlidesInEnglish() throws {
        try launch(["-fieldCaps", "never"], methods: "keyboard-us,engine-pinyin", options: "key_drawing=Glide")
        type("ok")
        var trail = false
        _ = KeyClock.after(0.25) { trail = self.h.controller.keys.touches.trailShown }
        h.touches([glideLine("hello")])
        XCTAssertTrue(trail, "the line under the finger")
        XCTAssertFalse(h.controller.keys.touches.trailShown, "gone with it")
        wait("ok hello ")
        h.touches([glideLine("world")])
        wait("ok hello world ")
        let other = app.buttons["cand-1"].label
        app.buttons["cand-1"].tap()
        XCTAssertTrue(h.until { fieldText() == "ok hello \(other) " }, fieldText())
        h.touches([glideLine("hello")])
        wait("ok hello \(other) hello ")
        app.buttons["key-backspace"].tap()
        XCTAssertTrue(h.until { fieldText().trimmingCharacters(in: .whitespaces) == "ok hello \(other)" }, fieldText())
        h.touches([glideLine("hello")])
        app.buttons["key-comma"].tap()
        XCTAssertTrue(h.until { fieldText().hasSuffix("hello, ") }, fieldText())
    }

    /// 符 held: 快速输入, waiting for its keyword; 123 held: Unicode, nothing listed whatever was copied.
    // @Uat("QU-01", "QU-32")
    func testTheHeldKeysInputs() throws {
        UIPasteboard.general.string = "公园"
        try launch()
        app.buttons["key-symbols"].press(forDuration: 0.8)
        XCTAssertTrue(h.until { said.hasPrefix("快速输入") }, said)
        for traits in [{ _ in }, { (f: FakeProxy) in f.textContentType = .oneTimeCode }] as [(FakeProxy) -> Void] {
            h.otherField(traits)
            app.buttons["key-numbers"].press(forDuration: 0.8)
            XCTAssertTrue(h.until { said.hasPrefix("Unicode") }, said)
            XCTAssertFalse(candidate("公").exists || candidate("公园").exists || app.buttons["cand-0"].exists, app.debugDescription)
            app.buttons["key-backspace"].tap()
            XCTAssertTrue(h.until { !said.hasPrefix("Unicode") }, said)
        }
    }

    // the code row's words, the hint of an input waiting among them
    private var said: String {
        h.settle()
        return app.staticTexts["preedit"].exists ? preedit : ""
    }

    // MARK: addresses

    /// An address's own keys beside Space for , and 。, typed as they are; its starts, then its host's ends.
    // @Uat("KB-22", "KB-47")
    func testAWebAddressField() throws {
        try launch(["-fieldCaps", "never"])
        h.otherField { $0.keyboardType = .URL; $0.autocapitalizationType = .none }
        for k in ["/", "period", "domain"] { XCTAssertTrue(app.buttons["key-\(k)"].exists, k) }
        XCTAssertFalse(app.buttons["key-comma"].exists)
        XCTAssertEqual(app.buttons["key-period"].label, ".")
        app.buttons["key-domain"].tap()
        wait(".com")
        h.otherField { $0.keyboardType = .URL; $0.autocapitalizationType = .none }
        if app.buttons["bar-menu"].exists, app.buttons["bar-menu"].label == "隐藏工具栏" { app.buttons["bar-menu"].tap() }
        XCTAssertEqual(offered, ["https://", "www."])
        app.buttons["address-0"].tap()
        wait("https://")
        XCTAssertEqual(offered, ["www."])
        // by English: pinyin's letters are the bar's till they go in
        app.buttons["key-lang"].tap()
        type("www")
        app.buttons["key-period"].tap()
        type("example")
        XCTAssertEqual(offered, [".com", ".cn", ".com.cn", ".net", ".org"])
        app.buttons["address-1"].tap()
        wait("https://www.example.cn")
        XCTAssertEqual(h.proxy.selection.location, "https://www.example.cn".utf16.count)
        XCTAssertEqual(offered, [])
    }

    private var offered: [String] {
        h.settle()
        return (0..<9).map { app.buttons["address-\($0)"] }.filter(\.exists).map(\.label)
    }

    // MARK: a long press's list

    private func flipPunctuation() {
        h.controller.gesture(.command("punctuation"))
        h.advance(8.5)
    }

    private static let chineseComma = ["。", "？", "！", "：", "；", "“", "‘", "（", "）", "～"]
    private static let englishComma = [".", "?", "!", ":", ";", "\"", "'", "(", ")", "~"]

    /// ， held is one list on every keyboard, in the marks it will type; let go it types the one it opened on, and drawn
    /// in its corner, swiped up, the same.
    // @Uat("KB-73", "KB-75", "KB-83")
    func testTheCommasListOnEveryKeyboard() throws {
        try eachRow([("Full", "comma", "key-n"), ("Keys14", "comma", "key-r1c1"), ("Keys18", "comma", "key-r1c1"),
                     ("ZhuyinFull", "comma", "key-u"), ("ZhuyinNine", "r4c4", "key-r1c2")], { $0.0 }) { keyboard, comma, there in
            try launch(options: "pinyin_keyboard=\(keyboard),key_swipes=@1\\nfn/comma.up\tfirst", key: there)
            var got = list(comma)
            XCTAssertEqual(got.labels, Self.chineseComma, keyboard)
            XCTAssertEqual(got.first, "。", keyboard)
            XCTAssertEqual(fieldText(), empty, "\(keyboard): slid off, nothing typed")
            app.buttons["key-\(comma)"].press(forDuration: 1)
            wait("。", "\(keyboard) held and let go")
            // a function key's swipe is set by the user: 长按首选
            swipeUp(comma)
            wait("。。", "\(keyboard) swiped up")
            flipPunctuation()
            got = list(comma)
            XCTAssertEqual(got.labels, Self.englishComma, keyboard)
            XCTAssertEqual(got.first, ".", keyboard)
            swipeUp(comma)
            wait("。。.", "\(keyboard) swiped up, English marks")
            flipPunctuation()
        }
        // English's own keyboard: half width whatever the toggle; its nine keys' marks are the 1's (testTheNineKeysOne)
        try launch(methods: "keyboard-us,engine-pinyin")
        XCTAssertEqual(list("comma").labels, Self.englishComma)
    }

    /// ，'s list changed once is every keyboard's; a first of the user's is what it opens on and types.
    // @Uat("KB-74", "KB-75")
    func testTheUsersListsReachEveryKeyboard() throws {
        let mine = "fn/comma\tset\t:!\t.\t?\t!\t…"
        try eachRow([("Full", "comma", "key-n"), ("Keys14", "comma", "key-r1c1"), ("ZhuyinNine", "r4c4", "key-r1c2")], { $0.0 }) { keyboard, comma, there in
            try launch(options: "pinyin_keyboard=\(keyboard),key_lists=@2\\n\(mine)", key: there)
            let got = list(comma)
            XCTAssertEqual(got.labels, ["。", "？", "！", "…"], keyboard)
            XCTAssertEqual(got.first, "！", keyboard)
            app.buttons["key-\(comma)"].press(forDuration: 1)
            wait("！", keyboard)
        }
        try launch(nine: true, options: "key_lists=@2\\nt9/5\tset\t:/\tj\tk\tl\t/")
        app.buttons["key-5"].press(forDuration: 1)
        wait("/")
        try launch(options: "key_lists=@2\\nfull/q\tset\t:Q\t1\tQ")
        XCTAssertEqual(list("q").first, "Q")
        app.buttons["key-q"].press(forDuration: 1)
        wait("Q")
    }

    /// The nine keys' 1: its marks follow the language and the toggle, on its face, in its list and as typed.
    // @Uat("KB-76", "KB-83")
    func testTheNineKeysOne() throws {
        try launch(nine: true)
        func face() -> String { h.controller.keys.scene?.keys.first { $0.id == "1" }?.label ?? "" }
        XCTAssertEqual(face(), "：；～")
        XCTAssertEqual(list("1").labels, ["1", "～", "；", "……", "：", "、", "“", "@", "-", "。"])
        flipPunctuation()
        XCTAssertEqual(face(), ":;~^")
        XCTAssertEqual(list("1").labels, ["1", "~", ";", "^", ":", "\\", "\"", "@", "-", "."])
        flipPunctuation()
        XCTAssertEqual(face(), "：；～")
        taps(["6", "4"])
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let word = app.buttons["cand-0"].label
        swipeUp("1")
        XCTAssertTrue(h.until { fieldText() == word + "1" }, "\(fieldText()), not the first and a 1: \(word)")
        // English's nine keys: the same, half width; changed for one it is changed for both
        try launch(nine: true, options: "english_keyboard=NineKeys,key_lists=@2\\nt9/1\tset\t*\t1\t.\t@")
        XCTAssertEqual(list("1").labels, ["1", "。", "@"])
        app.buttons["key-lang"].tap()
        XCTAssertEqual(face(), "@.")
        XCTAssertEqual(list("1").labels, ["1", ".", "@"])
    }

    /// What it shows, the user's list as it pops up, is what a tap types; 分词 while typing.
    // @Uat("KB-497")
    func testTheNineKeysOneShowsTheUsersList() throws {
        func face() -> String { h.controller.keys.scene?.keys.first { $0.id == "1" }?.label ?? "" }
        try launch(nine: true, options: "key_lists=@2\\nt9/1\tset\t*\t~\t@\t1")
        XCTAssertEqual(face(), "～@")
        app.buttons["key-1"].tap()
        wait("～")
        app.buttons["key-6"].tap()
        XCTAssertTrue(h.until { face() == "分词" })
        // a , ends an option
        try launch(nine: true, options: "key_lists=@2\\nt9/1\tset\t*\t?\t!\t.\t~\t，")
        XCTAssertEqual(face(), "，。？！")
        // the column without one of the four: they stay on the key
        try launch(nine: true, options: "scroll_lists=@1\\nnine\tt|~")
        XCTAssertEqual(face(), "，。？！")
    }

    /// The rest of 1's list on the bar, one picked in the mark's place; gone with the next key, ⌫ or a move.
    // @Uat("KB-498")
    func testTheNineKeysOneOffersTheRestOfItsList() throws {
        func offered() -> [String] { Array(KeyboardViewController.barMarks.words.prefix(2)) }
        try launch(nine: true)
        app.buttons["key-1"].tap()
        wait("：")
        XCTAssertEqual(offered(), ["；", "～"])
        candidate("～").tap()
        wait("～")
        XCTAssertEqual(offered(), ["：", "；"])
        candidate("；").tap()
        wait("；")
        app.buttons["key-backspace"].tap()
        wait("在这里打字")
        XCTAssertEqual(offered(), [])
        XCTAssertFalse(app.buttons["drop-predictions"].exists)
        app.buttons["key-1"].tap()
        wait("：")
        app.buttons["drop-predictions"].tap()
        XCTAssertEqual(offered(), [])
        app.buttons["key-1"].tap()
        app.buttons["key-6"].tap()
        XCTAssertEqual(offered(), [])
        XCTAssertFalse(app.buttons["drop-predictions"].exists)
    }

    // @Uat("KB-498")
    func testMarksPastTheBarsEndAreInItsList() throws {
        try launch(nine: true, options: "candidate_bar_count=Four,key_lists=@2\nt9/1\tset\t*\t……\t（）\t，\t。\t？\t！\t、\t～")
        // it pops up as ， …… （） 。 and 、 ？ ！ ～ over them
        app.buttons["key-1"].tap()
        wait("，")
        XCTAssertEqual(app.buttons["expand"].isHittable, true)
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual((0..<3).map { app.cells["expanded-\($0)"].label }, ["？", "！", "～"])
        app.cells["expanded-2"].tap()
        wait("～")
        XCTAssertEqual(Array(KeyboardViewController.barMarks.words.prefix(2)), ["，", "……"])
    }

    func testASumStaysOnTheBarAfterOne() throws {
        try launch(["-text", "3+3"], nine: true, options: "key_lists=@2\nt9/1\tset\t*\t=\t~")
        app.buttons["key-1"].tap()
        wait("3+3=")
        XCTAssertEqual(KeyboardViewController.barMarks.words, [])
    }

    // MARK: 🌐

    // @Uat("SET-08")
    func testTheSwitchKeyGoesRoundAndSpaceSaysWhich() throws {
        try launch()
        XCTAssertEqual(method, "拼音")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "英文")
        XCTAssertTrue(app.buttons["key-q"].exists && app.buttons["key-m"].exists, "still the full keyboard")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "拼音")
    }

    /// Pressed again at once 🌐 goes down the list; after a pause it goes back to the one used before; and by the list
    /// alone with 在常用的两个之间切换 off.
    // @Uat("SET-28")
    func testAfterAPauseTheSwitchKeyGoesBack() throws {
        let three = "engine-pinyin,keyboard-us,engine-wubi"
        try launch(methods: three)
        func press(after s: TimeInterval) -> String {
            h.advance(s)
            app.buttons["key-lang"].tap()
            return method
        }
        XCTAssertEqual([press(after: 2), press(after: 0.1)], ["英文", "五笔"])
        XCTAssertEqual([press(after: 2), press(after: 2), press(after: 2)], ["拼音", "五笔", "拼音"])
        XCTAssertEqual([press(after: 2), press(after: 0.1), press(after: 0.1)], ["五笔", "英文", "拼音"])
        h.hide()
        h.settings.set(false, forKey: InputMethod.quickSwitchKey)
        h.show()
        XCTAssertEqual(method, "拼音")
        XCTAssertEqual([press(after: 2), press(after: 2)], ["英文", "五笔"])
    }

    /// 🌐 from the nine keys is English's own full keyboard, or its nine keys once chosen; and back to the nine keys.
    // @Uat("T9-58")
    func testTheNineKeysAndEnglishsOwnKeyboard() throws {
        for english in ["Full", "NineKeys"] {
            try launch(nine: true, options: "english_keyboard=\(english)")
            app.buttons["key-lang"].tap()
            XCTAssertEqual(method, "英文")
            XCTAssertEqual(app.buttons["key-q"].exists, english == "Full", english)
            XCTAssertEqual(app.buttons["key-6"].exists, english == "NineKeys", english)
            XCTAssertTrue(app.buttons["key-shift"].exists, english)
            app.buttons["key-lang"].tap()
            XCTAssertEqual(method, "拼音")
            XCTAssertTrue(app.buttons["key-6"].exists && app.buttons["key-reset"].exists, english)
        }
    }

    // MARK: the grouped keys

    /// 14 keys: three rows of capitals, their corners the full keyboard's, no ⇧ and no 中/英 below.
    // @Uat("PY-84")
    func testTheFourteenKeys() throws {
        try launch(options: "pinyin_keyboard=Keys14", key: "key-r1c1")
        let keys = try XCTUnwrap(h.controller.keys.scene).keys
        var rows: [[KeyNode]] = []
        for k in keys.sorted(by: { ($0.bounds.top, $0.bounds.left) < ($1.bounds.top, $1.bounds.left) }) {
            if let top = rows.last?.first?.bounds.top, abs(top - k.bounds.top) < 4 { rows[rows.count - 1].append(k) } else { rows.append([k]) }
        }
        XCTAssertEqual(rows.count, 4)
        let faces = rows.prefix(3).map { $0.compactMap { k in k.role == "backspace" ? "⌫" : k.label } }
        XCTAssertEqual(faces, [["QW", "ER", "TY", "UI", "OP"], ["AS", "DF", "GH", "JK", "L"], ["分词", "ZX", "CV", "BN", "M", "⌫"]])
        XCTAssertEqual(rows[3].map(\.id), ["symbols", "numbers", "comma", "space", "period", "lang", "enter"])
        XCTAssertFalse(app.buttons["key-shift"].exists)
        // swiped up, a key types its corner
        let corners = [("r1c1", "1"), ("r1c5", "5"), ("r2c1", "6"), ("r2c5", "0"), ("r3c1", "～"), ("r3c2", "！"), ("r3c3", "@"), ("r3c4", "？")]
        try eachRow(corners, { "\($0.0) \($0.1)" }) { key, corner in
            h.otherField()
            swipeUp(key)
            wait(corner, key)
        }
    }

    /// The code row's syllables: of the first keys, one taken leads the code, ⌫ gives it back.
    // @Uat("PY-86")
    func testTheFourteenKeysSyllables() throws {
        try launch(options: "pinyin_keyboard=Keys14", key: "key-r1c1")
        XCTAssertFalse(app.buttons["code-syllable-0"].exists, "nothing typed")
        taps(["r3c3", "r1c4"])
        XCTAssertTrue(app.buttons["code-syllable-0"].waitForExistence(timeout: 5))
        var said: [String] { (0..<12).map { app.buttons["code-syllable-\($0)"] }.filter(\.exists).map(\.label) }
        XCTAssertTrue(said.contains("ni") && said.contains("bu"), "\(said)")
        let before = preedit
        let ni = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'code-syllable-' AND label == 'ni'")).firstMatch
        XCTAssertGreaterThanOrEqual(ni.frame.width, 40)
        ni.tap()
        XCTAssertTrue(h.until { preedit.hasPrefix("ni") && !said.contains("bu") }, preedit)
        XCTAssertTrue(candidate("你").exists, app.debugDescription)
        app.buttons["key-backspace"].tap()
        XCTAssertTrue(h.until { said.contains("ni") }, "\(said)")
        XCTAssertEqual(preedit, before)
    }

    /// 🌐 from the 14 keys is English's full keyboard, and back to the 14.
    // @Uat("PY-91")
    func testTheFourteenKeysAndEnglish() throws {
        try launch(options: "pinyin_keyboard=Keys14", key: "key-r1c1")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "英文")
        XCTAssertTrue(app.buttons["key-q"].exists && !app.buttons["key-r1c1"].exists)
        app.buttons["key-lang"].tap()
        XCTAssertTrue(app.buttons["key-r1c1"].exists)
    }

    /// In an address the 14 keys' code goes in as letters before .com and @, nothing of the engine's own in the field.
    // @Uat("PY-93")
    func testTheFourteenKeysInAnAddress() throws {
        try eachRow([("url", "domain", ".com"), ("email", "@", "@")], { $0.0 }) { kind, key, end in
            try launch(["-fieldCaps", "never"], options: "pinyin_keyboard=Keys14", key: "key-r1c1")
            h.otherField { $0.keyboardType = kind == "url" ? .URL : .emailAddress; $0.autocapitalizationType = .none }
            taps(["r3c3", "r1c4"])
            app.buttons["key-\(key)"].tap()
            XCTAssertTrue(h.until { fieldText().hasSuffix(end) }, fieldText())
            let name = fieldText().dropLast(end.count)
            XCTAssertTrue(!name.isEmpty && name.allSatisfy { $0.isASCII && $0.isLetter }, "\(kind): \(fieldText().unicodeScalars.map(\.value))")
            XCTAssertGreaterThanOrEqual(app.buttons["key-space"].frame.width, h.window.bounds.width * 0.15)
        }
    }

    // MARK: 双拼, 码表, 笔画

    /// 小鹤 on 18 keys: capitals, no ⇧, 我's syllable beside the code, the sentence whole.
    // @Uat("SP-14")
    func testShuangpinOnEighteenKeys() throws {
        try launch(methods: "engine-shuangpin,keyboard-us", options: "ShuangpinProfile=Xiaohe,shuangpin_keyboard=Keys18", key: "key-lang")
        let keys = try XCTUnwrap(h.controller.keys.scene).keys
        func on(_ letter: Character) throws -> String {
            try XCTUnwrap(keys.first { ($0.kind == "letter" || $0.letters != nil) && ($0.label ?? "").uppercased().contains(letter.uppercased()) }?.id, "\(letter)")
        }
        XCTAssertFalse(app.buttons["key-shift"].exists)
        taps(try "wo".map(on))
        let wo = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'code-syllable-' AND label == 'wo'")).firstMatch
        XCTAssertTrue(wo.waitForExistence(timeout: 5), app.debugDescription)
        taps(try "mfjbtmquiifj".map(on))
        let sentence = candidate("我们今天去吃饭")
        XCTAssertTrue(sentence.waitForExistence(timeout: 5), app.debugDescription)
        sentence.tap()
        wait("我们今天去吃饭")
    }

    /// 自然码 on the nine keys: the column lists the syllables, the code row none; the sentence whole.
    // @Uat("SP-15")
    func testShuangpinOnTheNineKeys() throws {
        try launch(methods: "engine-shuangpin,keyboard-us", options: "ShuangpinProfile=Ziranma,shuangpin_keyboard=NineKeys", key: "key-6")
        taps(["9", "6"])
        let wo = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'nine-side-' AND label == 'wo'")).firstMatch
        XCTAssertTrue(wo.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(app.buttons["code-syllable-0"].exists)
        taps("635686784435".map { String($0) })
        let sentence = candidate("我们今天去吃饭")
        XCTAssertTrue(sentence.waitForExistence(timeout: 5), app.debugDescription)
        sentence.tap()
        wait("我们今天去吃饭")
    }

    /// 双拼 added and never set is 小鹤.
    // @Uat("SP-27", "SP-93")
    func testShuangpinIsXiaoheAsInstalled() throws {
        try launch(methods: "engine-shuangpin,keyboard-us")
        XCTAssertFalse(app.staticTexts["notice"].exists)
        type("nihc")
        first("你好")
        app.buttons["key-space"].tap()
        wait("你好")
        h.relaunched(text: "")
        h.show()
        type("nihc")
        first("你好")
    }

    /// 二笔's 拼 key in ⇧'s place: pinyin looked up till it is pressed again; 五笔 has ⇧ there.
    // @Uat("TBL-47")
    func testTheLookUpKey() throws {
        try launch(methods: "engine-erbi,engine-wubi", key: "key-lang")
        let key = try XCTUnwrap(h.controller.keys.scene?.keys.first { $0.label == "拼" }).id
        XCTAssertFalse(app.buttons["key-shift"].exists)
        app.buttons["key-\(key)"].tap()
        type("hao")
        XCTAssertTrue(candidate("好").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(preedit.hasPrefix("拼"), preedit)
        candidate("好").tap()
        type("ni")
        XCTAssertTrue(candidate("你").waitForExistence(timeout: 5), "still on after a pick")
        candidate("你").tap()
        wait("好你")
        // on, its node is another
        app.buttons["key-\(try XCTUnwrap(h.controller.keys.scene?.keys.first { $0.label == "拼" }).id)"].tap()
        type("wch")
        first("汪")
        XCTAssertFalse(preedit.hasPrefix("拼"), preedit)
        h.otherField()
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "五笔")
        XCTAssertTrue(app.buttons["key-shift"].exists)
        XCTAssertFalse(h.controller.keys.scene?.keys.contains { $0.label == "拼" } ?? true)
    }

    /// 笔画's two keys: 、 and * idle, 分词 and 通配 with strokes typed; 0 ends the strokes and types itself; 重输 drops them.
    // @Uat("TBL-63")
    func testStrokesAndTheirTwoKeys() throws {
        try launch(methods: "engine-stroke,keyboard-us", key: "key-reset")
        func faces() -> [String] { h.controller.keys.scene?.keys.compactMap(\.label) ?? [] }
        XCTAssertTrue(faces().contains("、") && faces().contains("*"), "\(faces())")
        XCTAssertFalse(faces().contains("分词") || faces().contains("通配"), "\(faces())")
        taps(["s", "z", "h", "s"])
        first("中")
        XCTAssertTrue(faces().contains("分词") && faces().contains("通配"), "\(faces())")
        app.buttons["key-space"].tap()
        wait("中")
        func tapFace(_ face: String) throws {
            let id = try XCTUnwrap(h.controller.keys.scene?.keys.first { $0.label == face }, face).id
            app.buttons["key-\(id)"].tap()
        }
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        try tapFace("、")
        try tapFace("*")
        wait("中、*")
        taps(["h", "s", "reset"])
        XCTAssertTrue(idle)
        wait("中、*")
        app.buttons["key-0"].tap()
        wait("中、*0")
        taps(["s", "z", "h", "s"])
        first("中")
        app.buttons["key-0"].tap()
        wait("中、*0中0")
    }

    /// The code of 笔画 parted into two words.
    // @Uat("TBL-90")
    func testTwoCharactersByTheirStrokes() throws {
        try launch(methods: "engine-stroke,keyboard-us", key: "key-reset")
        taps(["s", "z", "h"])
        let split = try XCTUnwrap(h.controller.keys.scene?.keys.first { $0.label == "分词" }).id
        taps([split, "s", "z", "h"])
        XCTAssertTrue(h.until(10) { app.buttons["cand-0"].exists && app.buttons["cand-0"].label == "中国" }, app.debugDescription)
        app.buttons["key-space"].tap()
        wait("中国")
    }

    // MARK: numbers and symbols

    /// The number pad's digits are digits, not the nine keys' letters; with a code typed one picks.
    // @Uat("T9-18")
    func testTheNumberPadsDigitsFromTheNineKeys() throws {
        try launch(nine: true)
        taps(["numbers", "2", "3"])
        wait("23")
        XCTAssertTrue(idle)
        app.buttons["key-back"].tap()
        h.otherField()
        taps(["6", "4"])
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let word = app.buttons["cand-0"].label
        taps(["numbers", "1"])
        wait(word)
        XCTAssertTrue(preedit.isEmpty, preedit)
    }

    /// The pad's rows and its column as Android's; 返回 to the letters.
    // @Uat("PAN-01")
    func testTheNumberPad() throws {
        try launch()
        app.buttons["key-numbers"].tap()
        func x(_ id: String) -> CGFloat { app.buttons["key-\(id)"].frame.midX }
        func y(_ id: String) -> CGFloat { app.buttons["key-\(id)"].frame.midY }
        for row in [["1", "2", "3", "backspace"], ["4", "5", "6", "space"], ["7", "8", "9", "="], ["symbols", "back", "0", ".", "enter"]] {
            for (a, b) in zip(row, row.dropFirst()) {
                XCTAssertLessThan(x(a), x(b), "\(a) \(b)")
                XCTAssertEqual(y(a), y(b), accuracy: 2, "\(a) \(b)")
            }
        }
        XCTAssertEqual(x("0"), x("8"), accuracy: 2)
        XCTAssertEqual(x("."), x("9"), accuracy: 2)
        let column = (0..<4).map { app.buttons["scroll-\(["+", "-", "*", "/"][$0])"] }
        XCTAssertTrue(column.allSatisfy(\.exists))
        XCTAssertTrue(zip(column, column.dropFirst()).allSatisfy { $0.frame.minY < $1.frame.minY })
        XCTAssertLessThan(column[0].frame.maxX, app.buttons["key-1"].frame.midX)
        taps(["4", "2"])
        wait("42")
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-q"].exists)
    }

    /// A field of numbers has the pad at once, the next one the letters; the letters' own 123 is the same pad.
    // @Uat("PAN-20")
    func testANumberFieldAndBack() throws {
        try launch()
        func numbers() -> Bool { app.buttons["key-back"].exists && app.buttons["key-="].exists }
        h.otherField { $0.keyboardType = .numbersAndPunctuation }
        XCTAssertTrue(numbers())
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-q"].exists)
        app.buttons["key-numbers"].tap()
        XCTAssertTrue(numbers())
        h.otherField { $0.keyboardType = .default }
        XCTAssertTrue(app.buttons["key-q"].exists, "the letters again")
        app.buttons["key-numbers"].tap()
        XCTAssertTrue(numbers())
    }

    /// The column below its first four; its brackets in pairs, a sum typed through it.
    // @Uat("PAN-36")
    func testTheNumberPadsColumn() throws {
        try launch()
        app.buttons["key-numbers"].tap()
        for s in ["+", "-", "*", "/", "%", ",", ":", "(", ")", "#"] { XCTAssertTrue(app.buttons["scroll-\(s)"].exists, s) }
        app.buttons["scroll-%"].tap()
        app.buttons["scroll-("].tap()
        wait("%()")
        h.otherField()
        if !app.buttons["key-1"].exists { app.buttons["key-numbers"].tap() }
        for k in ["key-1", "key-2", "scroll-*", "key-3", "key-="] { app.buttons[k].tap() }
        wait("12*3=")
    }

    /// 符's categories in their order; a symbol typed goes back to the letters, and has 最近 there the next time.
    // @Uat("PAN-04", "PAN-30")
    func testTheSymbolPanel() throws {
        try launch()
        app.buttons["key-symbols"].tap()
        let list = ["常用", "中文", "英文", "网址", "括号", "箭头", "数学", "序号", "图形", "全角", "拼音"]
        func names() -> [String] {
            h.elements().filter { $0.id.hasPrefix("category-") }.map { app.buttons[$0.id] }.sorted { $0.frame.minY < $1.frame.minY }.map(\.label)
        }
        XCTAssertEqual(names(), list)
        func category(_ name: String) {
            app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'category-' AND label == %@", name)).firstMatch.tap()
        }
        category("中文")
        // below what is in sight
        for _ in 0..<4 where !app.buttons["symbol-《"].exists { app.scrollViews["symbols"].swipeUp(velocity: .default) }
        app.buttons["symbol-《"].tap()
        wait("《》")
        XCTAssertEqual(h.proxy.selection.location, 1)
        XCTAssertTrue(app.buttons["key-q"].exists, "back at the letters")
        app.buttons["key-backspace"].tap()
        wait(empty)
        app.buttons["key-symbols"].tap()
        XCTAssertEqual(names(), ["最近"] + list)
        app.buttons["key-back"].tap()
        try eachRow(["〖", "〘", "❨", "❲", "❴", "«", "‹", "❛", "❝", "「", "（", "【"]) { open in
            h.otherField()
            app.buttons["key-symbols"].tap()
            // some are another category's alone; those below what is in sight are not there
            for c in ["括号", "中文", "英文"] where !app.buttons["symbol-\(open)"].exists {
                category(c)
                for _ in 0..<20 where !app.buttons["symbol-\(open)"].exists { app.scrollViews["symbols"].swipeUp(velocity: .default) }
            }
            app.buttons["symbol-\(open)"].tap()
            XCTAssertTrue(h.until { h.proxy.text.count == 2 && h.proxy.text.hasPrefix(open) }, "\(open): \(h.proxy.text)")
            XCTAssertEqual(h.proxy.selection.location, open.utf16.count, open)
            app.buttons["key-backspace"].tap()
            wait(empty, open)
        }
    }

    /// The emoji panel's tabs in their order; one of 动物与自然 typed.
    // @Uat("PAN-09")
    func testTheEmojiPanel() throws {
        try launch()
        if !app.buttons["bar-emoji"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-emoji"].tap()
        let tabs = h.elements().filter { $0.id.hasPrefix("emoji-tab-") }.map { ($0.object.accessibilityLabel ?? "", h.frame(of: $0.object).minX) }
            .sorted { $0.1 < $1.1 }.map(\.0)
        XCTAssertEqual(tabs, ["最近使用", "笑脸", "人物", "动物与自然", "食物与饮料", "旅行与地点", "活动", "物品", "符号", "旗帜"])
        app.buttons["emoji-tab-nature"].tap()
        let cat = app.cells.matching(NSPredicate(format: "label == '🐱'")).firstMatch
        XCTAssertTrue(cat.waitForExistence(timeout: 5), app.debugDescription)
        cat.tap()
        wait("🐱")
    }

    /// Out of the letters' last place in the code: the row tapped between u and n, a typed there.
    // @Uat("PY-39")
    func testALetterMissedIsPutWhereTheRowIsTapped() throws {
        try launch()
        type("nishiwozuixihunde")
        func bar(in v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(bar).first }
        let b = try XCTUnwrap(bar(in: h.controller.view))
        let shown = preedit
        let end = try XCTUnwrap(shown.range(of: "hun")?.upperBound)
        let x = String(shown[..<shown.index(before: end)]).size(withAttributes: [.font: UIFont.systemFont(ofSize: 13)]).width
        b.tapCode(atX: x)
        XCTAssertTrue(h.until { preedit.contains("hu|n") }, preedit)
        type("a")
        XCTAssertTrue(h.until { preedit.replacingOccurrences(of: "|", with: "").contains("xi huan de") }, preedit)
        first("你是我最喜欢的")
        app.buttons["key-space"].tap()
        wait("你是我最喜欢的")
    }

    // MARK: strokes, ⇧ held, a layout's own keys

    /// A line drawn on the 14 and 18 keys and 双拼's nine is a stroke, as on the full keyboard; a tap types still.
    // @Uat("KB-42")
    func testStrokesOnKeysOfSeveralLetters() throws {
        let rows = [("engine-pinyin", "pinyin_keyboard=Keys14", ["r2c3", "r1c4"], "r1c1"),
                    ("engine-pinyin", "pinyin_keyboard=Keys18", ["r2c4", "r1c5"], "r1c1"),
                    ("engine-shuangpin", "ShuangpinProfile=Ziranma,shuangpin_keyboard=NineKeys", ["9", "6"], "2"),
                    ("engine-shuangpin", "ShuangpinProfile=Ziranma,shuangpin_keyboard=Keys14", ["r2c3", "r1c4"], "r1c1")]
        try eachRow(rows, { "\($0.0) \($0.1)" }) { im, options, typed, key in
            try launch(methods: "\(im),keyboard-us", options: options + ",key_drawing=StrokeFilter", key: "key-\(key)")
            taps(typed)
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
            let code = preedit
            for (dx, dy, stroke) in [(90.0, 0.0, "一"), (0, 80, "丨")] {
                swipe(key, dx, dy)
                XCTAssertTrue(h.until { preedit.hasSuffix(stroke) }, "\(dx),\(dy): \(preedit)")
                app.buttons["key-backspace"].tap()
                XCTAssertEqual(preedit, code)
            }
            app.buttons["key-\(key)"].tap()
            XCTAssertNotEqual(preedit, code)
        }
    }

    /// 声调 the same way: a line to the right is the first tone.
    // @Uat("KB-42")
    func testATonesLineOnFourteenKeys() throws {
        try launch(options: "pinyin_keyboard=Keys14,key_drawing=StrokeFilter", key: "key-r1c1")
        h.controller.keys.gesture(.command("filter_kind"))
        taps(["r2c3", "r1c4"])
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let code = preedit
        swipe("r1c1", 90, 0)
        XCTAssertTrue(h.until { preedit != code }, preedit)
        XCTAssertFalse(preedit.hasSuffix("一"), preedit)
    }

    /// 乱序17's taps go with where they landed, as the full keyboard's.
    // @Uat("SP-101")
    func testLuan17sTapsHaveTheirPlace() throws {
        try launch(methods: "engine-shuangpin", options: "ShuangpinProfile=Luan17", key: "key-lang")
        var places: [KeyTouch?] = []
        let tapped = h.controller.keys.tapped
        h.controller.keys.tapped = { name, touch in
            places.append(touch)
            tapped(name, touch)
        }
        type("hh")
        XCTAssertEqual(places.count, 2)
        for touch in places {
            let t = try XCTUnwrap(touch)
            XCTAssertEqual(t.keys[Int(t.hit)].send, "h")
        }
        XCTAssertEqual(preedit, "hua")
    }

    /// 乱序17's keys go by their own settings, not the full keyboard's.
    // @Uat("KB-142")
    func testLuan17sKeysHaveTheirOwnSettings() throws {
        try launch(methods: "engine-shuangpin", options: "ShuangpinProfile=Luan17,key_swipes=@1\\nfull/h.up\ttext:full", key: "key-lang")
        swipe("h", 0, -60)
        XCTAssertFalse(fieldText().contains("full"), fieldText())
        XCTAssertEqual(list("d").labels.last, "U")
        XCTAssertEqual(list("d").first, "+")
    }

    /// ⇧ held locks capitals, as a double tap; held again, off.
    // @Uat("KB-522")
    func testShiftHeldLocksCapitals() throws {
        try launch(["-fieldCaps", "never"], methods: "keyboard-us", key: "key-q")
        app.buttons["key-shift"].press(forDuration: 0.6)
        type("qw")
        XCTAssertEqual(fieldText(), "QW")
        app.buttons["key-shift"].press(forDuration: 0.6)
        type("e")
        XCTAssertEqual(fieldText(), "QWe")
    }

    private func putLayout(_ board: String, _ change: (String) -> String) throws {
        let file = try XCTUnwrap(Bundle(for: KeyboardHarness.self).url(forResource: board, withExtension: "xml"))
        var text = change(try String(contentsOf: file, encoding: .utf8))
        let head = try XCTUnwrap(text.range(of: "id=\"\(board)\" name=\"[^\"]*\"", options: .regularExpression))
        text.replaceSubrange(head, with: "id=\"my-\(board)\" name=\"我的\" based-on=\"\(board)\"")
        let dir = h.home.appendingPathComponent("layouts", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try text.write(to: dir.appendingPathComponent("my-\(board).xml"), atomically: true, encoding: .utf8)
    }

    /// docs/layout-format.md's commands as a key's own tap, and code: whatever ⇧ is.
    // @Uat("ST-720")
    func testAnImportedLayoutsCommandsAreTapped() throws {
        func shown<V: UIView>(_: V.Type) -> V? {
            func find(_ v: UIView) -> V? { v as? V ?? v.subviews.lazy.compactMap(find).first }
            return find(h.controller.view)
        }
        let rows: [(String, () -> Bool)] = [
            ("ime-picker", { shown(MethodPicker.self) != nil }), ("quickphrase", { shown(CandidateBar.self)?.shown.quick == true }), ("unicode", { self.preedit.hasPrefix("Unicode") }),
            ("newline", { self.h.proxy.text == "字\n" }), ("shortcut:cursor_left", { self.h.proxy.selection.location == 0 }),
            ("code:U+00E9", { self.h.proxy.text == "字é" }),
        ]
        try eachRow(rows, { $0.0 }) { send, done in
            try harness()
            try putLayout("qwerty") { 
                $0.replacingOccurrences(of: #"id="comma" role="comma""#, with: #"id="cmd""#)
                    .replacingOccurrences(of: #"label="{comma}" send="," shortcut="comma""#, with: "label=\"令\" send=\"\(send)\"")
            }
            try launch(["-text", "字"], options: "pinyin_keyboard=Custom,pinyin_keyboard_layout=my-qwerty")
            app.buttons["key-shift"].tap()
            app.buttons["key-cmd"].tap()
            XCTAssertTrue(done(), "\(send): \(h.proxy.text) \(preedit) \(app.debugDescription)")
        }
    }

    /// A row of the filters' commands on the nine keys of 双拼: a stroke, a tone, and ⌫ after each; nothing typed, nothing done.
    // @Uat("ST-737")
    func testARowOfFilterKeysNarrowsTheCandidates() throws {
        let filters = ["stroke_h", "stroke_s", "stroke_p", "stroke_n", "stroke_z", "tone_1", "tone_2", "tone_3", "tone_4"]
        try harness()
        try putLayout("nine") {
            let keys = filters.map { "<key id=\"\($0)\" kind=\"function\" label=\"\($0)\" width=\"11\" send=\"shortcut:\($0)\"/>" }.joined()
            return $0.replacingOccurrences(of: "<row", with: "<row>\(keys)</row><row", range: $0.range(of: "<row"))
        }
        try launch(["-text", "字"], methods: "engine-shuangpin,keyboard-us",
                   options: "ShuangpinProfile=Ziranma,shuangpin_keyboard=Custom,shuangpin_keyboard_layout=my-nine", key: "key-4")
        filters.forEach { app.buttons["key-\($0)"].tap() }
        XCTAssertEqual(h.proxy.text + preedit, "字")
        app.buttons["key-4"].tap()
        app.buttons["key-5"].tap()
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let first = app.buttons["cand-0"].label, typed = preedit
        // 好 has every tone, and would stay first by one alone
        for (keys, word) in [(["stroke_z", "stroke_p"], "好"), (["tone_1", "stroke_n", "stroke_h"], "高"), (["tone_4", "stroke_s"], "号")] {
            keys.forEach { app.buttons["key-\($0)"].tap() }
            XCTAssertTrue(h.until(5) { app.buttons["cand-0"].label == word }, "\(keys): \(app.buttons["cand-0"].label)")
            keys.forEach { _ in app.buttons["key-backspace"].tap() }
            XCTAssertTrue(h.until(5) { app.buttons["cand-0"].label == first }, "⌫ after \(keys): \(app.buttons["cand-0"].label)")
            XCTAssertEqual(preedit, typed)
        }
        XCTAssertEqual(h.proxy.text.first, "字")
    }

    /// A private code the engine refuses types nothing: the selection stays.
    // @Uat("ST-720")
    func testACodeNoEngineTakesLeavesTheSelection() throws {
        try harness()
        try putLayout("qwerty") {
            $0.replacingOccurrences(of: #"id="comma" role="comma""#, with: #"id="cmd""#)
                .replacingOccurrences(of: #"label="{comma}" send="," shortcut="comma""#, with: #"label="码" send="code:U+E123""#)
        }
        try launch(["-text", "字"], options: "pinyin_keyboard=Custom,pinyin_keyboard_layout=my-qwerty")
        h.proxy.select(NSRange(location: 0, length: 1))
        // closed for memory, its pack gone since: no engine takes the key
        h.removePack()
        Typing.shared.close()
        app.buttons["key-cmd"].tap()
        XCTAssertEqual(h.proxy.text, "字")
        XCTAssertEqual(h.proxy.calls.filter { $0.hasPrefix("insert") }, [])
    }

    /// `direction="horizontal"`: a scroll list's items side by side, scrolled left and right.
    // @Uat("ST-721")
    func testAnImportedLayoutsScrollListMayGoAcross() throws {
        try harness()
        try putLayout("number") {
            $0.replacingOccurrences(of: #"list="number" width="16" rows="3""#, with: #"list="number" direction="horizontal" width="40" show="3""#)
        }
        try launch(options: "number_keyboard_layout=my-number,scroll_lists=@1\\nnumber\tt|%\tt|a\tt|b\tt|c\tt|d")
        app.buttons["key-numbers"].tap()
        func at(_ t: String) throws -> CGRect { h.frame(of: try XCTUnwrap(h.find("scroll-\(t)"), app.debugDescription)) }
        let (first, second) = (try at("%"), try at("a"))
        XCTAssertEqual(first.minY, second.minY)
        XCTAssertEqual(first.maxX, second.minX, accuracy: 1)
        // UIKit's own pan is not faked: where it would end, and where the list rests instead
        let list = try XCTUnwrap((h.find("scroll-a") as? UIView)?.superview as? SlotList)
        var end = CGPoint(x: first.width * 0.8, y: 0)
        list.delegate?.scrollViewWillEndDragging?(list, withVelocity: .zero, targetContentOffset: &end)
        list.contentOffset = end
        h.settle()
        XCTAssertEqual(try at("a").minX, first.minX, accuracy: 2, "scrolled by one")
        let was = h.proxy.text
        app.buttons["scroll-a"].tap()
        XCTAssertEqual(h.proxy.text, was + "a")
    }

    /// 五笔's 全部字根 at 紧凑, where two lines of roots cannot be read: names, held as names are.
    // @Uat("TBL-51")
    func testWubisAllRootsAreItsNamesAtCompact() throws {
        for (upright, turned, compact) in [(20, 34, true), (30, 49, false)] {
            try launch(methods: "engine-wubi,keyboard-us",
                       options: "Wubi/KeyLabels=Roots,keyboard_height_follow_theme=false,keyboard_height_percent=\(upright),"
                        + "keyboard_height_percent_landscape=\(turned)")
            XCTAssertEqual(h.controller.keys.compact, compact, "\(upright)")
            XCTAssertEqual(face("g")?.label == "王", compact, "\(upright): \(face("g")?.label ?? "")")
            XCTAssertEqual(h.controller.keys.method.table?.roots.isEmpty, compact)
        }
    }

    /// 五笔's names on the keys: the corner is the letter, but where the user set the swipe.
    func testALettersCornerUnderItsNameIsWhatTheUserSet() throws {
        try launch(methods: "engine-wubi,keyboard-us", options: "Wubi/KeyLabels=Names,key_swipes=@1\\nfull/q.up\tpress_u002f")
        XCTAssertEqual(face("q")?.label, "金")
        XCTAssertTrue(drawn("q").contains("/"), "\(drawn("q"))")
        XCTAssertTrue(drawn("w").contains { $0.lowercased() == "w" }, "\(drawn("w"))")
    }

    /// A user's layout: `commit:;` is that mark in Chinese too; a number pad's `pad=full` keys are there.
    // @Uat("KB-523")
    func testAUsersLayoutsKeys() throws {
        try harness()
        try putLayout("qwerty") { $0.replacingOccurrences(of: #"<key id="q" label="{case:q}" send="q""#, with: #"<key id="q" label="{case:q}" send="commit:;""#) }
        try putLayout("number") {
            $0.replacingOccurrences(of: #"<key id="=" kind="letter""#, with: #"<key id="padkey" when="pad=full" kind="letter""#)
        }
        try launch(options: "pinyin_keyboard=Custom,pinyin_keyboard_layout=my-qwerty,number_keyboard_layout=my-number")
        app.buttons["key-;"].tap()
        XCTAssertEqual(fieldText(), ";")
        app.buttons["key-shift"].tap()
        app.buttons["key-;"].tap()
        XCTAssertEqual(fieldText(), ";;")
        XCTAssertEqual(face("w")?.label, "w", "⇧ once is used up by it")
        app.buttons["key-numbers"].tap()
        XCTAssertTrue(h.controller.keys.scene?.keys.contains { $0.id == "padkey" } == true, app.debugDescription)
    }

    // @Uat("KB-551")
    func testOffTheHeldKeyNothingIsPickedAndBackOnItPicksAgain() throws {
        try launch()
        let q = at("q")
        let out: [(CGFloat, CGFloat, Double)] = [(q.x, q.y, 0), (q.x, q.y + 1, 0.7), (q.x, q.y + 80, 0.8), (q.x, q.y + 80, 0.9)]
        h.touches([out])
        h.advance(1)
        XCTAssertEqual(h.proxy.text, "", "let go off the key")
        h.touches([out + [(q.x, q.y, 1.0), (q.x, q.y, 1.1)]])
        h.advance(1)
        XCTAssertEqual(h.proxy.text, "1", "back on it")
    }
}
