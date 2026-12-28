import UIKit
import XCTest

/// Android's P1 cases of each input method's keyboards, the bar and what is set for a key, on the iPhone's own keyboard.
final class BoardsUatHarnessTests: UatHarnessCase {
    private var keys: [String] { h.controller.keys.scene?.keys.map(\.id) ?? [] }

    /// The key of a board of groups whose letters are [letters].
    private func group(_ letters: String) -> String {
        h.controller.keys.scene?.keys.first { $0.label?.uppercased() == letters }?.id ?? "none \(letters)"
    }

    // MARK: P0

    // @Uat("KB-07")
    func testShiftMakesTheNextLetterACapital() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_auto_caps=false")
        app.buttons["key-shift"].tap()
        type("hi")
        first("Hi")
        app.buttons["key-space"].tap()
        wait("Hi ")
    }

    // @Uat("KB-18")
    func testSpaceTakesTheFirstCandidate() throws {
        try launch()
        type("shijian")
        let word = app.buttons["cand-0"].label
        app.buttons["key-space"].tap()
        wait(word)
        XCTAssertTrue(!app.staticTexts["preedit"].exists || preedit.isEmpty)
        XCTAssertTrue(app.buttons["drop-predictions"].exists || app.buttons["bar-menu"].exists, app.debugDescription)
    }

    // @Uat("KB-24")
    func testPinyinInAnEmailGoesInAsTyped() throws {
        try launch(["-fieldKeyboard", "email"])
        type("xiaoming")
        app.buttons["key-@"].tap()
        type("qq")
        app.buttons["key-domain"].tap()
        wait("xiaoming@qq.com")
    }

    /// Chinese in a field turned a password (the system gives one its own keyboard, but a web page's may turn as it is typed
    /// in): nothing picked or typed apart in it is learned, by pinyin or by 五笔; nor is what is typed apart there
    /// carried to the next field, while a run in a plain field is learned as the field is left.
    // @Uat("PR-108", "TBL-100")
    func testNothingOfAPasswordIsLearned() throws {
        try launch(methods: "engine-pinyin,engine-wubi,keyboard-us")
        type("wangxiaoming")
        first("王小明")
        /// A password's field, which begins on English, switched to [name].
        func secret(_ name: String) {
            h.otherField { $0.isSecureTextEntry = true }
            for _ in 0..<3 where method != name { app.buttons["key-lang"].tap() }
            XCTAssertEqual(method, name)
        }
        for _ in 0..<2 {
            secret("拼音")
            type("wangxiaoming")
            for word in ["汪", "小明"] { take(word) }
            wait("汪小明")
        }
        h.otherField()
        type("wangxiaoming")
        first("王小明")
        for _ in 0..<3 where method != "五笔" { app.buttons["key-lang"].tap() }
        XCTAssertEqual(method, "五笔")

        func apart() {
            for c in ["sb", "je"] {
                type(c)
                app.buttons["key-space"].tap()
            }
            wait("李明")
        }
        func offered() -> Bool {
            type("sbj")
            h.settle()
            return candidate("李明").exists
        }
        secret("五笔")
        apart()
        app.buttons["key-comma"].tap()
        h.otherField()
        XCTAssertFalse(offered(), "typed in a password")
        secret("五笔")
        apart()
        h.otherField()
        XCTAssertFalse(offered(), "carried to the next field")
        h.otherField()
        apart()
        h.otherField { $0.isSecureTextEntry = true }
        h.otherField()
        XCTAssertTrue(offered(), "typed in a plain field")
    }

    // @Uat("TBL-22")
    func testWubiAndPinyinMixed() throws {
        try launch(methods: "engine-wubipinyin", key: "key-q")
        XCTAssertTrue(keys.contains("shift") && !keys.contains("lookup"), "\(keys)")
        type("wqiy")
        first("你")
        XCTAssertEqual(fieldText(), h.proxy.placeholder)
        for _ in 0..<4 { app.buttons["key-backspace"].tap() }
        type("hao")
        try eachRow(["好", "号", "虚"]) { word in
            var there = candidate(word).exists
            if !there {
                app.buttons["expand"].tap()
                there = app.cells.matching(NSPredicate(format: "label == %@", word)).firstMatch.waitForExistence(timeout: 3)
                app.buttons["expand"].tap()
            }
            XCTAssertTrue(there, word)
        }
    }

    // MARK: boards of groups

    /// 18 keys: 🌐 to English is its full keyboard, and back the 18; neither has a 中/英 below.
    // @Uat("SP-20")
    func testEighteenKeysAndEnglish() throws {
        try launch(methods: "engine-shuangpin,keyboard-us", options: "ShuangpinProfile=Ziranma,shuangpin_keyboard=Keys18", key: "key-lang")
        XCTAssertFalse(keys.contains("ascii") || app.buttons["中/英"].exists)
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "英文")
        XCTAssertTrue(keys.contains("q") && keys.contains("p") && !app.buttons["中/英"].exists)
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "双拼")
        XCTAssertFalse(keys.contains("q"), "\(keys)")
    }

    /// In an address the 18 keys' code goes in as letters before .com and @; the nine keys' column has the syllables of what
    /// is typed, then the address's keys.
    // @Uat("SP-21")
    func testShuangpinsBoardsInAnAddress() throws {
        try launch(methods: "engine-shuangpin,keyboard-us", options: "ShuangpinProfile=Ziranma,shuangpin_keyboard=Keys18", key: "key-lang")
        let space = app.buttons["key-space"].frame.width
        XCTAssertGreaterThan(space, h.controller.view.bounds.width * 0.15)
        try eachRow([("an address", UIKeyboardType.URL, "domain", ".com"), ("an e-mail", .emailAddress, "@", "@")], { $0.0 }) { name, type, key, end in
            h.otherField { $0.keyboardType = type }
            taps([group("BN"), group("IO")])
            app.buttons["key-\(key)"].tap()
            XCTAssertTrue(h.until { fieldText().hasSuffix(end) }, "\(name): \(fieldText())")
            XCTAssertTrue(fieldText().dropLast(end.count).allSatisfy { $0.isASCII && $0.isLetter } && fieldText().count == end.count + 2,
                          "\(name): \(fieldText())")
        }
        try launch(methods: "engine-shuangpin,keyboard-us", options: "ShuangpinProfile=Ziranma,shuangpin_keyboard=NineKeys", key: "key-6")
        h.otherField { $0.keyboardType = .URL }
        taps(["6", "4"])
        XCTAssertTrue(column.contains("ni") && !column.contains(".com"), "\(column)")
        let word = app.buttons["cand-0"].label
        app.buttons["key-space"].tap()
        wait(word)
        let com = try XCTUnwrap(column.firstIndex(of: ".com"), "\(column)")
        app.buttons["nine-side-\(com)"].tap()
        wait(word + ".com")
    }

    /// 自然码 on 14 keys: its groups, 你好 by them.
    // @Uat("SP-26")
    func testShuangpinOnFourteenKeys() throws {
        try launch(methods: "engine-shuangpin,keyboard-us", options: "ShuangpinProfile=Ziranma,shuangpin_keyboard=Keys14", key: "key-lang")
        for g in ["QW", "ER", "TY", "UI", "OP", "AS", "DF", "GH", "JK", "L", "ZX", "CV", "BN", "M"] {
            XCTAssertNotNil(face(group(g)), "\(g): \(keys)")
        }
        taps([group("BN"), group("UI"), group("GH"), group("JK")])
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.buttons["code-syllable-0"].exists)
    }

    /// 微软's ; : a key right of l that spells ing, a mark where it can be none.
    // @Uat("SP-03")
    func testMicrosoftsSemicolon() throws {
        try launch(methods: "engine-shuangpin,keyboard-us", options: "ShuangpinProfile=MS", key: "key-l")
        XCTAssertTrue(keys.contains("semicolon"), "\(keys)")
        XCTAssertGreaterThan(app.buttons["key-;"].frame.minX, app.buttons["key-l"].frame.minX)
        XCTAssertEqual(app.buttons["key-a"].frame.width, app.buttons["key-s"].frame.width, accuracy: 1)
        taps(["x", ";"])
        XCTAssertTrue(candidate("性").waitForExistence(timeout: 5) || candidate("星").exists, app.debugDescription)
        XCTAssertEqual(fieldText(), h.proxy.placeholder)
        h.otherField()
        app.buttons["key-;"].tap()
        wait("；")
        h.otherField()
        taps(["n", "i"])
        let ni = app.buttons["cand-0"].label
        app.buttons["key-;"].tap()
        wait(ni + "；")
    }

    /// 乱序17: three rows of six with its own names, no ⇧ nor 分词, the row below as the 18 keys'; ⋯ offers no 键盘.
    // @Uat("SP-76", "SP-78")
    func testLuan17() throws {
        try launch(methods: "engine-shuangpin,engine-pinyin", options: "ShuangpinProfile=Luan17", key: "key-lang")
        let names = [["HP", "SH", "ZH", "B", "X", "MS"], ["L", "D", "Y", "WZ", "JK", "NR"], ["CH", "Q", "G", "CF", "T"]]
        var under: CGFloat = 0
        for row in names {
            let frames = row.map { app.buttons["key-\(group($0))"].frame }
            XCTAssertEqual(Set(frames.map { $0.minY.rounded() }).count, 1, "\(row)")
            XCTAssertEqual(frames.map(\.minX), frames.map(\.minX).sorted(), "\(row)")
            XCTAssertGreaterThan(frames[0].minY, under)
            under = frames[0].minY
        }
        XCTAssertFalse(keys.contains("shift") || keys.contains("apostrophe"), "\(keys)")
        for k in ["symbols", "numbers", "comma", "space", "period", "lang", "enter", "backspace"] { XCTAssertTrue(keys.contains(k), k) }
        toolbar()
        app.buttons["bar-more"].tap()
        XCTAssertTrue(app.buttons["more-close"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["more-keyboard"].exists)
        app.buttons["more-close"].tap()
        try launch(methods: "engine-shuangpin", options: "ShuangpinProfile=Xiaohe", key: "key-q")
        XCTAssertTrue(keys.contains("p"), "the full keyboard again")
    }

    /// 1 on 双拼's nine keys divides the syllables of what is typed, and is a mark with nothing typed.
    // @Uat("SP-22")
    func testShuangpinsNineKeysOne() throws {
        try launch(methods: "engine-shuangpin", options: "ShuangpinProfile=Ziranma,shuangpin_keyboard=NineKeys", key: "key-6")
        taps(["6", "4", "1", "4", "3"])
        XCTAssertTrue(preedit.contains("'"), preedit)
        h.otherField()
        app.buttons["key-1"].tap()
        XCTAssertTrue(h.until { h.proxy.text.count == 1 }, h.proxy.text)
        XCTAssertTrue(h.proxy.text.allSatisfy(\.isPunctuation), h.proxy.text)
    }

    /// 拼音 on 18 keys: its three rows, 分词 among them, 你好 by its groups.
    // @Uat("PY-105")
    func testPinyinOnEighteenKeys() throws {
        try launch(options: "pinyin_keyboard=Keys18", key: "key-lang")
        for g in ["Q", "WE", "RT", "Y", "U", "IO", "P", "A", "SD", "FG", "H", "JK", "L", "Z", "XC", "V", "BN", "M"] {
            XCTAssertNotNil(face(group(g)), "\(g): \(h.controller.keys.scene?.keys.compactMap(\.label) ?? [])")
        }
        // 双拼's ing is no key of pinyin's: no : for it (KB-84)
        XCTAssertFalse(list(group("L")).labels.contains { ":：".contains($0) })
        taps([group("BN"), group("IO"), group("H"), group("A"), group("IO")])
        XCTAssertTrue(app.buttons["code-syllable-0"].waitForExistence(timeout: 5))
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        candidate("你好").tap()
        wait("你好")
    }

    /// The 14 keys' 分词: the quotes with nothing typed, else it divides xi'an.
    // @Uat("PY-87")
    func testTheFourteenKeysDivider() throws {
        try launch(options: "pinyin_keyboard=Keys14", key: "key-r1c1")
        app.buttons["key-'"].tap()
        wait("‘’")
        h.otherField()
        taps([group("ZX"), group("UI"), "'", group("AS"), group("BN")])
        XCTAssertTrue(preedit.contains("'") || preedit.contains("xi an"), preedit)
        first("西安")
        app.buttons["key-space"].tap()
        wait("西安")
    }

    /// A group held: its corner under the finger, then its letters; a letter picked goes in after the first candidate.
    // @Uat("PY-89")
    func testAGroupHeld() throws {
        try launch(options: "pinyin_keyboard=Keys14", key: "key-r1c1")
        let qw = list(group("QW")), l = list(group("L")), a = list(group("AS"))
        XCTAssertEqual(qw.first, "1")
        XCTAssertEqual(Set(qw.labels), ["1", "Q", "W", "q", "w"])
        XCTAssertTrue(["l", "L", "0"].allSatisfy { l.labels.contains($0) }, "\(l.labels)")
        XCTAssertEqual(l.first, "0")
        XCTAssertEqual(a.first, "6")
        XCTAssertTrue(["6", "A", "S", "a", "s", "@", "*"].allSatisfy { a.labels.contains($0) }, "\(a.labels)")
        taps([group("BN"), group("UI")])
        let typed = app.buttons["cand-0"].label
        pick("q", on: group("QW"))
        wait(typed + "q")
    }

    // MARK: tables

    /// 仓颉: the roots on the keys and in the code row, 拼 in ⇧'s place; the letters once 字根键盘 is off.
    // @Uat("TBL-46")
    func testCangjiesRoots() throws {
        try launch(methods: "engine-cangjie", key: "key-o")
        XCTAssertTrue(drawn("a").contains("日") && drawn("b").contains("月") && drawn("c").contains("金"), "\(drawn("a"))")
        XCTAssertFalse(keys.contains("shift"))
        XCTAssertTrue(keys.contains("lookup"), "\(keys)")
        type("onf")
        XCTAssertEqual(preedit, "人弓火")
        XCTAssertTrue(candidate("你").waitForExistence(timeout: 5), app.debugDescription)
        try launch(methods: "engine-cangjie", options: "Cangjie/KeyLabels=None", key: "key-o")
        XCTAssertFalse(drawn("a").contains("日"), "\(drawn("a"))")
        type("onf")
        XCTAssertEqual(preedit, "onf")
    }

    /// 五笔 has ⇧: a capital goes in after the first candidate of what is typed.
    // @Uat("TBL-47a")
    func testWubisShift() throws {
        try launch(methods: "engine-wubi", key: "key-q")
        XCTAssertFalse(keys.contains("lookup"))
        app.buttons["key-shift"].tap()
        XCTAssertEqual(face("a")?.label, "A")
        type("a")
        wait("A")
        XCTAssertFalse(app.buttons["key-shift"].isSelected)
        type("ig")
        let ig = app.buttons["cand-0"].label
        XCTAssertTrue(app.buttons["key-shift"].exists)
        app.buttons["key-shift"].tap()
        type("a")
        wait("A" + ig + "A")
    }

    /// Enter says 确定 with a table's code typed, and puts the code in; not so in pinyin.
    // @Uat("TBL-48")
    func testATablesEnterSaysSo() throws {
        try launch(methods: "engine-wubi,engine-pinyin", key: "key-q")
        XCTAssertNotEqual(app.buttons["key-enter"].label, "确定")
        type("ggg")
        XCTAssertTrue(h.until { app.buttons["key-enter"].label == "确定" }, app.buttons["key-enter"].label)
        app.buttons["key-enter"].tap()
        wait("ggg")
        app.buttons["key-lang"].tap()
        type("ni")
        XCTAssertNotEqual(app.buttons["key-enter"].label, "确定")
    }

    /// 二笔's ; right of l: hl; is 号's own code. No such key for the others.
    // @Uat("TBL-50")
    func testErbisSemicolon() throws {
        try launch(methods: "engine-erbi,engine-wubi,engine-pinyin", key: "key-l")
        XCTAssertGreaterThan(app.buttons["key-;"].frame.minX, app.buttons["key-l"].frame.minX)
        type("hl")
        app.buttons["key-;"].tap()
        wait("号")
        for _ in 0..<2 {
            app.buttons["key-lang"].tap()
            XCTAssertFalse(keys.contains("semicolon"), method)
        }
    }

    // MARK: English

    /// Only an address, an e-mail or a password is typed as it is: elsewhere words are offered and a sentence's start is a
    /// capital, whatever the field asks.
    // @Uat("EN-10", "EN-41", "EN-42")
    func testEnglishInEachKindOfField() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_auto_caps=true")
        try eachRow([("an address", UIKeyboardType.URL), ("an e-mail", .emailAddress)], { $0.0 }) { name, kind in
            h.otherField { $0.keyboardType = kind; $0.autocapitalizationType = .none }
            XCTAssertFalse(app.buttons["key-shift"].isSelected, name)
            type("teh")
            wait("teh", name)
            XCTAssertNotEqual(app.buttons["cand-0"].exists ? app.buttons["cand-0"].label : "", "The", name)
        }
        let fields: [(String, (FakeProxy) -> Void)] = [
            ("plain", { _ in }), ("no suggestions", { $0.autocorrectionType = .no }), ("words", { $0.autocapitalizationType = .words }),
        ]
        try eachRow(fields, { $0.0 }) { name, set in
            h.otherField(set)
            h.advance(1)
            type("teh")
            XCTAssertTrue(candidate("The").waitForExistence(timeout: 5), "\(name): \(app.debugDescription)")
            app.buttons["key-space"].tap()
            wait("The ", name)
        }
        h.settings.set(false, forKey: Shared.englishAutoCapsKey)
        h.otherField()
        type("a")
        wait("a")
    }

    /// A one-time code's: words offered, nothing corrected, no capital but one the field asks for.
    // @Uat("EN-62")
    func testEnglishGoesInAsTypedInACodesField() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_auto_caps=true")
        let fields: [(String, UITextAutocapitalizationType, String)] = [
            ("silent", .sentences, "teh"), ("no capitals", .none, "teh"), ("words", .words, "Teh"),
        ]
        try eachRow(fields, { $0.0 }) { name, capitals, typed in
            h.otherField { $0.textContentType = .oneTimeCode; $0.autocapitalizationType = capitals }
            h.advance(1)
            type("teh")
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), "\(name): \(app.debugDescription)")
            app.buttons["key-space"].tap()
            wait(typed + " ", name)
        }
    }

    /// 九键英文 where the field wants no suggestions guesses all the same.
    // @Uat("T9-44")
    func testEnglishsNineKeysGuessWithoutSuggestions() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_keyboard=NineKeys,english_auto_caps=false", key: "key-4")
        h.otherField { $0.autocorrectionType = .no }
        h.advance(1)
        taps(["4", "6", "6", "3"])
        XCTAssertTrue(candidate("good").waitForExistence(timeout: 5) && candidate("home").exists, app.debugDescription)
    }

    /// 九键英文's ⇧: a sentence's start by itself, once a letter, twice all of them.
    // @Uat("T9-31")
    func testEnglishsNineKeysShift() throws {
        try launch(methods: "keyboard-us,engine-pinyin", options: "english_keyboard=NineKeys,english_auto_caps=true", key: "key-4")
        h.advance(1)
        XCTAssertEqual(face("4")?.label?.contains("GHI"), true, "\(face("4")?.label ?? "")")
        taps(["4", "3", "5", "5", "6", "space"])
        wait("Hello ")
        XCTAssertEqual(face("4")?.label?.contains("ghi"), true, "\(face("4")?.label ?? "")")
        taps(["shift", "4", "6"])
        var word = app.buttons["cand-0"].label
        XCTAssertTrue(word.first?.isUppercase == true && word.last?.isLowercase == true, word)
        app.buttons["key-space"].tap()
        h.advance(1)
        let c = at("shift")
        h.touches([[(c.x, c.y, 0), (c.x, c.y, 0.05)], [(c.x, c.y, 0.15), (c.x, c.y, 0.2)]])
        taps(["4", "6"])
        word = app.buttons["cand-0"].label
        XCTAssertEqual(word, word.uppercased())
    }

    /// 九键英文连按: ⇧ ends the run, the same key after it another letter, a capital.
    // @Uat("T9-49")
    func testShiftEndsARunOfTaps() throws {
        try launch(methods: "keyboard-us,engine-pinyin",
                   options: "english_keyboard=NineKeys,t9_english_typing=MultiTap,t9_multi_tap=Slow,english_auto_caps=false", key: "key-4")
        let four = at("4"), shift = at("shift")
        h.touches([[(four.x, four.y, 0), (four.x, four.y, 0.03)], [(shift.x, shift.y, 0.15), (shift.x, shift.y, 0.18)],
                   [(four.x, four.y, 0.3), (four.x, four.y, 0.33)]])
        wait("gG")
    }

    // MARK: the nine keys

    /// 5 held: its letters about the digit, one picked goes in as it is, after the first candidate of what is typed.
    // @Uat("T9-09")
    func testANineKeysLetters() throws {
        try launch(nine: true)
        let five = list("5")
        XCTAssertEqual(five.first, "5")
        XCTAssertTrue(["l", "j", "K", "5", "J", "L", "k"].allSatisfy { five.labels.contains($0) }, "\(five.labels)")
        for (i, letter) in ["L", "l"].enumerated() {
            if i == 1 { taps(["6", "4"]) }
            let before = h.proxy.text, typed = i == 1 ? app.buttons["cand-0"].label : ""
            pick(letter, on: "5")
            wait(before + typed + letter)
            XCTAssertTrue(app.staticTexts["preedit"].exists == false || preedit.isEmpty)
        }
    }

    /// 连按选字母 as installed is off: two quick 4s are two keys, two quick 1s two commas; on, 44 is h and 11 is 。
    // @Uat("T9-19", "T9-24")
    func testQuickTapsOnTheNineKeys() throws {
        func twice(_ key: String) {
            let c = at(key)
            h.touches([[(c.x, c.y, 0), (c.x, c.y, 0.03)], [(c.x, c.y, 0.15), (c.x, c.y, 0.18)]])
            h.advance(0.1)
        }
        try launch(nine: true)
        twice("4")
        XCTAssertNotEqual(preedit, "h")
        XCTAssertTrue(["哈哈", "广告", "个个", "刚刚", "哥哥"].contains { candidate($0).exists }, app.debugDescription)
        h.otherField()
        twice("1")
        wait("：：")
        try launch(nine: true, options: "t9_multi_tap=Medium")
        twice("1")
        wait("；")
        h.otherField()
        twice("4")
        XCTAssertEqual(preedit, "h")
        XCTAssertFalse(candidate("广告").exists || candidate("哈哈").exists)
        XCTAssertTrue(["和", "会", "还", "好"].contains(app.buttons["cand-0"].label), app.buttons["cand-0"].label)
        h.advance(2)
        taps(["2", "6"])
        XCTAssertTrue(["还", "汉", "含", "喊"].contains { candidate($0).exists }, app.debugDescription)
        h.otherField()
        app.buttons["key-7"].tap()
        h.advance(2)
        let seven = preedit
        twice("4")
        app.buttons["key-backspace"].tap()
        XCTAssertEqual(preedit, seven, "the letter of two taps goes whole")
    }

    /// U out of 8's list: 拆字 in pinyin and 双拼, the letter in English; the small u the letter everywhere.
    // @Uat("T9-86", "PY-176")
    func testUOnTheNineKeys() throws {
        try launch(nine: true, methods: "engine-pinyin,keyboard-us", options: "english_keyboard=NineKeys,english_auto_caps=false")
        pick("u", on: "8")
        wait("u")
        h.otherField()
        pick("U", on: "8")
        XCTAssertEqual(fieldText(), h.proxy.placeholder)
        XCTAssertFalse(preedit.isEmpty, "拆字")
        // 木木
        taps(["6", "8", "6", "8"])
        XCTAssertTrue(candidate("林").waitForExistence(timeout: 5), app.debugDescription)
        h.otherField()
        app.buttons["key-lang"].tap()
        pick("U", on: "8")
        wait("U")
    }

    // MARK: what is set for a key

    /// A text with variables: the corner says the time now, the swipe types it; without the tick, as it is written.
    // @Uat("KB-94", "KB-372")
    func testATextWithTheTimeInIt() throws {
        func clock() -> String { let f = DateFormatter(); f.dateFormat = "HH:mm"; return f.string(from: Date()) }
        try launch(options: "key_swipes=@1\\nfull/q.down\ttext:你好\\nfull/w.down\ttext:${fullhour}:${minute}")
        XCTAssertTrue(drawn("q").contains("你好"), "\(drawn("q"))")
        swipe("w", 0, 50)
        wait("${fullhour}:${minute}", "no variables asked for")
        try launch(options: "key_swipes=@1\\nfull/w.down\tvtext:${fullhour}:${minute}")
        let before = clock()
        let corner = drawn("w")
        swipe("w", 0, 50)
        let typed = fieldText(), after = clock()
        XCTAssertTrue([before, after].contains(typed), "\(typed), not \(before)")
        XCTAssertTrue(corner.contains(before) || corner.contains(after), "\(corner)")
    }

    /// 按键 n on a swipe is n tapped: it goes on with the code. A corner's digit goes in after the first candidate.
    // @Uat("KB-489", "KB-491")
    func testASwipeAsAnothersTapAndOneOfADigit() throws {
        try launch(options: "key_swipes=@1\\nfull/x.down\tpress_n\\nfull/w.down\tpress_u0027")
        swipe("x", 0, 50)
        type("ihao")
        XCTAssertTrue(h.until { preedit.replacingOccurrences(of: " ", with: "") == "nihao" }, preedit)
        swipe("e", 0, -50)
        wait("你好3")
        type("ni")
        swipe("w", 0, 50)
        XCTAssertTrue(h.until { preedit.contains("'") }, preedit)
        XCTAssertEqual(fieldText(), "你好3")
    }

    /// 重复上屏: the word, not the space after it; nothing while typing nor in a password; forgotten once put away.
    // @Uat("KB-492")
    func testTheLastWordAgain() throws {
        try launch(options: "swipe_guard_typing=false,key_swipes=@1\\nfull/w.down\trepeat_commit")
        type("nihao")
        candidate("你好").tap()
        app.buttons["key-space"].tap()
        swipe("w", 0, 50)
        wait("你好 你好")
        type("ni")
        swipe("w", 0, 50)
        XCTAssertEqual(preedit, "ni")
        XCTAssertEqual(fieldText(), "你好 你好")
        h.otherField()
        swipe("w", 0, 50)
        wait("你好", "in another field")
        h.hide()
        h.show()
        swipe("w", 0, 50)
        XCTAssertEqual(fieldText(), "你好")
        XCTAssertEqual(label("notice", in: h.window)?.text, "还没有可以重复的内容")
    }

    /// The bar's second and third, English and back, and an input method by name or not in the list.
    // @Uat("KB-508", "KB-509", "KB-510")
    func testCandidatesAndMethodsByCommand() throws {
        try launch(methods: "engine-pinyin,engine-wubi,keyboard-us", options: "swipe_guard_typing=false,key_swipes=@1\\nfull/q.down\tcandidate_2"
            + "\\nfull/w.down\tcandidate_3\\nfull/e.down\tswitch_language\\nfull/r.down\tim_wubi\\nfull/t.down\tim_erbi")
        swipe("q", 0, 50)
        XCTAssertEqual(fieldText(), empty)
        var picked = ""
        for (key, at) in [("q", 1), ("w", 2)] {
            type("ni")
            picked += Typing.shared.candidates(from: at, count: 1)[0].text
            swipe(key, 0, 50)
            wait(picked)
        }
        swipe("t", 0, 50)
        XCTAssertEqual(label("notice", in: h.window)?.text, "还没添加二笔，在设置的「输入法」里添加")
        XCTAssertEqual(Typing.shared.im, InputMethod.pinyin)
        swipe("r", 0, 50)
        XCTAssertEqual(Typing.shared.im, InputMethod.wubi)
        swipe("e", 0, 50)
        XCTAssertTrue(Typing.shared.english)
        swipe("e", 0, 50)
        XCTAssertEqual(Typing.shared.im, InputMethod.wubi)
    }

    /// The word before goes and comes back; a break, and none where Return searches.
    // @Uat("KB-511", "KB-512")
    func testNewLineAndTheWordBefore() throws {
        try launch(options: "swipe_guard_typing=false,key_swipes=@1\\nfull/q.down\tdelete_word\\nfull/w.down\tnew_line\\nfull/e.down\trestore")
        type("women")
        candidate("我们").tap()
        type("nihao")
        swipe("q", 0, 50)
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(fieldText(), "我们")
        swipe("q", 0, 50)
        wait(empty)
        swipe("e", 0, 50)
        wait("我们")
        swipe("w", 0, 50)
        wait("我们\n")
        XCTAssertFalse(h.proxy.calls.contains("insert \n"), "a page's Enter key, a one-line field's Return")
        h.otherField { $0.returnKeyType = .search }
        swipe("w", 0, 50)
        XCTAssertEqual(fieldText(), empty)
        XCTAssertEqual(label("notice", in: h.window)?.text, "这个框不能换行")
        // an English word is the field's as it is typed
        h.otherField()
        app.buttons["key-lang"].tap()
        XCTAssertTrue(Typing.shared.english)
        type("hel")
        wait("Hel")
        swipe("q", 0, 50)
        wait(empty)
        swipe("e", 0, 50)
        wait("Hel")
    }

    /// Held Return let go: a line, never a chat's send; in a field that takes none, Return itself.
    // @Uat("KB-370", "KB-512")
    func testHoldingReturnNeverSends() throws {
        try launch(options: "swipe_guard_typing=false,key_swipes=@1\\nfull/w.down\tnew_line")
        func held(_ set: (FakeProxy) -> Void) -> (text: String, pressed: Bool) {
            h.otherField(set)
            type("women")
            let calls = h.proxy.calls.count
            app.buttons["key-enter"].press(forDuration: 1)
            return (h.proxy.text, h.proxy.calls.dropFirst(calls).contains("insert \n"))
        }
        for key in [UIReturnKeyType.default, .send] {
            let r = held { $0.returnKeyType = key }
            XCTAssertEqual(r.text, "我们\n", "\(key.rawValue)")
            XCTAssertFalse(r.pressed, "\(key.rawValue)")
        }
        swipe("w", 0, 50)
        XCTAssertEqual(h.proxy.text, "我们\n\n")
        h.proxy.select(NSRange(location: 1, length: 2))
        h.controller.newline()
        XCTAssertEqual(h.proxy.text, "我\n\n", "in the place of what is selected")
        // told by nothing from a chat's: a space, and not sent
        let line = held { $0.returnKeyType = .send; $0.oneLine = true }
        h.proxy.oneLine = false
        XCTAssertEqual(line.text, "我们 ")
        XCTAssertFalse(line.pressed)
        // as a tap: the letters go in, then Return itself
        let taps: [(FakeProxy) -> Void] = [UIReturnKeyType.search, .go, .next, .done].map { key in { $0.returnKeyType = key } }
            + [UIKeyboardType.emailAddress, .URL].map { board in { $0.keyboardType = board; $0.returnKeyType = .send } }
        for (i, tap) in taps.enumerated() {
            let r = held(tap)
            XCTAssertEqual(r.text, "women", "\(i)")
            XCTAssertFalse(r.pressed, "\(i)")
            app.buttons["key-enter"].press(forDuration: 1)
            XCTAssertTrue(h.proxy.calls.contains("insert \n"), "\(i)")
        }
        for board in [UIKeyboardType.emailAddress, .URL] {
            h.otherField { $0.keyboardType = board; $0.returnKeyType = .send }
            swipe("w", 0, 50)
            XCTAssertEqual(h.proxy.text, "")
            XCTAssertEqual(label("notice", in: h.window)?.text, "这个框不能换行")
        }
        h.otherField { $0.keyboardType = .numberPad; $0.returnKeyType = .send }
        h.controller.newline()
        XCTAssertTrue(h.proxy.calls.contains("insert \n"), "digits: Return's own")
    }

    /// In the emoji and the clipboard search what takes away or puts back does it to the letters searched for.
    // @Uat("KB-511")
    func testTheWordBeforeInASearch() throws {
        try launch(["-testPanels", "YES", "-fillClips", "2"], options: "key_swipes=@1\\nfn/backspace.up\tdelete_word\\nfn/backspace.down\trestore")
        type("women")
        candidate("我们").tap()
        toolbar()
        app.buttons["bar-emoji"].tap()
        app.buttons["key-search"].tap()
        type("xiao")
        XCTAssertEqual(app.staticTexts["emoji-query"].label, "xiao")
        swipe("backspace", 0, -50)
        XCTAssertEqual(app.staticTexts["emoji-query"].label, "打拼音找表情")
        swipe("backspace", 0, -50)
        swipe("backspace", 0, 50)
        XCTAssertEqual(app.staticTexts["emoji-query"].label, "xiao")
        h.controller.gesture(.command("new_line"))
        XCTAssertEqual(app.staticTexts["emoji-query"].label, "xiao")
        XCTAssertEqual(fieldText(), "我们")
        while app.buttons["key-back"].exists { app.buttons["key-back"].tap() }
        toolbar()
        app.buttons["bar-clipboard"].tap()
        app.buttons["clip-search"].tap()
        for c in ["g", "y"] { app.buttons["clip-key-\(c)"].tap() }
        h.controller.gesture(.command("new_line"))
        XCTAssertEqual(fieldText(), "我们")
        h.controller.gesture(.command("delete_word"))
        XCTAssertEqual(app.staticTexts["clip-search-typed"].label, "打拼音或字母")
        h.controller.gesture(.command("restore"))
        XCTAssertEqual(app.staticTexts["clip-search-typed"].label, "gy")
        XCTAssertEqual(fieldText(), "我们")
    }

    // @Uat("KB-513", "KB-514")
    func testPanelsAndSwitchesByCommand() throws {
        try launch(options: "key_swipes=@1\\nfull/q.down\tone_handed\\nfull/w.down\tkey_sound\\nfull/e.down\tclipboard_favorites\\nfull/r.down\tkaomoji"
            + "\\nfull/t.down\tvibration")
        let wide = app.buttons["key-g"].frame.width
        swipe("q", 0, 50)
        XCTAssertLessThan(app.buttons["key-g"].frame.width, wide)
        swipe("q", 0, 50)
        XCTAssertEqual(app.buttons["key-g"].frame.width, wide, accuracy: 0.5)
        for (key, names) in [("w", ["按键音：关", "按键音：开"]), ("t", ["振动：关", "振动：开"])] {
            var said = Set<String>()
            for _ in 0..<2 {
                swipe(key, 0, 50)
                said.insert(label("notice", in: h.window)?.text ?? "")
            }
            XCTAssertEqual(said, Set(names))
        }
        swipe("r", 0, 50)
        XCTAssertFalse(app.buttons["key-g"].exists)
    }

    // @Uat("KB-513")
    func testFavoritesByCommand() throws {
        try launch(["-testPanels", "YES", "-fillClips", "2"], options: "key_swipes=@1\\nfull/e.down\tclipboard_favorites")
        swipe("e", 0, 50)
        XCTAssertTrue(app.buttons["clip-favorites"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.buttons["clip-favorites"].isSelected, "on 收藏, not the clips of 最近")
        XCTAssertFalse(app.cells.matching(NSPredicate(format: "label BEGINSWITH '第 1 条'")).firstMatch.exists)
    }

    /// 光标左移, 右移, 上移 and 下移, a step a swipe.
    // @Uat("KB-493")
    func testTheCursorAStepASwipe() throws {
        try launch(options: "key_swipes=@1\\nfull/q.down\tcursor_left\\nfull/w.down\tcursor_right\\nfull/e.down\ttext:x")
        type("nihao")
        candidate("你好").tap()
        swipe("q", 0, 50)
        swipe("e", 0, 50)
        wait("你x好")
        swipe("w", 0, 50)
        swipe("e", 0, 50)
        wait("你x好x")
        try launch(["-text", "一二\n三四"], options: "key_swipes=@1\\nfull/q.down\tcursor_up\\nfull/w.down\tcursor_down\\nfull/e.down\ttext:x")
        for (key, text) in [("q", "一二x\n三四"), ("w", "一二x\n三四x"), ("q", "一二xx\n三四x"), ("q", "x一二xx\n三四x")] {
            swipe(key, 0, 50)
            swipe("e", 0, 50)
            wait(text)
        }
    }

    /// 笔画筛选: what q's own down swipe is set to goes before the line drawn; w's is the line; up is none.
    // @Uat("KB-144")
    func testAKeysOwnStrokeBeforeTheLineDrawn() throws {
        try launch(options: "key_drawing=StrokeFilter,key_swipes=@1\\nfull/q.down\tstroke_h")
        type("wo")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        for (key, dx, dy, stroke) in [("q", 0.0, 60.0, "一"), ("w", 0, 80, "丨"), ("q", 90, 0, "一")] {
            swipe(key, dx, dy)
            XCTAssertTrue(h.until { preedit.hasSuffix(stroke) }, "\(key) \(dx),\(dy): \(preedit)")
            app.buttons["key-backspace"].tap()
            XCTAssertEqual(preedit, "wo")
        }
        swipe("q", 0, -60)
        XCTAssertEqual(preedit, "wo")
        XCTAssertEqual(fieldText(), h.proxy.placeholder)
    }

    /// 展开/收起工具栏 as a key's swipe.
    // @Uat("TB-375")
    func testTheToolbarsCommand() throws {
        try launch(options: "key_swipes=@1\\nfull/q.up\ttoolbar")
        if app.buttons["bar-more"].exists { app.buttons["bar-menu"].tap() }
        XCTAssertFalse(app.buttons["bar-more"].exists)
        swipe("q", 0, -50)
        XCTAssertTrue(h.until { app.buttons["bar-more"].exists }, app.debugDescription)
        swipe("q", 0, -50)
        XCTAssertTrue(h.until { !app.buttons["bar-more"].exists })
        XCTAssertEqual(fieldText(), h.proxy.placeholder)
    }

    /// 切换输入法 on the toolbar is the 🌐 key's tap.
    // @Uat("TB-374")
    func testTheToolbarsSwitch() throws {
        try launch()
        h.hide()
        let moved = barMoved(stored: "", works: ToolbarWorks.names.map { $0.key }, key: "globe", place: "toolbar", at: nil, row: 390,
                             preferred: 44, menu: true, reserved: 0)
        h.settings.set(try XCTUnwrap(moved).stored, forKey: ToolbarWorks.key)
        h.show()
        toolbar()
        app.buttons["bar-globe"].tap()
        XCTAssertEqual(method, "英文")
        toolbar()
        app.buttons["bar-globe"].tap()
        XCTAssertEqual(method, "拼音")
    }

    // MARK: the bar

    /// A sum's answer in place of the sum, with = typed and without.
    // @Uat("TB-26")
    func testAnAnswerInTheSumsPlace() throws {
        try eachRow(["1+2*2=", "1+2*2"]) { sum in
            try launch(["-text", String(sum.dropLast())], methods: "keyboard-us,engine-pinyin")
            app.buttons["key-numbers"].tap()
            app.buttons["key-\(sum.last!)"].tap()
            if app.buttons["bar-menu"].exists, app.buttons["bar-menu"].label == "隐藏工具栏" { app.buttons["bar-menu"].tap() }
            let five = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'calculation' AND label BEGINSWITH '5，'")).firstMatch
            XCTAssertTrue(five.waitForExistence(timeout: 5), "\(sum): \(app.debugDescription)")
            five.tap()
            wait("5", sum)
        }
    }

    /// An email's letters after its @ keep the suffixes they start.
    // @Uat("KB-46")
    func testLettersAfterTheAt() throws {
        try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin")
        type("zhang")
        app.buttons["key-@"].tap()
        type("g")
        let gmail = app.buttons.matching(NSPredicate(format: "label == '@gmail.com'")).firstMatch
        XCTAssertTrue(gmail.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(app.buttons.matching(NSPredicate(format: "label == '@qq.com'")).firstMatch.exists)
        gmail.tap()
        wait("zhang@gmail.com")
        XCTAssertEqual(h.proxy.selection.location, 15)
    }

    /// A field that turns to one of numbers: no suffix of the address before stays.
    // @Uat("KB-51")
    func testAnotherKindOfFieldHasNoSuffixes() throws {
        try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin")
        let any = app.buttons.matching(NSPredicate(format: "label BEGINSWITH '@' AND label CONTAINS '.'")).firstMatch
        XCTAssertTrue(any.waitForExistence(timeout: 5), app.debugDescription)
        h.otherField { $0.keyboardType = .numberPad }
        XCTAssertFalse(any.exists, app.debugDescription)
        h.otherField { $0.keyboardType = .emailAddress }
        XCTAssertTrue(any.waitForExistence(timeout: 5))
    }

    // MARK: panels, and a keyboard changed as it is typed on

    /// Space slid on the number pad moves the cursor.
    // @Uat("PAN-14")
    func testSpaceSlidOnTheNumberPad() throws {
        try launch(["-text", "abcdefgh"])
        app.buttons["key-numbers"].tap()
        swipe("space", -60)
        let there = h.proxy.selection.location
        XCTAssertLessThan(there, 8)
        app.buttons["key-1"].tap()
        XCTAssertEqual(h.proxy.text, String("abcdefgh".prefix(there)) + "1" + "abcdefgh".dropFirst(there))
    }

    /// The emoji and kaomoji panels' mark follows 中英文标点, and is not among the recently used.
    // @Uat("PAN-24")
    func testThePanelsMarkFollowsThePunctuation() throws {
        try eachRow([("Chinese marks", true, "。", "，"), ("English marks", false, ".", ",")], { $0.0 }) { name, chinese, stop, comma in
            try launch()
            if !chinese {
                toolbar()
                app.buttons["bar-more"].tap()
                app.buttons["more-punctuation"].tap()
                app.buttons["more-close"].tap()
            }
            h.controller.keys.board = "Emoji"
            XCTAssertTrue(app.buttons["key-period"].waitForExistence(timeout: 5), app.debugDescription)
            XCTAssertTrue(drawn("period").contains(stop), "\(drawn("period"))")
            app.buttons["key-period"].tap()
            wait(stop)
            h.controller.keys.board = "Emoticon"
            XCTAssertTrue(app.buttons["key-comma"].waitForExistence(timeout: 5), app.debugDescription)
            app.buttons["key-comma"].tap()
            wait(stop + comma, name)
            for panel in RecentStore.Panel.allCases {
                XCTAssertEqual(RecentStore.shown(panel, in: h.settings).filter { [stop, comma].contains($0) }, [], "\(name): \(panel)")
            }
        }
    }

    /// The keyboard changed under pinyin half typed: dropped, not put in; what is typed next stands alone.
    // @Uat("LC-14")
    func testAnotherKeyboardUnderPinyin() throws {
        try launch()
        type("ni")
        h.settings.set("Keys14", forKey: Shared.pinyinKeyboardKey)
        h.hide()
        h.show()
        XCTAssertEqual(fieldText(), h.proxy.placeholder)
        XCTAssertTrue(idle)
        XCTAssertTrue(app.buttons["key-r1c1"].exists)
        h.settings.set("Full", forKey: Shared.pinyinKeyboardKey)
        h.hide()
        h.show()
        type("hao")
        XCTAssertEqual(preedit, "hao")
        first("好")
    }

    /// The system's dark while pinyin is typed: the keys are drawn anew, the code and its candidates stay.
    // @Uat("LC-16")
    func testTheKeysDrawnAnewUnderPinyin() throws {
        try launch()
        type("ni")
        let was = app.buttons["cand-0"].label
        step("l1-dark")
        defer { step("l2-light") }
        XCTAssertTrue(h.until { h.controller.keys.sceneTheme?.dark == true })
        XCTAssertEqual(preedit, "ni")
        XCTAssertEqual(app.buttons["cand-0"].label, was)
        type("hao")
        first("你好")
    }

    /// 粘贴后回到键盘 off: the panel stays, one clip pasted after another.
    // @Uat("TB-31")
    func testPastingKeepsThePanel() throws {
        try launch(["-testPanels", "YES", "-fillClips", "2"])
        h.settings.set(false, forKey: ClipSettings.returnsKey)
        toolbar()
        app.buttons["bar-clipboard"].tap()
        let clip = app.cells.matching(NSPredicate(format: "label BEGINSWITH '第 1 条'")).firstMatch
        XCTAssertTrue(clip.waitForExistence(timeout: 5), app.debugDescription)
        let text = clip.label
        clip.tap()
        wait(text)
        XCTAssertTrue(app.buttons["clip-back"].exists)
        clip.tap()
        wait(text + text)
        XCTAssertTrue(app.buttons["clip-back"].exists)
    }
}
