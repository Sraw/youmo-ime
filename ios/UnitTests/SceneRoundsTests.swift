import XCTest

/// Whatever keeps a scene from being built is thrown, for the keyboard to draw the built-in theme.
final class SceneRoundsTests: XCTestCase {
    private struct Unread: Error {}

    private func failure(_ build: @escaping () throws -> SceneAnswer) -> Error? {
        do {
            _ = try SceneRounds.scene(build) { _ in }
            return nil
        } catch { return error }
    }

    func testEachFailureIsThrown() {
        XCTAssertTrue(failure { throw Unread() } is Unread)
        guard case let SceneFailure.problems(p)? = failure({ .problems([(line: 3, message: "no")]) }) else { return XCTFail("problems") }
        XCTAssertEqual(p, ["3 no"])
        var rounds = 0
        guard case SceneFailure.lacking? = failure({
            rounds += 1
            return .lacking([])
        }) else { return XCTFail("lacking") }
        XCTAssertEqual(rounds, SceneRounds.most)
    }
}
