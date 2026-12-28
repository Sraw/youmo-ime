import XCTest
@testable import Youmo

/// The pack page's decisions: what it says of the installed pack, which opened files are the system's copies to
/// remove, and that a file which is not a pack is refused with the shelf's reason, nothing installed.
final class PackImportTests: XCTestCase {
    // @Uat("ST-63")
    func testInstalledSaysVersionAndSize() {
        let info = PackInfo(version: 3, format: 1, size: 312_400_000)
        XCTAssertEqual(PackImport.describe(.success(info)), "已导入 v3（312 MB）")
        XCTAssertEqual(PackImport.describe(.success(info), bundled: true), "自带 v3（312 MB）")
    }

    func testUnusableSaysWhy() {
        let e = TypingError.Failed(message: "签名不对：不是幽默输入法发布的包")
        XCTAssertEqual(PackImport.describe(.failure(e)), "文字包不能用（签名不对：不是幽默输入法发布的包），请重新导入")
    }

    /// A device spells the same container /var/mobile/… and /private/var/mobile/…; a scene's app gets its copy in
    /// tmp/<bundle id>-Inbox.
    func testSystemCopiesHoweverSpelled() {
        let app = "/var/mobile/Containers/Data/Application/A1"
        let copy = { (path: String, home: String) in
            PackImport.isSystemCopy(URL(fileURLWithPath: path), home: URL(fileURLWithPath: home))
        }
        XCTAssertTrue(copy("/private\(app)/Documents/Inbox/text.youmopack", app))
        XCTAssertTrue(copy("\(app)/Documents/Inbox/text-1.youmopack", "/private\(app)"))
        XCTAssertTrue(copy("/private\(app)/tmp/io.github.sraw.youmo-Inbox/text.youmopack", app))
        XCTAssertTrue(copy("\(app)/Documents/../tmp/x-Inbox/text.youmopack", app))
        XCTAssertFalse(copy("/private/var/mobile/Library/Mobile Documents/x/text.youmopack", app))
        XCTAssertFalse(copy("/private\(app)0/Documents/Inbox/text.youmopack", app), "another app's container")
    }

    func testSystemCopyInThisContainer() throws {
        let home = URL(fileURLWithPath: NSHomeDirectory())
        let docs = try XCTUnwrap(FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first)
        XCTAssertTrue(PackImport.isSystemCopy(docs.appendingPathComponent("Inbox/text.youmopack"), home: home))
        let tmp = FileManager.default.temporaryDirectory.appendingPathComponent("io.github.sraw.youmo-Inbox/t.youmopack")
        XCTAssertTrue(PackImport.isSystemCopy(tmp, home: home))
    }

    /// Nothing of the app's own comes to onOpenURL from inside its container, so what does is the system's copy.
    func testAppLendsNoFiles() {
        XCTAssertNotEqual(Bundle.main.object(forInfoDictionaryKey: "UIFileSharingEnabled") as? Bool, true)
        XCTAssertEqual(Bundle.main.object(forInfoDictionaryKey: "LSSupportsOpeningDocumentsInPlace") as? Bool, false)
    }

    func testSweepEmptiesInboxesOnly() throws {
        let fm = FileManager.default
        let inbox = fm.temporaryDirectory.appendingPathComponent("io.github.sraw.youmo-Inbox")
        let left = inbox.appendingPathComponent("text.youmopack")
        let other = fm.temporaryDirectory.appendingPathComponent("kept.youmopack")
        try fm.createDirectory(at: inbox, withIntermediateDirectories: true)
        try Data("x".utf8).write(to: left)
        try Data("x".utf8).write(to: other)
        defer { try? fm.removeItem(at: other) }
        PackImport.sweepInboxes()
        XCTAssertFalse(fm.fileExists(atPath: left.path))
        XCTAssertTrue(fm.fileExists(atPath: other.path))
    }

    // MARK: the app's own pack and an imported one

    /// The App Group and the app's own pack, ours for the test.
    private func packs(own: Int, imported: Data?) throws -> (dir: URL, imported: URL) {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("packs-\(UUID().uuidString)", isDirectory: true)
        let group = dir.appendingPathComponent("group", isDirectory: true)
        try FileManager.default.createDirectory(at: group, withIntermediateDirectories: true)
        Shared.testContainer = group
        Shared.testBundledPack = dir.appendingPathComponent("own.youmopack")
        try TestPack.make(version: own).write(to: Shared.testBundledPack!)
        let at = group.appendingPathComponent("text.youmopack")
        try imported?.write(to: at)
        addTeardownBlock {
            Shared.testContainer = nil
            Shared.resetForTests()
            try? FileManager.default.removeItem(at: dir)
        }
        return (dir, at)
    }

    func testNewerImportedPackWins() throws {
        let p = try packs(own: 3, imported: nil)
        XCTAssertEqual(Shared.pack, Shared.bundledPack, "nothing imported")
        for (version, format, wins) in [(4, 1, true), (3, 1, false), (2, 1, false), (9, 99, false), (9, 0, false)] {
            try TestPack.make(version: version, format: format).write(to: p.imported)
            XCTAssertEqual(Shared.pack, wins ? p.imported : Shared.bundledPack, "v\(version), format \(format)")
        }
        try TestPack.make(version: 4).write(to: p.imported)
        Shared.testBundledPack = p.dir.appendingPathComponent("own.youmopack")
        XCTAssertTrue(Shared.passOver(p.imported, Shared.stamp(p.imported)), "it did not open")
        XCTAssertEqual(Shared.pack, Shared.bundledPack)
        XCTAssertTrue(PackImport.status().hasSuffix("导入的打不开，没有用它"), PackImport.status())
        let own = try XCTUnwrap(Shared.bundledPack)
        XCTAssertFalse(Shared.passOver(own, Shared.stamp(own)), "the app's own has none to take its place")
        // imported again
        try TestPack.make(version: 5).write(to: p.imported, options: .atomic)
        XCTAssertEqual(Shared.pack, p.imported)
    }

    /// One imported between the old one's failing to open and its being judged: the new one is opened, not passed over.
    func testAPackImportedMeanwhileIsNotPassedOver() throws {
        let p = try packs(own: 3, imported: TestPack.make(version: 4))
        let failed = Shared.stamp(p.imported)
        try TestPack.make(version: 5).write(to: p.imported, options: .atomic)
        // as the keyboard asks, then the app
        XCTAssertTrue(Shared.passOver(p.imported, failed))
        XCTAssertEqual(Shared.pack, p.imported)
        try TestPack.real(at: p.imported)
        XCTAssertTrue(PackImport.gaveWay(p.imported, failed), "tried again")
        XCTAssertNil(Shared.brokenPack)
        XCTAssertFalse(PackImport.gaveWay(p.imported, Shared.stamp(p.imported)), "it opens: not the pack's doing")
        Shared.testBundledPack = nil
        XCTAssertTrue(Shared.passOver(p.imported, failed), "with none of the app's own too")
    }

    func testImportedPackRemovedOnceUseless() throws {
        // [gone]: caught up with, or no longer read; a newer one, and one for a newer app, stay
        for (version, format, gone) in [(4, 1, false), (3, 1, true), (2, 1, true), (9, 0, true), (9, 99, false)] {
            let p = try packs(own: 3, imported: TestPack.make(version: version, format: format))
            PackImport.dropSuperseded(opens: { _ in false })
            XCTAssertTrue(PackImport.imported, "kept where the app's own does not open")
            PackImport.dropSuperseded(opens: { $0 == Shared.bundledPack })
            XCTAssertEqual(PackImport.imported, !gone, "v\(version), format \(format) at \(p.imported.path)")
        }
        _ = try packs(own: 3, imported: TestPack.make(version: 9, signed: false))
        PackImport.dropSuperseded(opens: { _ in true })
        XCTAssertFalse(PackImport.imported, "of a key no longer trusted")
        XCTAssertFalse(PackImport.opens(try XCTUnwrap(Shared.bundledPack)), "a pack of nothing")
    }

    /// Words that cannot be kept are not the pack's doing: it stays in use, and the reason is the words' own.
    func testAGoodPackIsKeptWhereTheWordsDoNotOpen() throws {
        let p = try packs(own: 1, imported: nil)
        try TestPack.real(at: p.imported)
        let words = try XCTUnwrap(Shared.container).appendingPathComponent("engine", isDirectory: true)
        try FileManager.default.createDirectory(at: words, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o555])
        let said = expectation(description: "done")
        LearnedWords.run({ try $0.learnedWords().count }) { r in
            guard case .failure(let e) = r else { return XCTFail("opened on words not written") }
            XCTAssertEqual(LearnedWords.describe(e), "词库现在打不开：腾出空间，再试一次")
            said.fulfill()
        }
        wait(for: [said], timeout: 30)
        XCTAssertEqual(Shared.pack, p.imported)
        XCTAssertNil(Shared.brokenPack)
    }

    /// A learning record that does not read, set aside as a word page opens it: the page's to say, as no later engine
    /// finds it again.
    // @Uat("WD-47")
    func testLearningSetAsideIsToldOnThePages() throws {
        let p = try packs(own: 1, imported: nil)
        try TestPack.real(at: p.imported)
        let words = try XCTUnwrap(Shared.container).appendingPathComponent("engine", isDirectory: true)
        try FileManager.default.createDirectory(at: words, withIntermediateDirectories: true)
        try Data(repeating: 0x5a, count: 400).write(to: words.appendingPathComponent("learn.log"))
        KeptAside.shared.found = false
        addTeardownBlock { KeptAside.shared.found = false }
        let said = expectation(description: "done")
        LearnedWords.run({ try $0.learnedWords().count }) { _ in said.fulfill() }
        wait(for: [said], timeout: 30)
        XCTAssertTrue(KeptAside.shared.found)
    }

    /// The app finds it out for itself as it starts, and reads the app's own in all its pages.
    func testABrokenPackGivesWayInTheApp() throws {
        let p = try packs(own: 1, imported: TestPack.make(version: 99_999))
        try TestPack.real(at: try XCTUnwrap(Shared.testBundledPack))
        let pages: [(@escaping (Result<Int, Error>) -> Void) -> Void] = [
            { done in LearnedWords.run({ try $0.learnedWords().count }, done: done) },
            { done in LearnedWords.dictionary({ _ in 0 }, done: done) },
            { done in LearnedWords.inTurn("look", { PackImport.look(); return .success(0) }, done: done) },
        ]
        for (i, page) in pages.enumerated() {
            // written anew: not passed over yet
            try TestPack.make(version: 99_999).write(to: p.imported, options: .atomic)
            XCTAssertEqual(Shared.pack, p.imported, "\(i)")
            let said = expectation(description: "done")
            page { r in
                if case .failure(let e) = r { XCTFail("\(i): \(e)") }
                said.fulfill()
            }
            wait(for: [said], timeout: 30)
            XCTAssertEqual(Shared.pack, Shared.bundledPack, "\(i)")
            XCTAssertTrue(PackImport.status().hasSuffix("导入的打不开，没有用它"), PackImport.status())
            XCTAssertTrue(PackImport.imported, "the user's to delete")
        }
    }

    // @Uat("ST-63")
    func testImportNotNewerRefused() throws {
        let p = try packs(own: 3, imported: nil)
        let picked = p.dir.appendingPathComponent("picked.youmopack")
        // cut too: told by its head, before it is read through
        for (version, compressed, cut) in [(2, false, false), (3, false, false), (2, true, false), (3, true, true)] {
            try TestPack.make(version: version, compressed: compressed, cut: cut).write(to: picked)
            XCTAssertEqual(PackImport.run(from: picked), "导入失败：App 自带的文字包（v3）不比它旧，不用导入")
            XCTAssertTrue(FileManager.default.fileExists(atPath: picked.path), "the user's file is left")
        }
        XCTAssertFalse(PackImport.imported)
        XCTAssertFalse(FileManager.default.fileExists(atPath: p.imported.path + ".part"))
    }

    // @Uat("ST-63")
    func testACutOffPackSaysToDownloadItAgain() throws {
        let p = try packs(own: 3, imported: nil)
        let picked = p.dir.appendingPathComponent("picked.youmopack")
        for compressed in [false, true] {
            try TestPack.make(version: 4, compressed: compressed, cut: true).write(to: picked)
            XCTAssertEqual(PackImport.run(from: picked), "导入失败：包里的文件坏了（engine/pinyin.data），请重新下载", "\(compressed)")
            XCTAssertFalse(PackImport.imported)
            XCTAssertFalse(FileManager.default.fileExists(atPath: p.imported.path + ".part"))
        }
    }

    // @Uat("ST-63")
    func testNotAPackRefused() throws {
        let pack = try XCTUnwrap(Shared.pack)
        let before = FileManager.default.fileExists(atPath: pack.path)
        let junk = FileManager.default.temporaryDirectory.appendingPathComponent("junk.youmopack")
        try Data("not a zip".utf8).write(to: junk)
        defer { try? FileManager.default.removeItem(at: junk) }
        XCTAssertEqual(PackImport.run(from: junk), "导入失败：不是幽默输入法的资源包")
        XCTAssertTrue(FileManager.default.fileExists(atPath: junk.path), "the user's file is left")
        XCTAssertEqual(FileManager.default.fileExists(atPath: pack.path), before, "the installed pack untouched")
        XCTAssertFalse(FileManager.default.fileExists(atPath: pack.path + ".part"))
    }
}
