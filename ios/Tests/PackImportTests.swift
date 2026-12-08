import XCTest
@testable import Youmo

/// The pack page's decisions: what it says of the installed pack, which opened files are the system's copies to
/// remove, and that a file which is not a pack is refused with the shelf's reason, nothing installed.
final class PackImportTests: XCTestCase {
    func testInstalledSaysVersionAndSize() {
        let info = PackInfo(version: 3, format: 1, size: 312_400_000)
        XCTAssertEqual(PackImport.describe(.success(info)), "已导入 v3（312 MB）")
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

    func testNotAPackRefused() throws {
        let pack = try XCTUnwrap(Shared.pack)
        let before = FileManager.default.fileExists(atPath: pack.path)
        let junk = FileManager.default.temporaryDirectory.appendingPathComponent("junk.youmopack")
        try Data("not a zip".utf8).write(to: junk)
        defer { try? FileManager.default.removeItem(at: junk) }
        XCTAssertEqual(PackImport.run(from: junk), "导入失败：不是幽默输入法的资源包")
        XCTAssertEqual(FileManager.default.fileExists(atPath: pack.path), before, "the installed pack untouched")
        XCTAssertFalse(FileManager.default.fileExists(atPath: pack.path + ".part"))
    }
}
