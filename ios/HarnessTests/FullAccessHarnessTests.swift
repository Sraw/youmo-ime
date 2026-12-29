import XCTest

/// The keyboard without 允许完全访问, the App Group read-only as a device has it then (the simulator's sandbox does not).
final class FullAccessHarnessTests: HarnessCase {
    private var notice: String { app.staticTexts["notice"].waitForExistence(timeout: 3) ? app.staticTexts["notice"].label : "" }

    private func group(writable: Bool) throws {
        let all = FileManager.default.enumerator(at: h.home, includingPropertiesForKeys: nil)?.compactMap { $0 as? URL } ?? []
        // nor the words' own directories, copied with their mode: the copy could not be deleted
        let dirs = [h.home] + all.filter { $0.hasDirectoryPath && !$0.deletingLastPathComponent().pathComponents.contains("engine") }
        for d in dirs { try FileManager.default.setAttributes([.posixPermissions: writable ? 0o755 : 0o555], ofItemAtPath: d.path) }
        // a file is written in place too. Not the pack, the run's own, linked; nor the words, which the keyboard copies
        // to open for writing: the copy would take this mode along, as no sandbox gives it one ([contents] sees to them)
        for f in all where !f.hasDirectoryPath && f.lastPathComponent != "text.youmopack" && !f.pathComponents.contains("engine") {
            try FileManager.default.setAttributes([.posixPermissions: writable ? 0o644 : 0o444], ofItemAtPath: f.path)
        }
        guard !writable else { return }
        // iOS ends the keyboard as the switch is turned, so its log is never still open to write; the same directory
        // opened again is left as it is, hence another between
        let other = FileManager.default.temporaryDirectory.appendingPathComponent("journal-other")
        try FileManager.default.createDirectory(at: other, withIntermediateDirectories: true)
        journalOpen(dir: other.path, keyboard: true, verbose: false)
        Journal.open(keyboard: true)
    }

    private func files() -> Set<String> {
        Set((FileManager.default.enumerator(atPath: h.home.path)?.allObjects as? [String]) ?? [])
    }

    private func without(_ more: [String] = [], methods: String = "engine-pinyin,keyboard-us", options: String = "") throws {
        try launch(more, methods: methods, options: options)
        h.hide()
        try group(writable: false)
        h.fullAccess = false
        h.show()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), app.debugDescription)
    }

    override func tearDown() {
        if h != nil { try? group(writable: true) }
        super.tearDown()
    }

    /// It types, learns nothing, writes nothing to the group, and says so above the keys, three times at most.
    // @Uat("SET-24")
    func testTypesAndLearnsNothing() throws {
        try without()
        XCTAssertEqual(notice, FullAccess.learning(settings: true))
        let before = files()
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好")
        XCTAssertFalse(Typing.shared.keeps)
        for _ in 0..<2 {
            h.hide()
            h.show()
            XCTAssertEqual(notice, FullAccess.learning(settings: true))
        }
        h.hide()
        h.show()
        XCTAssertFalse(app.staticTexts["notice"].exists, "said three times")
        XCTAssertEqual(files(), before)
    }

    /// 双拼 by a scheme of the user's own, read from the group; one the app changed since is typed from the next field.
    // @Uat("SP-124")
    func testAnOwnSchemeTypesWithoutFullAccess() throws {
        try harness()
        XCTAssertNil(schemeAddReady(userDir: Schemes.dir, id: "Sogou").error)
        try without(methods: "engine-shuangpin", options: "ShuangpinProfile=Sogou")
        XCTAssertTrue(app.buttons["key-;"].exists)
        type("nihk")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        try group(writable: true)
        let text = try XCTUnwrap(schemeText(userDir: Schemes.dir, id: "Sogou")).replacingOccurrences(of: "ao=K", with: "ao=C")
        XCTAssertNil(schemeKeep(userDir: Schemes.dir, bytes: Data(text.utf8), name: "搜狗", over: "Sogou").error)
        try group(writable: false)
        h.otherField()
        type("nihc")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
    }

    /// A phrase's line is offered, and says why it does nothing.
    // @Uat("WD-43")
    func testAListIsNotChangedWithoutFullAccess() throws {
        try harness()
        try WordText.phrases.write("dz,1=北京市海淀区\n", in: h.home)
        try without()
        type("dz")
        hold(candidate("北京市海淀区"))
        app.buttons["menu-从自定义短语中删除"].tap()
        XCTAssertEqual(app.staticTexts["notice"].label, FullAccess.unlisting)
        XCTAssertTrue(candidate("北京市海淀区").exists)
        XCTAssertEqual(try WordText.phrases.read(in: h.home), "dz,1=北京市海淀区\n")
    }

    /// What the engine is told of a field that holds text, and of it again once the cursor moved there.
    private func told(_ set: (FakeProxy) -> Void) -> [String?] {
        Typing.shared.lastTold = nil
        h.otherField(text: "前文") {
            $0.textContentType = nil
            $0.isSecureTextEntry = false
            $0.secretUnsaid = false
            set($0)
        }
        let opened = Typing.shared.lastTold
        Typing.shared.lastTold = nil
        // until then a change is taken for the field's start
        h.advance(0.6)
        h.proxy.tapCursor(at: 1)
        h.settle()
        h.advance(0.3)
        return [opened, Typing.shared.lastTold]
    }

    private func readsOnlyPlainFields() {
        let sensitive: [UITextContentType] = [.username, .password, .newPassword, .oneTimeCode, .creditCardNumber]
        for c in sensitive { XCTAssertEqual(told { $0.textContentType = c }, [nil, nil], c.rawValue) }
        XCTAssertEqual(told { $0.isSecureTextEntry = true }, [nil, nil], "secure")
        XCTAssertEqual(told { $0.secretUnsaid = true }, [nil, nil], "does not say whether it is secret")
        for c in [nil, .name, .emailAddress, .fullStreetAddress, .telephoneNumber, .URL] as [UITextContentType?] {
            XCTAssertEqual(told { $0.textContentType = c }, ["前文", "前"], c?.rawValue ?? "none")
        }
    }

    /// The text before the cursor ranks the words without 完全访问 too, but a sensitive field's is never read
    /// (PRIVACY.md), with it or without.
    // @Uat("PR-119")
    func testASensitiveFieldIsNotReadWithoutFullAccess() throws {
        try without()
        readsOnlyPlainFields()
    }

    // @Uat("PR-119")
    func testASensitiveFieldIsNotReadWithFullAccess() throws {
        try launch()
        readsOnlyPlainFields()
    }

    /// 滑行输入 needs no learning: a line over nihao types 你好, as on Android.
    func testGlidesWithoutLearning() throws {
        try without(options: "key_drawing=Glide")
        h.touches([glideLine("nihao")])
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好")
    }

    /// The app is told that it came up, for 开始使用's ticks (that a device's sandbox lets it out: by hand).
    // @Uat("SET-32")
    func testTellsTheAppItCameUp() throws {
        try without()
        h.hide()
        let told = expectation(forNotification: Shared.keyboardShownNote, object: nil)
        h.show()
        wait(for: [told], timeout: 5)
    }

    /// On later it learns in the same process, with no new install; off again what was learned is left as it was.
    // @Uat("SET-24")
    func testTurnedOnAndOff() throws {
        try without()
        h.hide()
        try group(writable: true)
        h.fullAccess = true
        h.show()
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        XCTAssertTrue(Typing.shared.keeps)
        h.hide()
        let log = h.home.appendingPathComponent("engine/learn.log")
        let learned = try Data(contentsOf: log)
        XCTAssertFalse(learned.isEmpty)
        try group(writable: false)
        h.fullAccess = false
        h.show()
        XCTAssertEqual(notice, FullAccess.learning(settings: true), "said anew once it was on")
        type("shijie")
        XCTAssertTrue(candidate("世界").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        h.hide()
        XCTAssertEqual(try Data(contentsOf: log), learned)
    }

    /// The words added, blocked, pinned and learned in the App Group and the imported aux codes are used, read only; what
    /// is done to them here goes with the engine, and no copy of them is left.
    // @Uat("SET-24")
    func testTheUsersWordsAreUsedAndNotChanged() throws {
        try launch(options: "AuxCode=Imported")
        // learned, and one pinned, by the keyboard itself
        type("shijie")
        let words = Typing.shared.candidates(from: 0, count: 8).map(\.text)
        let other = try XCTUnwrap(words.dropFirst().first { $0.count == 2 })
        let at = try XCTUnwrap(words.firstIndex(of: other))
        let line = try XCTUnwrap(Typing.shared.menu(at, other, paged: false, learning: true).first { $0.label.contains("固定") })
        XCTAssertNotNil(Typing.shared.menuAct(line.id))
        h.hide()
        let store = try XCTUnwrap(Shared.learningDir())
        let engine = try Keyboard.onStore(data: try XCTUnwrap(Shared.pack).path, userDir: store.path, offsetMs: Shared.offsetMs,
                                          lockWaitMs: Shared.appLockWaitMs, clearing: false)
        XCTAssertEqual(try engine.putWord(text: "莫猴键", pinyin: "", block: false), .done)
        XCTAssertEqual(try engine.putWord(text: "你好", pinyin: "", block: true), .done)
        _ = try engine.close(timeoutMs: 5000)
        XCTAssertGreaterThan(auxCodeImport(userDir: store.path, bytes: Data("你=qq\n尼=qa\n".utf8)).chars, 0)
        let log = h.home.appendingPathComponent("engine/learn.log")
        let kept = try Data(contentsOf: log), before = files()

        try group(writable: false)
        h.fullAccess = false
        h.show()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), app.debugDescription)
        type("mohoujian")
        XCTAssertTrue(candidate("莫猴键").waitForExistence(timeout: 5), "added: \(app.debugDescription)")
        for _ in 0..<9 { app.buttons["key-backspace"].tap() }
        type("shijie")
        XCTAssertEqual(Typing.shared.candidates(from: 0, count: 1).map(\.text), [other], "pinned")
        for _ in 0..<6 { app.buttons["key-backspace"].tap() }
        type("ni")
        XCTAssertTrue(app.buttons["aux-code"].waitForExistence(timeout: 5), "the imported table: \(app.debugDescription)")
        type("hao")
        XCTAssertFalse(Typing.shared.candidates(from: 0, count: 60).map(\.text).contains("你好"), "blocked")
        app.buttons["key-space"].tap()
        XCTAssertFalse(Typing.shared.keeps)
        h.hide()
        XCTAssertEqual(try Data(contentsOf: log), kept)
        XCTAssertEqual(files(), before)
        XCTAssertEqual(copies(), [])
    }

    private func copies() -> [String] { (try? FileManager.default.contentsOfDirectory(atPath: WordsCopy.root.path)) ?? [] }

    /// Two keyboard processes at once as one app gives way to another: each deletes its own copy, and the next start those
    /// alone whose process ended. (A lock is its open file's, so one process is as good as two here.)
    func testACopyOfTheWordsIsItsProcesssAlone() throws {
        try harness()
        let engine = h.home.appendingPathComponent("engine", isDirectory: true)
        try FileManager.default.createDirectory(at: engine, withIntermediateDirectories: true)
        for name in ["learn.log", "backups", "learn.restore.unreadable"] { try Data("x".utf8).write(to: engine.appendingPathComponent(name)) }
        let one = try XCTUnwrap(WordsCopy()), two = try XCTUnwrap(WordsCopy())
        let files = { (c: WordsCopy) in try? FileManager.default.contentsOfDirectory(atPath: c.dir.path) }
        // one whose process was killed: its lock let go of, its files there; and one with no lock at all
        for (name, locked) in [("killed", true), ("bare", false)] {
            let left = WordsCopy.root.appendingPathComponent("\(name)/engine", isDirectory: true)
            try FileManager.default.createDirectory(at: left, withIntermediateDirectories: true)
            try Data("x".utf8).write(to: left.appendingPathComponent("learn.log"))
            if locked { try Data().write(to: WordsCopy.root.appendingPathComponent("\(name).lock")) }
        }
        WordsCopy.sweep()
        XCTAssertEqual(files(one), ["learn.log"])
        XCTAssertEqual(files(two), ["learn.log"])
        XCTAssertEqual(copies().count, 4, "\(copies())")
        one.drop()
        one.drop()
        XCTAssertNil(files(one))
        XCTAssertEqual(files(two), ["learn.log"], "another's close leaves it")
        two.drop()
        XCTAssertEqual(copies(), [])
    }

    /// Typed on beside another process's copy: that one stays, its own goes as the keyboard hides. None is left of an
    /// engine that does not open.
    func testNoCopyOfTheWordsIsLeft() throws {
        try without()
        let other = try XCTUnwrap(WordsCopy())
        XCTAssertEqual(copies().count, 4, "\(copies())")
        h.hide()
        XCTAssertEqual(copies().count, 2, "\(copies())")
        XCTAssertTrue(FileManager.default.fileExists(atPath: other.dir.path))
        h.show()
        XCTAssertEqual(copies().count, 4, "\(copies())")
        h.hide()
        other.drop()

        try group(writable: true)
        try TestPack.make(version: 99_999).write(to: h.home.appendingPathComponent("text.youmopack"), options: .atomic)
        try group(writable: false)
        h.show()
        XCTAssertFalse(app.buttons["key-n"].exists, "the gate")
        XCTAssertEqual(copies(), [])
    }

    /// iOS lets no keyboard without it buzz or click: said, the setting left.
    func testFeedbackSaysWhy() throws {
        try without()
        h.controller?.panels.act("vibration")
        XCTAssertEqual(notice, FullAccess.feedback)
        XCTAssertNil(Shared.settings?.string(forKey: "haptic_on_keypress"))
    }

    /// 清掉最近 says at once why it cannot, before asking anything.
    func testClearingSaysWhyFirst() throws {
        try without()
        h.controller?.panels.act("clear_recent")
        XCTAssertEqual(notice, FullAccess.clearing)
        XCTAssertFalse(app.buttons["clear-Hour"].exists, "asked first")
    }

    /// The clipboard's place says why it has none; no pasteboard is read.
    // @Uat("SET-24")
    func testClipboardSaysWhy() throws {
        UIPasteboard.general.string = "别处复制的"
        let reads = try PasteboardReads()
        defer { reads.stop() }
        try without()
        // the notice is over the toolbar
        h.advance(8.5)
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-clipboard"].tap()
        XCTAssertTrue(app.staticTexts["clip-no-access"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(app.staticTexts["clip-no-access"].label, FullAccess.clipboardHint)
        XCTAssertFalse(app.buttons["clip-paste"].exists)
        app.buttons["clip-back"].tap()
        XCTAssertFalse(app.staticTexts["clip-no-access"].exists)
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5))
        XCTAssertEqual(reads.seen, [], "the pasteboard's content read")
    }

    // each file in the group but the pack, with what is in it
    private func contents() -> [String: Data] {
        var all: [String: Data] = [:]
        for case let name as String in FileManager.default.enumerator(atPath: h.home.path)?.allObjects ?? [] where name != "text.youmopack" {
            if let d = FileManager.default.contents(atPath: h.home.appendingPathComponent(name).path) { all[name] = d }
        }
        return all
    }

    /// [act] on a keyboard launched by [up] with full access, then shown without it: nothing written to the group's files
    /// nor its settings, by it or by hiding.
    private func writesNothing(_ up: () throws -> Void, _ act: () throws -> Void) throws {
        try up()
        h.hide()
        try group(writable: false)
        h.fullAccess = false
        h.show()
        XCTAssertTrue(app.buttons["key-space"].waitForExistence(timeout: 5), app.debugDescription)
        let before = contents()
        try act()
        h.hide()
        h.show()
        XCTAssertEqual(contents(), before, "the group's files")
        XCTAssertEqual(h.settings.writtenWithout, [], "the group's settings")
    }

    private func idleBar() {
        // the notice is over the toolbar
        h.advance(8.5)
        if app.buttons["drop-predictions"].waitForExistence(timeout: 3) { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
    }

    /// A toolbar button pinned from its long press's menu holds for now and is written nowhere.
    // @Uat("SET-24")
    func testPinningOnTheToolbarWritesNothing() throws {
        try writesNothing({ try launch() }) {
            idleBar()
            XCTAssertTrue(app.buttons["bar-clipboard"].waitForExistence(timeout: 5), app.debugDescription)
            app.buttons["bar-clipboard"].press(forDuration: 1)
            XCTAssertTrue(app.buttons["toolbar-left"].waitForExistence(timeout: 5), app.debugDescription)
            app.buttons["toolbar-left"].tap()
            XCTAssertTrue((Shared.settings?.string(forKey: ToolbarWorks.key) ?? "").contains(",|,clipboard,+"), "held for now")
            XCTAssertNil(h.settings.string(forKey: ToolbarWorks.key))
        }
    }

    /// The pet moved (a screen reader's move, the same write as a drag's) holds for now and is written nowhere.
    // @Uat("SET-24")
    func testMovingThePetWritesNothing() throws {
        try writesNothing({
            try launch(["-testTheme", "fx-above"], options: "keyboard_motion=true,disable_animation=false,pet_actions=@1,pet_spots=@1")
        }) {
            let pet = try XCTUnwrap(h.find("pet"), app.debugDescription)
            // not 回到主题定的位置, which is where it starts
            let moves = (pet.accessibilityCustomActions ?? []).filter { $0.name.hasPrefix("宠物往") }
            XCTAssertFalse(moves.isEmpty, "\(pet.accessibilityCustomActions?.map(\.name) ?? [])")
            let moved = moves.filter { $0.actionHandler?($0) ?? false }
            h.settle()
            XCTAssertFalse(moved.isEmpty, "no move taken")
            XCTAssertNotEqual(Shared.settings?.string(forKey: FxSettings.petSpotsKey), "@1", "held for now")
            XCTAssertEqual(h.settings.string(forKey: FxSettings.petSpotsKey), "@1")
        }
    }

    /// An emoji used is not kept in 最近, not even for now.
    // @Uat("SET-24")
    func testEmojiRecentsWriteNothing() throws {
        guard Bundle(for: KeyboardHarness.self).path(forResource: "emoji", ofType: "data", inDirectory: "engine") != nil else {
            throw KeyboardHarness.missing("built without engine/emoji.data (build.sh's ENGINE_FILES)")
        }
        try writesNothing({ try launch() }) {
            idleBar()
            app.buttons["bar-emoji"].tap()
            let cell = app.cells["emoji-1-6"]
            XCTAssertTrue(cell.waitForExistence(timeout: 5), app.debugDescription)
            let used = cell.label
            cell.tap()
            XCTAssertEqual(fieldText(), used)
            app.buttons["emoji-tab-recent"].tap()
            let kept = app.cells.matching(NSPredicate(format: "identifier BEGINSWITH 'emoji-0-' AND label == %@", used)).firstMatch
            XCTAssertFalse(kept.waitForExistence(timeout: 2))
        }
    }

    /// ＋添加 and an entry's 删除 say why not, and the entry stays; the symbol panel's lock holds for now and says so.
    // @Uat("SET-24", "QU-331", "QU-332", "PAN-190")
    func testQuickPhrasesSayWhy() throws {
        try launch()
        let book = try QuickPhrases(host: XCTUnwrap(ClipStore.host))
        let mine = QuickPhrase(key: "yi", content: "甲甲", note: "", folder: "", variables: false)
        _ = try book.put(old: nil, phrase: mine, now: ClipStore.now)
        h.hide()
        try group(writable: false)
        h.fullAccess = false
        h.show()
        UIPasteboard.general.string = "别处复制的"
        idleBar()
        h.controller.panels.act("quick_input")
        hold(candidate("甲甲"))
        app.buttons["menu-删除"].tap()
        XCTAssertEqual(app.staticTexts["notice"].label, FullAccess.deleting)
        XCTAssertTrue(candidate("甲甲").exists)
        candidate("＋添加").tap()
        XCTAssertEqual(app.staticTexts["notice"].label, FullAccess.adding)
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["key-lock"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-lock"].tap()
        h.advance(0.5)
        XCTAssertTrue(app.staticTexts["notice"].label.contains(FullAccess.unkept), app.staticTexts["notice"].label)
        app.buttons["category-ascii"].tap()
        for _ in 0..<2 { app.buttons["symbol-@"].tap() }
        XCTAssertEqual(fieldText(), "@@")
        XCTAssertEqual(try book.list().entries, [mine])
        XCTAssertEqual(h.settings.writtenWithout, [], "the group's settings")
    }

    /// A symbol used is not kept in 最近.
    // @Uat("SET-24")
    func testSymbolRecentsWriteNothing() throws {
        try writesNothing({ try launch() }) {
            app.buttons["key-symbols"].tap()
            XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5), app.debugDescription)
            app.buttons["category-ascii"].tap()
            app.buttons["symbol-@"].tap()
            XCTAssertEqual(fieldText(), "@")
        }
    }

    /// A suffix tapped in an email field is not counted.
    // @Uat("SET-24")
    func testAddressCountsWriteNothing() throws {
        try writesNothing({ try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin", key: "key-y") }) {
            // the notice is over the bar; the suffixes are on the folded one
            h.advance(8.5)
            let menu = app.buttons["bar-menu"]
            if menu.waitForExistence(timeout: 5), menu.label == "隐藏工具栏" { menu.tap() }
            let gmail = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'address-' AND label == '@gmail.com'")).firstMatch
            XCTAssertTrue(gmail.waitForExistence(timeout: 5), app.debugDescription)
            gmail.tap()
            XCTAssertEqual(fieldText(), "@gmail.com")
        }
    }

    /// The tables' new order is not told where telling it could not be kept: no notice, nothing written.
    // @Uat("SET-24")
    func testOrderNoticeWritesNothing() throws {
        try harness()
        let dir = try XCTUnwrap(Shared.learningDir())
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try XCTUnwrap(Data(base64Encoded: LearnLog073.orders)).write(to: dir.appendingPathComponent("learn.log"))
        // never shown with full access: that would take the notice
        try group(writable: false)
        h.fullAccess = false
        let before = contents()
        try launch(methods: "engine-erbi", options: "Wubi/OrderPolicy=Freq", key: "key-lang")
        h.advance(1)
        XCTAssertNotEqual(notice, "候选现在会按前文和你的选择排。要某个字一直第一，长按它选固定首位。")
        h.hide()
        XCTAssertEqual(contents(), before, "the group's files")
        XCTAssertEqual(h.settings.writtenWithout, [], "the group's settings")
    }

    /// The app's settings are read; one changed on the keyboard holds while it runs, is said not to be kept, and the app's stays.
    // @Uat("SET-24")
    func testSettingNotKept() throws {
        try launch()
        h.settings.set("NineKeys", forKey: Shared.pinyinKeyboardKey)
        h.hide()
        try group(writable: false)
        h.fullAccess = false
        h.show()
        XCTAssertTrue(app.buttons["key-6"].waitForExistence(timeout: 5), "the app's nine keys: \(app.debugDescription)")
        h.controller?.panels.act("one_handed")
        h.advance(0.5)
        XCTAssertEqual(notice, FullAccess.unkept)
        XCTAssertNotNil(Shared.settings?.string(forKey: "keyboard_style_portrait"), "held for now")
        XCTAssertNil(h.settings.string(forKey: "keyboard_style_portrait"), "nothing written")
    }
}
