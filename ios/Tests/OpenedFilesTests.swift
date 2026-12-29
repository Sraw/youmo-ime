import SwiftUI
import XCTest
@testable import Youmo

@MainActor
final class OpenedFilesTests: XCTestCase {
    private let dir = FileManager.default.temporaryDirectory.appendingPathComponent("opened-\(UUID().uuidString)")

    override func setUpWithError() throws {
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws {
        try FileManager.default.removeItem(at: dir)
    }

    private func kind(_ name: String, _ text: String) throws -> OpenedFile {
        let url = dir.appendingPathComponent(name)
        try Data(text.utf8).write(to: url)
        return OpenedFiles.kind(of: url)
    }

    // @Uat("SP-125", "ST-535", "ST-536", "GD-23")
    func testAFileFromAnotherAppIsToldByItsContentThenItsName() throws {
        XCTAssertEqual(try kind("mine.txt", "<keyboard id=\"a\"/>"), .layout)
        XCTAssertEqual(try kind("mine", "[方案]\n方案名称=甲\n"), .scheme)
        XCTAssertEqual(try kind("a.youmosp", ""), .scheme)
        XCTAssertEqual(try kind("a.theme", ""), .theme)
        XCTAssertEqual(try kind("a.YOUMOPACK", ""), .pack)
        XCTAssertEqual(try kind("a.youmobackup", ""), .backup)
        XCTAssertEqual(try kind("words.txt", "你好\tni hao\n"), .dictionary)
        XCTAssertEqual(try kind("notes.md", "你好"), .other)
    }

    private func until(_ what: String, _ check: () -> Bool) async throws {
        // UIKit ends the app over an alert closed while it still comes up
        for _ in 0..<100 where !check() || moving { try await Task.sleep(nanoseconds: 100_000_000) }
        XCTAssertTrue(check(), "\(what): \(presented)")
    }

    /// What is over the app's first page, from the first page up: an alert by its title and message.
    private var presented: [String] {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        var up = scenes.flatMap(\.windows).first { $0.isKeyWindow }?.rootViewController?.presentedViewController
        var all: [String] = []
        while let v = up {
            all.append((v as? UIAlertController).map { "\($0.title ?? "")|\($0.message ?? "")" } ?? sheet(v))
            up = v.presentedViewController
        }
        return all
    }

    /// An import's question by its title; "sheet" for any other.
    private func sheet(_ v: UIViewController) -> String {
        let title = (v as? UINavigationController)?.topViewController?.navigationItem.title
        if title == "导入布局" { return LayoutModel.shared.opened?.said.title ?? "sheet" }
        return v.children.lazy.map(sheet).first { $0 != "sheet" } ?? "sheet"
    }

    /// The layout's question answered as its buttons do.
    private func answer(_ yes: Bool) throws {
        let layouts = LayoutModel.shared
        let asked = try XCTUnwrap(layouts.opened)
        if yes { layouts.taken = asked }
        layouts.opened = nil
    }

    private func words(_ name: String) throws -> URL {
        let url = dir.appendingPathComponent(name)
        try Data("你好\tni hao\n".utf8).write(to: url)
        return url
    }

    private var moving: Bool {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        var up = scenes.flatMap(\.windows).first { $0.isKeyWindow }?.rootViewController?.presentedViewController
        while let v = up {
            if v.isBeingPresented || v.isBeingDismissed { return true }
            up = v.presentedViewController
        }
        return false
    }

    /// The first page's topmost alert answered by its button [title], as a tap does.
    private func tap(_ title: String) throws {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        var top = scenes.flatMap(\.windows).first { $0.isKeyWindow }?.rootViewController
        while let over = top?.presentedViewController { top = over }
        let alert = try XCTUnwrap(top as? UIAlertController, "\(presented)")
        let button = try XCTUnwrap(alert.actions.first { $0.title == title }, "\(alert.actions.map(\.title))")
        typealias Handler = @convention(block) (UIAlertAction) -> Void
        let handler = (button.value(forKey: "handler") as AnyObject?).map { unsafeBitCast($0, to: Handler.self) }
        alert.dismiss(animated: true) { handler?(button) }
    }

    /// A page's own sheet, or it gone.
    private func share(_ url: URL?) { LayoutModel.shared.exported = url }

    private func pause(_ seconds: Double) async throws { try await Task.sleep(nanoseconds: UInt64(seconds * 1e9)) }

    private func layout(_ file: String, named name: String) throws -> URL {
        let themes = try XCTUnwrap(ProcessInfo.processInfo.environment["YOUMO_THEMES"])
        let text = try String(contentsOfFile: "\(themes)/azerty.layout", encoding: .utf8)
        let was = try XCTUnwrap(text.range(of: " name=\"[^\"]*\"", options: .regularExpression))
        let url = dir.appendingPathComponent(file)
        try Data(text.replacingCharacters(in: was, with: " name=\"\(name)\"").utf8).write(to: url)
        return url
    }

    private let askWords = "拼音词库|您想导入这个词库吗？", askPack = "资源包|您想导入这个资源包吗？"

    /// Another layout of the same id, opened while the first is asked about, is neither saved nor lost.
    // @Uat("ST-536")
    func testWhatIsSavedIsTheLayoutAskedAbout() async throws {
        let (model, layouts) = (OpenedModel.shared, LayoutModel.shared)
        let names = { layouts.cards.filter { $0.own && ["甲", "乙"].contains($0.name) }.map(\.name) }
        try await until("the first page") { presented.isEmpty }
        model.open(try layout("a.layout", named: "甲"), .layout)
        try await until("the first") { presented.first?.hasPrefix("导入布局 甲？") == true }
        model.open(try layout("b.layout", named: "乙"), .layout)
        try await pause(1.5)
        XCTAssertEqual(presented.first?.hasPrefix("导入布局 甲？"), true, "\(presented)")
        try answer(true)
        try await until("saved") { !names().isEmpty }
        XCTAssertEqual(names(), ["甲"])
        // where it is used, asked first
        try await until("used where") { layouts.asking != nil && !presented.isEmpty }
        layouts.asking = nil
        try await until("the second") { presented.first?.hasPrefix("导入布局 乙？") == true }
        try answer(false)
        try await until("answered") { presented.isEmpty }
        XCTAssertEqual(names(), ["甲"])
        for c in layouts.cards where c.own { layouts.delete(c.id) }
        try await until("deleted") { names().isEmpty }
    }

    /// One picked that is read just as the first is said yes to is asked about after it.
    func testALayoutReadAsAnotherIsTakenIsAskedAboutNext() async throws {
        let layouts = LayoutModel.shared
        try await until("the first page") { presented.isEmpty }
        layouts.open(try layout("a.layout", named: "甲"))
        try await until("the first") { presented.first?.hasPrefix("导入布局 甲？") == true }
        layouts.open(try layout("b.layout", named: "乙"))
        try answer(true)
        try await until("used where") { layouts.asking != nil && !presented.isEmpty }
        layouts.asking = nil
        try await until("the second") { presented.first?.hasPrefix("导入布局 乙？") == true }
        try answer(false)
        try await until("answered") { presented.isEmpty }
        for c in layouts.cards where c.own { layouts.delete(c.id) }
        try await until("deleted") { !layouts.cards.contains { $0.own } }
    }

    /// Each is asked about once what is there is gone: another page's sheet, another kind's question.
    // @Uat("ST-372", "WD-49")
    func testAFileOpenedOverAnythingIsAskedAboutAfterIt() async throws {
        let model = OpenedModel.shared
        try await until("the first page") { presented.isEmpty }
        share(try words("shared.txt"))
        try await until("a sheet") { presented.first == "sheet" }
        model.open(try words("a.youmopack"), .pack)
        model.open(try layout("b.layout", named: "乙"), .layout)
        model.open(try words("c.txt"), .dictionary)
        model.open(try words("d.md"), .other)
        try await pause(1)
        XCTAssertEqual(presented.first, "sheet")
        share(nil)
        try await until("the pack") { presented == [askPack] }
        try tap("取消")
        try await until("the layout") { presented.first?.hasPrefix("导入布局 乙？") == true }
        try answer(false)
        try await until("the list") { presented == [askWords] }
        try tap("取消")
        try await until("the last") { presented == ["不是能导入的文件|"] }
        try tap("好")
        try await until("answered") { presented.isEmpty }
        try await pause(1)
        XCTAssertFalse(model.asking)
        XCTAssertEqual(presented, [])
    }

    /// SwiftUI drops a question that comes under a sheet, and may take the sheet with it.
    func testAQuestionASheetKeptBackIsAskedAgain() async throws {
        let model = OpenedModel.shared
        try await until("the first page") { presented.isEmpty }
        model.page = OpenedModel.File(url: try words("a.txt"))
        try await until("a sheet") { presented.first == "sheet" }
        model.pack = OpenedModel.File(url: try words("b.youmopack"))
        try await pause(1)
        model.open(try words("c.md"), .other)
        model.page = nil
        try await until("the pack") { presented == [askPack] }
        try tap("取消")
        try await until("the last") { presented == ["不是能导入的文件|"] }
        try tap("好")
        try await until("answered") { presented.isEmpty }
    }

    /// The first list's import ends with the second's copy left, and the second goes in.
    // @Uat("WD-49")
    func testAListOpenedWhileAnotherGoesInIsImportedToo() async throws {
        let model = OpenedModel.shared
        let inbox = FileManager.default.temporaryDirectory.appendingPathComponent("io.github.sraw.youmo-Inbox")
        try FileManager.default.createDirectory(at: inbox, withIntermediateDirectories: true)
        // words the pack has make no batch
        let given = { (name: String, word: String) throws -> URL in
            let url = inbox.appendingPathComponent(name)
            try Data("\(word)\t10\n".utf8).write(to: url)
            return url
        }
        try packed()
        let which = { self.presented.last?.hasPrefix("并入哪个词库？") == true }
        try await until("the first page") { presented.isEmpty }
        model.open(try given("甲.txt", "莫猴饼\tmo hou bing"), .dictionary)
        try await until("asked") { presented == [askWords] }
        try tap("确定")
        try await until("which", which)
        // the first's import waits for the store
        var held = true
        LearnedWords.inTurn("held") { Thread.sleep(forTimeInterval: 6) } done: { held = false }
        try tap("并入用户词库")
        try await until("going in") { presented == ["sheet"] }
        try await pause(1)
        model.page = nil
        try await until("closed") { presented.isEmpty }
        model.open(try given("乙.txt", "莫猴糕\tmo hou gao"), .dictionary)
        try await until("the second asked") { presented == [askWords] }
        try tap("确定")
        try await until("the second, which", which)
        try await until("the first in") { !held }
        try await pause(2)
        try tap("并入用户词库")
        try await until("going in") { presented == ["sheet"] }
        // its file is read before it waits its turn at the store
        var batches: [WordBatch] = []
        for _ in 0..<20 where !batches.contains(where: { $0.file == "乙.txt" }) {
            try await pause(0.5)
            var listed: Result<[WordBatch], Error>?
            LearnedWords.run({ try $0.importBatches() }) { listed = $0 }
            try await until("listed") { listed != nil }
            batches = try XCTUnwrap(listed).get()
        }
        XCTAssertEqual(presented, ["sheet"], "nothing said to be wrong")
        XCTAssertEqual(Set(batches.map(\.file)).intersection(["甲.txt", "乙.txt"]), ["甲.txt", "乙.txt"])
        for b in batches { LearnedWords.run({ try $0.dropImport(batch: b) }) { _ in } }
        model.page = nil
        try await until("closed") { presented.isEmpty }
        let kept = FileManager.default.temporaryDirectory.appendingPathComponent("opened-words")
        XCTAssertEqual((try? FileManager.default.contentsOfDirectory(atPath: kept.path)) ?? [], [], "the user's words left behind")
    }

    private func packed() throws {
        if Shared.pack.map({ FileManager.default.fileExists(atPath: $0.path) }) != true {
            // an app built without one
            let pack = try XCTUnwrap(ProcessInfo.processInfo.environment["YOUMO_TEST_PACK"])
            addTeardownBlock { _ = PackImport.delete() }
            XCTAssertNil(PackImport.run(from: URL(fileURLWithPath: pack)))
        }
    }

    /// One told to go into the user's words, refused once its page is gone.
    // @Uat("WD-49")
    func testAnImportRefusedAfterItsPageClosedIsTold() async throws {
        try packed()
        let model = OpenedModel.shared
        try await until("the first page") { presented.isEmpty }
        let url = dir.appendingPathComponent("己.txt")
        try Data("莫猴勺\tmo hou shao\t10\n".utf8).write(to: url)
        model.open(url, .dictionary)
        try await until("asked") { presented == [askWords] }
        try tap("确定")
        try await until("which") { presented.last?.hasPrefix("并入哪个词库？") == true }
        LearnedWords.inTurn("held") { Thread.sleep(forTimeInterval: 6) } done: {}
        try tap("并入用户词库")
        try await until("going in") { presented == ["sheet"] && model.importing > 0 }
        // what was read through, gone before its turn
        let tmp = FileManager.default.temporaryDirectory
        let read = try FileManager.default.contentsOfDirectory(at: tmp, includingPropertiesForKeys: nil)
            .filter { $0.lastPathComponent.hasPrefix("words-") }
        XCTAssertFalse(read.isEmpty)
        for f in read { try FileManager.default.removeItem(at: f) }
        model.page = nil
        try await until("told") { presented == ["没导入：文件不见了，再导入一次|"] }
        try tap("好")
        try await until("answered") { presented.isEmpty }
    }

    func testWhatCouldNotBeToldIsToldOnceActive() async throws {
        try await until("the first page") { presented.isEmpty }
        Untold.keep("没导入：甲")
        Untold.keep("没导入：乙")
        XCTAssertEqual(presented, [])
        NotificationCenter.default.post(name: UIApplication.didBecomeActiveNotification, object: nil)
        try await until("told") { presented == ["没导入：甲\n\n没导入：乙|"] }
        try tap("好")
        try await until("answered") { presented.isEmpty }
        // over a page going away
        share(try words("shared.txt"))
        try await until("a sheet") { presented.first == "sheet" }
        share(nil)
        try await pause(0.05)
        tellAnywhere("没导入：丙")
        try await until("told after it") { presented == ["没导入：丙|"] }
        try tap("好")
        try await until("answered") { presented.isEmpty }
    }

    private func bases() async -> [String] {
        guard let dir = BaseDictionariesView.dir else { return [] }
        return await withCheckedContinuation { c in BaseShelf.names(in: dir) { c.resume(returning: $0) } }
    }

    /// A dictionary told to go into the base goes on once its page is closed, from another app's file and from 基础词库 alike.
    // @Uat("WD-14i", "WD-49")
    func testAConfirmedImportIntoTheBaseGoesOnOncePagesClose() async throws {
        let shelf = try XCTUnwrap(BaseDictionariesView.dir)
        let clear = {
            BaseShelf.change(in: shelf, { dir in
                for name in ["丁", "戊"] { _ = try baseDelete(dir: dir, name: name) }
                return nil
            }) { _, _ in }
        }
        clear()
        // gone before the next test: a word the base has makes no batch
        addTeardownBlock {
            clear()
            _ = await self.bases()
        }
        // the import waits behind it, its page closed meanwhile
        let hold = {
            BaseShelf.change(in: shelf, { _ in
                Thread.sleep(forTimeInterval: 5)
                return nil
            }) { _, _ in }
        }
        let given = { (name: String) throws -> URL in
            let url = self.dir.appendingPathComponent(name)
            try Data("莫猴钉\tmo hou ding\t10\n".utf8).write(to: url)
            return url
        }
        let model = OpenedModel.shared
        try await until("the first page") { presented.isEmpty }
        model.open(try given("丁.txt"), .dictionary)
        try await until("asked") { presented == [askWords] }
        try tap("确定")
        try await until("which") { presented.last?.hasPrefix("并入哪个词库？") == true }
        hold()
        try tap("并入基础词库（推荐）")
        try await until("going in") { presented == ["sheet"] && model.importing > 0 }
        model.page = nil
        try await until("closed") { presented.isEmpty }
        XCTAssertGreaterThan(model.importing, 0, "closed before it was done")
        var now = await bases()
        XCTAssertTrue(now.contains("丁"), "\(now)")
        try await until("told done") { model.importing == 0 }
        XCTAssertEqual(presented, [])

        UserDefaults.standard.set(try given("戊.txt").path, forKey: "importBase")
        defer { UserDefaults.standard.removeObject(forKey: "importBase") }
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let first = try XCTUnwrap(scenes.flatMap(\.windows).first { $0.isKeyWindow }?.rootViewController)
        let page = UIHostingController(rootView: NavigationView { BaseDictionariesView() }.navigationViewStyle(.stack))
        first.present(page, animated: true)
        try await until("the page asks") { presented.last?.hasPrefix("并入基础词库|") == true }
        hold()
        try tap("导入词库")
        try await until("answered") { presented == ["sheet"] }
        try await pause(0.5)
        page.dismiss(animated: true)
        try await until("the page closed") { presented.isEmpty }
        now = await bases()
        XCTAssertTrue(now.contains("戊"), "\(now)")
    }

    /// A page closed while its file was read leaves what that wrote: the next start takes it, and no other file.
    func testTheStartTakesWhatWasLeftOfTheWords() throws {
        let tmp = FileManager.default.temporaryDirectory
        let left = tmp.appendingPathComponent("words-\(UUID().uuidString)"), other = dir.appendingPathComponent("words-mine")
        for f in [left, other] { try Data("你好".utf8).write(to: f) }
        XCTAssertEqual(OpenedFiles.readThrough().lastPathComponent.prefix(6), "words-")
        OpenedFiles.dropKept()
        XCTAssertFalse(FileManager.default.fileExists(atPath: left.path))
        XCTAssertTrue(FileManager.default.fileExists(atPath: other.path))
    }

    func testAFileThatDoesNotOpenGoesByItsName() {
        XCTAssertEqual(OpenedFiles.kind(of: dir.appendingPathComponent("gone.theme")), .theme)
        XCTAssertEqual(OpenedFiles.kind(of: dir.appendingPathComponent("gone")), .other)
    }

    /// The inbox is swept as the app goes to the background: a dictionary's questions outlast that.
    func testADictionarysCopyIsTakenOutOfTheInboxAndAnotherAppsFileIsNot() throws {
        let inbox = FileManager.default.temporaryDirectory.appendingPathComponent("io.github.sraw.youmo-Inbox")
        try FileManager.default.createDirectory(at: inbox, withIntermediateDirectories: true)
        let copy = inbox.appendingPathComponent("words.txt")
        try Data("你好".utf8).write(to: copy)
        let kept = OpenedFiles.kept(copy)
        PackImport.sweepInboxes()
        XCTAssertEqual(kept.lastPathComponent, "words.txt")
        XCTAssertEqual(try String(contentsOf: kept, encoding: .utf8), "你好")
        XCTAssertFalse(FileManager.default.fileExists(atPath: copy.path))
        OpenedFiles.drop(kept)
        XCTAssertFalse(FileManager.default.fileExists(atPath: kept.path), "the user's words left behind")
        let elsewhere = URL(fileURLWithPath: "/private/var/mobile/Containers/words.txt")
        XCTAssertEqual(OpenedFiles.kept(elsewhere), elsewhere)
    }
}
