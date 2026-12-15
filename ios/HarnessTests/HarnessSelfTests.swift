import XCTest

/// The harness's own parts: FakeProxy against ProxyCases' answers (the real proxy's, by testProxySmoke), the clock,
/// and the gate the keyboard shows without what it needs.
final class HarnessSelfTests: HarnessCase {
    func testProxyCases() {
        // as testProxySmoke: a wrong case not hiding the rest
        continueAfterFailure = true
        for c in ProxyCases.all {
            let p = FakeProxy(kind: .swiftui)
            for op in c.ops {
                switch op {
                case let .insert(t): p.insertText(t)
                case let .delete(n): for _ in 0..<n { p.deleteBackward() }
                case let .move(by): p.adjustTextPosition(byCharacterOffset: by)
                }
            }
            XCTAssertEqual(p.documentContextBeforeInput, c.before, c.name)
            XCTAssertEqual(p.documentContextAfterInput, c.after, c.name)
        }
    }

    func testClockRunsWhatFallsDue() {
        let clock = VirtualClock()
        var ran: [String] = []
        _ = clock.after(100, repeats: false) { ran.append("a") }
        let stop = clock.after(30, repeats: true) { ran.append("r") }
        clock.advance(70) {}
        XCTAssertEqual(ran, ["r", "r"])
        stop()
        clock.advance(50) {}
        XCTAssertEqual(ran, ["r", "r", "a"])
    }

    /// Rust's windows go by the harness's clock as Swift's timers do, also after the keyboard was put away (Rust's field
    /// made anew) and shown again: a word offer seen once up a second of it, however long the run really took.
    func testRustOnTheClock() throws {
        try launch()
        h.hide()
        h.show()
        let offers = WordOffers()
        let offer = WordOffer(id: 7, words: [OfferedWord(text: "你好", code: "nihao")])
        XCTAssertTrue(offers.told(offer: offer))
        XCTAssertEqual(offers.due(before: "你好", said: false, voiceOver: false).count, 1)
        h.advance(Double(offerSeenMs() - 1) / 1000)
        XCTAssertNil(offers.seen())
        h.advance(0.001)
        XCTAssertEqual(offers.seen(), 7)
    }

    /// Without 完全访问 the keyboard is the gate that asks for it.
    func testNoFullAccessGate() throws {
        try harness()
        h.fullAccess = false
        h.show()
        XCTAssertTrue(app.staticTexts["gateTitle"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(app.staticTexts["gateTitle"].label, "需要「允许完全访问」才能打字")
        XCTAssertFalse(app.buttons["key-n"].exists)
        app.buttons["gateSwitch"].tap()
        XCTAssertEqual(h.system.advanced, 1)
    }

    /// The harness's moves of the keyboard make the controllers' calls testFieldNews measured; back from the home
    /// screen also in the order seen under load, the controller put away told too. The keyboard types after each.
    func testLifecycleAsMeasured() throws {
        try launch()
        func raw(_ act: () -> Void) -> [String] {
            let mark = DebugLife.total
            act()
            let new = Array(DebugLife.events.suffix(DebugLife.total - mark))
            let base = Int(DebugLife.events.dropLast(new.count).last?.split(separator: " ").first ?? "") ?? 0
            return new.map { e in
                let parts = e.split(separator: " ", maxSplits: 1)
                return "\((Int(parts[0]) ?? 0) - base) \(parts.count > 1 ? parts[1] : "")"
            }
        }
        func typesNihao() {
            type("nihao")
            XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
            app.buttons["key-space"].tap()
            XCTAssertTrue(fieldText().hasSuffix("你好"), fieldText())
        }
        let other = raw { h.otherField(text: "x") }
        XCTAssertEqual(LifecycleTable.shape(other), LifecycleTable.otherField)
        let told = FieldNewsTable.news[.swiftui]?[.otherField] ?? []
        for (i, call) in ["textWillChange", "textDidChange", "selectionDidChange"].enumerated() {
            XCTAssertEqual(other.filter { $0 == "0 \(call)" }.count, told[i].upperBound, call)
        }
        typesNihao()
        XCTAssertEqual(LifecycleTable.shape(raw { h.hide(); h.show() }), LifecycleTable.hideAndShow)
        typesNihao()
        XCTAssertEqual(LifecycleTable.shape(raw { h.hostLeaves(); h.hostBack() }), LifecycleTable.homeAndBack)
        typesNihao()
        let underLoad = raw { h.hostLeaves(); h.hostBack(activeFirst: true) }
        XCTAssertEqual(LifecycleTable.shape(underLoad), LifecycleTable.homeAndBack)
        XCTAssertTrue(underLoad.contains("0 hostDidBecomeActive"), "the one put away told: \(underLoad)")
        XCTAssertLessThan(underLoad.firstIndex(of: "1 hostDidBecomeActive") ?? .max, underLoad.firstIndex(of: "1 viewWillAppear") ?? 0)
        typesNihao()
    }

    /// A controller let go without its field's end (its host killed) owns the session no more: the next one, likely made
    /// at its address, is not told the field's news as the owner before its own field starts.
    func testOwnerLetGoOwnsNothing() throws {
        try harness()
        for _ in 0..<20 {
            autoreleasepool { Typing.shared.own(KeyboardViewController()) }
            XCTAssertFalse(Typing.shared.owned(by: KeyboardViewController()))
        }
    }

    /// The keyboard's ⌄ (hide_keyboard) puts it away in a later turn, as dismissKeyboard does: not inside the tap.
    func testHideKeyboardLater() throws {
        try launch()
        let mark = DebugLife.total
        h.controller.hideKeyboard()
        let gone = DebugLife.events.suffix(DebugLife.total - mark).contains { $0.hasSuffix("viewDidDisappear") }
        XCTAssertFalse(gone, "put away within the call")
        h.settle()
        XCTAssertEqual(h.system.dismissed, 1)
        XCTAssertFalse(app.buttons["key-n"].exists, "put away once the run loop turned")
    }
}
