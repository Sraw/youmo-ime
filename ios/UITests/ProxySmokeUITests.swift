import XCTest

/// What the harness fakes, held to the real thing: the fields' news and reach (FieldNewsTable), the controllers' calls
/// (LifecycleTable) and the document proxy's own edits (ProxyCases), through the Debug keyboard's channel to its
/// proxy (DebugProxy); and each gesture the harness feeds as values, once by a real finger.
extension TypingUITests {
    private static var proxyCalls = 0

    private var proxyDir: URL? {
        let group = ProcessInfo.processInfo.environment["YOUMO_GROUP"] ?? ""
        return group.isEmpty ? nil : URL(fileURLWithPath: group).appendingPathComponent("debug-proxy", isDirectory: true)
    }

    /// The channel open for keyboards shown from now on, shut as the test ends.
    private func proxyOn() throws {
        let dir = try XCTUnwrap(proxyDir, "no YOUMO_GROUP: sim-test.sh gives the App Group's directory")
        try? FileManager.default.removeItem(at: dir)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        FileManager.default.createFile(atPath: dir.appendingPathComponent("on").path, contents: nil)
        addTeardownBlock { try? FileManager.default.removeItem(at: dir) }
    }

    /// [op] run by the keyboard shown on its real proxy; its answer.
    @discardableResult
    private func proxy(_ op: [String: Any], timeout: TimeInterval = 10) -> [String: Any] {
        guard let dir = proxyDir else { return ["error": "no channel"] }
        let n = Self.proxyCalls
        Self.proxyCalls += 1
        let tmp = dir.appendingPathComponent("\(n).cmd.tmp"), out = dir.appendingPathComponent("\(n).out")
        try? JSONSerialization.data(withJSONObject: op).write(to: tmp)
        try? FileManager.default.moveItem(at: tmp, to: dir.appendingPathComponent("\(n).cmd"))
        let until = Date().addingTimeInterval(timeout)
        while Date() < until {
            if let data = try? Data(contentsOf: out), let a = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
                try? FileManager.default.removeItem(at: out)
                return a
            }
            Thread.sleep(forTimeInterval: 0.05)
        }
        XCTFail("no answer to \(op)")
        return [:]
    }

    private func proxyNews() -> [Int] { proxy(["op": "news"])["news"] as? [Int] ?? [] }

    // the calls kept, and how many were ever made
    private func proxyLife() -> (calls: [String], total: Int) {
        let a = proxy(["op": "life"])
        return (a["life"] as? [String] ?? [], a["total"] as? Int ?? 0)
    }

    // a move past either end is not made at all and moves count UTF-16 units, so to the end by exactly what follows;
    // a long text shows only its reach at a time, so again until nothing is left
    private func proxyClear() {
        for _ in 0..<40 {
            let after = (proxy(["op": "read"])["after"] as? String ?? "").utf16.count
            if after > 0 { proxy(["op": "move", "by": after]) }
            let left = (proxy(["op": "read"])["before"] as? String ?? "").count
            if after == 0 && left == 0 { break }
            if left > 0 { proxy(["op": "delete", "times": left]) }
        }
        Thread.sleep(forTimeInterval: 0.5)
    }

    /// A page's cursor goes by characters, and not at all where there are fewer: FakeProxy's page and the look back over the
    /// last character count on it. (Other fields go by UTF-16 units: ProxyCases.)
    func testWebMoves() throws {
        try proxyOn()
        launch(["-webField", encoded("page <input size=12 value='seen'>")], methods: "keyboard-us,engine-pinyin")
        let web = app.webViews.textFields.firstMatch
        XCTAssertTrue(web.waitForExistence(timeout: 10))
        for x in [0.1, 0.97] {
            web.coordinate(withNormalizedOffset: CGVector(dx: x, dy: 0.5)).tap()
            sleep(1)
        }
        for c in ["😀", "👨‍👩‍👧", "🇨🇳", "e\u{301}"] {
            proxy(["op": "delete", "times": 12])
            proxy(["op": "insert", "text": "ab" + c])
            for (by, before, after) in [(-1, "ab", c), (-3, "ab", c), (1, "ab" + c, "")] {
                usleep(300_000)
                proxy(["op": "move", "by": by])
                usleep(500_000)
                let now = proxy(["op": "read"])
                XCTAssertEqual([now["before"] as? String ?? "", now["after"] as? String ?? ""], [before, after], "\(c) \(by)")
            }
            XCTAssertEqual(web.value as? String, "ab" + c)
        }
    }

    /// What UIKit tells the keyboard (textWillChange, textDidChange, selectionDidChange, counted by the keyboard's
    /// probe) after its own letters and after the app's own change, in each kind of field: a field that tells of
    /// neither leaves English unable to see a chat's send. Then each cell of FieldNewsTable, how much of a long text each
    /// kind shows, what each says of itself, and the controllers' calls of LifecycleTable.
    func testFieldNews() throws {
        try proxyOn()
        launch(methods: "keyboard-us,engine-pinyin")
        // the page's extra fields push the pack's status off the screen, where launch would look for it: imported above
        start(["-focusField", "-nativeFields", "YES", "-webField", "page <input id=w size=8>", "-fieldTests", "YES",
               "-letGoMs", "300", "-sameKind", "YES", "-fieldProbe", "YES", "-pinyinKeyboard", "Full",
               "-inputMethods", "keyboard-us,engine-pinyin", "-engineOptions", ""])
        show(app.buttons["key-lang"])
        for _ in 0..<9 where method != "英文" { app.buttons["key-lang"].tap() }
        let probe = app.staticTexts["fieldNews"]
        XCTAssertTrue(probe.waitForExistence(timeout: 5), app.debugDescription)
        let news = { probe.label.split(separator: " ").compactMap { Int($0) } }
        let fields = [("swiftui", field), ("uitextfield", app.textFields["nativeField"]),
                      ("uitextview", app.textViews["nativeView"]), ("web", app.webViews.textFields.firstMatch)]
        var seen: [String: [[Int]]] = [:]
        for (name, f) in fields {
            XCTAssertTrue(f.waitForExistence(timeout: 5), name)
            f.tap()
            sleep(1)
            let start = news()
            type("ok")
            usleep(500_000)
            let typed = news()
            // the native fields clear themselves a second after `ok`
            sleep(2)
            let after = news()
            let delta = { (a: [Int]) in zip(a, start).map { $0 - $1 } }
            seen[name] = [delta(typed), delta(after)]
            print("field news \(name): after two letters \(delta(typed)), after the app's change \(delta(after)) (will, did, " +
                  "selection); field now [\(f.value ?? "")]")
        }
        // as xplat.md §8 has it: no field tells of the keyboard's own letters, a UIKit field tells of its app's change
        for (name, news) in seen { XCTAssertEqual(news[0], [0, 0, 0], name) }
        for name in ["uitextfield", "uitextview"] { XCTAssertGreaterThan(seen[name]?[1][1] ?? 0, 0, name) }

        let kinds: [(FieldNewsTable.Kind, XCUIElement, XCUIElement)] = [
            (.swiftui, field, app.textFields["field2"]),
            (.uitextfield, app.textFields["nativeField"], app.textFields["nativeField2"]),
            (.uitextview, app.textViews["nativeView"], app.textViews["nativeView2"]),
        ]
        var table: [String: [String: [Int]]] = [:], reach: [String: [Int]] = [:], traits: [String: [String: Any]] = [:]
        let long = String(repeating: "一二三四五六七八九十", count: 1200)
        for (kind, f, second) in kinds {
            // the long text before scrolled the page down, past the fields above
            for _ in 0..<4 where !f.waitForExistence(timeout: 1) { app.swipeDown() }
            XCTAssertTrue(f.waitForExistence(timeout: 5), "\(kind.rawValue)\n\(app.debugDescription)")
            f.tap()
            sleep(1)
            proxyClear()
            var cells: [String: [Int]] = [:]
            func delta(_ act: FieldNewsTable.Act, wait: TimeInterval = 1, _ f: () -> Void) {
                let a = proxyNews()
                f()
                Thread.sleep(forTimeInterval: wait)
                cells[act.rawValue] = zip(proxyNews(), a).map { $0 - $1 }
            }
            delta(.keyboardInsert) { proxy(["op": "insert", "text": "abc def"]) }
            delta(.keyboardDelete) { proxy(["op": "delete", "times": 1]) }
            delta(.keyboardMove) { proxy(["op": "move", "by": -1]) }
            delta(.tapCursor) { f.coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.5)).tap() }
            delta(.appSelection) {
                f.coordinate(withNormalizedOffset: CGVector(dx: 0, dy: 0.5)).withOffset(CGVector(dx: 14, dy: 0)).doubleTap()
            }
            proxyClear()
            if kind == .swiftui {
                proxy(["op": "insert", "text": "x"])
                delta(.appText) { app.buttons["clearField"].tap() }
            } else {
                // the native fields clear themselves a second after `ok`: the insert's own news apart
                proxy(["op": "insert", "text": "ok"])
                Thread.sleep(forTimeInterval: 0.3)
                delta(.appText, wait: 1.7) {}
            }
            // the next field of its kind, the keyboard up: what the harness's otherField tells. Before the long text,
            // which widens a UIKit field and pushes the one beside it off the screen
            self.reach(second)
            delta(.otherField) { second.tap() }
            table[kind.rawValue] = cells
            for _ in 0..<4 where !(f.exists && f.isHittable) { app.swipeDown() }
            f.tap()
            sleep(1)
            proxyClear()
            proxy(["op": "insert", "text": long])
            Thread.sleep(forTimeInterval: 1)
            let end = proxy(["op": "read"])
            proxy(["op": "move", "by": -long.count])
            Thread.sleep(forTimeInterval: 1)
            let start = proxy(["op": "read"])
            reach[kind.rawValue] = [(end["before"] as? String ?? "").utf16.count, (start["after"] as? String ?? "").utf16.count]
            traits[kind.rawValue] = end["traits"] as? [String: Any] ?? [:]
            // the SwiftUI field grows with it, pushing the next fields off the screen, and shows the keyboard only its reach
            if kind == .swiftui { app.buttons["clearField"].tap() } else { proxyClear() }
        }

        // the controllers' calls, by their numbers from the one up before each
        func since(_ mark: Int) -> [String] {
            let (all, total) = proxyLife()
            // a total below the mark: another keyboard process, all of its calls new
            let new = Array(all.suffix(total >= mark ? total - mark : total))
            let base = Int(all.dropLast(new.count).last?.split(separator: " ").first ?? "") ?? 0
            return new.map { e in
                let parts = e.split(separator: " ", maxSplits: 1)
                return "\((Int(parts[0]) ?? 0) - base) \(parts.count > 1 ? parts[1] : "")"
            }
        }
        // reach() scrolls one way only, and a drag of its may coast past field2: back by drags that do not coast (a
        // swipe did, over it again)
        func toField2() {
            let f2 = app.textFields["field2"]
            self.reach(f2)
            let from = app.coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.25))
            let to = app.coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.5))
            for _ in 0..<16 where !(f2.exists && f2.isHittable) {
                from.press(forDuration: 0.05, thenDragTo: to, withVelocity: .slow, thenHoldForDuration: 0.3)
            }
            f2.tap()
        }
        for _ in 0..<4 where !(field.exists && field.isHittable) { app.swipeDown() }
        field.tap()
        sleep(1)
        var mark = proxyLife().total
        toField2()
        sleep(2)
        let otherField = since(mark)
        mark = proxyLife().total
        // the button clears the page's focus states; once it left the keyboard up (only the text's news measured), so
        // again from the first field, measured from there
        let gone = NSPredicate(format: "exists == false")
        for again in 0..<2 {
            if again > 0 {
                for _ in 0..<4 where !(field.exists && field.isHittable) { app.swipeDown() }
                field.tap()
                sleep(2)
                mark = proxyLife().total
            }
            self.reach(app.buttons["hideKeyboard"])
            app.buttons["hideKeyboard"].tap()
            let down = XCTNSPredicateExpectation(predicate: gone, object: app.buttons["key-lang"])
            if XCTWaiter.wait(for: [down], timeout: 5) == .completed { break }
        }
        XCTAssertFalse(app.buttons["key-lang"].exists, "the keyboard not hidden: hideAndShow measures nothing")
        sleep(1)
        toField2()
        // under four simulators' load the keyboard once took longer than the channel's 10 s to come back
        if !app.buttons["key-lang"].waitForExistence(timeout: 15) { toField2() }
        XCTAssertTrue(app.buttons["key-lang"].waitForExistence(timeout: 15), "the keyboard not shown again")
        sleep(2)
        let hideAndShow = since(mark)
        mark = proxyLife().total
        XCUIDevice.shared.press(.home)
        sleep(2)
        app.activate()
        sleep(3)
        let homeAndBack = since(mark)

        let found: [String: Any] = ["news": table, "reach": reach, "traits": traits,
                                    "life": ["otherField": otherField, "hideAndShow": hideAndShow, "homeAndBack": homeAndBack]]
        if let data = try? JSONSerialization.data(withJSONObject: found, options: [.sortedKeys]) {
            print("FIELDNEWS \(String(decoding: data, as: UTF8.self))")
        }
        for kind in FieldNewsTable.Kind.allCases {
            for act in FieldNewsTable.Act.allCases {
                let seen = table[kind.rawValue]?[act.rawValue] ?? [], want = FieldNewsTable.news[kind]?[act] ?? []
                XCTAssertTrue(seen.count == want.count && zip(want, seen).allSatisfy { $0.contains($1) }, "\(kind) \(act): \(seen)")
            }
            let r = FieldNewsTable.reach[kind]
            XCTAssertEqual(reach[kind.rawValue], [r?.before ?? long.utf16.count, r?.after ?? long.utf16.count], "\(kind) reach")
            let t = traits[kind.rawValue] ?? [:], want = FieldNewsTable.traits[kind] ?? .init()
            let got = FieldNewsTable.Traits(content: t["content"] as? String, keyboard: t["keyboard"] as? Int ?? -1,
                                            returnKey: t["returnKey"] as? Int ?? -1, capitals: t["capitals"] as? Int ?? -1,
                                            corrects: t["corrects"] as? Bool ?? false, secret: t["secret"] as? Bool)
            XCTAssertEqual(got, want, "\(kind) traits")
        }
        XCTAssertEqual(LifecycleTable.shape(otherField), LifecycleTable.otherField)
        XCTAssertEqual(LifecycleTable.shape(hideAndShow), LifecycleTable.hideAndShow)
        XCTAssertEqual(LifecycleTable.shape(homeAndBack), LifecycleTable.homeAndBack)
    }

    /// 复制 and 剪切 of a whole field, and a line up, as the harness has them on FakeProxy.cut: several paragraphs, of
    /// which the real proxy shows a few sentences, in the kinds of field that answer it differently.
    // @Uat("KB-520", "TB-28")
    func testWholeField() throws {
        try proxyOn()
        let text = "第一句。第二句😀？\n第二段👨‍👩‍👧长\n\n末段。末句"
        launch()
        for (name, page) in [("textview", ["-nativeFields", "YES"]),
                             ("textarea", ["-webField", "page <textarea id=w rows=3 cols=20></textarea>"])] {
            // the page's extra fields push the pack's status off the screen, where launch would look for it
            start(["-focusField", "-fieldTests", "YES", "-pinyinKeyboard", "Full", "-inputMethods", "engine-pinyin,keyboard-us",
                   "-engineOptions", "key_swipes=@1\\nfull/q.down\tcursor_up\\nfull/e.down\ttext:x"] + page)
            show(app.buttons["key-lang"])
            let f = name == "textview" ? app.textViews["nativeView"] : app.webViews.textViews.firstMatch
            for _ in 0..<4 where !f.waitForExistence(timeout: 2) { app.swipeUp() }
            f.tap()
            sleep(1)
            func swipe(_ key: String) {
                let k = app.buttons["key-\(key)"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
                k.press(forDuration: 0.05, thenDragTo: k.withOffset(CGVector(dx: 0, dy: 60)))
            }
            func has(_ text: String, _ what: String) {
                let there = expectation(for: NSPredicate { _, _ in (f.value as? String ?? "") == text }, evaluatedWith: nil)
                XCTAssertEqual(XCTWaiter().wait(for: [there], timeout: 20), .completed, "\(name) \(what): \(f.value ?? "")")
            }
            proxyClear()
            has("", "cleared")
            proxy(["op": "insert", "text": text])
            proxy(["op": "move", "by": -3])
            swipe("c")
            // what it says is gone in a second: told by what a paste puts in, where the cursor was before the copy
            sleep(2)
            has(text, "copied")
            swipe("v")
            let twice = String(text.dropLast(3)) + text + String(text.suffix(3))
            has(twice, "the copy pasted")
            swipe("x")
            has("", "cut")
            swipe("v")
            has(twice, "pasted")
            swipe("q")
            sleep(1)
            swipe("e")
            let blank = try XCTUnwrap(twice.range(of: "\n\n", options: .backwards))
            has(twice.replacingCharacters(in: blank, with: "\nx\n"), "a line up")
        }
    }

    /// 控制中心 and an alert of the system's over the keyboard and gone: LifecycleTable.overAndBack, what is typed still there.
    // @Uat("LC-42")
    func testOverlayLife() throws {
        try proxyOn()
        launch(["-testPanels", "YES"])
        let board = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        func drag(_ from: (Double, Double), _ to: (Double, Double)) {
            board.coordinate(withNormalizedOffset: CGVector(dx: from.0, dy: from.1))
                .press(forDuration: 0.05, thenDragTo: board.coordinate(withNormalizedOffset: CGVector(dx: to.0, dy: to.1)))
        }
        func told(_ name: String, _ over: () -> Void, _ back: () -> Void) {
            let mark = proxyLife().total
            over()
            sleep(2)
            step("overlay-\(name)")
            back()
            sleep(2)
            let now = proxyLife()
            let calls = now.calls.suffix(max(0, now.total - mark)).map { "0 " + ($0.split(separator: " ").last ?? "") }
            XCTAssertEqual(calls, LifecycleTable.overAndBack, name)
            XCTAssertEqual(preedit, "ni", name)
            XCTAssertEqual(fieldText(), field.placeholderValue ?? "", "nothing put in: \(name)")
        }
        type("ni")
        told("control-centre", { drag((0.9, 0.005), (0.9, 0.6)) }, { drag((0.5, 0.9), (0.5, 0.1)) })
        // 取消, the first of its two
        let alert = board.alerts.buttons.firstMatch
        reach(app.buttons["askSystem"])
        told("alert", {
            app.buttons["askSystem"].tap()
            XCTAssertTrue(alert.waitForExistence(timeout: 5), "no alert came")
        }, {
            alert.tap()
            XCTAssertTrue(alert.waitForNonExistence(timeout: 5))
        })
    }

    /// 数字键盘 locked, 控制中心 pulled down and put away, the keyboard up and then put away: still locked in another field of
    /// the app. The controller put away has to outlive the overlay: it alone hears that its own host is back.
    // @Uat("PAN-42")
    func testTheLockedNumbersThroughControlCentre() throws {
        try proxyOn()
        launch()
        // as testFieldNews: the extra fields push the pack's status off the screen
        start(["-focusField", "-nativeFields", "YES", "-fieldProbe", "YES", "-pinyinKeyboard", "Full",
               "-inputMethods", "engine-pinyin,keyboard-us", "-engineOptions", ""])
        show(app.buttons["key-lang"])
        let board = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        func over() {
            board.coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.005))
                .press(forDuration: 0.05, thenDragTo: board.coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.6)))
            sleep(5)
            board.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.9))
                .press(forDuration: 0.05, thenDragTo: board.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.1)))
            sleep(2)
        }
        func numbers(_ field: String, _ note: String) {
            reach(app.textFields[field])
            app.textFields[field].tap()
            // as [show]: a tap may only stop the page still scrolling
            for _ in 0..<2 where !app.buttons["key-space"].waitForExistence(timeout: 4) { app.textFields[field].tap() }
            XCTAssertTrue(app.buttons["key-back"].waitForExistence(timeout: 5), "\(note): \(app.debugDescription)")
        }
        app.buttons["key-numbers"].tap()
        // the lock is the keyboard process's: left on, the next test's keyboard comes up with the numbers
        addTeardownBlock { [app] in
            if let back = app?.buttons["key-back"], back.exists { back.tap() }
        }
        app.buttons["key-back"].press(forDuration: 0.8)
        over()
        XCTAssertTrue(app.buttons["key-back"].waitForExistence(timeout: 5), "the same field")
        numbers("nativeField", "another field")
        app.buttons["bar-hide"].tap()
        XCTAssertTrue(app.buttons["key-back"].waitForNonExistence(timeout: 5))
        over()
        numbers("nativeField2", "put away meanwhile")
        print("youmo: life \(proxyLife().calls.suffix(40))")
    }

    /// The real proxy does each of ProxyCases as FakeProxy does; then each gesture the harness gives as values, once
    /// by a real finger and a real timer: the space slid, ⌫ held on pinyin, two thumbs at once, a glide, a candidate held.
    func testProxySmoke() throws {
        try proxyOn()
        launch()
        Thread.sleep(forTimeInterval: 1)
        // every case's answer printed and held, a wrong one not hiding the rest
        continueAfterFailure = true
        for c in ProxyCases.all {
            proxyClear()
            for op in c.ops { proxy(op.json) }
            Thread.sleep(forTimeInterval: 0.3)
            let a = proxy(["op": "read"])
            let line = ["name": c.name, "before": a["before"] ?? NSNull(), "after": a["after"] ?? NSNull()]
            print("PROXYCASE " + String(decoding: try JSONSerialization.data(withJSONObject: line), as: UTF8.self))
            XCTAssertEqual(a["before"] as? String, c.before, c.name)
            XCTAssertEqual(a["after"] as? String, c.after, c.name)
        }
        continueAfterFailure = false
        proxyClear()
        proxy(["op": "insert", "text": "好👨‍👩‍👧👍a"])
        // the space slid two characters back
        let space = app.buttons["key-space"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        space.press(forDuration: 0.05, thenDragTo: space.withOffset(CGVector(dx: -35, dy: 0)), withVelocity: .default,
                    thenHoldForDuration: 0.1)
        app.buttons["key-q"].press(forDuration: 0.8)
        let slid = fieldText()
        XCTAssertTrue(["好👨‍👩‍👧1👍a", "好1👨‍👩‍👧👍a"].contains(slid), slid)
        // ⌫ held on pinyin by the real timer: the pinyin gone, the field's text not
        type("ni")
        app.buttons["key-backspace"].press(forDuration: 1.5)
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(fieldText(), slid)
        // two thumbs down at once
        let n = app.buttons["key-n"].frame, i = app.buttons["key-i"].frame
        try TimedTouches.send([[(i.midX, i.midY, 0), (i.midX, i.midY, 0.2)], [(n.midX, n.midY, 0), (n.midX, n.midY, 0.1)]])
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertEqual(preedit.filter(\.isLetter), "ni")
        app.buttons["key-space"].tap()
        // a glide over nihao
        app.terminate()
        launch(options: "key_drawing=Glide")
        var line: TimedTouches.Finger = []
        let keys = "nihao".map { k -> CGPoint in
            let f = app.buttons["key-\(k)"].frame
            return CGPoint(x: f.midX, y: f.midY)
        }
        for (p, q) in zip(keys, keys.dropFirst()) {
            for s in 0..<12 {
                let k = CGFloat(s) / 12
                line.append((p.x + (q.x - p.x) * k, p.y + (q.y - p.y) * k, Double(line.count) * 0.016))
            }
        }
        line.append((keys[keys.count - 1].x, keys[keys.count - 1].y, Double(line.count) * 0.016))
        try TimedTouches.send([line])
        let first = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label == '你好'"), object: app.buttons["cand-0"])
        XCTAssertEqual(XCTWaiter.wait(for: [first], timeout: 5), .completed, app.buttons["cand-0"].label)
        // a candidate held: its menu
        app.buttons["cand-0"].press(forDuration: 0.8)
        let menu = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'menu-固定'")).firstMatch
        XCTAssertTrue(menu.waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["menu-outside"].tap()
    }
}
