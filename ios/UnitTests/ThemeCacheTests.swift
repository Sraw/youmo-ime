import XCTest

/// The theme kept per light or dark (ThemeCache.swift).
final class ThemeCacheTests: XCTestCase {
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

    func testTwoShowingsHaveOneSetOfFiles() {
        var kept = KeptFiles<Files>()
        weak var day: Files?
        var made = 0
        let make = { () -> Files in
            made += 1
            return Files()
        }
        autoreleasepool {
            let one = kept.files("a@1", dark: false, make: make)
            day = one
            XCTAssertTrue(one === kept.files("a@1", dark: false, make: make))
        }
        XCTAssertEqual(made, 1)
        _ = kept.files("a@1", dark: true) {
            XCTAssertNil(day, "let go of before the next are made")
            return make()
        }
        _ = kept.files("a@2", dark: true, make: make)
        kept.drop()
        _ = kept.files("a@2", dark: true, make: make)
        XCTAssertEqual(made, 4)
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
