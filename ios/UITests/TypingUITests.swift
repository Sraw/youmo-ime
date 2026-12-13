import XCTest

/// The keyboard in the app's own field, driven by taps on its keys; the app's pack import and word page. Run in
/// name order (test1… first: it imports the pack the others type on). `SHOTS_DIR` (TEST_RUNNER_SHOTS_DIR from
/// xcodebuild): at each step the test writes `<step>.ready` there and waits for the driving script to take the
/// simulator's screenshot and footprint and write `<step>.done` (`*-restart-keyboard`: also kills the keyboard
/// process). `PACK_PATH`: import with `-importPack` instead of the document picker. sim-test.sh gives the
/// keyboard 完全访问 for all but testNoFullAccess.
final class TypingUITests: XCTestCase {
    var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
    }

    private var env: [String: String] { ProcessInfo.processInfo.environment }

    func start(_ args: [String]) {
        app = XCUIApplication()
        app.launchArguments = args
        app.launch()
    }

    var field: XCUIElement {
        app.textViews["field"].exists ? app.textViews["field"] : app.textFields["field"]
    }

    /// The app with the pack in, then our keyboard in its field; [level] the sentence models (nil: as set); [nine]
    /// pinyin by the nine keys; [methods] the input methods, the first typed with, and [options] the engine's settings;
    /// [key] one the keyboard shows.
    func launch(level: String? = nil, _ more: [String] = [], nine: Bool = false,
                        methods: String = "engine-pinyin,keyboard-us", options: String = "", key: String? = nil) {
        let more = more + ["-pinyinKeyboard", nine ? "NineKeys" : "Full", "-inputMethods", methods, "-engineOptions", options]
        start(["-focusField"] + (level.map { ["-modelLevel", $0] } ?? []) + more)
        ensurePack(more)
        show(app.buttons["key-lang"])
        XCTAssertTrue(app.buttons["key-space"].waitForExistence(timeout: 5), app.debugDescription)
        // the process may be the last test's, still on another of them
        let first = String(methods.split(separator: ",")[0])
        for _ in 0..<9 where method != names[first] { app.buttons["key-lang"].tap() }
        XCTAssertEqual(method, names[first])
        XCTAssertTrue(app.buttons[key ?? (nine ? "key-6" : "key-n")].waitForExistence(timeout: 5), app.debugDescription)
    }

    private let names = ["engine-pinyin": "拼音", "engine-shuangpin": "双拼", "engine-wubi": "五笔", "engine-wubipinyin": "五笔拼音",
                         "engine-cangjie": "仓颉", "engine-ziranma": "自然码", "engine-erbi": "二笔", "engine-stroke": "笔画",
                         "keyboard-us": "英文"]

    /// The input method's name, on Space.
    private var method: String {
        String(app.buttons["key-space"].label.split(whereSeparator: { " ，".contains($0) }).last ?? "")
    }

    /// Our keyboard in the field until [wanted] (a key, the gate) is on it; the globe until it comes (the system's
    /// keyboards may be before it).
    func show(_ wanted: XCUIElement) {
        XCTAssertTrue(field.waitForExistence(timeout: 10))
        field.tap()
        for _ in 0..<4 where !wanted.waitForExistence(timeout: 3) {
            // the globe's label is the system language's
            let globe = ["Next keyboard", "下一个键盘"].map { app.buttons[$0] }.first { $0.exists }
            // no keys at all: the tap only stopped the page still scrolling from a swipe
            if let globe { globe.tap() } else { field.tap() }
        }
        XCTAssertTrue(wanted.exists, "the keyboard did not show:\n\(app.debugDescription)")
    }

    private var gateTitle: String { app.staticTexts["gateTitle"].label }

    private var packStatus: String { app.staticTexts["packStatus"].label }

    /// The Debug keyboard's "<pid> <engines opened>", on [label] (the bar's preedit, or the gate's title).
    func opened(_ label: String) -> [Int] {
        (app.staticTexts[label].value as? String ?? "").split(separator: " ").compactMap { Int($0) }
    }

    func ensurePack(_ more: [String] = []) {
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

    func type(_ letters: String) {
        for c in letters {
            app.buttons["key-\(c)"].tap()
        }
    }

    /// The candidate shown as [text].
    func candidate(_ text: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'cand-' AND label == %@", text)).firstMatch
    }

    func fieldText() -> String {
        field.value as? String ?? ""
    }

    var preedit: String { app.staticTexts["preedit"].label }

    func step(_ name: String) {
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
    func stepWhile(_ name: String, _ action: () -> Void) {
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
    /// keyboard that is up.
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

    func wait(_ text: String, _ note: String = "") {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "value == %@", text), object: field)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed, "\(note): \(fieldText()), not \(text)")
    }

    private func waitBarEmpty(_ note: String) {
        let gone = XCTNSPredicateExpectation(predicate: NSPredicate(format: "exists == false"), object: app.buttons["cand-0"])
        XCTAssertEqual(XCTWaiter.wait(for: [gone], timeout: 5), .completed, note)
        XCTAssertEqual(preedit, "", note)
    }

    /// The cursor put among the text by a tap mid-word, the pinyin left behind; then typed and deleted there.
    func testEditMidWord() {
        launch(["-text", "mmmmmmmm mmmmmmmm"])
        type("ni")
        // iOS puts a tap's cursor at a word's edge: before the second word
        field.coordinate(withNormalizedOffset: CGVector(dx: 0, dy: 0.5)).withOffset(CGVector(dx: 110, dy: 0)).tap()
        waitBarEmpty("the tap left the pinyin")
        XCTAssertEqual(fieldText(), "mmmmmmmm mmmmmmmm")
        type("nihao")
        app.buttons["key-space"].tap()
        let typed = fieldText()
        XCTAssertTrue(typed.contains("你好"), typed)
        XCTAssertFalse(typed.hasSuffix("你好"), "typed at the tap: \(typed)")
        // predictions follow its own commit: not taken for a move
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        // the first Backspace may only close the predictions
        for _ in 0..<3 where fieldText() == typed { app.buttons["key-backspace"].tap() }
        wait(typed.replacingOccurrences(of: "你好", with: "你"), "one character at the cursor")
        step("18-edit-mid-word")
    }

    /// A selected word typed over, then one deleted.
    func testEditSelection() {
        launch(["-text", "abcdefgh"])
        let word = field.coordinate(withNormalizedOffset: CGVector(dx: 0, dy: 0.5)).withOffset(CGVector(dx: 40, dy: 0))
        word.doubleTap()
        step("19-edit-selected")
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好", "typed over the selection")
        app.terminate()
        launch(["-text", "abcdefgh"])
        word.doubleTap()
        app.buttons["key-backspace"].tap()
        // an empty field's value is its placeholder
        wait("在这里打字", "the selection deleted")
    }

    /// Backspace takes an emoji whole, and one of a run of the same.
    func testEditEmoji() {
        launch(["-text", "哈哈👨‍👩‍👧👍🏽🇨🇳😀"])
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.5)).tap()
        for left in ["哈哈👨‍👩‍👧👍🏽🇨🇳", "哈哈👨‍👩‍👧👍🏽", "哈哈👨‍👩‍👧", "哈哈", "哈"] {
            app.buttons["key-backspace"].tap()
            wait(left)
        }
        type("nihao")
        app.buttons["key-space"].tap()
        wait("哈你好")
    }

    /// The app clears its field under the keyboard (a message sent): what was typed for it goes, the next text is whole.
    func testEditCleared() {
        launch(["-fieldTests", "YES"])
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好")
        type("ni")
        app.buttons["clearField"].tap()
        waitBarEmpty("cleared")
        wait("在这里打字", "nothing but the placeholder")
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好", "typed after the clearing")
    }

    /// A secure field is the system keyboard's; ours comes back with nothing of it.
    func testEditSecure() {
        launch(["-fieldTests", "YES"])
        type("ni")
        app.secureTextFields["secureField"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForNonExistence(timeout: 5), "ours in a secure field")
        step("20-secure")
        show(app.buttons["key-n"])
        waitBarEmpty("back from the secure field")
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好")
    }

    /// Whether the keyboard was built with the engine's [file].
    private func has(_ file: String) -> Bool {
        (env["ENGINE_FILES"] ?? "").contains("\(file).data")
    }

    /// The engine's data from the keyboard's bundle: emoji among the candidates, a character by its parts (拆字).
    func testEngineData() throws {
        try XCTSkipUnless(has("emoji") && has("chaizi"), "built without them (build.sh's ENGINE_FILES)")
        launch()
        type("kaixin")
        XCTAssertTrue(candidate("😄").waitForExistence(timeout: 5))
        step("21-emoji")
        candidate("😄").tap()
        wait("😄")
        type("uniuniuniu")
        XCTAssertTrue(candidate("犇").waitForExistence(timeout: 5))
        step("22-chaizi")
        candidate("犇").tap()
        wait("😄犇")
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

    /// The row or link [id] tapped, scrolled to first (the keyboard may be over it).
    func open(_ id: String) {
        let link = app.descendants(matching: .any)[id].firstMatch
        // not swipeUp: it starts on the keyboard, where there is one, and scrolls nothing
        for _ in 0..<12 where !(link.waitForExistence(timeout: 1) && link.isHittable) {
            app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
                .press(forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.2)))
        }
        XCTAssertTrue(link.exists, "no \(id)\n\(app.debugDescription)")
        link.tap()
    }

    /// The word page, once its listing is read (读取中… until then); 莫猴's row on it.
    private func openWords() -> XCUIElement {
        if !app.buttons["learnedWords"].exists { open("settings-words") }
        open("learnedWords")
        XCTAssertTrue(app.navigationBars["自动学到的词"].waitForExistence(timeout: 10))
        // 读取中…, or 在等它放开… while the keyboard is asked again
        let reading = app.staticTexts.matching(NSPredicate(format: "label ENDSWITH '…'")).firstMatch
        expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: reading)
        // the page asks for 20 s: a keyboard in the background may get no CPU to let go of the store
        waitForExpectations(timeout: 40)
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
        // the word page asks first
        let sure = app.alerts.buttons["删除"]
        XCTAssertTrue(sure.waitForExistence(timeout: 5), app.debugDescription)
        sure.tap()
        let gone = NSPredicate(format: "exists == false")
        expectation(for: gone, evaluatedWith: word)
        waitForExpectations(timeout: 10)
        // listed again from the store: deleted there, not only from the page
        app.navigationBars.buttons.firstMatch.tap()
        // a device's store has more learned words than the test's: 莫猴's row alone is looked for
        XCTAssertFalse(openWords().exists)
        step("12-deleted")
        app.navigationBars.buttons.firstMatch.tap()
        app.navigationBars["词库与短语"].buttons.firstMatch.tap()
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
        waitFor(app.staticTexts["notice"], "label BEGINSWITH '这次学的词不保存'")
        let prediction = app.buttons["cand-0"]
        XCTAssertTrue(prediction.waitForExistence(timeout: 5), "a prediction")
        XCTAssertEqual(preedit, "")
        let predicted = prediction.label
        prediction.tap()
        XCTAssertEqual(fieldText(), "你好我们" + predicted, "the prediction tapped is typed")
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        XCTAssertTrue(app.buttons["bar-emoji"].waitForExistence(timeout: 5), "the bar's buttons, the notice gone")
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
        // the word page asks first
        let sure = app.alerts.buttons["删除"]
        XCTAssertTrue(sure.waitForExistence(timeout: 5), app.debugDescription)
        sure.tap()
        expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: word)
        waitForExpectations(timeout: 10)
    }

    /// Footprint by model level after typing and the symbol and number panels, each in a keyboard process of its own
    /// (the step kills it once measured, and the one before the first): sim-test.sh fails the run when a level's peak passes its limit.
    func test5Levels() {
        levels()
    }

    /// The same with the heaviest theme the app takes (ios/tools/heavy-theme.py), imported as a user does.
    func test5LevelsHeavy() throws {
        try importTheme("heavy")
        app.terminate()
        // 20 keys', 6 stickers, 3 icons
        levels(theme: "heavy", look: "\(try XCTUnwrap(importedTheme)) portrait 29 images")
        deleteTheme()
    }

    private var importedTheme: String?

    /// sim-test.sh's theme file of this name imported, the question, which says [saying], answered; then picked.
    private func importTheme(_ file: String, saying: String = "主题格式") throws {
        let dir = try XCTUnwrap(ProcessInfo.processInfo.environment["THEMES_DIR"])
        start(["-importTheme", "\(dir)/\(file).theme"])
        XCTAssertTrue(app.alerts.buttons["导入"].waitForExistence(timeout: 60), app.debugDescription)
        let said = app.alerts.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", saying)).firstMatch
        XCTAssertTrue(said.exists, app.alerts.debugDescription)
        step("30-theme-\(file)-ask")
        app.alerts.buttons["导入"].tap()
        openThemes()
        let card = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'theme-user:'")).firstMatch
        XCTAssertTrue(card.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertFalse(card.isSelected, "an import changes no choice")
        card.tap()
        expectation(for: NSPredicate(format: "isSelected == true"), evaluatedWith: card)
        waitForExpectations(timeout: 5)
        importedTheme = String(card.identifier.dropFirst("theme-user:".count))
    }

    private func openThemes() {
        let link = app.buttons["themes"]
        XCTAssertTrue(app.buttons["importPack"].waitForExistence(timeout: 10))
        for _ in 0..<4 where !link.isHittable { app.swipeUp() }
        link.tap()
    }

    private func deleteTheme() {
        start([])
        openThemes()
        let card = app.buttons["theme-user:\(importedTheme ?? "")"]
        XCTAssertTrue(card.waitForExistence(timeout: 10))
        card.press(forDuration: 1.2)
        app.buttons["删除主题"].tap()
        app.buttons["confirmDeleteTheme"].firstMatch.tap()
        XCTAssertTrue(card.waitForNonExistence(timeout: 10))
    }

    /// A theme with a picture imported (the app says the picture is not shown), drawn by the keyboard, another chosen,
    /// deleted: the built-in one again.
    func testThemes() throws {
        try importTheme("picture", saying: "iPhone 键盘不显示背景图")
        step("31-themes-page")
        app.terminate()
        launch()
        waitLook("\(try XCTUnwrap(importedTheme)) portrait")
        // drawn, it has no mark: a keyboard killed as it is, or hidden, leaves the theme chosen
        step("32-theme-user-no-mark-restart-keyboard")
        app.terminate()
        launch()
        waitLook("\(try XCTUnwrap(importedTheme)) portrait")
        app.terminate()
        step("32-theme-hidden-no-mark")
        app.terminate()
        start([])
        openThemes()
        let keycap = app.buttons["theme-keycap"]
        for _ in 0..<6 where !keycap.isHittable { app.swipeUp() }
        keycap.tap()
        expectation(for: NSPredicate(format: "isSelected == true"), evaluatedWith: keycap)
        waitForExpectations(timeout: 5)
        app.terminate()
        launch()
        waitLook("keycap portrait")
        step("33-theme-keycap-dark")
        step("34-theme-keycap-light")
        app.terminate()
        start([])
        openThemes()
        app.buttons["theme-user:\(importedTheme ?? "")"].tap()
        app.terminate()
        deleteTheme()
        app.terminate()
        launch()
        waitLook("pixel portrait")
    }

    /// Two files opened at once: the first one's question answered with 取消, the second's comes.
    func testTwoThemes() throws {
        let dir = try XCTUnwrap(ProcessInfo.processInfo.environment["THEMES_DIR"])
        start(["-importTheme", "\(dir)/picture.theme,\(dir)/heavy.theme"])
        XCTAssertTrue(app.alerts["导入主题 夜湖？"].waitForExistence(timeout: 60), app.debugDescription)
        app.alerts.buttons["取消"].tap()
        XCTAssertTrue(app.alerts["导入主题 heavy？"].waitForExistence(timeout: 60), app.debugDescription)
        app.alerts.buttons["取消"].tap()
        openThemes()
        XCTAssertTrue(app.buttons["theme-pixel"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'theme-user:'")).firstMatch.exists)
    }

    /// The keyboard ends each time it first draws a user's theme: after the second, the built-in one; the app says so,
    /// the theme is still there and can be picked.
    func testThemeThatCrashed() throws {
        try importTheme("picture")
        app.terminate()
        step("35-ends-restart-keyboard")
        launch(["-testThemeEnds", "YES"])
        waitLook("pixel portrait")
        step("35-ended-no-mark")
        app.terminate()
        start([])
        XCTAssertTrue(app.alerts.staticTexts["主题 夜湖 上次显示时出错，已换回默认主题"].waitForExistence(timeout: 10))
        app.alerts.buttons["好"].tap()
        openThemes()
        app.buttons["theme-user:\(importedTheme ?? "")"].tap()
        app.terminate()
        launch()
        waitLook("\(try XCTUnwrap(importedTheme)) portrait")
        app.terminate()
        deleteTheme()
    }

    /// The Debug keyboard's theme and its turn, on Space.
    private func waitLook(_ look: String) {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "value == %@", look), object: app.buttons["key-space"])
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed,
                       "\(app.buttons["key-space"].value ?? "no value"), not \(look)")
    }

    private func levels(theme: String? = nil, look: String = "") {
        let name = theme.map { "level-\($0)" } ?? "level"
        step("\(name)-start-restart-keyboard")
        for level in ["LOW", "MEDIUM", "HIGH"] {
            launch(level: level)
            // a theme unreadable would leave pixel drawn: less memory, not more
            if theme != nil { waitLook(look) }
            use("\(name)-\(level)", themes: level == "HIGH")
            app.terminate()
        }
    }

    /// What the gate measures: sentences, emoji, 拆字, the panels, [themes] the system's dark and light; the last step
    /// holds the peak to the limit.
    private func use(_ name: String, themes: Bool) {
        type("woxiangchifanle")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        app.buttons["key-space"].tap()
        type("jintiantianqizhenbucuo")
        app.buttons["key-space"].tap()
        // emoji drawn on the bar
        type("kaixin")
        XCTAssertTrue((has("emoji") ? candidate("😄") : app.buttons["cand-0"]).waitForExistence(timeout: 5))
        app.buttons["key-space"].tap()
        // 拆字, and the stroke look-up's hints
        type("uniuniuniu")
        XCTAssertTrue((has("chaizi") ? candidate("犇") : app.buttons["cand-0"]).waitForExistence(timeout: 5))
        app.buttons["key-space"].tap()
        step("\(name)-typed")
        panels(name)
        // the system's dark and back: one theme's images at a time
        if themes {
            step("\(name)-dark")
            step("\(name)-light")
        }
        step("\(name)-restart-keyboard")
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

    private func waitFor(_ e: XCUIElement, _ format: String, _ note: String = "") {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: format), object: e)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed, "\(note) \(format): \(e.exists ? e.label : "not there")")
    }

    private func menuLine(_ starts: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH %@", "menu-\(starts)")).firstMatch
    }

    /// The idle bar's buttons in sight: with few that work they all are, ⋯ in the menu key's place.
    /// Its › tapped where it is shut: ⋯ and the clipboard are in it, the pinned ones beside it either way.
    private func openToolbar() {
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
    }

    /// A held candidate's menu: pinned first, and 撤销 puts it back; a tap beside the card closes it. In the whole list too.
    func testCandidateMenu() {
        // 撤销 kept up longer than its 3 s: the taps to it take more on a loaded Mac
        launch(["-testUndoSeconds", "30"])
        type("shi")
        XCTAssertTrue(app.buttons["cand-2"].waitForExistence(timeout: 5))
        let first = app.buttons["cand-0"].label, third = app.buttons["cand-2"].label
        app.buttons["cand-2"].press(forDuration: 0.8)
        XCTAssertTrue(menuLine("固定").waitForExistence(timeout: 5), app.debugDescription)
        step("41-menu")
        menuLine("固定").tap()
        waitFor(app.buttons["undo-act"], "exists == true", "pinned")
        app.buttons["undo-act"].tap()
        waitFor(app.buttons["cand-0"], "label == '\(first)'", "the pin undone")
        waitFor(app.buttons["cand-2"], "label == '\(third)'", "the pin undone")
        app.buttons["cand-2"].press(forDuration: 0.8)
        XCTAssertTrue(menuLine("固定").waitForExistence(timeout: 5))
        app.buttons["menu-outside"].tap()
        waitFor(app.buttons["menu-outside"], "exists == false")
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        app.cells["expanded-0"].press(forDuration: 0.8)
        XCTAssertTrue(menuLine("固定").waitForExistence(timeout: 5), "the list's menu")
        app.buttons["menu-outside"].tap()
        XCTAssertEqual(fieldText(), "在这里打字", "nothing typed by a hold: the empty field says its hint")
    }

    /// A word blocked in the whole list leaves it at once, 撤销 brings it back, and a tap types the word it is on.
    func testExpandedBlocked() {
        // 撤销 kept up longer than its 3 s: the taps to it take more on a loaded Mac
        launch(["-testUndoSeconds", "30"])
        type("shi")
        XCTAssertTrue(app.buttons["expand"].waitForExistence(timeout: 5))
        app.buttons["expand"].tap()
        let cell = app.cells["expanded-4"]
        XCTAssertTrue(cell.waitForExistence(timeout: 5), app.debugDescription)
        let word = cell.label, next = app.cells["expanded-5"].label
        func block() {
            cell.press(forDuration: 0.8)
            XCTAssertTrue(menuLine("屏蔽").waitForExistence(timeout: 5))
            menuLine("屏蔽").tap()
            XCTAssertTrue(menuLine("确定屏蔽").waitForExistence(timeout: 5))
            menuLine("确定屏蔽").tap()
        }
        block()
        waitFor(app.buttons["undo-act"], "exists == true", "blocked")
        app.buttons["undo-act"].tap()
        waitFor(cell, "label == '\(word)'", "the block undone")
        block()
        waitFor(cell, "label == '\(next)'", "blocked: the next in its place")
        step("42-expanded-blocked")
        cell.tap()
        wait(next)
    }

    /// The last of the pinyin picked in the whole list brings the keys back, though 联想 follows.
    func testExpandedPredicting() {
        launch()
        type("shi")
        XCTAssertTrue(app.buttons["expand"].waitForExistence(timeout: 5))
        app.buttons["expand"].tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        let common = NSPredicate(format: "label IN {'事', '市', '使', '师', '世', '式', '实', '十', '始', '室'}")
        let cell = app.collectionViews["expanded"].cells.matching(common).firstMatch
        XCTAssertTrue(cell.exists, app.debugDescription)
        let word = cell.label
        cell.tap()
        wait(word)
        XCTAssertTrue(app.buttons["drop-predictions"].waitForExistence(timeout: 5), "联想 after it, the list no longer open")
        XCTAssertTrue(app.buttons["key-n"].exists, "the keys back")
    }

    /// A held candidate's menu goes with the list it is of; until then a tap on the bar only closes it. A word offered to be
    /// remembered tells the list anew once it was up a second, as Android's host does: a menu open then goes too.
    func testMenuGoes() {
        launch()
        type("nihao")
        app.buttons["key-space"].tap()
        wait("你好")
        type("shi")
        let first = app.buttons["cand-0"], second = app.buttons["cand-1"]
        XCTAssertTrue(second.waitForExistence(timeout: 5))
        // a modal's neighbours are not told of
        let there = app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: second.frame.midX, dy: second.frame.midY))
        first.press(forDuration: 0.8)
        XCTAssertTrue(menuLine("屏蔽").waitForExistence(timeout: 5))
        there.tap()
        waitFor(app.buttons["menu-outside"], "exists == false", "closed by a tap on the bar")
        XCTAssertEqual(fieldText(), "你好", "and that alone")
        XCTAssertTrue(second.exists)
        first.press(forDuration: 0.8)
        XCTAssertTrue(menuLine("屏蔽").waitForExistence(timeout: 5))
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.5)).tap()
        waitFor(app.buttons["menu-outside"], "exists == false", "gone with the list, the cursor moved")
        XCTAssertTrue(app.buttons["key-n"].isHittable)
        launch(methods: "engine-wubi")
        for code in ["ig", "ih"] {
            type(code)
            app.buttons["key-space"].tap()
        }
        type("je")
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        let held = app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: first.frame.midX, dy: first.frame.midY))
        app.buttons["key-space"].tap()
        // a prediction held before the offer of 汪小明 is seen (up 0.8 s after the finger, seen 1 s later): its menu goes
        // then, before XCTest's first look at it a second on
        held.press(forDuration: 0.8)
        Thread.sleep(forTimeInterval: 3)
        XCTAssertEqual(fieldText(), "汪小明", "held, not tapped")
        // the press late under the Mac's load, held after it was seen: then a menu of the list told, which works
        if app.buttons["menu-outside"].exists {
            menuLine("不再联想").tap()
            XCTAssertFalse(app.staticTexts["候选已经变了，没做"].waitForExistence(timeout: 3), "a menu still open is one that works")
            if app.buttons["undo-act"].exists { app.buttons["undo-act"].tap() }
        }
        waitFor(app.buttons["menu-outside"], "exists == false", "gone with the list told by the offer seen")
    }

    /// ⌄: the whole list after the bar's, scrolled and paged; ⌄ where it was; a pick of it typed and the keys back.
    func testExpanded() {
        launch()
        type("shi")
        let expand = app.buttons["expand"]
        XCTAssertTrue(expand.waitForExistence(timeout: 5))
        let at = expand.frame
        expand.tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(expand.frame, at, "⌄ stays where it is")
        XCTAssertEqual(expand.label, "隐藏候选词列表")
        XCTAssertFalse(app.buttons["key-page-up"].isEnabled, "at the top")
        step("42-expanded")
        app.buttons["key-page-down"].tap()
        waitFor(app.buttons["key-page-up"], "isEnabled == true")
        for _ in 0..<3 { app.collectionViews["expanded"].swipeUp(velocity: .fast) }
        step("42-expanded-far")
        // the last swipe still running, another cell would be under the tap
        Thread.sleep(forTimeInterval: 2)
        let some = app.collectionViews["expanded"].cells.allElementsBoundByIndex.filter(\.isHittable)
        let word = some[some.count / 2].label
        some[some.count / 2].tap()
        wait(word)
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), "the keys back")
        type("shi")
        expand.tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5))
        expand.tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
    }

    /// The emoji panel from the bar: one typed, then among the recently used at the next opening; a hand's other tones held
    /// and picked; the search by pinyin, its Backspace; the emoticons; ABC back.
    func testEmojiPanel() throws {
        try XCTSkipUnless(has("emoji"), "built without it (build.sh's ENGINE_FILES)")
        launch()
        openToolbar()
        XCTAssertTrue(app.buttons["bar-emoji"].waitForExistence(timeout: 5), app.debugDescription)
        step("43-toolbar")
        app.buttons["bar-emoji"].tap()
        XCTAssertTrue(app.cells["emoji-1-0"].waitForExistence(timeout: 5), app.debugDescription)
        let smile = app.cells["emoji-1-3"].label
        step("43-emoji")
        app.cells["emoji-1-3"].tap()
        wait(smile)
        app.buttons["emoji-tab-recent"].tap()
        XCTAssertTrue(app.cells["emoji-0-0"].waitForExistence(timeout: 5))
        XCTAssertEqual(app.cells["emoji-0-0"].label, smile)
        app.buttons["emoji-tab-people"].tap()
        let hand = app.cells["emoji-2-0"]
        XCTAssertTrue(hand.waitForExistence(timeout: 5))
        let plain = hand.label
        stepWhile("43-tones") { hand.press(forDuration: 1.5) }
        let toned = String(fieldText().dropFirst(smile.count))
        XCTAssertNotEqual(toned, plain)
        XCTAssertEqual(toned.unicodeScalars.first, plain.unicodeScalars.first, fieldText())
        app.buttons["key-search"].tap()
        XCTAssertTrue(app.buttons["key-x"].waitForExistence(timeout: 5), app.debugDescription)
        type("kaixin")
        waitFor(app.staticTexts["emoji-query"], "label == 'kaixin'")
        XCTAssertTrue(app.buttons["emoji-found-0"].waitForExistence(timeout: 5))
        step("43-search")
        let found = app.buttons["emoji-found-0"].label
        app.buttons["emoji-found-0"].tap()
        wait(smile + toned + found)
        app.buttons["key-backspace"].tap()
        waitFor(app.staticTexts["emoji-query"], "label == 'kaixi'")
        app.buttons["key-backspace"].press(forDuration: 1.5)
        waitFor(app.staticTexts["emoji-query"], "label == '打拼音找表情'")
        XCTAssertEqual(fieldText(), smile + toned + found, "a hold that clears the query stops at the field")
        app.buttons["emoji-tab-smileys"].tap()
        XCTAssertTrue(app.cells["emoji-1-0"].waitForExistence(timeout: 5))
        app.buttons["key-emoticon"].tap()
        XCTAssertTrue(app.cells["emoji-1-0"].waitForExistence(timeout: 5))
        step("43-emoticons")
        let face = app.cells["emoji-1-0"].label
        app.cells["emoji-1-0"].tap()
        wait(smile + toned + found + face)
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
    }

    /// An emoji without other tones held past a long press's time is typed as it is let go of.
    func testEmojiHeld() throws {
        try XCTSkipUnless(has("emoji"), "built without it (build.sh's ENGINE_FILES)")
        launch()
        openToolbar()
        app.buttons["bar-emoji"].tap()
        let cell = app.cells["emoji-1-4"]
        XCTAssertTrue(cell.waitForExistence(timeout: 5), app.debugDescription)
        let smile = cell.label
        cell.press(forDuration: 0.6)
        wait(smile)
    }

    /// An emoji used in a field nothing of which is kept is not among the recently used.
    func testEmojiNotKept() throws {
        try XCTSkipUnless(has("emoji"), "built without it (build.sh's ENGINE_FILES)")
        launch(["-codeField", "YES"])
        let code = app.textFields["codeField"]
        XCTAssertTrue(code.waitForExistence(timeout: 5))
        code.tap()
        openToolbar()
        XCTAssertTrue(app.buttons["bar-emoji"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["bar-emoji"].tap()
        let cell = app.cells["emoji-1-6"]
        XCTAssertTrue(cell.waitForExistence(timeout: 5), app.debugDescription)
        let used = cell.label
        cell.tap()
        waitFor(code, "value == '\(used)'")
        app.buttons["emoji-tab-recent"].tap()
        let kept = app.cells.matching(NSPredicate(format: "identifier BEGINSWITH 'emoji-0-' AND label == %@", used)).firstMatch
        XCTAssertFalse(kept.waitForExistence(timeout: 2))
    }

    /// The bar's buttons where they were after typing, in VoiceOver's words; ⋯'s panel changes the keyboard; 联想's ×
    /// brings them back.
    func testToolbar() {
        launch()
        openToolbar()
        let emoji = app.buttons["bar-emoji"], hide = app.buttons["bar-hide"], more = app.buttons["bar-more"]
        XCTAssertTrue(emoji.exists, app.debugDescription)
        let at = [emoji.frame, hide.frame]
        XCTAssertEqual([emoji.label, hide.label], ["表情", "隐藏键盘"])
        XCTAssertEqual(app.buttons["bar-clipboard"].label, "剪贴板", "the toolbar opened by ›")
        XCTAssertEqual(app.buttons["key-shift"].label, "大小写")
        XCTAssertEqual(app.buttons["key-backspace"].label, "退格")
        type("nihao")
        waitFor(emoji, "exists == false", "typing")
        XCTAssertEqual(app.buttons["expand"].frame, at[1], "⌄ in the hide key's place")
        app.buttons["key-space"].tap()
        waitFor(app.buttons["drop-predictions"], "exists == true")
        step("44-predictions")
        app.buttons["drop-predictions"].tap()
        waitFor(emoji, "exists == true", "idle again")
        XCTAssertEqual([emoji.frame, hide.frame], at)
        XCTAssertEqual(fieldText(), "你好")
        openToolbar()
        more.tap()
        XCTAssertTrue(app.buttons["more-keyboard"].waitForExistence(timeout: 5))
        step("44-more")
        app.buttons["more-close"].tap()
        waitFor(app.buttons["more-keyboard"], "exists == false", "closed")
        openToolbar()
        more.tap()
        app.buttons["more-keyboard"].tap()
        app.buttons["keyboard-NineKeys"].tap()
        XCTAssertTrue(app.buttons["key-6"].waitForExistence(timeout: 5))
        openToolbar()
        more.tap()
        app.buttons["more-keyboard"].tap()
        app.buttons["keyboard-Full"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
        hide.tap()
        waitFor(app.buttons["key-n"], "exists == false", "hidden")
    }

    /// The gate at HIGH with the whole emoji panel scrolled through: before it opened, while it is, and once closed.
    func test5LevelsEmoji() throws {
        try XCTSkipUnless(has("emoji"), "built without it (build.sh's ENGINE_FILES)")
        step("level-emoji-start-restart-keyboard")
        launch(level: "HIGH")
        type("woxiangchifanle")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        app.buttons["key-space"].tap()
        XCTAssertTrue(app.buttons["drop-predictions"].waitForExistence(timeout: 5))
        app.buttons["drop-predictions"].tap()
        openToolbar()
        XCTAssertTrue(app.buttons["bar-emoji"].waitForExistence(timeout: 5))
        step("level-emoji-HIGH-before")
        app.buttons["bar-emoji"].tap()
        XCTAssertTrue(app.cells["emoji-1-0"].waitForExistence(timeout: 5))
        step("level-emoji-HIGH-opened")
        for tab in ["smileys", "people", "nature", "food", "travel", "activities", "objects", "symbols", "flags"] {
            app.buttons["emoji-tab-\(tab)"].tap()
            for _ in 0..<(tab == "people" ? 8 : 3) { app.collectionViews["emoji-list"].swipeUp(velocity: .fast) }
        }
        step("level-emoji-HIGH-scrolled")
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
        step("level-emoji-HIGH-closed")
        use("level-emoji-HIGH", themes: false)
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
    /// typed and its candidates kept. (The footprint of a switch: test5LevelsHeavy.)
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

    /// The licences page: each kind of credit on it, a licence's text in the app.
    func testLicenses() {
        start([])
        let link = app.buttons["licenses"]
        for _ in 0..<5 where !link.isHittable { app.swipeUp() }
        link.tap()
        XCTAssertTrue(app.staticTexts["拼音词典和语言模型：libime"].waitForExistence(timeout: 5))
        step("licenses-1-light")
        step("licenses-2-dark")
        let crate = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'anyhow:'")).firstMatch
        for _ in 0..<12 where !(crate.exists && crate.isHittable) { app.swipeUp() }
        step("licenses-3-dark")
        crate.tap()
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'Permission is hereby granted'")).firstMatch
            .waitForExistence(timeout: 5))
        step("licenses-4-dark")
        step("licenses-5-light")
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

    /// The styles follow the screen's turn, also in a keyboard shown again for another field,
    /// whose return key is told before the view is in its window.
    func testLandscape() {
        defer { XCUIDevice.shared.orientation = .portrait }
        launch(["-testTheme", "picture", "-allowLandscape", "YES", "-letGoMs", "6000"])
        waitLook("picture portrait")
        XCUIDevice.shared.orientation = .landscapeLeft
        waitLook("picture landscape")
        // the app hides the keyboard, then shows it for the other field
        expectation(for: NSPredicate(format: "label == '搜索'"), evaluatedWith: app.buttons["key-enter"])
        waitForExpectations(timeout: 20)
        step("28-landscape")
        waitLook("picture landscape")
    }

    /// Shown and hidden thirty times in one process: the hidden keyboards' views go, and the memory stays as it was
    /// after the first fifteen (a keyboard left behind each time was half a megabyte). Then the gate at HIGH
    /// in that same process.
    func testShowings() {
        showings("showings")
    }

    /// The same with the heaviest theme, two keyboards' worth of it there at each showing, then turned on its side.
    func testShowingsHeavy() throws {
        try importTheme("heavy")
        app.terminate()
        showings("showings-heavy", turned: true)
        // the dark set drawn while the light one's layers are let go: the gate at the -dark step
        launch(level: "HIGH")
        type("nihao")
        step("29-showings-heavy-dark")
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 10), "the keyboard's process ended")
        type("nihao")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 10))
        step("29-showings-heavy-back-light")
        app.terminate()
        deleteTheme()
    }

    private func showings(_ name: String, turned: Bool = false) {
        step("29-\(name)-start-restart-keyboard")
        launch(level: "HIGH", ["-showings", "15"] + (turned ? ["-allowLandscape", "YES"] : []))
        type("nihao")
        app.buttons["key-space"].tap()
        step("29-\(name)-one")
        func shown() -> [Int] {
            app.buttons["showAgain"].tap()
            expectation(for: NSPredicate(format: "label CONTAINS '还有 0 次'"), evaluatedWith: app.buttons["showAgain"])
            // not yet begun, the label says 0 too
            Thread.sleep(forTimeInterval: 15 * 2.5)
            waitForExpectations(timeout: 60)
            XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
            // Shift builds the scene, and what its Backspace says, anew
            app.buttons["key-shift"].tap()
            app.buttons["key-shift"].tap()
            return (app.buttons["key-backspace"].value as? String ?? "").split(separator: " ").compactMap { Int($0) }
        }
        let first = shown()
        step("29-\(name)-half")
        let second = shown()
        step("29-\(name)")
        XCTAssertEqual(first.count, 4, "\(app.buttons["key-backspace"].value ?? "no value")")
        XCTAssertEqual(second.count, 4)
        XCTAssertEqual(second[0], first[0], "the keyboard's process ended in between")
        XCTAssertEqual(Array(second[1...2]), [1, 1], "scenes and bars alive")
        // the memory gate is sim-test.sh's LEVEL_LIMIT_MB at the step above; the growth is told for comparison
        print("youmo: \(name): \(second[3] - first[3]) KB more after fifteen more: \(first) \(second)")
        if turned {
            defer { XCUIDevice.shared.orientation = .portrait }
            let space = app.buttons["key-space"]
            for (to, way) in [(UIDeviceOrientation.landscapeLeft, "landscape"), (.portrait, "portrait")] {
                XCUIDevice.shared.orientation = to
                expectation(for: NSPredicate(format: "value CONTAINS %@", way), evaluatedWith: space)
                waitForExpectations(timeout: 10)
            }
        }
        use("level-\(name)-HIGH", themes: true)
        app.terminate()
    }

    /// 1 MB left whenever the large model is loaded: the engine is opened again after the first sentence, at MEDIUM after
    /// the second, then no more; every sentence is typed as ever.
    func testMemoryShort() {
        step("30-memory-start-restart-keyboard")
        launch(level: "HIGH", ["-testMemoryLeftMB", "1"])
        let first = opened("preedit")
        // each another: one just learned is sure without the large model
        for s in ["jintiantianqizhenbucuo", "womenmingtianquguangzhouchuchai", "tazuotianmeiyoulaishangban",
                  "zhegewentihaimeiyoujiejue", "xiawuyiqiqukandianyingba"] {
            type(s)
            let best = app.buttons["cand-0"].label
            XCTAssertGreaterThan(best.count, 6, s)
            app.buttons["key-space"].tap()
            XCTAssertTrue(fieldText().hasSuffix(best), "\(best): \(fieldText())")
        }
        app.terminate()
        launch(level: "HIGH")
        let second = opened("preedit")
        step("30-memory-end-restart-keyboard")
        XCTAssertEqual(second.first, first.first, "the keyboard's process ended in between")
        XCTAssertEqual(second.last, first.last.map { $0 + 2 }, "two for memory; the app's end closed none")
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
        if note.exists { XCTAssertEqual(note.label, "还没有词") }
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

    // MARK: the input methods

    private func waitFirst(_ text: String) {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label == %@", text), object: app.buttons["cand-0"])
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed, "first: \(app.buttons["cand-0"].label), not \(text)")
    }

    /// 🌐 to English: its corrections at Space, ⌫ taking one back, capitals at a sentence's start; and back, what is
    /// typed going in.
    func testEnglish() {
        launch()
        type("ni")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "英文")
        wait("ni", "the pinyin went in as letters")
        for _ in 0..<2 { app.buttons["key-backspace"].tap() }
        wait("在这里打字", "deleted")
        // the field's start: a capital by itself, the rest small
        type("teh")
        app.buttons["key-space"].tap()
        wait("The ")
        app.buttons["key-backspace"].tap()
        wait("Teh", "the correction taken back")
        step("30-english-undone")
        app.buttons["key-space"].tap()
        type("is")
        app.buttons["key-period"].tap()
        wait("Teh is. ")
        type("a")
        step("31-english-sentence")
        app.buttons["key-space"].tap()
        wait("Teh is. A ")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "拼音")
        type("nihao")
        waitFirst("你好")
        app.buttons["key-space"].tap()
        wait("Teh is. A 你好")
    }

    /// The word typed in English is in the field when another takes the cursor.
    func testEnglishLeft() {
        launch(methods: "keyboard-us,engine-pinyin")
        type("hello")
        wait("Hello", "shown in the field")
        // a digit held for goes after it
        app.buttons["key-t"].press(forDuration: 1)
        wait("Hello5")
        type("wor")
        wait("Hello5wor")
        open("inputMethods")
        XCTAssertTrue(app.buttons["method-keyboard-us"].waitForExistence(timeout: 5))
        back(1)
        wait("Hello5wor", "the keyboard hidden half way")
        show(app.buttons["key-lang"])
        // its tap put the cursor at one end or the other
        type("a")
        let typed = fieldText()
        XCTAssertTrue(["Hello5wora", "AHello5wor"].contains(typed), typed)
    }

    /// The app clears its field half way through a word (a message sent): the next word is its own. A candidate and a
    /// prediction go in; a capital again after the symbols; pinyin left half typed after a commit goes in.
    func testEnglishSent() {
        launch(["-fieldTests", "YES", "-sendAt", "no"], methods: "keyboard-us,engine-pinyin")
        type("no")
        type("thing")
        app.buttons["key-space"].tap()
        wait("Thing ", "not Nothing")
        type("hel")
        XCTAssertTrue(candidate("help").waitForExistence(timeout: 5), app.debugDescription)
        candidate("help").tap()
        wait("Thing help ")
        let next = app.buttons["cand-0"]
        XCTAssertTrue(next.waitForExistence(timeout: 5), "no predictions")
        let word = next.label
        next.tap()
        wait("Thing help \(word) ", "the prediction")
        app.buttons["clearField"].tap()
        wait("在这里打字")
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForNonExistence(timeout: 5))
        app.buttons["key-back"].tap()
        type("a")
        wait("A", "a sentence's start after the symbols")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(method, "拼音")
        type("nihao")
        app.buttons["key-space"].tap()
        wait("A你好")
        // told of the cursor where it is already
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.97, dy: 0.5)).tap()
        type("ni")
        app.buttons["key-lang"].tap()
        wait("A你好ni", "the pinyin went in as letters")
    }

    /// Back from the app's pages to its field.
    private func back(_ pages: Int) {
        for _ in 0..<pages { app.navigationBars.buttons.firstMatch.tap() }
        for _ in 0..<3 where !field.waitForExistence(timeout: 2) { app.swipeDown() }
    }

    /// What [slip], Space and ⌫ make of a web field with [limit], each step's text. A slip no other test takes back: that
    /// teaches the engine to leave it.
    private func webTyped(_ slip: String, _ limit: String) -> [String] {
        launch(["-webField", "page <input \(limit) value=olderwords12>"], methods: "keyboard-us,engine-pinyin")
        let web = app.webViews.textFields.firstMatch
        XCTAssertTrue(web.waitForExistence(timeout: 10))
        web.coordinate(withNormalizedOffset: CGVector(dx: 0.97, dy: 0.5)).tap()
        XCTAssertTrue(app.buttons["key-t"].waitForExistence(timeout: 5))
        sleep(1)
        type(slip)
        return ["", "key-space", "key-backspace"].map { key in
            if !key.isEmpty { app.buttons[key].tap() }
            usleep(700_000)
            return "\(web.value ?? "")"
        }
    }

    /// A web field corrects as any other; a full one (`<input maxlength>`) refuses the word and tells the keyboard nothing:
    /// what is left of the older text then.
    func testEnglishFullWebField() {
        XCTAssertEqual(webTyped("recieve", ""), ["olderwords12Recieve", "olderwords12Receive ", "olderwords12Recieve"],
                       "a web field does not show its older text: a capital as in an empty one")
        app.terminate()
        let full = webTyped("adn", "maxlength=12")
        step("42-web-full")
        XCTAssertEqual(full[0], "olderwords12")
        XCTAssertNotEqual(full[1], "olderwords12", "corrected")
        XCTAssertTrue(full.allSatisfy { $0.hasPrefix("olderwor") }, "\(full)")
        print("full web field: \(full)")
    }

    /// A chat page whose script clears its field after a word, telling the keyboard nothing: the next word as typed,
    /// not joined to the last. What the page did is printed (on the simulator its scripts have not run so far).
    func testEnglishWebSent() throws {
        let clear = "if(!window.n&&this.value.toLowerCase()=='ok'){window.n=1;setTimeout(()=>{this.value=''},1000)}"
        launch(["-webField", "chat <input id=f size=8 oninput=\"\(clear)\">"], methods: "keyboard-us,engine-pinyin")
        let web = app.webViews.textFields.firstMatch
        XCTAssertTrue(web.waitForExistence(timeout: 10))
        web.tap()
        XCTAssertTrue(app.buttons["key-y"].waitForExistence(timeout: 5))
        type("ok")
        sleep(2)
        let sent = "\(web.value ?? "")"
        type("yes")
        app.buttons["key-space"].tap()
        usleep(700_000)
        let next = "\(web.value ?? "")"
        print("web sent: [\(sent)] then [\(next)]")
        XCTAssertTrue(next.lowercased().contains("ye"), next)
        // without the page's script there is no send to test: a pass would say nothing
        guard sent.isEmpty else {
            throw XCTSkip("the page's script did not clear the field: [\(sent)]; the send is checked by hand in uat 08-english")
        }
        XCTAssertEqual(next, "yes ", "the word sent is not taken for the start of the next")
    }

    /// What UIKit tells the keyboard (textWillChange, textDidChange, selectionDidChange, counted by the keyboard's
    /// probe) after its own letters and after the app's own change, in each kind of field: a field that tells of
    /// neither leaves English unable to see a chat's send.
    func testFieldNews() {
        launch(["-nativeFields", "YES", "-webField", "page <input id=w size=8>"], methods: "keyboard-us,engine-pinyin")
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
    }

    /// The app's page: one added, put first, its keyboard; then the picker of 🌐 held.
    func testMethodsPage() {
        launch()
        open("inputMethods")
        app.buttons["method-add-engine-wubi"].tap()
        XCTAssertTrue(app.buttons["method-engine-wubi"].waitForExistence(timeout: 5), app.debugDescription)
        step("32-methods-page")
        app.buttons["method-engine-wubi"].tap()
        step("33-wubi-page")
        back(2)
        show(app.buttons["key-lang"])
        app.buttons["key-lang"].press(forDuration: 1)
        XCTAssertTrue(app.buttons["pick-engine-wubi"].waitForExistence(timeout: 5), app.debugDescription)
        step("34-picker")
        app.buttons["pick-engine-wubi"].tap()
        XCTAssertEqual(method, "五笔")
        type("q")
        waitFirst("我")
    }

    func testShuangpin() {
        let schemes = [("Xiaohe", "nihc"), ("Ziranma", "nihk"), ("MS", "nihk")]
        for (scheme, keys) in schemes {
            launch(methods: "engine-shuangpin", options: "ShuangpinProfile=\(scheme)")
            XCTAssertEqual(app.buttons["key-;"].exists, scheme == "MS", scheme)
            type(keys)
            waitFirst("你好")
            if scheme == "MS" { step("35-shuangpin-ms") }
            app.buttons["key-space"].tap()
            wait("你好", scheme)
        }
        launch(methods: "engine-shuangpin", options: "ShuangpinProfile=Luan17", key: "key-lang")
        step("36-luan17")
        app.buttons["key-n"].tap()
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), "typed on 乱序17's keys")
    }

    /// 五笔 with its roots on the keys, its words remembered from the bar; 拼 looks a character up; 仓颉.
    func testTables() {
        launch(methods: "engine-wubi", options: "Wubi/KeyLabels=Roots")
        step("37-wubi-roots")
        stepWhile("38-wubi-roots-held") { app.buttons["key-q"].press(forDuration: 2) }
        wait("在这里打字", "a key held for its roots types nothing")
        for (code, text) in [("ig", "汪"), ("ih", "汪小"), ("je", "汪小明")] {
            type(code)
            app.buttons["key-space"].tap()
            wait(text)
        }
        let offer = app.buttons["offer-0"]
        XCTAssertTrue(offer.waitForExistence(timeout: 10), "no word to remember:\n\(app.debugDescription)")
        XCTAssertEqual(offer.label, "汪小明 iije")
        offer.tap()
        XCTAssertTrue(app.buttons["unremember"].waitForExistence(timeout: 3), "no 撤销:\n\(app.debugDescription)")
        wait("汪小明", "the text as it was")
        type("iije")
        XCTAssertTrue(candidate("汪小明").waitForExistence(timeout: 5) || fieldText() == "汪小明汪小明", "not remembered: \(fieldText())")
        launch(methods: "engine-cangjie")
        type("a")
        waitFirst("日")
    }

    func testStroke() {
        launch(methods: "engine-stroke", key: "key-reset")
        step("39-stroke")
        for k in ["h", "s", "p", "n", "z"] { app.buttons["key-\(k)"].tap() }
        XCTAssertTrue(candidate("李").waitForExistence(timeout: 5), app.debugDescription)
        step("40-stroke-typed")
        candidate("李").tap()
        wait("李")
    }

    /// A phone without the system's own switch under the keyboard: one on the bar, its list where held.
    func testSwitchKey() {
        launch()
        XCTAssertFalse(app.buttons["switch-keyboard"].exists, "this phone has the system's own")
        launch(["-testSwitchKey", "YES"])
        let key = app.buttons["switch-keyboard"]
        XCTAssertTrue(key.waitForExistence(timeout: 5))
        let expand = key.frame
        type("ni")
        XCTAssertEqual(key.frame, expand, "it stays where it is")
        step("41-switch-key")
        key.tap()
        XCTAssertTrue(app.buttons["key-lang"].waitForNonExistence(timeout: 5))
    }

    private func typed(_ im: String) {
        let sentence = ["engine-shuangpin": "wox;ihifj", "engine-wubi": "wqvbggggtrnt", "engine-wubipinyin": "wqvbnihao",
                        "engine-cangjie": "onfdjmu", "engine-ziranma": "nihkwo", "engine-erbi": "nihkwo",
                        "keyboard-us": "thisisasentence"]
        if im == "engine-stroke" {
            for k in ["h", "s", "p", "n", "z"] { app.buttons["key-\(k)"].tap() }
        } else if im == "nine" {
            type("64426")
        } else {
            type((sentence[im] ?? "").filter(\.isLetter))
        }
        app.buttons["key-space"].tap()
    }

    private var others: [String] { names.keys.filter { $0 != "engine-pinyin" }.sorted(by: >) }

    /// Each input method's memory with the largest sentence models.
    func testMethodLevels() {
        step("level-methods-start-restart-keyboard")
        for im in others {
            launch(level: "HIGH", methods: im, key: "key-lang")
            for _ in 0..<2 { typed(im) }
            step("level-\(im)-HIGH-restart-keyboard")
            app.terminate()
        }
        launch(level: "HIGH", nine: true)
        for _ in 0..<2 { typed("nine") }
        step("level-nine-HIGH-restart-keyboard")
    }

    /// All of them in one process.
    func testMethodLevelsTogether() {
        step("level-together-start-restart-keyboard")
        launch(level: "HIGH", methods: (["engine-pinyin"] + others).joined(separator: ","))
        type("woxiangchifan")
        app.buttons["key-space"].tap()
        for im in others {
            app.buttons["key-lang"].press(forDuration: 1)
            app.buttons["pick-\(im)"].tap()
            XCTAssertEqual(method, names[im])
            typed(im)
        }
        step("level-all-methods-HIGH-restart-keyboard")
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
        // the dialog's action runs as it fades, after the tap returned
        expectation(for: NSPredicate(format: "label == '还没有文字包'"), evaluatedWith: app.staticTexts["packStatus"])
        waitForExpectations(timeout: 5)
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

    // MARK: the keys' gestures

    private func centre(_ key: String) -> XCUICoordinate {
        app.buttons["key-" + key].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
    }

    private func drag(_ key: String, _ dx: CGFloat, _ dy: CGFloat, hold: TimeInterval = 0.1) {
        let c = centre(key)
        c.press(forDuration: 0.05, thenDragTo: c.withOffset(CGVector(dx: dx, dy: dy)), withVelocity: .default,
                thenHoldForDuration: hold)
    }

    /// The space slid left moves the cursor by whole characters, then in the pinyin.
    func testSpaceSlides() {
        launch(["-text", "好👨‍👩‍👧👍a"])
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.5)).tap()
        drag("space", -35, 0)
        app.buttons["key-q"].press(forDuration: 0.8)
        let text = fieldText()
        XCTAssertTrue(["好👨‍👩‍👧1👍a", "好1👨‍👩‍👧👍a"].contains(text), text)
        type("nihao")
        drag("space", -15, 0)
        XCTAssertTrue(preedit.contains("|") && !preedit.hasSuffix("|"), preedit)
        XCTAssertEqual(fieldText(), text)
        app.buttons["key-space"].tap()
        // a part picked leads what is left of the pinyin: picked too
        if !preedit.isEmpty { app.buttons["key-space"].tap() }
        XCTAssertEqual(fieldText(), text.replacingOccurrences(of: "1", with: "1你好"), "nothing lost of what was typed")
    }

    /// ⌫ swiped left deletes at the lift what the strip says, also held past the strip's 3 s, back again nothing; up
    /// clears, down puts back, also all the field had and pinyin typed.
    func testBackspaceSwipes() {
        launch(["-text", "今天天气很好"])
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.5)).tap()
        stepWhile("30-backspace-swipe") { drag("backspace", -25, 0, hold: 4) }
        XCTAssertEqual(fieldText(), "今天天气")
        drag("backspace", 0, -60)
        XCTAssertNotEqual(fieldText(), "今天天气")
        drag("backspace", 0, 60)
        XCTAssertEqual(fieldText(), "今天天气")
        drag("backspace", -250, 0)
        // empty, the placeholder shows
        XCTAssertEqual(fieldText(), "在这里打字")
        drag("backspace", 0, 60)
        XCTAssertEqual(fieldText(), "今天天气", "all a swipe took")
        type("nihao")
        drag("backspace", 0, -60)
        // the notice takes the bar's place
        XCTAssertFalse(app.staticTexts["preedit"].exists && preedit != "")
        drag("backspace", 0, 60)
        XCTAssertEqual(preedit.filter(\.isLetter), "nihao", "typed again")
        XCTAssertEqual(fieldText(), "今天天气")
        drag("backspace", -60, 0)
        XCTAssertEqual(preedit, "")
        XCTAssertEqual(fieldText(), "今天天气")
    }

    /// The space swiped up opens 编辑菜单 on 粘贴.
    func testEditMenu() {
        launch(["-text", "abcdefgh"])
        field.coordinate(withNormalizedOffset: CGVector(dx: 0, dy: 0.5)).withOffset(CGVector(dx: 40, dy: 0)).doubleTap()
        // x swiped down: 剪切
        drag("x", 0, 60)
        XCTAssertNotEqual(fieldText(), "abcdefgh")
        stepWhile("31-edit-menu") { drag("space", 0, -50, hold: 2.5) }
        wait("abcdefgh")
    }

    /// The user's swipes: a's up is 选输入法, the next one under the finger; s's is 切输入法. With 笔画筛选 a line drawn
    /// across the letters while typing is a stroke, not a letter.
    func testKeySwipes() {
        launch(options: "key_swipes=full/a.up\tchoose_input_method\\nfull/s.up\tswitch_input_method")
        stepWhile("32-method-menu") { drag("a", 0, -50, hold: 2.5) }
        // a sentence's start
        type("hello")
        wait("Hello")
        drag("s", 0, -50)
        type("ni")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        wait("Hello")
    }

    func testStrokeFilter() {
        launch(options: "key_drawing=StrokeFilter")
        type("shi")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let first = app.buttons["cand-0"].label, typed = preedit
        // 丿 first
        drag("t", -60, 70)
        let others = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in self.app.buttons["cand-0"].label != first }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [others], timeout: 5), .completed)
        XCTAssertTrue(preedit.hasPrefix(typed), preedit)
    }

    private func at(_ key: String) -> CGPoint {
        let f = app.buttons["key-" + key].frame
        return CGPoint(x: f.midX, y: f.midY)
    }

    /// Two thumbs down at once: both keys typed, in the order they lift. Down one after the other is for youmo-board's
    /// tests: XCTest takes one finger for the other there.
    func testOverlappingTaps() throws {
        launch()
        for word in ["ni", "in"] {
            let first = at(String(word.prefix(1))), last = at(String(word.suffix(1)))
            // the one that stays goes first, or it is taken for the one that lifted
            try TimedTouches.send([[(last.x, last.y, 0), (last.x, last.y, 0.2)], [(first.x, first.y, 0), (first.x, first.y, 0.1)]])
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5), word)
            XCTAssertEqual(preedit.filter(\.isLetter), word)
            app.buttons["key-space"].tap()
        }
    }

    private func glideLine(_ word: String) -> TimedTouches.Finger {
        var line: TimedTouches.Finger = []
        let keys = word.map { at(String($0)) }
        for (p, q) in zip(keys, keys.dropFirst()) {
            for i in 0..<12 {
                let s = CGFloat(i) / 12
                line.append((p.x + (q.x - p.x) * s, p.y + (q.y - p.y) * s, Double(line.count) * 0.016))
            }
        }
        line.append((keys[keys.count - 1].x, keys[keys.count - 1].y, Double(line.count) * 0.016))
        return line
    }

    /// 滑行输入: a line over the letters of nihao is read as it.
    func testGlide() throws {
        launch(options: "key_drawing=Glide")
        try TimedTouches.send([glideLine("nihao")])
        waitFirst("你好")
        app.buttons["key-space"].tap()
        wait("你好")
    }

    /// The keys by the screen's edges and the bottom row are pressed as soon as the finger is down.
    func testEdgeKeysAnswerAtOnce() throws {
        launch()
        let screen = app.windows.firstMatch.frame
        for key in ["q", "p", "space", "enter"] {
            let f = app.buttons["key-" + key].frame
            let x = key == "q" ? screen.minX + 2 : key == "p" ? screen.maxX - 2 : f.midX
            try TimedTouches.send([[(x, f.maxY - 2, 0), (x, f.maxY - 2, 0.06)]])
        }
        app.buttons["key-a"].tap()
        // the longest a touch took from the screen to the keys, in ms
        let late = Int((app.buttons["key-enter"].value as? String) ?? "") ?? -1
        print("edge keys: \(late) ms")
        XCTAssertTrue((0..<150).contains(late), "\(late) ms")
    }
}
