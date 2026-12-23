import XCTest

/// The other UI test files' tests of the keyboard alone, in the harness.
final class ExtrasHarnessTests: HarnessCase {
    private func any(_ id: String) -> HElement { app.descendants(matching: 0).matching(identifier: id).firstMatch }

    private func holds(_ e: HElement, _ format: String, _ note: String = "") {
        let there = Expect(predicate: NSPredicate(format: format), object: e)
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "\(note) \(format): \(e.exists ? "\(e.value ?? "")" : "not there")")
    }

    private func seen(_ id: String, _ note: String = "") {
        XCTAssertTrue(any(id).waitForExistence(timeout: 5), "\(id) \(note)\n\(app.debugDescription)")
    }

    private func pairsHold(_ value: String, _ note: String) {
        let there = Expect(predicate: NSPredicate(format: "value == %@", value), object: field)
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "\(note): \(fieldText())")
    }

    // the panel closes after a pick
    private func pairsSymbol(_ s: String) {
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5))
        app.buttons["category-ascii"].tap()
        app.buttons["symbol-\(s)"].tap()
    }

    /// An empty email field offers the suffixes, @gmail.com tapped goes in with the cursor before its @, a name typed
    /// there comes before it (KB-44, KB-45); and a glide there types no word, as Android's (I22).
    // @From("testAddresses")
    // @Uat("KB-44", "KB-45")
    func testAddresses() throws {
        try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin", options: "key_drawing=Glide", key: "key-y")
        let menu = app.buttons["bar-menu"]
        if menu.waitForExistence(timeout: 5), menu.label == "隐藏工具栏" { menu.tap() }
        let first = app.buttons["address-0"]
        XCTAssertTrue(first.waitForExistence(timeout: 5), app.debugDescription)
        // the defaults' order: each test's book is new
        XCTAssertEqual(first.label, "@qq.com")
        let suffixes = (0..<7).map { app.buttons["address-\($0)"] }.map { $0.exists ? $0.label : "" }
        XCTAssertEqual(suffixes, ["@qq.com", "@163.com", "@gmail.com", "@outlook.com", "@126.com", "@foxmail.com", "@icloud.com"])
        if #available(iOS 26, *) {
            let row = try XCTUnwrap(sequence(first: h.find("address-0") as? UIView, next: { $0?.superview }).lazy.compactMap { $0 as? UIScrollView }.first)
            XCTAssertTrue(row.leftEdgeEffect.isHidden && row.rightEdgeEffect.isHidden, "a suffix blurred at the bar's end")
        }
        step("addresses")
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'address-' AND label == '@gmail.com'")).firstMatch.tap()
        let typed = { self.fieldText() }
        let gmail = Expect(predicate: NSPredicate { _, _ in typed() == "@gmail.com" }, object: nil)
        XCTAssertEqual(waiter([gmail], timeout: 5), .completed, typed())
        type("zhang")
        let name = Expect(predicate: NSPredicate { _, _ in typed() == "zhang@gmail.com" }, object: nil)
        XCTAssertEqual(waiter([name], timeout: 5), .completed, typed())
        // h-e-l-l-o drawn over the keys
        let keys = "hello".map { app.buttons["key-\($0)"].frame }
        var line: KeyboardHarness.TimedFinger = []
        for (p, q) in zip(keys, keys.dropFirst()) {
            for i in 0..<12 {
                let s = CGFloat(i) / 12
                line.append((p.midX + (q.midX - p.midX) * s, p.midY + (q.midY - p.midY) * s, Double(line.count) * 0.016))
            }
        }
        line.append((keys[4].midX, keys[4].midY, Double(line.count) * 0.016))
        h.touches([line])
        sleep(1)
        // no glide in an email field: the line is h's swipe up, its first (/), at the cursor, as on Android
        XCTAssertEqual(typed(), "zhang/@gmail.com", "no glide in an email field")
        // KB-44: a plain field offers none
        h.otherField { $0.keyboardType = .default }
        sleep(1)
        XCTAssertFalse(app.buttons["address-0"].exists, "a suffix in a plain field\n\(app.debugDescription)")
    }

    /// `12*3` and `=` from the symbols: 「36」 and 「12*3=36」 on the idle bar, the second's tap typing the result after the `=`;
    /// Backspace back to `12*3=` offers it again.
    // @From("testCalculation")
    // @Uat("TB-25")
    func testCalculation() throws {
        try launch(["-text", "12*3"])
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.5)).tap()
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5))
        app.buttons["category-ascii"].tap()
        app.buttons["symbol-="].tap()
        step("calculation-typed")
        seen("calculation", "the sum worked out: \(fieldText())")
        XCTAssertEqual(any("calculation").label, "36，替换算式")
        XCTAssertEqual(any("calculation-written").label, "12*3=36，接在算式后面")
        step("calculation")
        any("calculation-written").tap()
        holds(field, "value == '12*3=36'", "the result after the =")
        XCTAssertFalse(any("calculation").exists, "gone once typed")
        // a Backspace that leaves a sum before the cursor offers it again
        app.buttons["key-backspace"].tap()
        app.buttons["key-backspace"].tap()
        holds(field, "value == '12*3='", "the result deleted")
        seen("calculation", "offered again after Backspace: \(fieldText())")
        XCTAssertEqual(any("calculation").label, "36，替换算式")
        // over both sides' buttons, but ⌄ and the arrow back
        XCTAssertFalse(app.buttons["bar-emoji"].exists)
        XCTAssertTrue(app.buttons["bar-hide"].exists)
        XCTAssertEqual(app.buttons["bar-menu"].label, "展开工具栏")
        app.buttons["bar-menu"].tap()
        XCTAssertFalse(any("calculation").exists, "put away")
        XCTAssertTrue(app.buttons["bar-emoji"].waitForExistence(timeout: 5), "the bar as it was")
    }

    /// 123 held opens Unicode input: a name typed lists its characters, one picked goes in.
    // @From("testUnicode")
    func testUnicode() throws {
        try launch()
        app.buttons["key-numbers"].press(forDuration: 0.8)
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), "back on the letters")
        type("smile")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), app.debugDescription)
        step("unicode")
        let pick = app.buttons["cand-0"].label
        app.buttons["cand-0"].tap()
        let typed = Expect(predicate: NSPredicate { _, _ in
            let text = self.fieldText()
            return text != "在这里打字" && !text.isEmpty && pick.contains(text.unicodeScalars.first.map { String($0) } ?? "?")
        }, object: nil)
        XCTAssertEqual(waiter([typed], timeout: 5), .completed, "\(pick) → \(fieldText())")
    }

    // @From("testNineLetters")
    func testNineLetters() throws {
        // n on 2 and i on 3: 2 3 spells ni
        try launch(["-nineLetters", "abcn,defi,gh,jkl,mo,pqrs,tuv,wxyz"], nine: true, key: "key-2")
        step("nine-letters")
        XCTAssertTrue(app.buttons["key-2"].label.lowercased().contains("abcn"), app.buttons["key-2"].label)
        app.buttons["key-2"].tap()
        app.buttons["key-3"].tap()
        XCTAssertTrue(candidate("你").waitForExistence(timeout: 5), app.debugDescription)
        candidate("你").tap()
        let typed = Expect(predicate: NSPredicate { _, _ in self.fieldText() == "你" }, object: nil)
        XCTAssertEqual(waiter([typed], timeout: 5), .completed, fieldText())
    }

    /// ( goes in with its ) and the cursor between them, a ) typed there steps over the one there, ⌫ in an empty pair
    /// takes both (KB-26–28).
    // @From("testPairs")
    func testPairs() throws {
        try launch()
        pairsSymbol("(")
        pairsHold("()", "the pair")
        step("pairs-open")
        pairsSymbol(")")
        pairsHold("()", "the closer stepped over")
        pairsSymbol("(")
        pairsHold("()()", "a pair after it: the cursor was past the first")
        app.buttons["key-backspace"].tap()
        pairsHold("()", "the empty pair taken whole")
    }

    /// A field of digits and marks opens on the number board, the letters a key away; the next field on the letters.
    // @Uat("KB-472", "LC-05")
    func testNumbersAndPunctuation() throws {
        try launch()
        h.otherField { $0.keyboardType = .numbersAndPunctuation }
        XCTAssertEqual(h.controller.keys.board, "Number")
        app.buttons["key-5"].tap()
        XCTAssertEqual(fieldText(), "5")
        app.buttons["key-back"].tap()
        XCTAssertEqual(h.controller.keys.board, "Text")
        type("ni")
        XCTAssertTrue(candidate("你").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        XCTAssertTrue(fieldText().hasPrefix("5") && fieldText().count > 1, fieldText())
        h.otherField { $0.keyboardType = .default }
        XCTAssertEqual(h.controller.keys.board, "Text")
    }

    /// A memory warning puts the pet's sheets on the low budget (3 MB of 6) for the rest of the process, as HarmonyOS's:
    /// decoded anew at once, and so by the next keyboard too.
    func testMemoryWarningLowersThePetsBudget() throws {
        defer { PetView.lowMemory = false }
        try launch(["-testTheme", "fx-above"], options: "keyboard_motion=true,disable_animation=false")
        h.relaunched(text: "")
        // idle and typing of 16 frames 64 dp large, 2.3 MB each at 3 px a dp
        let theme = h.home.appendingPathComponent("test-themes/fx-above")
        let xml = theme.appendingPathComponent("theme.xml")
        var text = try String(contentsOf: xml, encoding: .utf8)
        XCTAssertTrue(text.contains("size=\"40dp\""))
        text = text.replacingOccurrences(of: "size=\"40dp\"", with: "size=\"64dp\"")
        let size = CGSize(width: 8 * 192, height: 2 * 192)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        for (state, frames) in [("idle", 4), ("typing", 2)] {
            let was = "sheet=\"pet-\(state).png\" frames=\"\(frames)\""
            XCTAssertTrue(text.contains(was), text)
            text = text.replacingOccurrences(of: was, with: "sheet=\"pet-\(state).png\" columns=\"8\" frames=\"16\"")
            try UIGraphicsImageRenderer(size: size, format: format).pngData {
                UIColor.purple.setFill()
                $0.fill(CGRect(origin: .zero, size: size))
            }.write(to: theme.appendingPathComponent("pet-\(state).png"))
        }
        try text.write(to: xml, atomically: true, encoding: .utf8)
        func bytes() -> Int { h.controller.pet?.sheets.values.reduce(0) { $0 + $1.width * $1.height * 4 } ?? 0 }
        let low = 3 << 20
        h.show()
        XCTAssertTrue(h.until { bytes() > low }, "\(bytes()) bytes")
        h.controller.didReceiveMemoryWarning()
        XCTAssertTrue(h.until { bytes() > 0 && bytes() <= low }, "\(bytes()) bytes after the warning")
        h.hide()
        h.show()
        XCTAssertTrue(h.until { bytes() > 0 }, "no pet")
        XCTAssertLessThanOrEqual(bytes(), low)
    }
}
