import XCTest

/// Two thumbs over each other (Fingers.swift) and the theme kept per light or dark (ThemeCache.swift).
final class TouchAndThemeTests: XCTestCase {
    func testASecondFingerLetsTheFirstKeyGo() {
        var f = Fingers<Int>()
        XCTAssertFalse(f.down(1))
        // the second thumb down before the first is up: the first key goes as lifted
        XCTAssertTrue(f.down(2))
        XCTAssertTrue(f.holds(2))
        XCTAssertFalse(f.holds(1))
        // the first thumb's lift is nobody's now; the second's is its key's
        XCTAssertFalse(f.up(1))
        XCTAssertTrue(f.up(2))
        XCTAssertFalse(f.up(2))
    }

    func testTheSameFingerDownAgainLetsNothingGo() {
        var f = Fingers<Int>()
        _ = f.down(1)
        XCTAssertFalse(f.down(1))
    }

    func testACancelLetsGoOfTheHeldKeyOnce() {
        var f = Fingers<Int>()
        XCTAssertFalse(f.cancel())
        _ = f.down(1)
        XCTAssertTrue(f.cancel())
        XCTAssertFalse(f.cancel())
        XCTAssertFalse(f.up(1))
    }

    private final class Read {}
    private final class Files {}

    func testOnlyTheShownThemesFilesAreKept() {
        var cache = ThemeCache<Read, Files>()
        var readings = 0
        weak var lightFiles: Files?
        func show(_ dark: Bool) {
            cache.show(dark: dark, reading: { _ in readings += 1; return Read() }, files: { _ in
                let f = Files()
                if !dark { lightFiles = f }
                return f
            })
        }
        show(false)
        XCTAssertNotNil(lightFiles)
        show(true)
        XCTAssertNil(lightFiles, "the light theme's pictures still held while dark is shown")
        XCTAssertEqual(cache.shown?.dark, true)
        show(false)
        XCTAssertNotNil(lightFiles)
        // each reading kept: the engine holds every theme object's
        XCTAssertEqual(readings, 2)
        show(false)
        XCTAssertEqual(readings, 2)
    }

    func testAThemeReadOnceIsTheSameObjectAgain() {
        var cache = ThemeCache<Read, Files>()
        cache.show(dark: false, reading: { _ in Read() }, files: { _ in nil })
        let light = cache.shown?.theme
        cache.show(dark: true, reading: { _ in Read() }, files: { _ in nil })
        cache.show(dark: false, reading: { _ in Read() }, files: { _ in nil })
        XCTAssertTrue(cache.shown?.theme === light)
    }
}
