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
        XCTAssertEqual(raw { h.covered(); h.uncovered() }, LifecycleTable.overAndBack)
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

    /// A controller loaded and dropped unshown, as iOS does while the process starts, is freed. iOS itself keeps one with
    /// auto layout in its root by then, which no harness sees: so nothing of ours is in its root.
    func testAControllerDroppedUnshownIsFreed() throws {
        try harness()
        weak var gone: KeyboardViewController?
        autoreleasepool {
            let c = KeyboardViewController()
            c.loadViewIfNeeded()
            XCTAssertEqual(c.view.subviews, [])
            gone = c
        }
        XCTAssertNil(gone)
    }

    /// Nothing is left of a showing once the next is up: neither the controller nor its root.
    func testShowingsLeaveNothing() throws {
        struct Left { weak var controller: KeyboardViewController?; weak var root: UIView? }
        // what the launch autoreleases holds its controller
        try autoreleasepool { try launch() }
        var left: [Left] = []
        for _ in 0..<10 {
            autoreleasepool {
                left.append(Left(controller: h.controller, root: h.controller.view))
                h.hide()
                h.show()
            }
        }
        _ = h.until { left.allSatisfy { $0.controller == nil && $0.root == nil } }
        XCTAssertEqual([left.filter { $0.controller != nil }.count, left.filter { $0.root != nil }.count], [0, 0], "controllers, roots")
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
