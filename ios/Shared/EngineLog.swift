import Foundation
import os

/// The engine's own messages in the system log, the keyboard's and the app's: why the learning did not open, or was not
/// saved. What happened is public; the message may quote what was typed, so it is private.
final class EngineLog: EngineLogs {
    static func start() {
        // a panic in a door without `throws` is answered as nothing done there, and logged by [panics]
        hookPanics()
        logTo(logs: EngineLog())
    }

    func log(error: Bool, class: String, message: String) {
        Shared.log.log(level: error ? .error : .info, "engine \(`class`, privacy: .public): \(message, privacy: .private)")
    }

    /// Rust's panics since the last time: what they say may hold typed text.
    static func panics() {
        for line in takePanics() {
            Shared.log.error("rust panic \(panicCount(), privacy: .public): \(line, privacy: .private)")
        }
    }
}
