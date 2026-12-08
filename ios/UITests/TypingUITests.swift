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

    /// The app with the pack in, then our keyboard in its field; [level] the sentence models (nil: as set); [nine]
    /// pinyin by the nine keys.
    private func launch(level: String? = nil, _ more: [String] = [], nine: Bool = false) {
        let more = more + ["-pinyinKeyboard", nine ? "NineKeys" : "Full"]
        start(["-focusField"] + (level.map { ["-modelLevel", $0] } ?? []) + more)
        ensurePack(more)
        show(app.buttons[nine ? "key-6" : "key-n"])
    }

    /// Our keyboard in the field until [wanted] (a key, the gate) is on it; the globe until it comes (the system's
    /// keyboards may be before it).
    private func show(_ wanted: XCUIElement) {
        XCTAssertTrue(field.waitForExistence(timeout: 10))
        field.tap()
        for _ in 0..<4 where !wanted.waitForExistence(timeout: 3) {
            // the globe's label is the system language's
            let globe = ["Next keyboard", "下一个键盘"].map { app.buttons[$0] }.first { $0.exists }
            globe?.tap()
        }
        XCTAssertTrue(wanted.exists, "the keyboard did not show:\n\(app.debugDescription)")
    }

    private var gateTitle: String { app.staticTexts["gateTitle"].label }

    private var packStatus: String { app.staticTexts["packStatus"].label }

    /// The Debug keyboard's "<pid> <engines opened>", on [label] (the bar's preedit, or the gate's title).
    private func opened(_ label: String) -> [Int] {
        (app.staticTexts[label].value as? String ?? "").split(separator: " ").compactMap { Int($0) }
    }

    private func ensurePack(_ more: [String] = []) {
        XCTAssertTrue(app.staticTexts["packStatus"].waitForExistence(timeout: 10))
        if !packStatus.hasPrefix("已导入") { importPack(more) }
    }

    /// Through the document picker (Files' 我的 iPhone, where sim-test.sh put it), or `-importPack` with PACK_PATH.
    /// [more]: the launch's own arguments, kept by the relaunch that imports.
    private func importPack(_ more: [String] = []) {
        if let path = env["PACK_PATH"], !path.isEmpty {
            app.terminate()
            start(["-focusField", "-importPack", path] + more)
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
            // the picker at times takes no notice of a tap: again while it still lists the file and nothing began
            for _ in 0..<5 {
                let began = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label != '还没有文字包'"),
                                                      object: app.staticTexts["packStatus"])
                if XCTWaiter.wait(for: [began], timeout: 10) == .completed { break }
                if file.exists, file.isHittable { file.tap() }
            }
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

    /// [step]'s screenshot and footprint taken while [action] runs (a key held down).
    private func stepWhile(_ name: String, _ action: () -> Void) {
        guard let dir = env["SHOTS_DIR"], !dir.isEmpty else { return action() }
        let done = URL(fileURLWithPath: dir).appendingPathComponent("\(name).done")
        FileManager.default.createFile(atPath: URL(fileURLWithPath: dir).appendingPathComponent("\(name).ready").path,
                                       contents: nil)
        action()
        let until = Date().addingTimeInterval(30)
        while !FileManager.default.fileExists(atPath: done.path) && Date() < until {
            Thread.sleep(forTimeInterval: 0.2)
        }
    }

    /// Without a pack the keyboard is the gate; the import through the picker (every run) brings the keys to the
    /// keyboard that is up; HIGH the default level.
    func test1Import() {
        start(["-focusField"])
        XCTAssertEqual(packStatus, "还没有文字包")
        show(app.staticTexts["gateTitle"])
        XCTAssertEqual(gateTitle, "需要导入文字包才能打字")
        XCTAssertTrue(app.buttons["gateSwitch"].exists)
        step("00-gate-no-pack")
        importPack()
        XCTAssertTrue(packStatus.hasPrefix("已导入 v"), packStatus)
        // the keyboard that is up switches to the keys: not shown again, no globe
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 10), "no keys in place:\n\(app.debugDescription)")
        XCTAssertFalse(app.staticTexts["gateTitle"].exists)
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
        // the page is still scrolled to 学到的词, its field off the top and so not there
        for _ in 0..<3 where !field.waitForExistence(timeout: 2) { app.swipeDown() }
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

    /// Footprint by model level after typing and the symbol and number panels, each in a keyboard process of its own
    /// (the step kills it once measured, and the one before the first): sim-test.sh fails the run when a level's peak passes its limit.
    func test5Levels() {
        levels()
    }

    /// The same with a theme's picture behind the keys (web/theme-maker/examples/picture): its bitmaps within the
    /// same limit.
    func test5LevelsPicture() {
        levels(theme: "picture")
    }

    /// The Debug keyboard's theme, its turn and its picture's px, on Space.
    private func waitLook(_ look: String) {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "value == %@", look), object: app.buttons["key-space"])
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed,
                       "\(app.buttons["key-space"].value ?? "no value"), not \(look)")
    }

    private func levels(theme: String? = nil) {
        let name = theme.map { "level-\($0)" } ?? "level"
        step("\(name)-start-restart-keyboard")
        for level in ["LOW", "MEDIUM", "HIGH"] {
            launch(level: level, theme.map { ["-testTheme", $0] } ?? [])
            // a theme unreadable, or its picture, would leave pixel drawn: less memory, not more
            if let theme { waitLook("\(theme) portrait 1200x780") }
            type("woxiangchifanle")
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
            app.buttons["key-space"].tap()
            type("jintiantianqizhenbucuo")
            app.buttons["key-space"].tap()
            step("\(name)-\(level)-typed")
            panels("\(name)-\(level)")
            // the system's dark and back: one picture at a time
            if level == "HIGH" {
                step("\(name)-\(level)-dark")
                step("\(name)-\(level)-light")
            }
            step("\(name)-\(level)-restart-keyboard")
            app.terminate()
        }
    }

    /// Every category of the symbol panel scrolled through (each its own fallback fonts, 图形 emoji too), the number
    /// board, then the letters again.
    private func panels(_ name: String) {
        app.buttons["key-symbols"].tap()
        for c in ["common", "chinese", "ascii", "brackets", "arrows", "math", "ordinals", "fullwidth", "shapes"] {
            let b = app.buttons["category-\(c)"]
            XCTAssertTrue(b.waitForExistence(timeout: 5), c)
            b.tap()
            for _ in 0..<(c == "shapes" ? 4 : 2) { app.scrollViews["symbols"].swipeUp(velocity: .fast) }
        }
        XCTAssertTrue(app.buttons["symbol-❧"].isHittable, "图形 scrolled to its end")
        step("\(name)-symbols")
        app.buttons["symbol-❧"].tap()
        XCTAssertTrue(app.buttons["key-numbers"].waitForExistence(timeout: 5))
        app.buttons["key-numbers"].tap()
        XCTAssertTrue(app.buttons["key-1"].waitForExistence(timeout: 5))
        for k in ["key-1", "scroll-+", "key-2"] { app.buttons[k].tap() }
        XCTAssertTrue(fieldText().hasSuffix("❧1+2"), fieldText())
        step("\(name)-numbers")
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
    }

    /// Enter follows the field's return key: its label (VoiceOver's, the scene's returnLabel) and its icon.
    func test8ReturnKey() {
        launch(level: nil, ["-submitLabel", "search"])
        // the keyboard is drawn before it is told the field: the label comes with the next scene
        let search = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label == '搜索'"), object: app.buttons["key-enter"])
        XCTAssertEqual(XCTWaiter.wait(for: [search], timeout: 5), .completed, app.buttons["key-enter"].label)
        step("17-return-search")
        app.terminate()
        launch()
        XCTAssertEqual(app.buttons["key-enter"].label, "换行")
    }

    /// 符 opens the symbol panel: a category's symbols, one typed goes back to the letters and is among the recently
    /// used; 123 the number board, its keypad and side column typed as they are.
    func test9Panels() {
        launch()
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5))
        app.buttons["category-ascii"].tap()
        step("18-symbols")
        app.buttons["symbol-@"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-recent"].waitForExistence(timeout: 5))
        app.buttons["category-recent"].tap()
        app.buttons["symbol-@"].tap()
        app.buttons["key-numbers"].tap()
        XCTAssertTrue(app.buttons["key-1"].waitForExistence(timeout: 5))
        for k in ["key-1", "key-2", "scroll-+", "key-3", "key-."] { app.buttons[k].tap() }
        step("19-numbers")
        XCTAssertEqual(field.value as? String, "@@12+3.")
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
    }

    /// The symbol panel locked: a symbol of the recently used tapped twice is typed twice, though the first tap makes
    /// it the most recent; 图形 scrolled down stays there as the lock is tapped.
    func testPanelLocked() {
        launch()
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5))
        app.buttons["key-lock"].tap()
        app.buttons["category-ascii"].tap()
        for s in ["@", "#", "$"] { app.buttons["symbol-\(s)"].tap() }
        app.buttons["category-recent"].tap()
        for _ in 0..<2 { app.buttons["symbol-@"].tap() }
        XCTAssertEqual(fieldText(), "@#$@@")
        app.buttons["category-shapes"].tap()
        for _ in 0..<4 { app.scrollViews["symbols"].swipeUp(velocity: .fast) }
        XCTAssertTrue(app.buttons["symbol-❧"].isHittable)
        app.buttons["key-lock"].tap()
        XCTAssertTrue(app.buttons["symbol-❧"].exists && app.buttons["symbol-❧"].isHittable, "the lock scrolled the grid")
        app.buttons["symbol-❧"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), "unlocked, a pick goes back")
        XCTAssertEqual(fieldText(), "@#$@@❧")
    }

    /// q held: its list (1 Q) over it, 1 under the finger typed on lifting; held and slid a key right, Q; slid down
    /// off it, nothing; swiped up, its first (1). The comma's list in the engine's marks.
    func testPopups() {
        launch()
        let q = app.buttons["key-q"]
        // the screenshot taken while the finger is still down
        stepWhile("20-popup") { q.press(forDuration: 2.5) }
        XCTAssertEqual(fieldText(), "1")
        let centre = q.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        centre.press(forDuration: 0.8, thenDragTo: centre.withOffset(CGVector(dx: 30, dy: 0)))
        XCTAssertEqual(fieldText(), "1Q")
        centre.press(forDuration: 0.8, thenDragTo: centre.withOffset(CGVector(dx: 0, dy: 60)))
        XCTAssertEqual(fieldText(), "1Q")
        // the comma's list in the engine's marks, its first (.) typed through the engine
        stepWhile("21-popup-marks") { app.buttons["key-comma"].press(forDuration: 2.5) }
        XCTAssertEqual(fieldText(), "1Q。")
        // swiped up off q at once: its first (1), its bubble shown over the bar while held
        stepWhile("21b-swipe-up") {
            centre.press(forDuration: 0.05, thenDragTo: centre.withOffset(CGVector(dx: 0, dy: -50)), withVelocity: .fast,
                         thenHoldForDuration: 2.5)
        }
        XCTAssertEqual(fieldText(), "1Q。1")
        // the comma's " (a row over its 。) twice: the host's punctuation pairs them
        let comma = app.buttons["key-comma"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        for _ in 0..<2 { comma.press(forDuration: 0.8, thenDragTo: comma.withOffset(CGVector(dx: 0, dy: -40))) }
        XCTAssertEqual(fieldText(), "1Q。1“”")
    }

    /// The system's dark and back while typing (sim-test.sh switches it at the steps): the keys drawn anew, what is
    /// typed and its candidates kept. (The footprint of a switch: test5LevelsPicture.)
    func testAppearance() {
        launch(["-testTheme", "picture"])
        type("nihao")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let typed = preedit
        for to in ["24-appearance-dark", "25-appearance-light"] {
            step(to)
            XCTAssertEqual(preedit, typed, to)
            XCTAssertTrue(app.buttons["cand-0"].exists, to)
        }
    }

    /// A key held while the field changes under it, or the keyboard goes, is let go of unacted: Backspace stops
    /// deleting, the comma's list open types nothing into the next field.
    func testLetGo() {
        let start = String(repeating: "x", count: 40)
        launch(level: nil, ["-letGoMs", "2500", "-text", start])
        let other = app.textFields["field2"]
        XCTAssertTrue(other.waitForExistence(timeout: 5))
        // the move 250 ms after Backspace's first delete, before its repeats begin (400 ms)
        app.buttons["switchOnEdit"].tap()
        app.buttons["key-backspace"].press(forDuration: 3)
        XCTAssertNotEqual(fieldText(), start)
        XCTAssertEqual(other.value as? String, "12345678", "Backspace went on in the next field")
        let before = fieldText()
        // 2.5 s after the tap: the comma held by then, its list open
        app.buttons["switchField"].tap()
        app.buttons["key-comma"].press(forDuration: 5)
        XCTAssertEqual(fieldText(), before, "the comma's list typed into the next field")
        XCTAssertEqual(other.value as? String, "12345678")
        app.buttons["hideKeyboard"].tap()
        app.buttons["key-comma"].press(forDuration: 5)
        field.tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
        // nothing of the list left over the bar
        step("26-let-go-hidden")
        XCTAssertEqual(fieldText(), before)
    }

    /// The same between two fields of one kind, which their traits do not tell apart.
    func testLetGoSameKind() {
        let start = String(repeating: "x", count: 40)
        launch(["-letGoMs", "2500", "-sameKind", "YES", "-text", start])
        let other = app.textFields["field2"]
        XCTAssertTrue(other.waitForExistence(timeout: 5))
        app.buttons["switchOnEdit"].tap()
        app.buttons["key-backspace"].press(forDuration: 3)
        XCTAssertNotEqual(fieldText(), start)
        XCTAssertEqual(other.value as? String, "12345678", "Backspace went on in the next field")
        let before = fieldText()
        app.buttons["switchField"].tap()
        app.buttons["key-comma"].press(forDuration: 5)
        XCTAssertEqual(fieldText(), before, "the comma's list typed into the next field")
        XCTAssertEqual(other.value as? String, "12345678")
    }

    /// The nine keys: 64 offers ni among the side's syllables, 64426 你好 first, Space commits it; idle, 1 types its
    /// first mark; 重输 drops what is typed.
    func testNine() {
        launch(nine: true)
        XCTAssertEqual(app.buttons["nine-side-0"].label, "，", "the side column's marks as typed")
        step("22-nine")
        type("64")
        let ni = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'nine-side-' AND label == 'ni'")).firstMatch
        XCTAssertTrue(ni.waitForExistence(timeout: 5), app.debugDescription)
        ni.tap()
        XCTAssertTrue(preedit.hasPrefix("ni"), preedit)
        type("426")
        let first = app.buttons["cand-0"]
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        XCTAssertEqual(first.label, "你好")
        step("23-nine-nihao")
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好")
        app.buttons["key-1"].tap()
        XCTAssertEqual(fieldText(), "你好，")
        app.buttons["nine-side-0"].tap()
        XCTAssertEqual(fieldText(), "你好，，")
        type("64")
        app.buttons["key-reset"].tap()
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(fieldText(), "你好，，")
        // while typing 1 parts syllables, and 0 commits the first before itself
        let xian = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'nine-side-' AND label == 'xian'")).firstMatch
        type("9426")
        XCTAssertTrue(xian.waitForExistence(timeout: 5))
        app.buttons["key-reset"].tap()
        type("94126")
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        XCTAssertFalse(xian.exists, "1 did not part 94 from 26")
        XCTAssertEqual(fieldText(), "你好，，")
        app.buttons["key-reset"].tap()
        type("64426")
        XCTAssertEqual(first.label, "你好")
        app.buttons["key-0"].tap()
        XCTAssertEqual(fieldText(), "你好，，你好0")
    }

    /// A nine key's digit, swiped to or under the finger when held, is the digit: idle typed, while typing the candidate
    /// of that number. A letter held for commits the list's first whatever page is shown, the rest dropped.
    func testNineHeld() {
        launch(nine: true)
        func swipeUp(_ key: String) {
            let c = app.buttons[key].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
            c.press(forDuration: 0.05, thenDragTo: c.withOffset(CGVector(dx: 0, dy: -50)), withVelocity: .fast,
                    thenHoldForDuration: 0.1)
        }
        swipeUp("key-8")
        XCTAssertEqual(fieldText(), "8")
        app.buttons["key-8"].press(forDuration: 1)
        XCTAssertEqual(fieldText(), "88")
        XCTAssertEqual(preedit, "")
        type("64426")
        XCTAssertTrue(app.buttons["cand-1"].waitForExistence(timeout: 5))
        let second = app.buttons["cand-1"].label
        swipeUp("key-2")
        XCTAssertTrue(fieldText().hasPrefix("88" + second), fieldText())
        app.buttons["key-reset"].tap()
        let before = fieldText()
        type("64426")
        XCTAssertEqual(app.buttons["cand-0"].label, "你好")
        app.buttons["page-down"].tap()
        XCTAssertNotEqual(app.buttons["cand-0"].label, "你好")
        // 5 held opens on 5, its first letter a key right
        let five = app.buttons["key-5"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        stepWhile("27-nine-held") {
            five.press(forDuration: 0.8, thenDragTo: five.withOffset(CGVector(dx: 36, dy: 0)), withVelocity: .default,
                       thenHoldForDuration: 1.5)
        }
        XCTAssertEqual(preedit, "")
        let typed = String(fieldText().dropFirst(before.count))
        XCTAssertTrue(typed.hasPrefix("你好") && typed.count == 3 && "jklJKL".contains(typed.last!), typed)
    }

    /// Backspace held over something typed stops once that is deleted: the field's text stays.
    func testBackspaceHeld() {
        launch(["-text", "xxxxxxxx"])
        type("ni")
        app.buttons["key-backspace"].press(forDuration: 2)
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(fieldText(), "xxxxxxxx")
        app.buttons["key-backspace"].press(forDuration: 2)
        XCTAssertNotEqual(fieldText(), "xxxxxxxx")
    }

    /// The picture's cut and the styles follow the screen's turn, also in a keyboard shown again for another field,
    /// whose return key is told before the view is in its window.
    func testLandscape() {
        defer { XCUIDevice.shared.orientation = .portrait }
        launch(["-testTheme", "picture", "-allowLandscape", "YES", "-letGoMs", "6000"])
        waitLook("picture portrait 1200x780")
        XCUIDevice.shared.orientation = .landscapeLeft
        waitLook("picture landscape 1600x460")
        // the app hides the keyboard, then shows it for the other field
        expectation(for: NSPredicate(format: "label == '搜索'"), evaluatedWith: app.buttons["key-enter"])
        waitForExpectations(timeout: 20)
        step("28-landscape")
        waitLook("picture landscape 1600x460")
    }

    /// The host app ended with the keyboard just up and a new one opened at once, five times: the keyboard comes back
    /// each time. A keyboard that crashed in between fails the run in sim-test.sh (its crash report), not here.
    func testRelaunch() {
        for _ in 0..<5 {
            launch()
            app.terminate()
        }
        launch()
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

    /// Without 完全访问 (sim-test.sh takes it away), pack or not: the keyboard is the gate saying so, no keys.
    func testNoFullAccess() {
        start(["-focusField"])
        show(app.staticTexts["gateTitle"])
        XCTAssertEqual(gateTitle, "需要「允许完全访问」才能打字")
        XCTAssertTrue(app.staticTexts["gateHint"].label.contains("允许完全访问"))
        XCTAssertFalse(app.buttons["key-n"].exists)
        step("13-no-full-access")
    }

    /// The pack deleted with the keyboard up: the gate at once; imported again with the keyboard still up (sim-test.sh
    /// opens the file with the app, as 用其他应用打开 does), the keys in the same process, its engine opened once.
    func testDelete() {
        launch()
        app.buttons["deletePack"].tap()
        // iOS 26 lists the dialog's button twice (the sheet and its popover form)
        let confirm = app.buttons["confirmDelete"].firstMatch
        XCTAssertTrue(confirm.waitForExistence(timeout: 5))
        confirm.tap()
        XCTAssertEqual(packStatus, "还没有文字包")
        XCTAssertFalse(app.buttons["deletePack"].exists)
        // in place: not shown again, no globe
        XCTAssertTrue(app.staticTexts["gateTitle"].waitForExistence(timeout: 5), "no gate:\n\(app.debugDescription)")
        XCTAssertEqual(gateTitle, "需要导入文字包才能打字")
        step("16-gate-deleted")
        let before = opened("gateTitle")
        XCTAssertEqual(before.count, 2, "no engine count on the gate")
        if (env["SHOTS_DIR"] ?? "").isEmpty {
            importPack()
        } else {
            // the picker would hide the keyboard (and iOS may end its process): opened from outside instead
            step("17-open-pack")
            expectation(for: NSPredicate(format: "label BEGINSWITH '已导入'"), evaluatedWith: app.staticTexts["packStatus"])
            waitForExpectations(timeout: 180)
        }
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 10), "no keys in place:\n\(app.debugDescription)")
        if !(env["SHOTS_DIR"] ?? "").isEmpty {
            // one reopen for one import, however many controllers the process made
            XCTAssertEqual(opened("preedit"), [before[0], before[1] + 1])
        }
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5))
    }
}
