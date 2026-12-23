import XCTest

/// Which files are loaded, and when: nothing is played aloud.
final class ThemeSoundsTests: XCTestCase {
    private final class Theme {}
    private var dir: URL!
    private let sounds = ThemeSounds()

    override func setUpWithError() throws {
        dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    }

    override func tearDown() { try? FileManager.default.removeItem(at: dir) }

    // 10 ms of silence
    private func wav(_ name: String) throws -> String {
        var d = Data()
        func le(_ v: UInt32, _ n: Int) { for i in 0..<n { d.append(UInt8(truncatingIfNeeded: v >> (8 * UInt32(i)))) } }
        d.append(contentsOf: "RIFF".utf8); le(36 + 160, 4)
        d.append(contentsOf: "WAVEfmt ".utf8); le(16, 4); le(1, 2); le(1, 2); le(8000, 4); le(16000, 4); le(2, 2); le(16, 2)
        d.append(contentsOf: "data".utf8); le(160, 4); d.append(Data(count: 160))
        let url = dir.appendingPathComponent(name)
        try d.write(to: url)
        return url.path
    }

    private func file(_ key: String, _ path: String, ok: Bool = true) -> ThemeSounds.File { .init(key: key, path: path, ok: ok) }

    private func use(_ t: AnyObject, _ read: @escaping () -> [ThemeSounds.File]) { sounds.use(t) { read } }

    private func wait(_ what: String, _ until: @escaping () -> Bool) {
        wait(for: [expectation(for: NSPredicate { _, _ in until() }, evaluatedWith: nil)], timeout: 10)
        XCTAssertTrue(until(), what)
    }

    // the loads asked for so far are done
    private func settle() {
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
    }

    func testItsFilesAreReadOffTheMainThreadAndComeTogether() throws {
        let (letter, own, bad) = (try wav("letter.wav"), try wav("a.wav"), try wav("bad.wav"))
        var (listedOnMain, onMain) = (false, true)
        sounds.use(Theme()) { [self] in
            listedOnMain = Thread.isMainThread
            let files = [file("letter", letter), file("keys", own), file("keys", bad, ok: false)]
            return {
                onMain = Thread.isMainThread
                return files
            }
        }
        sounds.load()
        XCTAssertEqual(sounds.given, [])
        XCTAssertNil(sounds.has(own))
        wait("loaded") { self.sounds.has(own) == true }
        XCTAssertTrue(listedOnMain)
        XCTAssertFalse(onMain)
        XCTAssertEqual(sounds.loaded, ["letter"])
        XCTAssertEqual(sounds.has(bad), false)
        XCTAssertNil(sounds.has(letter))
    }

    func testALoadForAThemeSinceLeftIsDropped() throws {
        let (first, second) = (try wav("first.wav"), try wav("second.wav"))
        let gate = DispatchSemaphore(value: 0)
        use(Theme()) { [self] in
            gate.wait()
            return [file("letter", first), file("keys", first)]
        }
        sounds.load()
        let next = Theme()
        var reads = 0
        use(next) { [self] in
            reads += 1
            return [file("space", second)]
        }
        sounds.load()
        sounds.load()
        gate.signal()
        wait("the second theme's") { self.sounds.loaded == ["space"] }
        XCTAssertNil(sounds.has(first))
        XCTAssertEqual(reads, 1)
    }

    func testShortOfMemoryTheKindsAloneUntilTheNextField() throws {
        let (letter, own) = (try wav("letter.wav"), try wav("a.wav"))
        let gate = DispatchSemaphore(value: 0)
        var reads = 0
        use(Theme()) { [self] in
            reads += 1
            gate.wait()
            return [file("letter", letter), file("keys", own)]
        }
        // the one in flight was for all of them, and is of the same theme
        sounds.load()
        sounds.memoryShort()
        gate.signal()
        settle()
        XCTAssertEqual(sounds.loaded, [])
        XCTAssertNil(sounds.has(own))
        gate.signal()
        sounds.load()
        wait("the kinds") { self.sounds.loaded == ["letter"] }
        XCTAssertNil(sounds.has(own))
        sounds.fieldStarted()
        sounds.load()
        XCTAssertEqual(sounds.loaded, ["letter"], "still playing until the others are there")
        gate.signal()
        wait("all") { self.sounds.has(own) == true }
        // a field after one where there was enough reads nothing
        sounds.fieldStarted()
        sounds.load()
        settle()
        XCTAssertEqual(sounds.has(own), true)
        XCTAssertEqual(reads, 3)
    }

    func testAFileLongUnplayedKeepsAPlayer() throws {
        for deleted in [true, false] {
            let files = try (0..<20).map { try wav("\(deleted)\($0).wav") }
            use(Theme()) { [self] in files.map { file("keys", $0) } }
            sounds.load()
            wait("loaded") { self.sounds.has(files[19]) == true }
            // the theme deleted while it is drawn
            if deleted { try files.forEach { try FileManager.default.removeItem(atPath: $0) } }
            for f in files {
                _ = sounds.play(f, volume: 0)
                settle()
            }
            XCTAssertTrue(files.allSatisfy { sounds.has($0) == true }, "deleted: \(deleted)")
        }
    }
}
