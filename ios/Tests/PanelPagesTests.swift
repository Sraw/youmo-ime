import XCTest
@testable import Youmo

final class PanelPagesTests: XCTestCase {
    // the App Group is the keyboard's and the UI tests' too: what a test changes there is put back
    private func keepingSettings(_ keys: [String]) {
        let was = keys.map { Shared.settings?.object(forKey: $0) }
        addTeardownBlock {
            for (k, v) in zip(keys, was) { Shared.settings?.set(v, forKey: k) }
        }
    }

    private func keepingClipboard() throws {
        let here = try XCTUnwrap(Shared.container?.appendingPathComponent("clipboard"))
        let aside = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let had = (try? FileManager.default.copyItem(at: here, to: aside)) != nil
        addTeardownBlock {
            try? FileManager.default.removeItem(at: here)
            if had { try? FileManager.default.moveItem(at: aside, to: here) }
            ClipStore.keepHere(here)
        }
    }

    private func phrase(_ key: String, _ content: String, folder: String = "") -> QuickPhrase {
        QuickPhrase(key: key, content: content, note: "", folder: folder)
    }

    func testTheShelvesAndTheSearch() {
        let list = QuickPhraseList(entries: [phrase("dz", "家"), phrase("", "没有", folder: "工作"), phrase("Yx", "a@B.c", folder: "工作")],
                                   folders: ["工作"], off: [])
        XCTAssertEqual(PhraseShelf.all.shows(list, "").count, 3)
        XCTAssertEqual(PhraseShelf.unfiled.shows(list, "").map(\.key), ["dz"])
        XCTAssertEqual(PhraseShelf.folder("工作").shows(list, " B.C ").map(\.key), ["Yx"])
        XCTAssertEqual(PhraseShelf.keyless.shows(list, "").map(\.content), ["没有"])
        XCTAssertEqual(PhraseShelf.folder("没了").kept(in: list), .all)
        XCTAssertEqual(PhraseShelf.keyless.kept(in: list), .keyless)
    }

    func testAPhraseOnDiskIsAndroidsFile() throws {
        let host = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: host) }
        let phrases = QuickPhrases(host: host.path)
        XCTAssertTrue(try phrases.put(old: nil, phrase: phrase("dz", "一\n二"), now: 1))
        XCTAssertFalse(try phrases.put(old: nil, phrase: phrase("dz", "一\n二"), now: 2))
        let mine = host.appendingPathComponent("data/quickphrase.d/mine.mb")
        XCTAssertTrue(try String(contentsOf: mine, encoding: .utf8).hasPrefix("#youmo-quickphrase-v2\n"))
        try phrases.setBuiltIn(name: "latex.mb", on: false)
        XCTAssertEqual(try phrases.list().off, ["latex.mb"])
    }

    func testTheClipboardStaysOutOfBackupsAlsoInANewDirectory() throws {
        try keepingClipboard()
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        func out() throws -> Bool? {
            try URL(fileURLWithPath: dir.path).resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup
        }
        ClipStore.keepHere(dir)
        XCTAssertEqual(try out(), true)
        XCTAssertTrue(try Clips(dir: dir.path).add(text: "a", now: 1, limit: 9))
        XCTAssertEqual(try out(), true, "its file replaced")
        try FileManager.default.removeItem(at: dir)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        XCTAssertEqual(try out(), false)
        ClipStore.keepHere(dir)
        XCTAssertEqual(try out(), true)
        let here = try XCTUnwrap(Shared.container?.appendingPathComponent("clipboard"))
        _ = ClipStore.clips
        try? FileManager.default.removeItem(at: here)
        try ClipStore.change { try FileManager.default.createDirectory(at: here, withIntermediateDirectories: true) }
        XCTAssertEqual(try URL(fileURLWithPath: here.path).resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup, true,
                       "made anew by a change")
    }

    func testRestoredFavouritesComeInWithTheNextUse() throws {
        try keepingClipboard()
        let dir = try XCTUnwrap(Shared.container?.appendingPathComponent("clipboard"))
        let clips = try XCTUnwrap(ClipStore.clips)
        try ClipStore.change { try clips.clear(now: 1) }
        let items = [["text": "back", "time": 1], ["text": String(repeating: "x", count: 100_001), "time": 2]]
        let waiting = dir.appendingPathComponent("favorites-to-merge.json")
        try JSONSerialization.data(withJSONObject: ["v": 1, "items": items]).write(to: waiting)
        XCTAssertEqual(try ClipStore.clips?.list(favorites: true).map(\.shown), ["back"])
        XCTAssertFalse(FileManager.default.fileExists(atPath: waiting.path))
        XCTAssertEqual(try clips.leftOut(), 1)
        try ClipStore.change { try clips.clear(now: 2) }
    }

    func testNothingIsWrittenUnlessTheProcessIsKeptFromSuspension() {
        var ran = 0
        let refusals: [ClipStore.Activity] = [{ $0(true) }, { _ in }]
        for refused in refusals { XCTAssertThrowsError(try ClipStore.change(by: refused) { ran += 1 }) }
        XCTAssertEqual(ran, 0)
        // the block late: it finds the change over, and ends
        var late: ((Bool) -> Void)?
        XCTAssertThrowsError(try ClipStore.change(by: { late = $0 }) { ran += 1 })
        late?(false)
        XCTAssertNoThrow(try ClipStore.change { ran += 1 })
        XCTAssertEqual(ran, 1)
    }

    func testWhatWasCopiedWithTheHistoryOffIsNotNew() {
        keepingSettings([ClipSettings.onKey, "clipboard.seen"])
        PasteMarks.seen = nil
        ClipSettings.turn(on: false)
        XCTAssertNil(PasteMarks.seen)
        ClipSettings.turn(on: true)
        XCTAssertEqual(PasteMarks.seen, UIPasteboard.general.changeCount)
        Shared.settings?.set([7, 0], forKey: "clipboard.seen")
        XCTAssertNil(PasteMarks.seen, "counted before a restart")
        XCTAssertFalse(PasteMarks.session.isEmpty)
        Shared.settings?.set([7, PasteMarks.session], forKey: "clipboard.seen")
        XCTAssertEqual(PasteMarks.seen, 7, "the same boot, whatever the clock says")
        Shared.settings?.set([7, "another boot"], forKey: "clipboard.seen")
        XCTAssertNil(PasteMarks.seen, "counted before a restart")
    }

    func testTheClipboardsSettings() throws {
        let name = "PanelPagesTests"
        let settings = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { settings.removePersistentDomain(forName: name) }
        XCTAssertEqual(ClipSettings(settings).limit, 10)
        XCTAssertTrue(ClipSettings(settings).keeps)
        settings.set(Int.max, forKey: ClipSettings.limitKey)
        XCTAssertEqual(ClipSettings(settings).limit, ClipSettings.unlimited)
        settings.set(-3, forKey: ClipSettings.limitKey)
        XCTAssertFalse(ClipSettings(settings).keeps)
    }
}
