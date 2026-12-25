import XCTest
@testable import Youmo

/// The word pages' own rules: what is written over what, a picked file, the search, what the engine is told.
final class WordPagesTests: XCTestCase {
    private var dir: URL!

    override func setUpWithError() throws {
        dir = FileManager.default.temporaryDirectory.appendingPathComponent("WordPagesTests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    }

    override func tearDown() {
        try? FileManager.default.removeItem(at: dir)
    }

    func testNoFileIsEmptyAndWrittenWhole() throws {
        XCTAssertEqual(try WordText.phrases.read(in: dir), "")
        try WordText.phrases.write("a,1=b\n", in: dir)
        XCTAssertEqual(try WordText.phrases.read(in: dir), "a,1=b\n")
        XCTAssertThrowsError(try WordText.phrases.read(in: nil))
    }

    // @Uat("WD-95")
    func testADamagedDictionarySaysSoOnOrOff() {
        let rows: [(on: Bool, words: Int32, missing: BaseMissing?, says: String)] = [
            (true, 12, nil, "已开启 · 12 个词"),
            (false, 12, nil, "已关闭"),
            (true, 0, .unreadable, "已开启 · 读不了，没有并入：删掉后重新导入"),
            (false, 0, .unreadable, "已关闭 · 读不了，没有并入：删掉后重新导入"),
            (true, 7, .unreadable, "已开启 · 文件损坏，并入了 7 个词，可能不全：删掉后重新导入"),
            (true, 0, .unconverted, "已开启 · 没转换成（手机空间不够？）：腾出空间后重新打开这一页"),
        ]
        for r in rows {
            XCTAssertEqual(BaseDictionariesView.summary(BaseDictionaryRow(name: "a", on: r.on, words: r.words, missing: r.missing)), r.says)
        }
    }

    // @Uat("WD-14i")
    func testAnImportCancelledLeavesNothing() throws {
        let picked = dir.appendingPathComponent("专业.txt"), lines = dir.appendingPathComponent("lines")
        let bases = dir.appendingPathComponent("bases")
        try "你好\tni hao\n世界\tshi jie\n".write(to: picked, atomically: true, encoding: .utf8)
        let words = basePrepare(path: picked.path, name: "专业.txt", out: lines.path, pack: nil, work: ImportWork()).words
        let run = ImportRun()
        run.cancel()
        XCTAssertTrue(run.cancelled)
        XCTAssertEqual(run.work.shown().said, "正在取消…")
        XCTAssertFalse(run.work.shown().cancellable)
        XCTAssertNil(try prepareWords(path: picked.path, name: "专业.txt", out: lines.path, work: run.work))
        XCTAssertEqual(baseImport(dir: bases.path, lines: lines.path, name: "专业", words: words, pack: nil, ims: [], work: run.work)?.refused, "CANCELLED")
        XCTAssertEqual((try? FileManager.default.contentsOfDirectory(atPath: bases.path)) ?? [], [])
        XCTAssertNil(baseImport(dir: bases.path, lines: lines.path, name: "专业", words: words, pack: nil, ims: [], work: ImportWork()))
    }

    func testAPinnedWordSaysWhichTableItIsUnder() {
        func said(_ form: String, _ table: String) -> String {
            LearnedItemsView.detail(LearnedItem(text: "你", reading: "", prev: "", kind: "", keys: "", shown: "wq", form: form,
                                                scheme: "", table: table, old: false), in: .pins)
        }
        XCTAssertEqual(said("table", "五笔"), "在 wq 下第一 · 五笔")
        XCTAssertEqual(said("table", ""), "在 wq 下第一 · 码表")
        XCTAssertEqual(said("full", ""), "在 wq 下第一 · 全拼")
    }

    /// The keyboard reads a file again only when its stamp changed: unchanged, the same; any write, another, even one
    /// of the same size within the same second.
    func testAFileIsReadAgainOnlyOnceWritten() throws {
        XCTAssertEqual(WordText.phrases.stamp(in: dir), "none")
        XCTAssertNil(WordText.phrases.stamp(in: nil))
        try WordText.phrases.write("a,1=b\n", in: dir)
        let first = WordText.phrases.stamp(in: dir)
        XCTAssertNotEqual(first, "none")
        XCTAssertEqual(WordText.phrases.stamp(in: dir), first)
        try WordText.phrases.write("c,1=d\n", in: dir)
        XCTAssertNotEqual(WordText.phrases.stamp(in: dir), first)
    }

    func testOneNotReadIsNotWrittenOver() throws {
        let file = dir.appendingPathComponent("host/pinyin/customphrase")
        // not UTF-8: there, and not read
        try WordText.phrases.write("", in: dir)
        try Data([0xff, 0xfe, 0xff]).write(to: file)
        var page = TextPage(.phrases, in: dir)
        XCTAssertThrowsError(try page.read())
        XCTAssertThrowsError(try page.write("a,1=b\n"))
        // readable again by the time of the save: still not what the page shows
        try Data("old,1=x\n".utf8).write(to: file)
        XCTAssertThrowsError(try page.write("a,1=b\n"))
        XCTAssertEqual(try WordText.phrases.read(in: dir), "old,1=x\n")
        XCTAssertEqual(try page.read(), "old,1=x\n")
        try page.write("a,1=b\n")
        try page.write("c,1=d\n")
        XCTAssertEqual(try WordText.phrases.read(in: dir), "c,1=d\n")
    }

    // @Uat("WD-135")
    func testAnUndoNotWrittenIsOfferedStill() throws {
        try WordText.phrases.write("a,1=b\n", in: dir)
        var page = TextPage(.phrases, in: dir)
        let before = try page.read()
        try page.write("")
        let undo = Undo(said: "已移除 1 个项目", text: before, over: "")
        let home = dir.appendingPathComponent("host/pinyin").path
        try FileManager.default.setAttributes([.posixPermissions: 0o500], ofItemAtPath: home)
        defer { try? FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: home) }
        let refused = page.takeBack(undo)
        XCTAssertNil(refused.problem)
        let again = try XCTUnwrap(refused.undo)
        XCTAssertTrue(again.stays && again.said.hasPrefix("没撤销成："), again.said)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: home)
        let done = page.takeBack(again)
        XCTAssertTrue(done.undo == nil && done.problem == nil)
        XCTAssertEqual(try WordText.phrases.read(in: dir), before)
    }

    /// Nor once the page has read what another wrote.
    func testAnUndoOverAnothersChangeIsRefusedAndOfferedNoMore() throws {
        var page = TextPage(.phrases, in: dir)
        _ = try page.read()
        try page.write("")
        let undo = Undo(said: "已移除 1 个项目", text: "a,1=b\n", over: "")
        try WordText.phrases.write("c,1=d\n", in: dir)
        _ = try page.read()
        let refused = page.takeBack(undo)
        XCTAssertNil(refused.undo)
        XCTAssertEqual(refused.problem, "没撤销：刚在别处改过")
        XCTAssertEqual(try WordText.phrases.read(in: dir), "c,1=d\n")
    }

    // @Uat("WD-135")
    func testPicksFollowTheirPhrases() {
        let of = { (keys: String) in keys.map { CustomPhrase(key: String($0), order: 1, value: "值") } }
        XCTAssertEqual(PhraseEdits.followed([0, 2], from: of("bcd"), to: of("abcd")), [1, 3])
        XCTAssertEqual(PhraseEdits.followed([1, 2], from: of("abc"), to: of("ac")), [1])
        XCTAssertEqual(PhraseEdits.followed([1], from: of("aab"), to: of("baa")), [2], "the second of two alike")
        XCTAssertEqual(PhraseEdits.followed([0], from: of("a"), to: []), [])
    }

    func testAnImportIntoTheBaseThatStaysIsToldThoughCancelled() {
        func refused(_ why: String, _ message: String) -> BasePicked {
            BasePicked(refused: why, message: message, rime: false, charset: nil, pinyinFirst: false, reading: "", weight: "",
                       words: 0, guessed: 0, textOnly: 0, unguessed: 0, unread: 0)
        }
        XCTAssertNil(BaseDictionariesView.notImported(refused("CANCELLED", ""), name: "甲"))
        XCTAssertEqual(BaseDictionariesView.notImported(refused("IO", "还在"), name: "甲"), "没导入成：还在")
        XCTAssertEqual(BaseDictionariesView.notImported(refused("TAKEN", ""), name: "甲"), "词库已存在")
    }

    func testOneChangedSinceIsNotWrittenOver() throws {
        var page = TextPage(.commonWords, in: dir)
        _ = try page.read()
        try WordText.commonWords.write("another's", in: dir)
        XCTAssertThrowsError(try page.write("mine"))
        XCTAssertEqual(try WordText.commonWords.read(in: dir), "another's")
    }

    /// A provider's file is there to read only once its presenter is asked for it.
    private final class Provider: NSObject, NSFilePresenter {
        let presentedItemURL: URL?
        let presentedItemOperationQueue = OperationQueue()

        init(_ url: URL) { presentedItemURL = url }

        func relinquishPresentedItem(toReader reader: @escaping ((() -> Void)?) -> Void) {
            try? Data("12345".utf8).write(to: presentedItemURL!)
            reader(nil)
        }
    }

    func testAPickedFileIsWaitedForAndBounded() throws {
        let url = dir.appendingPathComponent("picked.txt")
        FileManager.default.createFile(atPath: url.path, contents: nil)
        let provider = Provider(url)
        NSFileCoordinator.addFilePresenter(provider)
        defer { NSFileCoordinator.removeFilePresenter(provider) }
        let read = expectation(description: "read")
        PickedFile.run({ (Thread.isMainThread, try PickedFile.data(url, max: 5)) }) { r in
            XCTAssertEqual((try? r.get())?.0, false)
            XCTAssertEqual((try? r.get())?.1, Data("12345".utf8))
            read.fulfill()
        }
        wait(for: [read], timeout: 10)
        let refused = expectation(description: "refused")
        PickedFile.run({ try PickedFile.data(url, max: 4) }) { r in
            XCTAssertNil(try? r.get())
            refused.fulfill()
        }
        wait(for: [refused], timeout: 10)
    }

    private func word(_ text: String, _ pinyin: String, _ order: Int64, idle: Int32 = 0) -> UserWord {
        UserWord(text: text, pinyin: pinyin, count: 1, lastUsed: 20_749, idle: idle, order: order, table: "")
    }

    func testSearchByTextAndPinyinThoseStartingFirst() {
        let rows = WordRows(kind: .learned, words: [word("安好", "an hao", 1), word("你好", "ni hao", 3), word("好人", "hao ren", 2), word("Don't", "", 4)])
        func found(_ q: String, _ recent: Bool = false) -> [String] {
            rows.picked(places: rows.listed(query: q, recentFirst: recent, unusedOnly: false).places).map(\.text)
        }
        XCTAssertEqual(found(""), ["安好", "你好", "好人", "Don't"])
        XCTAssertEqual(found("", true), ["Don't", "你好", "好人", "安好"])
        XCTAssertEqual(found("Hao"), ["好人", "安好", "你好"])
        XCTAssertEqual(found("hao", true), ["好人", "你好", "安好"])
        XCTAssertEqual(found("n'i h"), ["你好"])
        XCTAssertEqual(found("dont"), ["Don't"])
        XCTAssertEqual(found("坏"), [])
    }

    // @Uat("WD-124")
    func testARowSaysItsUsesAndDayAndLongUnusedOnesAreFiltered() {
        let rows = WordRows(kind: .learned, words: [word("你好", "ni hao", 1), word("好人", "hao ren", 2, idle: 60)])
        XCTAssertEqual(rows.detail(place: 0, held: []), "ni hao · 打过 1 次 · 最近用于 2026年10月23日")
        let unused = rows.listed(query: "", recentFirst: false, unusedOnly: true)
        XCTAssertEqual(unused.places, [1])
        XCTAssertEqual(rows.listed(query: "", recentFirst: false, unusedOnly: false).said, "共 2 个")
    }

    func testTheSelectionFollowsItsWordsIntoTheListReadAgain() {
        let before = WordRows(kind: .added, words: [word("你好", "ni hao", 1), word("好人", "hao ren", 2)])
        let now = WordRows(kind: .added, words: [word("安好", "an hao", 3), word("好人", "hao ren", 2)])
        XCTAssertEqual(now.followed(before: before, places: [0, 1]), [1])
    }

    func testPagesLeftOnceNoneIsShown() {
        var v = PageVisits()
        v.came("home")
        v.came("group")
        v.went("home")
        XCTAssertFalse(v.none, "a group's page over it is not leaving")
        v.went("group")
        XCTAssertTrue(v.none, "by the back button's menu, past the first page")
        v.came("home")
        v.came("home")
        v.went("home")
        XCTAssertTrue(v.none)
    }

    // made with no engine: a call not overridden here goes to Rust with none and ends the process
    private final class Told: Keyboard, @unchecked Sendable {
        var calls: [String] = []
        var refusing = ""

        private func call(_ what: String) throws {
            calls.append(what)
            if what == refusing { throw TypingError.Busy }
        }

        override func setUseHabits(on: Bool) throws { try call("habits") }
        override func setAutoBackup(on: Bool) throws { try call("backups") }
        override func setNineLetters(text: String) throws { try call("nine letters") }
        override func setSentenceCaps(on: Bool) throws { try call("sentence caps") }
        override func setOptions(level: String, options: [String: String]) throws { try call("options") }
        override func setAdditionsMerged(phrases: String, commonWords: String, rareChars: String, merged: MergedSeen) throws {
            try call("texts")
        }
    }

    private func told(_ s: KeyboardSettings, was: KeyboardSettings?, refusing: String = "") -> ([String], Bool) {
        let k = Told(noHandle: .init())
        k.refusing = refusing
        let took = s.tell(k, was: was)
        return (k.calls, took)
    }

    func testTheEngineIsToldWhatChangedTheHabitsFirst() {
        let s = KeyboardSettings(level: "HIGH", habits: false, texts: [.phrases: "a,1=b"])
        XCTAssertTrue(told(s, was: s) == ([], true))
        XCTAssertTrue(told(s, was: nil) == (["habits", "backups", "nine letters", "sentence caps", "options", "texts"], true), "not known: all of it")
        XCTAssertTrue(told(s, was: .opened) == (["habits", "options", "texts"], true))
        XCTAssertTrue(told(KeyboardSettings(level: "", autoBackup: false), was: .opened) == (["backups"], true))
        XCTAssertTrue(told(KeyboardSettings(level: "LOW"), was: .opened) == (["options"], true))
        XCTAssertTrue(told(KeyboardSettings(level: "", nineLetters: "abcd,ef,ghi,jkl,mno,pqrs,tuv,wxyz"), was: .opened) == (["nine letters"], true))
        XCTAssertTrue(told(KeyboardSettings(level: "", sentenceCaps: false), was: .opened) == (["sentence caps"], true))
        XCTAssertTrue(told(s, was: .opened, refusing: "options") == (["habits", "options", "texts"], false))
        let merged = MergedSeen(path: "/d/merged.ymd", stamp: "1", token: "t", stale: false)
        XCTAssertTrue(told(KeyboardSettings(level: "", merged: merged), was: .opened) == (["texts"], true), "并入基础词库's file")
    }

    func testLongPress() {
        let suite = "WordPagesTests"
        let settings = UserDefaults(suiteName: suite)!
        defer { settings.removePersistentDomain(forName: suite) }
        XCTAssertEqual(Shared.longPressAfter(in: settings), 0.3)
        for (ms, s) in [(200, 0.2), (0, 0.1), (5000, 1)] {
            settings.set(ms, forKey: "keyboard_long_press_delay")
            XCTAssertEqual(Shared.longPressAfter(in: settings), s)
        }
    }
}
