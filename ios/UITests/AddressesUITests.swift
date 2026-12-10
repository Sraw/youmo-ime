import XCTest

/// 网址/邮箱后缀 on the folded toolbar, in an email field (an app's: a web page's says it is plain text, xplat.md §8).
extension TypingUITests {
    /// An empty email field offers the suffixes, @gmail.com tapped goes in with the cursor before its @, a name typed
    /// there comes before it (KB-44, KB-45); and a glide there types no word, as Android's (I22).
    func testAddresses() throws {
        launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin", options: "key_drawing=Glide", key: "key-y")
        let menu = app.buttons["bar-menu"]
        if menu.waitForExistence(timeout: 5), menu.label == "隐藏工具栏" { menu.tap() }
        let first = app.buttons["address-0"]
        XCTAssertTrue(first.waitForExistence(timeout: 5), app.debugDescription)
        // the defaults' order; an earlier run on this simulator counted @gmail.com, which then comes first
        XCTAssertTrue(["@qq.com", "@gmail.com"].contains(first.label), first.label)
        step("addresses")
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'address-' AND label == '@gmail.com'")).firstMatch.tap()
        let typed = { self.fieldText() }
        let gmail = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in typed() == "@gmail.com" }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [gmail], timeout: 5), .completed, typed())
        type("zhang")
        let name = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in typed() == "zhang@gmail.com" }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [name], timeout: 5), .completed, typed())
        // h-e-l-l-o drawn over the keys
        let keys = "hello".map { app.buttons["key-\($0)"].frame }
        var line: TimedTouches.Finger = []
        for (p, q) in zip(keys, keys.dropFirst()) {
            for i in 0..<12 {
                let s = CGFloat(i) / 12
                line.append((p.midX + (q.midX - p.midX) * s, p.midY + (q.midY - p.midY) * s, Double(line.count) * 0.016))
            }
        }
        line.append((keys[4].midX, keys[4].midY, Double(line.count) * 0.016))
        try TimedTouches.send([line])
        sleep(1)
        // no glide in an email field: the line is h's swipe up, its first (/), at the cursor, as on Android; the address
        // learned as the field is left is the field's, so the book has zhang/@gmail.com after this test
        XCTAssertEqual(typed(), "zhang/@gmail.com", "no glide in an email field")
    }
}
