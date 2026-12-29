import XCTest

/// The last scenes built, by what they are made of (KeptScenes.swift).
final class KeptScenesTests: XCTestCase {
    private final class Theme {}
    private final class Layout {}
    private struct Broken: Error {}

    func testASceneIsItsThemesItsLayoutsAndItsEnvs() throws {
        var kept = KeptScenes<Theme, Layout, Int>()
        var built = 0
        func scene(_ t: Theme, _ l: Layout, _ env: String) -> Int {
            kept.scene(t, l, env) { built += 1; return built }
        }
        let (t, l) = (Theme(), Layout())
        XCTAssertEqual(scene(t, l, "a"), 1)
        XCTAssertEqual(scene(t, l, "a"), 1)
        XCTAssertEqual(scene(t, l, "b"), 2)
        XCTAssertEqual(scene(Theme(), l, "a"), 3)
        XCTAssertEqual(scene(t, Layout(), "a"), 4)
        XCTAssertEqual(scene(t, l, "a"), 1)
        // the one longest unused goes: "b"
        XCTAssertEqual(scene(t, l, "c"), 5)
        XCTAssertEqual(scene(t, l, "a"), 1)
        XCTAssertEqual(scene(t, l, "b"), 6)
    }

    func testOneThatFailedIsNotKept() {
        var kept = KeptScenes<Theme, Layout, Int>()
        let (t, l) = (Theme(), Layout())
        XCTAssertThrowsError(try kept.scene(t, l, "a") { throw Broken() })
        XCTAssertEqual(kept.scene(t, l, "a") { 1 }, 1)
    }
}
