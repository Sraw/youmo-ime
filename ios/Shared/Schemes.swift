import Foundation

/// 双拼's scheme as chosen, the user's own among them: a file beside what the keyboard learns, read by the engine's rules.
enum Schemes {
    static let xiaohe = "Xiaohe"

    /// Where the files are, "" with no App Group.
    static var dir: String { Shared.container?.appendingPathComponent("engine", isDirectory: true).path ?? "" }

    static var stored: String { EngineOptions.set([EngineOptions.scheme], in: Shared.settings)[EngineOptions.scheme] ?? xiaohe }

    /// Read for this process: before the boards are asked about it, and again where its file may have changed.
    @discardableResult
    static func read() -> SchemeInUse { schemeInUse(userDir: dir, stored: stored) }
}
