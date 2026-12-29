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

    /// [setUp]: 开始使用 folded, whatever the app kept.
    func start(_ args: [String], setUp: Bool = true) {
        app = XCUIApplication()
        // the first page, not the guide of a new install over it, but for the guide's own tests
        app.launchArguments = args + (args.contains("-guide") ? [] : ["-guide", "NO"]) + (setUp ? ["-setup_tried", "YES"] : [])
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
    var method: String {
        String(app.buttons["key-space"].label.split(whereSeparator: { " ，".contains($0) }).last ?? "")
    }

    /// Our keyboard in the field until [wanted] (a key, the gate) is on it; the globe until it comes (the system's
    /// keyboards may be before it).
    func show(_ wanted: XCUIElement) {
        XCTAssertTrue(field.waitForExistence(timeout: 10))
        field.tap()
        for _ in 0..<4 {
            if wanted.waitForExistence(timeout: 3) { break }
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
        // 自带: a build with TEXT_PACK
        if !["已导入", "自带"].contains(where: packStatus.hasPrefix) { importPack(more) }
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

    #if !targetEnvironment(simulator)
    // made anew by each run: the last one's answers are of the same names
    private static let phoneSteps: String = {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("steps")
        try? FileManager.default.removeItem(at: dir)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir.path
    }()
    #endif

    func step(_ name: String) {
        guard var dir = env["SHOTS_DIR"], !dir.isEmpty else { return }
        #if !targetEnvironment(simulator)
        // the Mac reads the step in the log, and puts its answer here with devicectl
        dir = Self.phoneSteps
        print("DEVICE step \(name)")
        #endif
        let ready = URL(fileURLWithPath: dir).appendingPathComponent("\(name).ready")
        let done = URL(fileURLWithPath: dir).appendingPathComponent("\(name).done")
        FileManager.default.createFile(atPath: ready.path, contents: nil)
        let until = Date().addingTimeInterval(30)
        while !FileManager.default.fileExists(atPath: done.path) && Date() < until {
            Thread.sleep(forTimeInterval: 0.2)
        }
    }

    /// What the Mac answered to a step with; nil on a simulator, whose steps are answered with nothing.
    func answer(_ name: String) -> String? {
        #if targetEnvironment(simulator)
        return nil
        #else
        step(name)
        return try? String(contentsOfFile: "\(Self.phoneSteps)/\(name).done", encoding: .utf8)
        #endif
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
    // @Uat("ST-60", "ST-62", "ST-63")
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

    func wait(_ text: String, _ note: String = "") {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "value == %@", text), object: field)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed, "\(note): \(fieldText()), not \(text)")
    }

    private func waitBarEmpty(_ note: String) {
        let gone = XCTNSPredicateExpectation(predicate: NSPredicate(format: "exists == false"), object: app.buttons["cand-0"])
        XCTAssertEqual(XCTWaiter.wait(for: [gone], timeout: 5), .completed, note)
        XCTAssertEqual(preedit, "", note)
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

    /// 莫 then [last] picked apart, then both again: a word in no dictionary committed twice is learned (the user's own).
    /// One deleted once is not learned again: a test after another's deletion takes another [last].
    /// Learning, the second time the word is offered whole ([learning]); not learning, it is picked apart again.
    private func makeMohou(learning: Bool, last: String = "猴") {
        let word = "莫" + last
        for time in 0..<2 {
            type("mohou")
            if time == 1 && learning {
                XCTAssertTrue(candidate(word).waitForExistence(timeout: 5), "the first commit learned")
                candidate(word).tap()
                continue
            }
            XCTAssertTrue(candidate("莫").waitForExistence(timeout: 5))
            if time == 1 { XCTAssertFalse(candidate(word).exists, "nothing learned") }
            candidate("莫").tap()
            XCTAssertTrue(candidate(last).waitForExistence(timeout: 5))
            candidate(last).tap()
        }
        XCTAssertTrue(fieldText().contains(word + word), fieldText())
    }

    /// The row or link [id] tapped, scrolled to first (the keyboard may be over it).
    func open(_ id: String) {
        let link = app.descendants(matching: .any)[id].firstMatch
        reveal(link)
        XCTAssertTrue(link.exists, "no \(id)\n\(app.debugDescription)")
        link.tap()
    }

    /// The page scrolled till [e] is there and on screen: a List makes rows below the screen only once scrolled to.
    func reveal(_ e: XCUIElement, up: Bool = false) {
        // not swipeUp: it starts on the keyboard, where there is one, and scrolls nothing
        // XCTest calls a row under the navigation bar hittable, and a tap on it there is the bar's
        let bar = app.navigationBars.firstMatch
        // and one as high as half the screen (Dynamic Type) with its middle, where a tap goes, under the keyboard: that
        // begins its bar's height above the first key
        let key = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'key-'")).firstMatch
        func clear() -> Bool {
            !(bar.exists && e.frame.midY < bar.frame.maxY) && !(key.exists && e.frame.midY > key.frame.minY - 50)
        }
        for _ in 0..<12 where !(e.waitForExistence(timeout: 1) && e.isHittable && clear()) {
            // one scrolled past is there above the screen, or under the bar
            let up = e.exists ? e.frame.midY < max(app.frame.height * 0.15, bar.exists ? bar.frame.maxY : 0) : up
            app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: up ? 0.3 : 0.5))
                .press(forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: up ? 0.6 : 0.2)))
        }
    }

    /// The word page, once its listing is read (读取中… until then); [word]'s row on it.
    private func openWords(_ word: String = "莫猴") -> XCUIElement {
        if !app.buttons["learnedWords"].exists { open("settings-words") }
        open("learnedWords")
        XCTAssertTrue(app.navigationBars["自动学到的词"].waitForExistence(timeout: 10))
        // 读取中…, or 在等它放开… while the keyboard is asked again
        let reading = app.staticTexts.matching(NSPredicate(format: "label ENDSWITH '…'")).firstMatch
        expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: reading)
        // the page asks for 20 s: a keyboard in the background may get no CPU to let go of the store
        waitForExpectations(timeout: 40)
        return app.descendants(matching: .any)["word-\(word)"]
    }

    /// Learned in the keyboard, kept across its restart, listed on the app's word page, deleted there, and the
    /// keyboard's next showing has it no more. On a device it needs a store it was not deleted in before: 全部清空 first.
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
        // what an earlier test copied would be offered in the bar's place
        UIPasteboard.general.items = []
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
        makeMohou(learning: true, last: "候")
        let word = openWords("莫候")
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
        XCTAssertTrue(app.buttons["themeImport"].waitForExistence(timeout: 60), app.debugDescription)
        XCTAssertTrue(app.descendants(matching: .any)["themePicture"].firstMatch.exists, app.debugDescription)
        let said = app.staticTexts["themeSaid"]
        reveal(said)
        XCTAssertTrue(said.label.contains(saying), said.label)
        XCTAssertFalse(app.switches["themeLayouts"].exists, "a theme with no layouts asks of none")
        step("30-theme-\(file)-ask")
        app.buttons["themeImport"].tap()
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
        app.buttons["theme-more-user:\(importedTheme ?? "")"].tap()
        app.buttons["删除"].tap()
        app.buttons["confirmDeleteTheme"].firstMatch.tap()
        XCTAssertTrue(card.waitForNonExistence(timeout: 10))
    }

    /// A theme with a picture imported (the app says the picture is not shown), drawn by the keyboard, another chosen,
    /// deleted: the built-in one again.
    // @Uat("ST-09")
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
        XCTAssertTrue(app.staticTexts["导入主题 夜湖？"].waitForExistence(timeout: 60), app.debugDescription)
        app.buttons["取消"].tap()
        XCTAssertTrue(app.staticTexts["导入主题 heavy？"].waitForExistence(timeout: 60), app.debugDescription)
        app.buttons["取消"].tap()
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
            cameBack("\(name)-\(level)")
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
        cameBack("\(name) at its end")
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

    func waitFor(_ e: XCUIElement, _ format: String, _ note: String = "") {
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
    // @Uat("PY-68")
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
    // @Uat("PY-68", "PY-146")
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

    /// A character blocked under its code in 五笔 is found in the app, and given back there it is typed again.
    // @Uat("TBL-36")
    func testTableBlockGivenBack() {
        launch(methods: "engine-wubi,keyboard-us", key: "key-g")
        type("gg")
        let first = app.buttons["cand-0"]
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        let word = first.label
        first.press(forDuration: 0.8)
        XCTAssertTrue(menuLine("屏蔽").waitForExistence(timeout: 5), app.debugDescription)
        menuLine("屏蔽").tap()
        if menuLine("确定屏蔽").waitForExistence(timeout: 5) { menuLine("确定屏蔽").tap() }
        waitFor(first, "label != '\(word)'", "blocked")
        for _ in 0..<2 { app.buttons["key-backspace"].tap() }
        open("settings-words")
        open("码表里按码屏蔽的")
        let row = app.staticTexts[word].firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 10), app.debugDescription)
        // the one character is too narrow to swipe over
        app.cells.containing(.staticText, identifier: word).firstMatch.swipeLeft()
        app.buttons["恢复显示"].firstMatch.tap()
        XCTAssertTrue(app.alerts.buttons["恢复显示"].waitForExistence(timeout: 5), app.debugDescription)
        app.alerts.buttons["恢复显示"].tap()
        waitFor(row, "exists == false", "given back")
        app.navigationBars.buttons.firstMatch.tap()
        back(1)
        show(app.buttons["key-g"])
        type("gg")
        waitFor(first, "label == '\(word)'", "typed again")
    }

    /// A held candidate's menu goes with the list it is of; until then a tap on the bar only closes it.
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
    }

    /// ⌄ under a real finger: one that slips across or a little down opens the list, one down the bar's height hides.
    func testExpandUnderAFinger() {
        launch()
        type("shi")
        let expand = app.buttons["expand"]
        XCTAssertTrue(expand.waitForExistence(timeout: 5))
        func drag(_ dx: CGFloat, _ dy: CGFloat) {
            let from = expand.coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.6))
            from.press(forDuration: 0.05, thenDragTo: from.withOffset(CGVector(dx: dx, dy: dy)), withVelocity: .default, thenHoldForDuration: 0.05)
        }
        for (dx, dy) in [(15, 1), (15, -1), (0, 15)] as [(CGFloat, CGFloat)] {
            drag(dx, dy)
            XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), "\(dx), \(dy)")
            expand.tap()
            XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
        }
        drag(3, 60)
        waitFor(app.buttons["key-n"], "exists == false")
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

    /// The page split while 笔画筛选 draws on the keys: the mask the first time, the right scrolls, a line on the left
    /// filters by stroke.
    // @Uat("PY-356")
    func testExpandedZones() {
        launch(options: "key_drawing=StrokeFilter")
        type("hao")
        let expand = app.buttons["expand"]
        XCTAssertTrue(expand.waitForExistence(timeout: 5))
        expand.tap()
        XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
        step("44-zones-mask")
        // the mask gone by itself
        Thread.sleep(forTimeInterval: 2.5)
        let list = app.collectionViews["expanded"], typed = preedit
        let right = list.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.8))
        right.press(forDuration: 0.05, thenDragTo: right.withOffset(CGVector(dx: 0, dy: -150)))
        waitFor(app.buttons["key-page-up"], "isEnabled == true")
        XCTAssertEqual(preedit, typed, "scrolled, nothing filtered")
        let left = list.coordinate(withNormalizedOffset: CGVector(dx: 0.35, dy: 0.3))
        left.press(forDuration: 0.05, thenDragTo: left.withOffset(CGVector(dx: -40, dy: 60)))
        waitFor(app.staticTexts["preedit"], "label CONTAINS '丿'")
        XCTAssertTrue(preedit.hasPrefix(typed), preedit)
        step("44-zones-drawn")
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

    /// Enter's icon for a search field, by its screenshot (17-return-search); its labels are EditingHarnessTests'.
    func test8ReturnKey() {
        launch(level: nil, ["-submitLabel", "search"])
        // the keyboard is drawn before it is told the field: the label comes with the next scene
        let search = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label == '搜索'"), object: app.buttons["key-enter"])
        XCTAssertEqual(XCTWaiter.wait(for: [search], timeout: 5), .completed, app.buttons["key-enter"].label)
        step("17-return-search")
    }

    /// q held: its list (1 Q) over it, 1 under the finger typed on lifting; held and slid a key right, Q; slid down
    /// off it, nothing; swiped up, its first (1). The comma's list in the engine's marks.
    // @Uat("KB-05", "KB-16", "KB-30")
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

    /// The system's dark and back while typing (sim-test.sh switches it at the steps): the keys drawn anew, darker
    /// and then as before, what is typed and its candidates kept. (The footprint of a switch: test5LevelsHeavy.)
    // @Uat("LC-09")
    func testAppearance() {
        launch(["-testTheme", "picture"])
        type("nihao")
        XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
        let typed = preedit
        let light = ScreenLooks.luminance(app.buttons["key-q"].screenshot())
        for to in ["24-appearance-dark", "25-appearance-light"] {
            step(to)
            XCTAssertEqual(preedit, typed, to)
            XCTAssertTrue(app.buttons["cand-0"].exists, to)
            guard !(env["SHOTS_DIR"] ?? "").isEmpty else { continue }
            let now = ScreenLooks.luminance(app.buttons["key-q"].screenshot())
            if to.hasSuffix("dark") {
                XCTAssertLessThan(now, light - 0.1, "\(to): the keys drawn in the theme's dark colours")
            } else {
                XCTAssertEqual(now, light, accuracy: 0.03, "\(to): the light colours again")
            }
        }
    }

    /// 开始使用: nothing ticked by the system's keyboard typing, the first and third steps as ours comes up, nothing
    /// moving; folded at the app's next opening, what Full Access gives still there; the system's settings opened from it.
    // @Uat("SET-32")
    func testSetupSteps() {
        func step1() -> XCUIElement { app.descendants(matching: .any)["setup-step-1"].firstMatch }
        func step3() -> XCUIElement { app.descendants(matching: .any)["setup-step-3"].firstMatch }
        start([])
        ensurePack()
        // the system's keyboard the last used: the one that comes up next
        show(app.buttons["key-lang"])
        systemKeyboard()
        app.terminate()

        start(["-newUser", "YES"], setUp: false)
        XCTAssertTrue(app.buttons["setup-settings"].waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertEqual(step1().label, "第 1 步，添加键盘")
        let lit = ScreenLooks.luminance(XCUIScreen.main.screenshot())
        step("setup-0-new-dark")
        let dark = ScreenLooks.luminance(XCUIScreen.main.screenshot())
        step("setup-0-new-light")
        if !(env["SHOTS_DIR"] ?? "").isEmpty {
            XCTAssertLessThan(dark, lit - 0.3, "the page drawn dark")
            XCTAssertEqual(ScreenLooks.luminance(XCUIScreen.main.screenshot()), lit, accuracy: 0.03, "light again")
        }
        // a small screen has it below, not made yet
        reveal(field)
        field.tap()
        let a = app.keyboards.keys.matching(NSPredicate(format: "label ==[c] 'a'")).firstMatch
        XCTAssertTrue(a.waitForExistence(timeout: 5), "not the system's keyboard:\n\(app.debugDescription)")
        a.tap()
        XCTAssertEqual(fieldText().lowercased(), "a")
        sleep(1)
        XCTAssertEqual(step3().label, "第 3 步，试打字")
        step("setup-1-system-keyboard")
        let before = step3().frame
        show(app.buttons["key-lang"])
        waitFor(step3(), "label == '第 3 步，试打字，已完成'")
        XCTAssertEqual(step3().frame.height, before.height, accuracy: 0.5)
        fieldInSight("ours, taller than the system's")
        step("setup-2-done-dark")
        step("setup-2-done-light")
        app.terminate()

        // what the app itself kept
        start([], setUp: false)
        let done = app.descendants(matching: .any)["setup-done"].firstMatch
        XCTAssertTrue(done.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertFalse(step3().exists)
        open("setup-done")
        XCTAssertTrue(step1().waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(step1().label, "第 1 步，添加键盘，已完成")
        XCTAssertTrue(app.staticTexts["fullAccessWhy"].waitForExistence(timeout: 5))
        open("setup-settings")
        let settings = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
        XCTAssertTrue(settings.wait(for: .runningForeground, timeout: 10))
        settings.terminate()
    }

    /// From ours, which is up.
    private func systemKeyboard() {
        let globe = ["Next keyboard", "下一个键盘"].map { app.buttons[$0] }.first { $0.exists }
        XCTAssertNotNil(globe, app.debugDescription)
        globe?.tap()
        XCTAssertTrue(app.keyboards.keys.firstMatch.waitForExistence(timeout: 5), app.debugDescription)
    }

    /// A sheet's last field too stays above our keyboard, taller than the system's it was focused with.
    // @Uat("SET-36")
    func testLowFieldStaysInSight() {
        start([])
        ensurePack()
        show(app.buttons["key-lang"])
        systemKeyboard()
        open("settings-words")
        open("quickPhrases")
        app.buttons["quickAdd"].tap()
        let note = app.textFields["quickNote"]
        XCTAssertTrue(note.waitForExistence(timeout: 5), app.debugDescription)
        // two lines more put it where only the taller one reaches
        let content = app.descendants(matching: .any)["quickContent"].firstMatch
        content.tap()
        content.typeText("1\n2\n3\n4\n5")
        reveal(note)
        note.tap()
        XCTAssertTrue(app.keyboards.keys.firstMatch.waitForExistence(timeout: 5), app.debugDescription)
        sleep(1)
        step("low-field-0-system")
        ["Next keyboard", "下一个键盘"].map { app.buttons[$0] }.first { $0.exists }?.tap()
        XCTAssertTrue(app.buttons["key-lang"].waitForExistence(timeout: 5), app.debugDescription)
        fieldInSight("a sheet's", note)
        step("low-field-1-ours")
    }

    /// The field typed in whole above the keyboard, once the page has scrolled.
    func fieldInSight(_ note: String, _ typed: XCUIElement? = nil) {
        let typed = typed ?? field
        // the whole bar where it is there: the buttons in it start under the code row
        let top = [app.otherElements["toolbar"], app.buttons["bar-menu"]].first { $0.exists } ?? app.buttons["cand-0"]
        let above = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in typed.frame.maxY <= top.frame.minY }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [above], timeout: 5), .completed, "\(note): the field \(typed.frame), the keyboard from \(top.frame)")
        XCTAssertTrue(typed.isHittable, note)
    }

    /// The licences page: each kind of credit on it, a licence's text in the app.
    func testLicenses() {
        start([])
        open("about")
        XCTAssertTrue(app.staticTexts["about-version"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.staticTexts["about-version"].label.hasPrefix("版本 0."), app.staticTexts["about-version"].label)
        for id in ["about-help", "privacyPolicy"] { XCTAssertTrue(app.descendants(matching: .any)[id].firstMatch.exists, id) }
        step("licenses-0-about")
        let feedback = app.descendants(matching: .any)["about-feedback"].firstMatch
        reveal(feedback)
        XCTAssertTrue(feedback.exists)
        reveal(app.descendants(matching: .any)["licenses"].firstMatch, up: true)
        open("licenses")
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

    /// 关于's 「ICP备案号：…」: not there without a number; with one at the page's foot, opening MIIT's site in Safari.
    func testAboutFilingNumber() {
        start([])
        open("about")
        XCTAssertTrue(app.staticTexts["about-version"].waitForExistence(timeout: 5), app.debugDescription)
        reveal(app.descendants(matching: .any)["about-feedback"].firstMatch)
        XCTAssertFalse(app.descendants(matching: .any)["about-icp"].firstMatch.exists, app.debugDescription)
        app.terminate()
        start(["-icpNumber", "京ICP备12345678号-1A"])
        open("about")
        let icp = app.descendants(matching: .any)["about-icp"].firstMatch
        reveal(icp)
        XCTAssertTrue(icp.exists, app.debugDescription)
        XCTAssertEqual(icp.label, "ICP备案号：京ICP备12345678号-1A")
        step("about-icp")
        icp.tap()
        let safari = XCUIApplication(bundleIdentifier: "com.apple.mobilesafari")
        XCTAssertTrue(safari.wait(for: .runningForeground, timeout: 10))
        safari.terminate()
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

    /// The styles follow the screen's turn, also in a keyboard shown again for another field,
    /// whose return key is told before the view is in its window.
    func testLandscape() {
        defer { XCUIDevice.shared.orientation = .portrait }
        launch(["-testTheme", "picture", "-letGoMs", "6000"])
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
        launch(level: "HIGH", ["-showings", "15"])
        cameBack("29-\(name)")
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
        for time in 0..<5 {
            launch()
            cameBack("relaunch \(time)")
            app.terminate()
        }
        launch()
        cameBack("relaunch 5")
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

    /// Without 完全访问 (sim-test.sh takes it away): it types, and says what it does not do.
    func testNoFullAccess() {
        // the pack first: over the gate the notice would be said already; and the keys whatever the last test left
        start([])
        ensurePack()
        start(["-focusField", "-pinyinKeyboard", "Full", "-inputMethods", "engine-pinyin,keyboard-us", "-engineOptions", ""])
        show(app.buttons["key-n"])
        XCTAssertTrue(app.staticTexts["notice"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(app.staticTexts["notice"].label.contains("允许完全访问"))
        step("13-no-full-access")
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        XCTAssertTrue(fieldText().hasSuffix("你好"), fieldText())
    }

    // MARK: the input methods

    private func waitFirst(_ text: String) {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label == %@", text), object: app.buttons["cand-0"])
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 5), .completed, "first: \(app.buttons["cand-0"].label), not \(text)")
    }

    /// Back from the app's pages to its field.
    private func back(_ pages: Int) {
        for _ in 0..<pages { app.navigationBars.buttons.firstMatch.tap() }
        for _ in 0..<3 where !field.waitForExistence(timeout: 2) { app.swipeDown() }
    }

    func encoded(_ html: String) -> String { html.addingPercentEncoding(withAllowedCharacters: .alphanumerics)! }

    /// What [slip], then each of [keys] (Space and ⌫) make of the web field [html], each step's text. A slip no other test
    /// takes back: that teaches the engine to leave it. [shown]: tapped twice, which makes the page tell the keyboard its
    /// older text; come to from another field with the keyboard up it may not.
    private func webTyped(_ slip: String, _ html: String, shown: Bool = true, keys: [String] = ["key-space", "key-backspace"]) -> [String] {
        app?.terminate()
        launch(["-webField", encoded("page \(html)")], methods: "keyboard-us,engine-pinyin")
        let web = (html.hasPrefix("<textarea") ? app.webViews.textViews : app.webViews.textFields).firstMatch
        XCTAssertTrue(web.waitForExistence(timeout: 10))
        for x in shown ? [0.1, 0.97] : [0.97] {
            web.coordinate(withNormalizedOffset: CGVector(dx: x, dy: 0.5)).tap()
            XCTAssertTrue(app.buttons["key-t"].waitForExistence(timeout: 5))
            sleep(1)
        }
        type(slip)
        return ([""] + keys).map { key in
            if !key.isEmpty { app.buttons[key].tap() }
            usleep(700_000)
            return "\(web.value ?? "")"
        }
    }

    /// A web field corrects as any other. A full one (`<input maxlength>`, `<textarea maxlength>`) refuses the word and
    /// tells the keyboard nothing: its older text stays, but for the one character ⌫ is pressed for.
    // @Uat("EN-63")
    func testEnglishFullWebField() {
        // another test's 句首自动大写 off is gone at the next launch
        start(["-fieldCaps", "never"])
        XCTAssertEqual(webTyped("recieve", "<input value=''>", keys: []), ["Recieve"], "an empty one starts a sentence")
        XCTAssertEqual(webTyped("recieve", "<input value='older words '>"),
                       ["older words recieve", "older words receive ", "older words recieve"])
        XCTAssertEqual(webTyped("beleive", "<textarea rows=1>older words </textarea>"),
                       ["older words beleive", "older words believe ", "older words beleive"])
        for shown in [true, false] {
            XCTAssertEqual(webTyped("adn", "<input maxlength=12 value='older words '>", shown: shown),
                           ["older words ", "older words ", "older words"], "\(shown)")
            XCTAssertEqual(webTyped("adn", "<textarea rows=1 maxlength=12>older words </textarea>", shown: shown),
                           ["older words ", "older words ", "older words"], "\(shown)")
        }
        // an emoji last: the page's cursor goes over it in one step
        XCTAssertEqual(webTyped("adn", "<input maxlength=8 value='older 😀'>"), ["older 😀", "older 😀", "older "])
        // cut by the page's own script instead
        XCTAssertEqual(webTyped("adn", "<input value='older words ' oninput='this.value=this.value.slice(0,12)'>"),
                       ["older words ", "older words ", "older words"])
        step("42-web-full")
        // room for a part of it
        XCTAssertEqual(webTyped("adn", "<input maxlength=14 value='older words '>"),
                       ["older words ad", "older words ad", "older words a"])
    }

    /// An app's own field that refuses what is too long, and one whose app keeps the cursor at the end, which answers no
    /// look: what is typed there stays as typed.
    // @Uat("EN-63")
    func testEnglishFieldsOfTheAppsOwn() {
        launch(["-ownFields", "YES"], methods: "keyboard-us,engine-pinyin")
        for (id, texts) in [("fullField", ["older words ", "older words ", "older words"]),
                            ("pinnedField", ["older adn", "older adn ", "older adn"])] {
            let f = app.textFields[id]
            reach(f)
            f.coordinate(withNormalizedOffset: CGVector(dx: 0.97, dy: 0.5)).tap()
            sleep(1)
            type("adn")
            let seen = ["", "key-space", "key-backspace"].map { key in
                if !key.isEmpty { app.buttons[key].tap() }
                usleep(900_000)
                return "\(f.value ?? "")"
            }
            XCTAssertEqual(seen, texts, id)
        }
    }

    /// A web page's number field, the keyboard coming up for it: the number board first, the letters a key away. (Tapped
    /// with the keyboard up on another field, it is told nothing of the new one's kind.)
    // @Uat("KB-472")
    func testWebNumberField() {
        start(["-inputMethods", "engine-pinyin,keyboard-us", "-webField", "page <input type=number>"])
        ensurePack(["-webField", "page <input type=number>"])
        let web = app.webViews.textFields.firstMatch
        XCTAssertTrue(web.waitForExistence(timeout: 10))
        reveal(web)
        web.tap()
        for _ in 0..<4 where !app.buttons["key-space"].waitForExistence(timeout: 5) {
            ["Next keyboard", "下一个键盘"].map { app.buttons[$0] }.first { $0.exists }?.tap()
        }
        XCTAssertTrue(app.buttons["key-5"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-5"].tap()
        step("43-web-number")
        XCTAssertEqual(web.value as? String, "5")
        app.buttons["key-back"].tap()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5))
    }

    /// 换行 on a page that sends on Enter, the keyboard's Return saying nothing of it: a line in its box of lines, nothing
    /// in its one-line field, and not sent. (The page is a form: its scripts have not run on the simulator so far.)
    // @Uat("KB-512")
    func testNewLineOnAPageThatSends() {
        func typed(_ html: String, lines: Bool) -> String {
            launch(["-webField", "page <form>\(html)</form>"], methods: "keyboard-us,engine-pinyin", options: "key_swipes=@1\\nfull/q.down\tnew_line")
            let field = (lines ? app.webViews.textViews : app.webViews.textFields).firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 10))
            field.tap()
            XCTAssertTrue(app.buttons["key-q"].waitForExistence(timeout: 5), app.debugDescription)
            type("x")
            let q = app.buttons["key-q"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
            q.press(forDuration: 0.05, thenDragTo: q.withOffset(CGVector(dx: 0, dy: 50)), withVelocity: .default, thenHoldForDuration: 0.1)
            type("a")
            usleep(700_000)
            return "\(field.value ?? "")".lowercased()
        }
        XCTAssertEqual(typed("<textarea rows=2 cols=8></textarea>", lines: true), "x\na")
        XCTAssertEqual(typed("<input size=8>", lines: false), "xa")
        // the key itself does send: the page goes
        app.buttons["key-enter"].tap()
        let line = app.webViews.textFields.firstMatch
        let sent = NSPredicate { _, _ in !line.exists || "\(line.value ?? "")".lowercased() != "xa" }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: sent, object: nil)], timeout: 5), .completed)
    }

    /// Return held in an app's chat whose Return sends: a line, and only a tap sends.
    // @Uat("KB-370", "KB-512")
    func testHeldReturnInAChat() {
        launch(["-chatField", "YES"], methods: "keyboard-us,engine-pinyin", options: "key_swipes=@1\\nfull/q.down\tnew_line")
        let chat = app.textViews["chatView"]
        XCTAssertTrue(chat.waitForExistence(timeout: 10))
        chat.tap()
        XCTAssertTrue(app.buttons["key-x"].waitForExistence(timeout: 5), app.debugDescription)
        type("x")
        app.buttons["key-enter"].press(forDuration: 1)
        type("a")
        let q = app.buttons["key-q"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        q.press(forDuration: 0.05, thenDragTo: q.withOffset(CGVector(dx: 0, dy: 50)), withVelocity: .default, thenHoldForDuration: 0.1)
        type("b")
        usleep(700_000)
        XCTAssertEqual("\(chat.value ?? "")".lowercased(), "x\na\nb")
        app.buttons["key-enter"].tap()
        let sent = NSPredicate { _, _ in "\(chat.value ?? "")".isEmpty }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: sent, object: nil)], timeout: 5), .completed)
    }

    /// A chat page whose script clears its field after a word: the next word as typed, not joined to the last.
    // @Uat("EN-40")
    func testEnglishWebSent() {
        let clear = "if(!window.n&&this.value=='ok'){window.n=1;setTimeout(()=>{this.value=''},1000)}"
        launch(["-webField", encoded("chat <input id=f size=8 oninput=\"\(clear)\">")], methods: "keyboard-us,engine-pinyin",
               options: "english_auto_caps=false")
        let web = app.webViews.textFields.firstMatch
        XCTAssertTrue(web.waitForExistence(timeout: 10))
        web.tap()
        XCTAssertTrue(app.buttons["key-y"].waitForExistence(timeout: 5))
        type("ok")
        XCTAssertEqual(web.value as? String, "ok")
        sleep(2)
        XCTAssertEqual("\(web.value ?? "")", "", "the page's script clears it")
        type("yes")
        app.buttons["key-space"].tap()
        usleep(700_000)
        XCTAssertEqual(web.value as? String, "yes ", "the word sent is not taken for the start of the next")
    }

    /// The app's page: one added, put first, its keyboard; then the picker of 🌐 held.
    // @Uat("SET-09", "SET-12")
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
            cameBack("level-\(im)")
            for _ in 0..<2 { typed(im) }
            step("level-\(im)-HIGH-restart-keyboard")
            app.terminate()
        }
        launch(level: "HIGH", nine: true)
        cameBack("level-nine")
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

    /// A second list opened with the first's page still there: the page says so, and closing it asks about that one.
    // @Uat("WD-49")
    func testWordFilesWaiting() {
        launch()
        let yes = app.alerts["拼音词库"].buttons["确定"], waiting = app.staticTexts["wordsWaiting"]
        step("40-open-words")
        XCTAssertTrue(yes.waitForExistence(timeout: 15), app.debugDescription)
        yes.tap()
        let into = app.alerts.buttons["并入用户词库"]
        XCTAssertTrue(into.waitForExistence(timeout: 15), app.debugDescription)
        into.tap()
        XCTAssertTrue(app.buttons["drop-40-open-words.txt"].waitForExistence(timeout: 15), app.debugDescription)
        XCTAssertFalse(waiting.exists)
        step("41-open-words")
        XCTAssertTrue(waiting.waitForExistence(timeout: 15), app.debugDescription)
        XCTAssertFalse(yes.exists)
        step("42-waiting")
        app.buttons["关闭"].tap()
        XCTAssertTrue(yes.waitForExistence(timeout: 10), app.debugDescription)
        app.alerts["拼音词库"].buttons["取消"].tap()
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
            let yes = app.alerts["资源包"].buttons["确定"]
            XCTAssertTrue(yes.waitForExistence(timeout: 10), "not asked about: \(app.debugDescription)")
            yes.tap()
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

    private func at(_ key: String) -> CGPoint {
        let f = app.buttons["key-" + key].frame
        return CGPoint(x: f.midX, y: f.midY)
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
