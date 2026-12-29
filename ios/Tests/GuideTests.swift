import Combine
import XCTest
@testable import Youmo

/// The guide and the versions' intros over the first page: what is shown to whom, and what is written.
final class GuideTests: XCTestCase {
    private let suite = "guide.\(UUID().uuidString)"
    private lazy var settings = UserDefaults(suiteName: suite)!
    private let home = FileManager.default.temporaryDirectory.appendingPathComponent("guide-\(UUID().uuidString)")

    override func setUpWithError() throws {
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        Shared.testContainer = home
        Shared.testSettings = settings
    }

    override func tearDown() {
        Shared.testContainer = nil
        Shared.testSettings = nil
        settings.removePersistentDomain(forName: suite)
        try? FileManager.default.removeItem(at: home)
    }

    private func judged(tried: Bool = false, pack: Bool = false) -> GuideKept {
        GuideKeys.judge(settings, tried: tried, learning: home, importedPack: pack)
        return GuideKeys.kept(settings)
    }

    private func write(_ name: String) throws { try Data([1]).write(to: home.appendingPathComponent(name)) }

    // @Uat("GD-06")
    func testANewInstallIsLedOnce() throws {
        // the folder is there with the lock alone where nothing was learned
        try write("engine.lock")
        XCTAssertTrue(judged().guidePending)
        XCTAssertEqual(judged().introSeen, introVersions().last)
        settings.set(false, forKey: GuideKeys.pending)
        settings.set("Full", forKey: Shared.pinyinKeyboardKey)
        XCTAssertFalse(judged(tried: true).guidePending)
        XCTAssertEqual(judged().introSeen, introVersions().last, "judged once")
    }

    // @Uat("GD-12")
    func testAnyTraceOfBeforeIsAnUpdate() throws {
        XCTAssertFalse(judged(tried: true).guidePending)
        for trace in 0..<3 {
            settings.removePersistentDomain(forName: suite)
            if trace == 1 { settings.set("NineKeys", forKey: Shared.pinyinKeyboardKey) }
            if trace == 2 { try write("learn.log") }
            let kept = judged(pack: trace == 0)
            XCTAssertFalse(kept.guidePending, "\(trace)")
            XCTAssertEqual(kept.introSeen, "0.7.0", "told of what is newer")
        }
    }

    private func opened(tried: Bool = false) -> GuideModel {
        let model = GuideModel()
        model.decide(tried: tried)
        // the keyboards are read off the main thread
        let read = expectation(description: "read")
        LayoutModel.shared.keyboards(InputMethod.pinyin) { _ in read.fulfill() }
        wait(for: [read], timeout: 10)
        return model
    }

    // @Uat("GD-01")
    func testTheGuidesPagesInOrder() {
        _ = judged()
        let model = opened()
        XCTAssertEqual(model.pages, ["welcome", "enable", "ims", "f:stroke_filter", "f:chaizi", "f:swipe_keys"])
        XCTAssertEqual(model.page, "welcome")
        XCTAssertEqual(model.keyboards.map(\.value), guideKeyboards())
        for page in model.pages { XCTAssertFalse(GuidePages.title(page).isEmpty, page) }
        model.go(to: "ims")
        XCTAssertEqual(opened(tried: true).page, "ims", "left there: gone on with")
        model.go(to: "f:swipe_keys")
        model.end()
        XCTAssertNil(model.shown)
        XCTAssertNil(opened().shown, "done: not again, though iOS does not say that the keyboard is on")
    }

    // @Uat("GD-02", "GD-04", "GD-21")
    func testTheTicksAreWrittenInTheirOrderOnTheWayOnAlone() {
        settings.set(#"["engine-pinyin","keyboard-us","newer"]"#, forKey: InputMethod.listKey)
        GuideKeys.put(guideClassify(used: false, importedPack: false), in: settings)
        let model = opened()
        model.go(to: "ims")
        model.toggle("engine-shuangpin")
        model.toggle("engine-pinyin")
        model.toggle("engine-wubi")
        model.pick(scheme: "MS")
        model.go(to: "enable")
        XCTAssertNil(settings.string(forKey: EngineOptions.scheme), "back writes nothing")
        XCTAssertEqual(model.pages[4], "f:chaizi_sp")
        model.go(to: "ims")
        XCTAssertEqual(model.picks.ims, ["engine-shuangpin", "engine-wubi"], "kept")
        model.skip()
        XCTAssertNil(settings.string(forKey: EngineOptions.scheme), "nor does 跳过")
        model.go(to: "ims")
        model.go(to: "f:stroke_filter")
        XCTAssertEqual(settings.string(forKey: InputMethod.listKey), #"["engine-shuangpin","engine-wubi","keyboard-us","newer"]"#)
        XCTAssertEqual(settings.string(forKey: EngineOptions.scheme), "MS")
        XCTAssertNil(settings.object(forKey: Shared.pinyinKeyboardKey), "拼音 is not ticked")
    }

    // @Uat("GD-03", "GD-08")
    func testPinyinsKeyboardAndAListChangedMeanwhile() {
        _ = judged()
        let model = opened()
        model.go(to: "ims")
        // a backup restored on the page before
        settings.set(#"["engine-wubi","engine-pinyin","keyboard-us"]"#, forKey: InputMethod.listKey)
        model.go(to: "enable")
        model.go(to: "ims")
        XCTAssertEqual(model.picks.ims, ["engine-wubi", "engine-pinyin"], "untouched ticks follow it")
        model.pick(keyboard: "NineKeys")
        XCTAssertEqual(model.pages[4], "f:chaizi_keys")
        model.go(to: "f:stroke_filter")
        let read = expectation(description: "read")
        LayoutModel.shared.keyboards(InputMethod.pinyin) { _ in read.fulfill() }
        wait(for: [read], timeout: 10)
        XCTAssertEqual(settings.string(forKey: Shared.pinyinKeyboardKey), "NineKeys")
    }

    func testABackupRestoredReplacesTheTicks() throws {
        func restores(_ name: String, _ settings: UserDefaults) throws -> Restores {
            let dir = home.appendingPathComponent(name, isDirectory: true)
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            return try Restores(dir: dir, settings: settings, launch: Restores.random(), wait: 0, wantStore: {}, pack: { nil })
        }
        let theirs = try XCTUnwrap(UserDefaults(suiteName: "\(suite).theirs"))
        defer { theirs.removePersistentDomain(forName: "\(suite).theirs") }
        theirs.set(#"["engine-wubi","keyboard-us"]"#, forKey: InputMethod.listKey)
        let file = home.appendingPathComponent("theirs.youmobackup")
        _ = try restores("theirs", theirs).export(to: file)

        _ = judged()
        let model = opened()
        model.go(to: "ims")
        model.toggle("engine-shuangpin")
        model.restore(running: true)
        model.go(to: "f:stroke_filter")
        model.skip()
        model.end()
        XCTAssertEqual(model.page, "ims", "not turned while it runs")
        let own = try restores("own", settings)
        let read = try own.inspect(file)
        _ = try own.restore(read.id, from: read.preview.platform)
        model.restore(running: false)
        XCTAssertEqual(model.picks.ims, ["engine-wubi"])
        model.toggle("engine-pinyin")
        model.go(to: "f:stroke_filter")
        XCTAssertEqual(InputMethod.list(settings.string(forKey: InputMethod.listKey)), ["engine-wubi", "engine-pinyin", "keyboard-us"])
        // the backup page's work of another kind leaves them
        model.go(to: "ims")
        model.toggle("engine-shuangpin")
        model.restore(running: true)
        model.restore(running: false)
        XCTAssertEqual(model.picks.ims, ["engine-wubi", "engine-pinyin", "engine-shuangpin"])
    }

    /// Begun over any page of the guide, by a file opened from elsewhere; one that fails lets go as well.
    func testNoPageIsTurnedWhileABackupIsRestored() throws {
        _ = judged()
        let model = opened()
        for page in model.pages {
            model.go(to: page)
            model.restore(running: true)
            model.go(to: page == "ims" ? "enable" : "ims")
            model.skip()
            model.end()
            XCTAssertEqual(model.page, page)
            XCTAssertEqual(model.shown, .full)
            model.restore(running: false)
            XCTAssertFalse(model.restoring)
        }
        let dir = home.appendingPathComponent("broken", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let file = home.appendingPathComponent("broken.youmobackup")
        try Data("no backup".utf8).write(to: file)
        let backup = BackupModel(try Restores(dir: dir, settings: settings, launch: Restores.random(), wait: 0, wantStore: {}, pack: { nil }))
        let busy = backup.$works.map { $0 > 0 }.removeDuplicates().dropFirst().sink { model.restore(running: $0) }
        defer { busy.cancel() }
        model.go(to: "welcome")
        backup.open(file)
        XCTAssertTrue(model.restoring)
        let failed = expectation(for: NSPredicate { _, _ in backup.message != nil }, evaluatedWith: nil)
        wait(for: [failed], timeout: 10)
        XCTAssertFalse(model.restoring)
        model.go(to: "enable")
        XCTAssertEqual(model.page, "enable")
    }

    // @Uat("GD-13")
    func testAnUpdateIsShownTheNewestIntroOnce() {
        _ = judged(tried: true)
        let model = opened()
        XCTAssertEqual(model.pages, ["f:expanded_zones"])
        XCTAssertNil(model.version, "one version's: not named")
        XCTAssertEqual(GuideKeys.kept(settings).introSeen, "0.8.0", "seen once on screen")
        XCTAssertNil(opened().shown)
        settings.set("", forKey: GuideKeys.seen)
        XCTAssertGreaterThan(opened().pages.count, 1)
        settings.set("", forKey: GuideKeys.seen)
        settings.set(true, forKey: GuideKeys.never)
        XCTAssertNil(opened().shown, "以后不再显示")
    }

    /// Each page's pictures, light and dark, and no word of what an iPhone has not.
    func testEveryPageHasItsPictures() throws {
        let pages = introVersions().flatMap { versionIntro(version: $0, english: false) }
            + [["PINYIN_CHAIZI"], ["PINYIN_CHAIZI_KEYS"], ["SHUANGPIN_CHAIZI"]].flatMap { guidePages(available: $0 + ["STROKE_FILTER"], english: false) }
        for page in pages {
            for name in [page.picture, page.picture + "_night"] {
                let path = try XCTUnwrap(Bundle.main.path(forResource: name, ofType: "webp"), name)
                XCTAssertNotNil(UIImage(contentsOfFile: path), name)
                XCTAssertLessThanOrEqual(try Data(contentsOf: URL(fileURLWithPath: path)).count, 60 << 10, name)
            }
            for word in ["语音", "手写", "资源包"] { XCTAssertFalse((page.title + page.body).contains(word), page.id) }
        }
    }
}
