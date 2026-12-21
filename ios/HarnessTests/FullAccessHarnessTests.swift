import XCTest

/// The keyboard without 允许完全访问, the App Group read-only as a device has it then (the simulator's sandbox does not).
final class FullAccessHarnessTests: HarnessCase {
    private var notice: String { app.staticTexts["notice"].waitForExistence(timeout: 3) ? app.staticTexts["notice"].label : "" }

    private func group(writable: Bool) throws {
        let all = FileManager.default.enumerator(at: h.home, includingPropertiesForKeys: nil)?.compactMap { $0 as? URL } ?? []
        let dirs = [h.home] + all.filter(\.hasDirectoryPath)
        for d in dirs { try FileManager.default.setAttributes([.posixPermissions: writable ? 0o755 : 0o555], ofItemAtPath: d.path) }
    }

    private func files() -> Set<String> {
        Set((FileManager.default.enumerator(atPath: h.home.path)?.allObjects as? [String]) ?? [])
    }

    private func without(_ more: [String] = [], options: String = "") throws {
        try launch(more, options: options)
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

    /// The app is told that it came up, for 开始使用's ticks (that a device's sandbox lets it out: by hand).
    // @Uat("SET-32")
    func testTellsTheAppItCameUp() throws {
        try without()
    /// 滑行输入 needs no learning: a line over nihao types 你好, as on Android.
    func testGlidesWithoutLearning() throws {
        try without(options: "key_drawing=Glide")
        h.touches([glideLine("nihao")])
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好")
    }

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
        let words = Typing.shared.candidates(from: 0, count: 8)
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
        XCTAssertEqual(Typing.shared.candidates(from: 0, count: 1), [other], "pinned")
        for _ in 0..<6 { app.buttons["key-backspace"].tap() }
        type("ni")
        XCTAssertTrue(app.buttons["aux-code"].waitForExistence(timeout: 5), "the imported table: \(app.debugDescription)")
        type("hao")
        XCTAssertFalse(Typing.shared.candidates(from: 0, count: 60).contains("你好"), "blocked")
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

    /// The clipboard's place says why it has none; no pasteboard is read.
    // @Uat("SET-24")
    func testClipboardSaysWhy() throws {
        UIPasteboard.general.string = "别处复制的"
    /// 清掉最近 says at once why it cannot, before asking anything.
    func testClearingSaysWhyFirst() throws {
        try without()
        h.controller?.panels.act("clear_recent")
        XCTAssertEqual(notice, FullAccess.clearing)
        XCTAssertFalse(app.buttons["clear-Hour"].exists, "asked first")
    }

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
