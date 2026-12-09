import XCTest
@testable import Youmo

/// The steps of a restore with a failure at each, as HarmonyOS's RestoreTurn.test.ets.
final class RestoreTurnTests: XCTestCase {
    /// youmo-backup with two steps of the platform's and the engine's, and the phone.
    private final class Phone {
        struct Io: Error {}

        var committed = false
        var written: [String] = []
        var todo = ["settings", "input-methods", RestoreTurn.revert]
        var calls: [String] = []
        /// the nth call fails
        var failAt = -1
        /// what fails each time
        var fails = ""
        var error: Error = Io()
        /// the call does its work and fails after it
        var after = false

        private func call(_ what: String, _ work: () -> Void = {}) throws {
            calls.append(what)
            let failing = calls.count - 1 == failAt || what == fails
            if !failing || after { work() }
            if failing { throw error }
        }

        var pending: BackupPending {
            var p = BackupPending.waiting
            (p.steps, p.turn, p.stillPending) = (todo, "t", committed)
            return p
        }

        func commit() throws -> BackupPending {
            try call("commit") { committed = true }
            return pending
        }

        var turn: RestoreTurn {
            RestoreTurn(
                committed: { self.committed },
                held: { work in
                    try self.call("held")
                    try work()
                },
                begins: { _, _ in
                    try self.call("begins")
                    return true
                },
                write: { step, _ in try self.call("write") { self.written.append(step) } },
                revert: {
                    try self.call("revert") { self.written.append(RestoreTurn.revert) }
                    return true
                },
                done: { _, step in
                    try self.call("done") {
                        self.todo.removeAll { $0 == step }
                        self.committed = !self.todo.isEmpty
                    }
                    return self.pending
                },
                failed: { _ in self.calls.append("failed") },
                recover: {
                    self.calls.append("recover")
                    return self.pending
                },
                warn: { _, _ in })
        }

        func said(_ commit: () throws -> BackupPending) -> String {
            guard let p = try? turn.run(before: nil, commit) else { return "nothing" }
            return p.stillPending ? "pending" : "done"
        }
    }

    func testEveryStepInOrder() {
        let p = Phone()
        XCTAssertEqual(p.said(p.commit), "done")
        XCTAssertEqual(p.calls.joined(separator: " "), "held commit begins write done begins write done begins revert done")
        XCTAssertEqual(p.written, ["settings", "input-methods", RestoreTurn.revert])
    }

    func testNothingIsSaidToBeRestoredOnlyWhereNothingWas() {
        for after in [false, true] {
            for n in 0..<11 {
                let p = Phone()
                (p.failAt, p.after) = (n, after)
                let told = p.said(p.commit)
                XCTAssertEqual(told == "nothing", !p.committed && p.written.isEmpty, "\(after) \(n)")
                XCTAssertFalse(told == "done" && p.committed, "\(after) \(n)")
                // and gone on with, it ends
                p.failAt = -1
                if told == "pending" {
                    XCTAssertEqual(p.said { p.turn.recover() }, "done", "\(after) \(n)")
                    XCTAssertTrue(p.todo.isEmpty)
                }
            }
        }
    }

    func testAKeyboardThatHoldsTheWordsIsTold() throws {
        for at in ["held", "revert"] {
            let p = Phone()
            (p.committed, p.fails, p.error) = (true, at, RestoreFailure.keyboardBusy)
            var before = p.pending
            before.canAbandon = true
            let left = try p.turn.run(before: at == "held" ? before : nil) { p.turn.recover() }
            XCTAssertTrue(left.stillPending)
            XCTAssertEqual(left.canAbandon, at == "held")
            XCTAssertTrue(BackupTexts.waiting(left).contains("键盘还在用学到的词"))
        }
    }
}
