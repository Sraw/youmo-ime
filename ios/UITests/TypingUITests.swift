import XCTest

/// The keyboard in the app's own field, driven by taps on its keys; the app's pack import and word page. Run in
/// name order (test1… first: it imports the pack the others type on). `SHOTS_DIR` (TEST_RUNNER_SHOTS_DIR from
/// xcodebuild): at each step the test writes `<step>.ready` there and waits for the driving script to take the
/// simulator's screenshot and footprint and write `<step>.done` (`*-restart-keyboard`: also kills the keyboard
/// process). `PACK_PATH`: import with `-importPack` instead of the document picker. sim-test.sh gives the
/// keyboard 完全访问 for all but testNoFullAccess.
final class TypingUITests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
    }

    private var env: [String: String] { ProcessInfo.processInfo.environment }

    private func start(_ args: [String]) {
        app = XCUIApplication()
        app.launchArguments = args
        app.launch()
    }

    private var field: XCUIElement {
        app.textViews["field"].exists ? app.textViews["field"] : app.textFields["field"]
    }

    /// The app with the pack in, then our keyboard in its field; [level] the sentence models (nil: as set).
    private func launch(level: String? = nil, _ more: [String] = []) {
        start(["-focusField"] + (level.map { ["-modelLevel", $0] } ?? []) + more)
        ensurePack()
        XCTAssertTrue(field.waitForExistence(timeout: 10))
        field.tap()
        let n = app.buttons["key-n"]
        // our keyboard, else the globe until it comes (the system's keyboards may be before it)
        for _ in 0..<4 where !n.waitForExistence(timeout: 3) {
            // the globe's label is the system language's
            let globe = ["Next keyboard", "下一个键盘"].map { app.buttons[$0] }.first { $0.exists }
            globe?.tap()
        }
        XCTAssertTrue(n.exists, "the keyboard did not show:\n\(app.debugDescription)")
    }

    private var packStatus: String { app.staticTexts["packStatus"].label }

    private func ensurePack() {
        XCTAssertTrue(app.staticTexts["packStatus"].waitForExistence(timeout: 10))
        if !packStatus.hasPrefix("已导入") { importPack() }
    }

    /// Through the document picker (Files' 我的 iPhone, where sim-test.sh put it), or `-importPack` with PACK_PATH.
    private func importPack() {
        if let path = env["PACK_PATH"], !path.isEmpty {
            app.terminate()
            start(["-focusField", "-importPack", path])
        } else {
            app.buttons["importPack"].tap()
            let file = app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH 'text'")).firstMatch
            if !file.waitForExistence(timeout: 5) {
                // the picker opens at its last place: browse to 我的 iPhone
                let browse = app.buttons.matching(NSPredicate(format: "label IN {'浏览', 'Browse'}")).firstMatch
                if browse.waitForExistence(timeout: 5) { browse.tap() }
                let local = app.descendants(matching: .any)
                    .matching(NSPredicate(format: "label CONTAINS 'iPhone' AND elementType != %d",
                                          XCUIElement.ElementType.window.rawValue)).firstMatch
                XCTAssertTrue(local.waitForExistence(timeout: 10), "no 我的 iPhone:\n\(app.debugDescription)")
                local.tap()
            }
            XCTAssertTrue(file.waitForExistence(timeout: 10), "no pack in the picker:\n\(app.debugDescription)")
            step("00-picker")
            file.tap()
        }
        let imported = NSPredicate(format: "label BEGINSWITH '已导入'")
        expectation(for: imported, evaluatedWith: app.staticTexts["packStatus"])
        waitForExpectations(timeout: 180)
    }

    private func type(_ letters: String) {
        for c in letters {
            app.buttons["key-\(c)"].tap()
        }
    }

    /// The candidate shown as [text].
    private func candidate(_ text: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'cand-' AND label == %@", text)).firstMatch
    }

    private func fieldText() -> String {
        field.value as? String ?? ""
    }

    private var preedit: String { app.staticTexts["preedit"].label }

    private func step(_ name: String) {
        guard let dir = env["SHOTS_DIR"], !dir.isEmpty else { return }
        let ready = URL(fileURLWithPath: dir).appendingPathComponent("\(name).ready")
        let done = URL(fileURLWithPath: dir).appendingPathComponent("\(name).done")
        FileManager.default.createFile(atPath: ready.path, contents: nil)
        let until = Date().addingTimeInterval(30)
        while !FileManager.default.fileExists(atPath: done.path) && Date() < until {
            Thread.sleep(forTimeInterval: 0.2)
        }
    }

    /// The import through the picker, every run; HIGH the default level.
    func test1Import() {
        start([])
        XCTAssertTrue(app.staticTexts["packStatus"].waitForExistence(timeout: 10))
        importPack()
        let high = app.segmentedControls.buttons["高"]
        XCTAssertTrue(high.waitForExistence(timeout: 5))
        XCTAssertTrue(high.isSelected, "HIGH is the default")
    }

    func test2Nihao() {
        launch()
        XCTAssertEqual(preedit, "", "with 完全访问 no notice")
        step("01-keyboard")
        type("nihao")
        let first = app.buttons["cand-0"]
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        XCTAssertEqual(first.label, "你好")
        XCTAssertEqual(preedit, "ni hao")
        step("02-nihao")
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好")
        app.buttons["key-period"].tap()
        XCTAssertEqual(fieldText(), "你好。")
        step("03-committed")
        // a sentence: the models at work, the first candidate tapped
        type("woxiangchifan")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        step("04-sentence")
        app.buttons["cand-0"].tap()
        XCTAssertTrue(fieldText().hasPrefix("你好。"))
        XCTAssertGreaterThan(fieldText().count, 3)
        step("05-picked")
    }

    /// A tap in the field moves the cursor away from what is typed: the pinyin and candidates are dropped.
    func test3Cursor() {
        launch()
        type("nihao")
        app.buttons["key-space"].tap()
        type("ni")
        XCTAssertEqual(preedit, "ni")
        step("06-composing")
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.5)).tap()
        let gone = NSPredicate(format: "exists == false")
        expectation(for: gone, evaluatedWith: app.buttons["cand-0"])
        waitForExpectations(timeout: 5)
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(fieldText(), "你好", "nothing of the dropped pinyin in the field")
        step("07-cursor-moved")
        // typing goes on at the new place
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
    }

    /// 莫 then 猴 picked apart, then 莫猴 again: a word in no dictionary committed twice is learned (the user's own).
    /// Learning, the second time 莫猴 is offered whole ([learning]); not learning, it is picked apart again.
    private func makeMohou(learning: Bool) {
        for time in 0..<2 {
            type("mohou")
            if time == 1 && learning {
                XCTAssertTrue(candidate("莫猴").waitForExistence(timeout: 5), "the first commit learned")
                candidate("莫猴").tap()
                continue
            }
            XCTAssertTrue(candidate("莫").waitForExistence(timeout: 5))
            if time == 1 { XCTAssertFalse(candidate("莫猴").exists, "nothing learned") }
            candidate("莫").tap()
            XCTAssertTrue(candidate("猴").waitForExistence(timeout: 5))
            candidate("猴").tap()
        }
        XCTAssertTrue(fieldText().contains("莫猴莫猴"), fieldText())
    }

    /// The word page, once its listing is read (读取中… until then); 莫猴's row on it.
    private func openWords() -> XCUIElement {
        let link = app.buttons["learnedWords"]
        if !link.isHittable { app.swipeUp() }
        link.tap()
        XCTAssertTrue(app.navigationBars["学到的词"].waitForExistence(timeout: 10))
        let reading = app.staticTexts.matching(NSPredicate(format: "label == '读取中…'")).firstMatch
        expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: reading)
        waitForExpectations(timeout: 15)
        return app.descendants(matching: .any)["word-莫猴"]
    }

    /// Learned in the keyboard, kept across its restart, listed on the app's word page, deleted there, and the
    /// keyboard's next showing has it no more.
    func test4Learning() {
        launch()
        makeMohou(learning: true)
        step("08-learned")
        app.terminate()
        step("09-restart-keyboard")
        launch()
        type("mohou")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertEqual(app.buttons["cand-0"].label, "莫猴", "learned across the keyboard's restart")
        step("10-learned-kept")
        app.buttons["key-space"].tap()
        let word = openWords()
        XCTAssertTrue(word.waitForExistence(timeout: 10), "on the word page:\n\(app.debugDescription)")
        step("11-word-page")
        word.swipeLeft()
        let delete = app.buttons["删除"].firstMatch
        XCTAssertTrue(delete.waitForExistence(timeout: 5))
        delete.tap()
        let gone = NSPredicate(format: "exists == false")
        expectation(for: gone, evaluatedWith: word)
        waitForExpectations(timeout: 10)
        // listed again from the store: deleted there, not only from the page
        app.navigationBars.buttons.firstMatch.tap()
        // a device's store has more learned words than the test's: 莫猴's row alone is looked for
        XCTAssertFalse(openWords().exists)
        step("12-deleted")
        app.navigationBars.buttons.firstMatch.tap()
        field.tap()
        type("mohou")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        XCTAssertNotEqual(app.buttons["cand-0"].label, "莫猴", "the keyboard's next showing has it no more")
    }

    /// The app takes the store with the keyboard up (the word page beside it on an iPad; here the DEBUG hold of
    /// 6 s): the keyboard lets go at once and types from memory meanwhile, a prediction tapped then is typed (not
    /// lost to a reopen under it), and once the app lets go a reset has the store again: what is learned is kept.
    func test7StoreWanted() {
        launch(["-holdStoreMs", "6000"])
        type("nihao")
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好", "typed with the store")
        let hold = app.buttons["holdStore"]
        XCTAssertTrue(hold.waitForExistence(timeout: 5))
        let held = Date()
        hold.tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 3), "the keyboard still up")
        type("women")
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好我们", "typed from memory")
        let prediction = app.buttons["cand-0"]
        XCTAssertTrue(prediction.waitForExistence(timeout: 5), "a prediction")
        XCTAssertEqual(preedit, "")
        let predicted = prediction.label
        prediction.tap()
        XCTAssertEqual(fieldText(), "你好我们" + predicted, "the prediction tapped is typed")
        step("16-store-wanted")
        Thread.sleep(forTimeInterval: max(0, 7 - Date().timeIntervalSince(held)))
        // the cursor moved (a reset): the store had again, the app done with it
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.5)).tap()
        makeMohou(learning: true)
        let word = openWords()
        XCTAssertTrue(word.waitForExistence(timeout: 10), "learned into the store:\n\(app.debugDescription)")
        word.swipeLeft()
        let delete = app.buttons["删除"].firstMatch
        XCTAssertTrue(delete.waitForExistence(timeout: 5))
        delete.tap()
        expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: word)
        waitForExpectations(timeout: 10)
    }

    /// Footprint by model level, each in a keyboard process of its own (the step kills it once measured, and the
    /// one before the first): sim-test.sh fails the run when a level's peak passes its limit.
    func test5Levels() {
        step("level-start-restart-keyboard")
        for level in ["LOW", "MEDIUM", "HIGH"] {
            launch(level: level)
            type("woxiangchifanle")
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
            app.buttons["key-space"].tap()
            type("jintiantianqizhenbucuo")
            app.buttons["key-space"].tap()
            step("level-\(level)-restart-keyboard")
            app.terminate()
        }
    }

    /// The host app ended three times with the keyboard up, which tells the keyboard nothing: the word page still gets
    /// the store. (That a device does not kill the keyboard for holding it when suspended is checked by hand.)
    func test6HostEnded() {
        for _ in 0..<3 {
            launch()
            type("nihao")
            app.buttons["key-space"].tap()
            XCTAssertTrue(fieldText().hasSuffix("你好"))
            app.terminate()
        }
        start([])
        _ = openWords()
        // a note once read only when nothing is learned or the store did not open (你好 is no learned word)
        let note = app.staticTexts["wordsNote"]
        if note.exists { XCTAssertEqual(note.label, "还没有学到的词") }
        step("15-host-ended")
    }

    /// Without 完全访问 (sim-test.sh takes it away): the bar says so, typing goes on, nothing is learned. Only
    /// that: the simulator does not keep such a keyboard from writing the App Group as a device may, so the lock
    /// it cannot make there is the typist's test (a store that may not be written).
    func testNoFullAccess() {
        launch()
        XCTAssertTrue(preedit.contains("允许完全访问"), "the notice: \(preedit)")
        step("13-no-full-access")
        makeMohou(learning: false)
        XCTAssertFalse(openWords().exists, "not learned")
        let note = app.staticTexts["wordsNote"]
        if note.exists { XCTAssertEqual(note.label, "还没有学到的词") }
        step("14-nothing-learned")
    }
}
