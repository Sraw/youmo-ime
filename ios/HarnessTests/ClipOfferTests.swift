import UIKit
import XCTest

private final class Board: Pasteboard {
    var changeCount = 1
    var types = [["public.utf8-plain-text"]]
    var kind = ClipTake.Kind.text
    var looked = 0, reads = 0

    func looks(_ told: @escaping (ClipTake.Kind) -> Void) {
        looked += 1
        told(kind)
    }

    func text(most: Int) -> ClipTake.Copy {
        reads += 1
        return .none
    }
}

/// What the bar offers of a copy, never read for it.
final class ClipOfferTests: XCTestCase {
    private let board = Board()
    private var defaults: UserDefaults!
    private let suite = "offer.\(UUID().uuidString)"
    private lazy var offer = ClipOffer(board, away: { $0() }, back: { $0() })

    override func setUpWithError() throws {
        defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        Shared.testSettings = defaults
    }

    override func tearDown() {
        Shared.testSettings = nil
        UserDefaults.standard.removePersistentDomain(forName: suite)
        XCTAssertEqual(board.reads, 0, "read for the offer")
    }

    private func look(allowed: Bool = true, masks: Bool = true) -> Int64? {
        var ago: Int64?
        offer.look(allowed: allowed, masks: masks) { ago = $0 }
        return ago
    }

    // @Uat("TB-09")
    func testACopyIsOfferedByWhatItLooksLikeTillUsed() {
        for kind in [ClipTake.Kind.text, .number, .link, .address] {
            board.changeCount += 1
            board.kind = kind
            XCTAssertNotNil(look())
            XCTAssertEqual(offer.kind, kind)
            XCTAssertEqual(offer.count, board.changeCount)
        }
        // another field, another keyboard: by the time it was first seen
        PasteMarks.offered = (board.changeCount, ClipStore.now - 20_000)
        XCTAssertGreaterThanOrEqual(try XCTUnwrap(look()), 20_000)
        offer.done()
        XCTAssertNil(offer.kind)
        let used = try? XCTUnwrap(look())
        XCTAssertGreaterThan(used ?? 0, 30_000, "used: long past its time")
    }

    // @Uat("TB-09")
    func testNoOfferOfWhatIsReadKeptOrNoText() {
        PasteMarks.seen = board.changeCount
        XCTAssertNil(look())
        // offered, then read by the panel
        board.changeCount += 1
        XCTAssertNotNil(look())
        PasteMarks.seen = board.changeCount
        XCTAssertNil(look(), "offered again after the panel read it")
        board.changeCount += 1
        XCTAssertNil(look(allowed: false))
        XCTAssertNotNil(look(), "a password's field hides it, no more")
        for types in [[], [["public.png"]], [["public.file-url", "public.utf8-plain-text"]]] {
            board.changeCount += 1
            board.types = types
            XCTAssertNil(look())
            XCTAssertNil(offer.kind)
        }
    }

    /// A password's copy is offered as dots, and what it looks like is not asked.
    // @Uat("TB-83")
    func testAMarkedCopyIsOfferedAsDots() {
        board.types = [["public.utf8-plain-text", "org.nspasteboard.ConcealedType"]]
        XCTAssertNotNil(look())
        XCTAssertEqual(offer.kind, .hidden)
        XCTAssertEqual(board.looked, 0)
        XCTAssertNotNil(look(masks: false))
        XCTAssertEqual(offer.kind, .text)
    }

    /// Another app's copy is seen as the field tells of something, and only where one may be offered.
    // @Uat("TB-09")
    func testAnotherAppsCopyIsAskedAfter() {
        var changed = 0
        offer.ask { changed += 1 }
        XCTAssertNotNil(look())
        offer.ask { changed += 1 }
        XCTAssertEqual(changed, 0, "the same copy")
        board.changeCount += 1
        offer.ask { changed += 1 }
        XCTAssertEqual(changed, 1)
        XCTAssertNil(look(allowed: false))
        board.changeCount += 1
        offer.ask { changed += 1 }
        XCTAssertEqual(changed, 1, "a password's field")
    }

    /// An answer that comes after the field changed is not for the new one.
    func testALateAnswerIsDropped() {
        var waiting: [() -> Void] = []
        let slow = ClipOffer(board, away: { $0() }, back: { waiting.append($0) })
        var told = 0
        slow.look(allowed: true, masks: true) { _ in told += 1 }
        slow.forget()
        waiting.forEach { $0() }
        XCTAssertEqual(told, 0)
        XCTAssertNil(slow.kind)
    }
}
