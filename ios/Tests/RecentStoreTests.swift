import XCTest
@testable import Youmo

final class RecentStoreTests: XCTestCase {
    func testKeptByTheHabitsAndClearedWithThem() throws {
        let name = "RecentStoreTests"
        let d = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { d.removePersistentDomain(forName: name) }
        for (i, e) in ["a", "b", "a", "c"].enumerated() {
            RecentStore.use(e, .emoji, at: Date(timeIntervalSince1970: Double(i + 1)), in: d)
        }
        RecentStore.use("^_^", .emoticon, at: Date(timeIntervalSince1970: 9), in: d)
        XCTAssertEqual(RecentStore.shown(.emoji, in: d), ["c", "a", "b"])
        d.set(false, forKey: "learning.use_habits")
        RecentStore.use("d", .emoji, in: d)
        XCTAssertEqual(RecentStore.shown(.emoji, in: d), [])
        d.set(true, forKey: "learning.use_habits")
        XCTAssertEqual(RecentStore.shown(.emoji, in: d), ["c", "a", "b"])
        RecentStore.clear(from: 3000, in: d)
        XCTAssertEqual(RecentStore.shown(.emoji, in: d), ["b"])
        XCTAssertEqual(RecentStore.shown(.emoticon, in: d), [])
        RecentStore.clear(in: d)
        for p in RecentStore.Panel.allCases { XCTAssertEqual(RecentStore.shown(p, in: d), []) }
    }

    func testWhatTheKeyboardReadBeforeAClearingDoesNotComeBackWithItsWrite() throws {
        let name = "RecentStoreTests.two"
        let d = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { d.removePersistentDomain(forName: name) }
        RecentStore.use("a", .emoji, in: d)
        RecentStore.use("b", .emoji, in: d)
        // the keyboard's write, as it is after a pick, made late
        let key = "picker_recently_used.Emoji"
        let late = try XCTUnwrap(d.object(forKey: key))
        RecentStore.clear(in: d)
        d.set(late, forKey: key)
        XCTAssertEqual(RecentStore.shown(.emoji, in: d), [])
        RecentStore.use("c", .emoji, in: d)
        XCTAssertEqual(RecentStore.shown(.emoji, in: d), ["c"])
    }
}
