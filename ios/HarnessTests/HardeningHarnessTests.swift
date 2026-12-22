import UIKit
import XCTest

/// What a device does to the keyboard that a clean close never shows: the process killed, the disk full.
final class HardeningHarnessTests: HarnessCase {
    private func waitFirst(_ text: String) {
        let there = Expect(predicate: NSPredicate(format: "label == %@", text), object: app.buttons["cand-0"])
        XCTAssertEqual(waiter([there], timeout: 5), .completed, "first: \(app.buttons["cand-0"].label), not \(text)")
    }

    // 莫猴, in no dictionary: picked apart once, then offered whole (test4Learning's)
    private func learnMohou() {
        for time in 0..<2 {
            type("mohou")
            if time == 1 {
                XCTAssertTrue(candidate("莫猴").waitForExistence(timeout: 5), "the first commit learned")
                candidate("莫猴").tap()
                continue
            }
            XCTAssertTrue(candidate("莫").waitForExistence(timeout: 5), app.debugDescription)
            candidate("莫").tap()
            XCTAssertTrue(candidate("猴").waitForExistence(timeout: 5), app.debugDescription)
            candidate("猴").tap()
        }
        XCTAssertTrue(fieldText().hasSuffix("莫猴莫猴"), fieldText())
    }

    private var learnLog: URL { h.home.appendingPathComponent("engine/learn.log") }

    /// A new word committed, then the process killed with the keyboard up (no hide, no close): it is in learn.log and
    /// first for its letters in the next process.
    func testANewWordOutlivesAKill() throws {
        try launch()
        let before = (try? Data(contentsOf: learnLog))?.count ?? 0
        learnMohou()
        try h.killed()
        XCTAssertGreaterThan((try? Data(contentsOf: learnLog))?.count ?? 0, before, "learn.log")
        h.show()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), app.debugDescription)
        type("mohou")
        waitFirst("莫猴")
    }

    /// Killed with letters on the bar: the next process starts with an empty bar and types on.
    func testAKillWhileComposingLeavesAnEmptyBar() throws {
        try launch()
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
        try h.killed()
        h.show()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), app.debugDescription)
        let bar = app.staticTexts["preedit"]
        XCTAssertTrue(!bar.exists || bar.label.isEmpty, "left on the bar: \(bar.exists ? bar.label : "")")
        type("shijie")
        XCTAssertTrue(candidate("世界").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        XCTAssertTrue(fieldText().hasSuffix("世界"), fieldText())
        XCTAssertFalse(fieldText().contains("你好"), fieldText())
    }

    /// Killed at once on HIGH, the large model still loading where the build has one: the next process types.
    func testAKillWhileTheLargeModelLoads() throws {
        try launch(level: "HIGH")
        print("killed with \(largeModels()) large model(s) loaded")
        try h.killed()
        h.show()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), app.debugDescription)
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 10), app.debugDescription)
        app.buttons["key-space"].tap()
        XCTAssertEqual(fieldText(), "你好")
    }

    /// Learning with the container's disk full: no crash, typing goes on, and what was learned before is left whole and
    /// still read once there is room again.
    func testLearningOnAFullDiskKeepsWhatWasLearned() throws {
        let given = ProcessInfo.processInfo.environment["YOUMO_FULL_VOLUME"] ?? ""
        guard !given.isEmpty else { throw KeyboardHarness.missing("no YOUMO_FULL_VOLUME: sim-test.sh gives a full volume") }
        let volume = FullVolume(URL(fileURLWithPath: given, isDirectory: true))
        try launch()
        learnMohou()
        h.hide()
        let learned = try Data(contentsOf: learnLog)

        // the container moved onto the volume, the pack read where it is (no link across volumes)
        try volume.makeRoom()
        let home = volume.root.appendingPathComponent("harness-\(UUID().uuidString)", isDirectory: true)
        let was = Shared.testContainer
        defer {
            Shared.testContainer = was
            try? FileManager.default.removeItem(at: home)
            volume.fill()
        }
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        for name in try FileManager.default.contentsOfDirectory(atPath: h.home.path) where name != "text.youmopack" {
            try FileManager.default.copyItem(at: h.home.appendingPathComponent(name), to: home.appendingPathComponent(name))
        }
        volume.fill()
        let pack = URL(fileURLWithPath: ProcessInfo.processInfo.environment["YOUMO_TEST_PACK"] ?? "")
        func newProcess() {
            h.resetProcess()
            Shared.testContainer = home
            Shared.testBundledPack = pack
            h.show()
        }
        newProcess()
        XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), app.debugDescription)
        type("shijie")
        XCTAssertTrue(candidate("世界").waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["key-space"].tap()
        XCTAssertTrue(fieldText().hasSuffix("世界"), fieldText())
        let said = app.staticTexts["notice"]
        print("on a full disk the keyboard says: \(said.exists ? said.label : "(nothing)")")
        h.hide()
        let log = home.appendingPathComponent("engine/learn.log")
        XCTAssertTrue(try Data(contentsOf: log).starts(with: learned), "learn.log damaged")

        try volume.makeRoom()
        newProcess()
        type("mohou")
        waitFirst("莫猴")
        h.hide()
    }
}

/// A volume sim-test.sh left full but for a file `filler` in its root: room made by emptying it, filled again by
/// writing it till the disk refuses.
struct FullVolume {
    let root: URL
    private var filler: String { root.appendingPathComponent("filler").path }

    init(_ root: URL) { self.root = root }

    func makeRoom() throws {
        guard truncate(filler, 0) == 0 else { throw KeyboardHarness.missing("no \(filler) to make room with: \(errno)") }
    }

    func fill() {
        let fd = open(filler, O_WRONLY | O_CREAT | O_APPEND, 0o644)
        guard fd >= 0 else { return }
        defer { close(fd) }
        // never the Mac's own disk: the volume may not have been mounted, or be gone by now
        var disk = statfs()
        guard fstatfs(fd, &disk) == 0, UInt64(disk.f_bsize) * disk.f_blocks < 64 << 20 else {
            return XCTFail("not the tiny volume: \(root.path)")
        }
        let zeros = [UInt8](repeating: 0, count: 1 << 20)
        for size in [1 << 20, 4096, 512, 1] {
            while write(fd, zeros, size) > 0 {}
        }
    }
}

/// Each read of the general pasteboard's content while one is counting (changeCount and its types are no read of it):
/// its getters swapped for counting ones, once for the process.
final class PasteboardReads {
    private static var counting: PasteboardReads?
    private static let lock = NSLock()
    private var reads: [String] = []

    var seen: [String] { Self.lock.withLock { reads } }

    private static let swapped: Void = {
        let cls: AnyClass = object_getClass(UIPasteboard.general) ?? UIPasteboard.self
        typealias Get = @convention(c) (AnyObject, Selector) -> AnyObject?
        for name in ["string", "strings", "URL", "URLs", "image", "images", "color", "colors", "items", "itemProviders"] {
            let sel = NSSelectorFromString(name)
            guard let m = class_getInstanceMethod(cls, sel) else { continue }
            let old = unsafeBitCast(method_getImplementation(m), to: Get.self)
            let new: @convention(block) (AnyObject) -> AnyObject? = { me in
                PasteboardReads.note(name)
                return old(me, sel)
            }
            method_setImplementation(m, imp_implementationWithBlock(new))
        }
        typealias Typed = @convention(c) (AnyObject, Selector, NSString) -> AnyObject?
        for name in ["dataForPasteboardType:", "valueForPasteboardType:"] {
            let sel = NSSelectorFromString(name)
            guard let m = class_getInstanceMethod(cls, sel) else { continue }
            let old = unsafeBitCast(method_getImplementation(m), to: Typed.self)
            let new: @convention(block) (AnyObject, NSString) -> AnyObject? = { me, type in
                PasteboardReads.note(name)
                return old(me, sel, type)
            }
            method_setImplementation(m, imp_implementationWithBlock(new))
        }
    }()

    private static func note(_ name: String) {
        lock.withLock { counting?.reads.append(name) }
    }

    /// Counting from now; a read of its own counted first, so a spy that sees nothing cannot pass.
    init() throws {
        _ = Self.swapped
        Self.lock.withLock { Self.counting = self }
        _ = UIPasteboard.general.string
        guard seen.contains("string") else {
            stop()
            throw KeyboardHarness.Missing(what: "the pasteboard's reads are not counted")
        }
        Self.lock.withLock { reads = [] }
    }

    func stop() {
        Self.lock.withLock { if Self.counting === self { Self.counting = nil } }
    }
}
