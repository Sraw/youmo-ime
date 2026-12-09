import Foundation

/// The order a restore's, an undo's or a giving up's steps are done in, and what a failure at any of them leaves, as
/// HarmonyOS's RestoreTurn; Restores does each on the phone.
struct RestoreTurn {
    /// the engine's own step: its 退回恢复前
    static let revert = "learning"
    static let busy = "KeyboardBusy"

    /// A restore or an undo committed and not over.
    let committed: () -> Bool
    /// [work] with no engine on the learning; throws where the keyboard does not let go of it.
    let held: (_ work: () throws -> Void) throws -> Void
    let begins: (_ turn: String, _ step: String) throws -> Bool
    let write: (_ step: String, _ p: BackupPending) throws -> Void
    /// false: no engine opens.
    let revert: () throws -> Bool
    let done: (_ turn: String, _ step: String) throws -> BackupPending
    let failed: (_ turn: String) -> Void
    let recover: () -> BackupPending
    let warn: (_ what: String, _ e: Error) -> Void

    /// Throws only with nothing changed; what is committed is done, or told as still to be. [before]: what was still to
    /// be done before this turn.
    func run(before: BackupPending?, _ commit: () throws -> BackupPending) throws -> BackupPending {
        var at: BackupPending?
        var inTheWay = false
        do {
            try held { at = settle(try commit()) }
            if let p = at, p.steps.contains(Self.revert) { (at, inTheWay) = reverted(p) }
        } catch {
            if at == nil && !committed() { throw error }
            inTheWay = Self.isBusy(error)
            warn("committed", error)
        }
        var p = at ?? before ?? .waiting
        p.stillPending = committed() || (at?.stillPending ?? true)
        if inTheWay { p.reason = Self.busy }
        return p
    }

    private static func isBusy(_ e: Error) -> Bool { (e as? RestoreFailure) == .keyboardBusy }

    /// The steps asked for but the engine's, which holds the learning itself.
    private func settle(_ first: BackupPending) -> BackupPending {
        var p = first
        while let step = p.steps.first(where: { $0 != Self.revert }) {
            do {
                if try begins(p.turn, step) { try write(step, p) }
                p = try done(p.turn, step)
            } catch {
                warn(step, error)
                failed(p.turn)
                return recover()
            }
        }
        return p
    }

    /// And whether the keyboard is in its way.
    private func reverted(_ p: BackupPending) -> (BackupPending, Bool) {
        var inTheWay = false
        do {
            if try !begins(p.turn, Self.revert) || revert() { return (try done(p.turn, Self.revert), false) }
        } catch {
            inTheWay = Self.isBusy(error)
            warn(Self.revert, error)
        }
        failed(p.turn)
        return (p, inTheWay)
    }
}
