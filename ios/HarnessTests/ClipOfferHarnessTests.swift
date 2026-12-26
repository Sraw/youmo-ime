import UIKit
import XCTest

/// What was just copied, on the idle bar; what is tapped past the keys, heard and felt.
final class ClipOfferHarnessTests: UatHarnessCase {
    private var offer: HElement { app.buttons["clip-offer"] }

    private func copy(_ text: String, marked: Bool = false) {
        UIPasteboard.general.items = [marked ? ["public.utf8-plain-text": text, "org.nspasteboard.ConcealedType": Data()]
            : ["public.utf8-plain-text": text]]
        h.settle()
    }

    private func start(_ more: [String] = []) throws {
        try launch(["-testPanels", "YES", "-fillClips", "0"] + more)
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
    }

    /// Offered without a read, by what it looks like; read and typed by the tap, kept, and offered no more.
    // @Uat("TB-09")
    func testACopyIsOfferedUnreadAndTypedByATap() throws {
        try start()
        let reads = try PasteboardReads()
        defer { reads.stop() }
        copy("散步")
        XCTAssertTrue(offer.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(offer.label, "粘贴复制的内容")
        h.otherField()
        XCTAssertTrue(offer.waitForExistence(timeout: 5), "another field's bar")
        XCTAssertEqual(reads.seen, [], "read for the offer")
        offer.tap()
        XCTAssertTrue(h.until(5) { self.fieldText() == "散步" }, fieldText())
        XCTAssertFalse(offer.exists)
        XCTAssertEqual(try ClipStore.clips?.list(favorites: false, mask: true).map(\.shown), ["散步"])
        h.otherField()
        XCTAssertFalse(offer.waitForExistence(timeout: 1), "offered again")
    }

    private func toolbar(_ v: UIView) -> Toolbar? {
        v as? Toolbar ?? v.subviews.lazy.compactMap { self.toolbar($0) }.first
    }

    /// What a keyboard put away asked is answered as the next one shows: the toolbar there stays open.
    // @Uat("TB-09")
    func testAnAnswerForTheKeyboardBeforeLeavesTheToolbarOpen() throws {
        try start()
        let before = h.controller.panels
        h.settings.set(false, forKey: ClipSettings.offersKey)
        h.hide()
        h.show()
        XCTAssertFalse(h.controller.panels === before)
        copy("散步")
        if !app.buttons["bar-more"].exists { app.buttons["bar-menu"].tap() }
        XCTAssertTrue(app.buttons["bar-more"].waitForExistence(timeout: 5), app.debugDescription)
        // asked by the one before alone
        h.settings.set(true, forKey: ClipSettings.offersKey)
        before.lookAtCopied()
        h.settings.set(false, forKey: ClipSettings.offersKey)
        XCTAssertFalse(h.until(10) {
            toolbar(h.controller.view)?.setNeedsLayout()
            h.settle()
            return !app.buttons["bar-more"].exists
        }, app.debugDescription)
        XCTAssertFalse(offer.exists)
    }

    // @Uat("TB-09")
    func testTheOfferSaysWhatTheCopyLooksLike() throws {
        try start()
        try eachRow([("135790", "复制的号码"), ("https://example.com/a", "复制的链接"), ("明天见", "复制的内容")]) { text, said in
            copy(text)
            XCTAssertTrue(h.until(5) { self.offer.exists && self.offer.label == "粘贴\(said)" }, app.debugDescription)
        }
        copy("hush", marked: true)
        XCTAssertTrue(h.until(5) { self.offer.exists && self.offer.label == "粘贴，敏感内容，已隐藏" }, app.debugDescription)
        offer.tap()
        XCTAssertTrue(h.until(5) { self.fieldText() == "hush" }, fieldText())
        XCTAssertEqual(try ClipStore.clips?.list(favorites: false, mask: true).map(\.sensitive), [true])
    }

    // @Uat("TB-40")
    func testTheOfferGoesAfterThirtySeconds() throws {
        try start()
        copy("散步")
        XCTAssertTrue(offer.waitForExistence(timeout: 5), app.debugDescription)
        h.advance(25)
        XCTAssertTrue(offer.exists)
        h.advance(6)
        XCTAssertFalse(offer.exists)
        XCTAssertTrue(app.buttons["bar-more"].exists || app.buttons["bar-menu"].exists, app.debugDescription)
    }

    /// The arrow puts it away for good; the toolbar is there again.
    // @Uat("TB-40")
    func testTheArrowPutsTheOfferAway() throws {
        try start()
        copy("散步")
        XCTAssertTrue(offer.waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["bar-menu"].tap()
        XCTAssertFalse(offer.exists)
        h.otherField()
        XCTAssertFalse(offer.waitForExistence(timeout: 1))
    }

    /// None in a password's field, though there after it; none with 显示剪贴板提示 or the history off, or without 完全访问.
    // @Uat("TB-09")
    func testNoOfferWhereNoneMayBe() throws {
        try start()
        h.otherField { $0.isSecureTextEntry = true }
        copy("散步")
        XCTAssertFalse(offer.waitForExistence(timeout: 1), "a password's field")
        h.otherField { $0.isSecureTextEntry = false }
        XCTAssertTrue(offer.waitForExistence(timeout: 5), "the next field")
        for key in [ClipSettings.offersKey, ClipSettings.onKey] {
            h.settings.asTheApp { h.settings.set(false, forKey: key) }
            h.otherField()
            XCTAssertFalse(offer.waitForExistence(timeout: 1), key)
            h.settings.asTheApp { h.settings.set(true, forKey: key) }
        }
        h.hide()
        h.fullAccess = false
        h.relaunch()
        copy("公园")
        XCTAssertFalse(offer.waitForExistence(timeout: 1), "no full access")
    }

    /// A field that turns out secret as it is typed in: what was offered before goes.
    // @Uat("TB-09")
    func testAFieldTurnedSecretDropsTheOffer() throws {
        try start()
        copy("散步")
        XCTAssertTrue(offer.waitForExistence(timeout: 5), app.debugDescription)
        h.proxy.isSecureTextEntry = true
        XCTAssertFalse(h.controller.learning)
        h.settle()
        XCTAssertFalse(offer.waitForExistence(timeout: 1))
    }

    // MARK: felt

    private var heard: [String] = []

    private func felt(_ id: String, _ want: [String], _ element: HElement? = nil, line: UInt = #line) {
        let e = element ?? app.descendants(matching: 0)[id].firstMatch
        XCTAssertTrue(e.waitForExistence(timeout: 5), "\(id): \(app.debugDescription)", line: line)
        heard = []
        e.tap()
        XCTAssertEqual(heard, want, id, line: line)
    }

    /// Each tap of the bar and the panels once, as a key's; a key's own once still.
    // @Uat("PAN-71")
    func testTheBarAndThePanelsFeelAsKeys() throws {
        try start()
        KeyFeedback.told = { self.heard.append($0) }
        felt("key-n", ["letter"])
        felt("key-i", ["letter"])
        felt("你", ["letter"], candidate("你"))
        if app.buttons["drop-predictions"].exists { felt("drop-predictions", ["letter"]) }
        if app.buttons["bar-menu"].exists, !app.buttons["bar-more"].exists { felt("bar-menu", ["letter"]) }
        felt("bar-more", ["letter"])
        felt("more-close", ["letter"])
        app.buttons["key-symbols"].tap()
        felt("symbol-，", ["letter"])
        copy("散步")
        felt("clip-offer", ["letter"])
    }

    /// Without 完全访问 the system lets a keyboard make no sound: none is asked for.
    // @Uat("PAN-71")
    func testNothingIsFeltWithoutFullAccess() throws {
        try start()
        h.hide()
        h.fullAccess = false
        h.relaunch()
        // the notice is over the toolbar
        h.advance(8.5)
        if app.buttons["drop-predictions"].waitForExistence(timeout: 3) { app.buttons["drop-predictions"].tap() }
        KeyFeedback.told = { self.heard.append($0) }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3) { felt("bar-menu", []) }
        felt("bar-more", [])
        felt("more-close", [])
    }
}
