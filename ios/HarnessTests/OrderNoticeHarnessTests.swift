import XCTest

/// The notice of the tables' new order, over what 0.7.3 left.
final class OrderNoticeHarnessTests: HarnessCase {
    func testOrderNoticeIsWhole() throws {
        try harness()
        let dir = try XCTUnwrap(Shared.learningDir())
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try XCTUnwrap(Data(base64Encoded: LearnLog073.orders)).write(to: dir.appendingPathComponent("learn.log"))
        try launch(methods: "engine-erbi", options: "Wubi/OrderPolicy=Freq", key: "key-lang")
        let notice = app.staticTexts["notice"]
        XCTAssertTrue(notice.waitForExistence(timeout: 5))
        XCTAssertEqual(notice.label, "候选现在会按前文和你的选择排。要某个字一直第一，长按它选固定首位。")
        assertNoticeWhole()
    }

    /// A line said goes after a second or as one types; one with 撤销 stays three; the engine's own failure two, till a code
    /// needs its place.
    // @Uat("TB-483")
    func testHowLongANoticeStays() throws {
        try launch()
        let bar = try XCTUnwrap(sequence(first: h.find("preedit") as? UIView, next: { $0?.superview }).lazy.compactMap { $0 as? CandidateBar }.first)
        let turn = ProxyTurn()
        let notices = Notices(bar, turn: turn)
        func stays(_ say: () -> Void) -> (Bool, Bool, Bool, Bool) {
            say()
            let at = [0.9, 0.2, 1.0, 1.0].map { s -> Bool in
                h.advance(s)
                return bar.notice != nil
            }
            return (at[0], at[1], at[2], at[3])
        }
        XCTAssertTrue(stays { notices.say("复制了") } == (true, false, false, false))
        XCTAssertTrue(stays { notices.say("读不出", steady: true) } == (true, true, false, false))
        XCTAssertTrue(stays { notices.say("删了", undo: ("撤销", "undo", {})) } == (true, true, true, false))
        notices.say("复制了")
        notices.told()
        XCTAssertNil(bar.notice)
        notices.say("读不出", steady: true)
        notices.told()
        XCTAssertNotNil(bar.notice)
        app.buttons["key-n"].tap()
        notices.told()
        XCTAssertNil(bar.notice, "over the code")
        XCTAssertTrue(stays { notices.say("长句子", lasts: Notices.once) } == (true, true, true, true))
        notices.forget()
    }
}
