import XCTest
@testable import Youmo

/// A disk with no room: the pack import, a backup made, a restore and a theme import each fail saying so, with nothing
/// half written and what was there before left as it was. On sim-test.sh's tiny volume (YOUMO_FULL_VOLUME), whose
/// `filler` is shortened to set up and filled again before the work is tried.
final class LowStorageTests: XCTestCase {
    /// The volume, room made on it by shortening its filler, and filled again until the disk says ENOSPC.
    private struct FullVolume {
        let root: URL
        var filler: URL { root.appendingPathComponent("filler") }

        func room(_ bytes: Int64 = 4 << 20) throws {
            let size = try XCTUnwrap(FileManager.default.attributesOfItem(atPath: filler.path)[.size] as? Int64)
            XCTAssertEqual(truncate(filler.path, max(0, size - bytes)), 0, String(cString: strerror(errno)))
        }

        func fill() {
            let fd = open(filler.path, O_WRONLY | O_APPEND | O_CREAT, 0o644)
            guard fd >= 0 else { return XCTFail("filler: \(String(cString: strerror(errno)))") }
            defer { close(fd) }
            var disk = statfs()
            guard fstatfs(fd, &disk) == 0, UInt64(disk.f_bsize) * disk.f_blocks < 64 << 20 else {
                return XCTFail("not the tiny volume: \(root.path)")
            }
            // ever smaller, to the last byte of the last block
            for size in [1 << 16, 4096, 512, 1] {
                let chunk = [UInt8](repeating: 0, count: size)
                while chunk.withUnsafeBytes({ write(fd, $0.baseAddress, size) }) == size {}
            }
        }
    }

    private var volume: FullVolume!
    private var made: [URL] = []
    private var suites: [String] = []

    override func setUpWithError() throws {
        let env = ProcessInfo.processInfo.environment
        guard let path = env["YOUMO_FULL_VOLUME"], !path.isEmpty else {
            if env["YOUMO_HARNESS_STRICT"] == "1" { throw CocoaError(.fileNoSuchFile) }
            throw XCTSkip("no YOUMO_FULL_VOLUME (sim-test.sh makes one)")
        }
        // never the Mac's own disk: a path with no volume mounted on it is
        let size = try FileManager.default.attributesOfFileSystem(forPath: path)[.systemSize] as? Int64
        guard let size, size < 64 << 20 else { throw CocoaError(.fileWriteVolumeReadOnly) }
        volume = FullVolume(root: URL(fileURLWithPath: path, isDirectory: true))
        // what a test left half done would make room for the next
        volume.fill()
    }

    override func tearDown() {
        made.forEach { try? FileManager.default.removeItem(at: $0) }
        suites.forEach { UserDefaults.standard.removePersistentDomain(forName: $0) }
        volume?.fill()
    }

    /// A directory of the test's own, on the volume ([full]) or where there is room.
    private func dir(_ name: String, full: Bool) throws -> URL {
        let base = full ? volume.root : FileManager.default.temporaryDirectory
        let d = base.appendingPathComponent("\(name)-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        made.append(d)
        return d
    }

    private func listed(_ d: URL) -> [String] {
        (FileManager.default.enumerator(atPath: d.path)?.allObjects as? [String] ?? []).sorted()
    }

    /// The simulator's processes write to the mount at all: else every test below would pass for the wrong reason.
    func testTheVolumeIsWritableAndThenFull() throws {
        try volume.room()
        let d = try dir("probe", full: true)
        XCTAssertNoThrow(try Data(count: 100_000).write(to: d.appendingPathComponent("room")))
        volume.fill()
        XCTAssertThrowsError(try Data(count: 100_000).write(to: d.appendingPathComponent("more"))) { e in
            XCTAssertEqual((e as NSError).code, NSFileWriteOutOfSpaceError, "\(e)")
        }
    }

    func testAPackWithNoRoomLeavesTheOldOneByteForByte() throws {
        try volume.room()
        let group = try dir("group", full: true)
        Shared.testContainer = group
        Shared.testBundledPack = nil
        addTeardownBlock {
            Shared.testContainer = nil
            Shared.resetForTests()
        }
        let old = try TestPack.make(version: 5)
        let installed = group.appendingPathComponent("text.youmopack")
        try old.write(to: installed)
        let picked = try dir("picked", full: false).appendingPathComponent("text.youmopack")
        try TestPack.make(version: 90_000).write(to: picked)
        volume.fill()

        XCTAssertEqual(PackImport.run(from: picked), "导入失败：空间不够")
        XCTAssertEqual(try Data(contentsOf: installed), old, "the old pack as it was")
        XCTAssertEqual(listed(group), ["text.youmopack"], "no .part left")
    }

    private struct Phone {
        let dir: URL
        let settings: UserDefaults

        func restores() throws -> Restores {
            try Restores(dir: dir, settings: settings, launch: Restores.random(), wait: 0, wantStore: {}, pack: { nil })
        }
    }

    private func phone(_ name: String, full: Bool) throws -> Phone {
        let suite = "low-storage-\(name)"
        suites.append(suite)
        UserDefaults.standard.removePersistentDomain(forName: suite)
        return Phone(dir: try dir(name, full: full), settings: try XCTUnwrap(UserDefaults(suiteName: suite)))
    }

    func testABackupWithNoRoomSaysSoAndLeavesNoPart() throws {
        let p = try phone("mine", full: false)
        p.settings.set(false, forKey: "Prediction")
        try WordText.phrases.write("dz,1=北京\n", in: p.dir)
        try volume.room()
        let out = try dir("out", full: true)
        volume.fill()

        XCTAssertThrowsError(try p.restores().export(to: out.appendingPathComponent("all.youmobackup"))) { e in
            XCTAssertEqual(BackupTexts.notExported(e), "没有备份：iPhone 剩余空间不够", "\(e)")
        }
        XCTAssertEqual(listed(out), [], "nothing half written")
    }

    func testARestoreWithNoRoomChangesNothing() throws {
        let from = try phone("from", full: false)
        from.settings.set(false, forKey: "Prediction")
        from.settings.set(450, forKey: "keyboard_long_press_delay")
        try WordText.phrases.write("dz,1=北京\n", in: from.dir)
        let file = try dir("file", full: false).appendingPathComponent("all.youmobackup")
        _ = try from.restores().export(to: file)

        try volume.room()
        let p = try phone("mine", full: true)
        p.settings.set(true, forKey: "Prediction")
        try WordText.phrases.write("mine,1=我的\n", in: p.dir)
        let r = try p.restores()
        let before = listed(p.dir)
        volume.fill()

        XCTAssertThrowsError(try r.restore(r.inspect(file).id)) { e in
            XCTAssertTrue(BackupTexts.failed(e).contains("空间不够"), BackupTexts.failed(e))
        }
        XCTAssertNil(r.pending, "nothing left to finish")
        XCTAssertEqual(p.settings.object(forKey: "Prediction") as? Bool, true)
        XCTAssertNil(p.settings.object(forKey: "keyboard_long_press_delay"))
        XCTAssertEqual(try WordText.phrases.read(in: p.dir), "mine,1=我的\n")
        XCTAssertEqual(listed(p.dir), before, "nothing staged left")
    }

    func testAThemeWithNoRoomIsNotListed() throws {
        let made = try dir("made", full: false)
        let at = made.appendingPathComponent("themes/mint")
        try FileManager.default.createDirectory(at: at, withIntermediateDirectories: true)
        var text = try XCTUnwrap(builtInThemeText(id: "pixel"))
        let named = try XCTUnwrap(text.range(of: "name=\"[^\"]*\"", options: .regularExpression))
        text.replaceSubrange(named, with: "name=\"mint\"")
        try text.write(to: at.appendingPathComponent("theme.xml"), atomically: true, encoding: .utf8)
        let file = made.appendingPathComponent("mint.theme")
        try Themes(home: made.path).export(id: "mint", out: file.path)

        try volume.room()
        let home = try dir("home", full: true)
        let suite = "low-storage-themes"
        suites.append(suite)
        let themes = Themes(home: home.path)
        let m = ThemeModel(themes: themes, settings: try XCTUnwrap(UserDefaults(suiteName: suite)))
        let before = listed(home)
        volume.fill()

        m.open(file)
        let asked = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in m.opened != nil || m.message != nil }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [asked], timeout: 20), .completed)
        if m.opened != nil { m.place() }
        let done = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in !m.reading && m.message != nil }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [done], timeout: 20), .completed, "\(m.message ?? "no message")")
        XCTAssertTrue(m.message?.contains("空间不够") == true, m.message ?? "")
        XCTAssertEqual(try themes.list().map(\.name), [])
        XCTAssertEqual(listed(home), before, "nothing half written")
    }
}
