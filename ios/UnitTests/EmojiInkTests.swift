import XCTest

/// Which emoji are shown, and how many are drawn without a font of the keyboard's own (EmojiInk.swift).
final class EmojiInkTests: XCTestCase {
    func testOneInTheEyeIsShown() {
        for e in ["😀", "👩‍❤️‍👨", "👨‍❤️‍👨", "👩‍❤️‍💋‍👩", "👩🏻‍❤️‍👨🏽", "👩🏻‍🤝‍👨🏻", "👨‍👩‍👧", "🇨🇳", "1️⃣", "❤️"] {
            XCTAssertTrue(EmojiShows.shows(e), e)
        }
        for e in ["😀\u{200D}😀", "👩\u{200D}🌵", "\u{1FAFF}", "a", ""] { XCTAssertFalse(EmojiShows.shows(e), e) }
    }

    func testWithoutAFontOfOursNoMoreThanAFewAreDrawn() throws {
        var asked = 0
        EmojiInk.start { _ in
            asked += 1
            return nil
        }
        defer { EmojiInk.start() }
        let emoji = (0x1F300...0x1F64F).compactMap(UnicodeScalar.init).filter(\.properties.isEmojiPresentation).map(String.init)
        XCTAssertGreaterThan(emoji.count, EmojiInk.few + 50)
        XCTAssertTrue(EmojiInk.bounded)
        XCTAssertEqual(emoji.filter { EmojiInk.image($0, 23.7, scale: 1) != nil }, Array(emoji.prefix(EmojiInk.few)))
        EmojiInk.letGo()
        XCTAssertNotNil(EmojiInk.image(emoji[0], 24, scale: 1), "one drawn before")
        XCTAssertFalse(EmojiInk.draws(emoji[EmojiInk.few]), "kept by the system though the panel closed")
        XCTAssertEqual(asked, 1)
    }

    /// The system's font keeps what it drew for each size apart: the few are drawn at one, shown at the size asked for.
    func testWithoutAFontOfOursAllAreDrawnAtOneSize() throws {
        EmojiInk.start { _ in nil }
        defer { EmojiInk.start() }
        let grid = try XCTUnwrap(EmojiInk.image("😀", 23.7, scale: 3)), found = try XCTUnwrap(EmojiInk.image("😀", 24, scale: 3))
        XCTAssertEqual(grid.cgImage?.height, found.cgImage?.height, "the same pixels")
        XCTAssertEqual(found.size.height / grid.size.height, 72 / 71, accuracy: 0.0001)
    }

    func testWithOneAllAre() {
        EmojiInk.start()
        XCTAssertFalse(EmojiInk.bounded)
        for e in ["😀", "👩‍❤️‍👨"] { XCTAssertNotNil(EmojiInk.image(e, 23.7, scale: 3)) }
    }
}
