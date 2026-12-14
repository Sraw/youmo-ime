/// Rust's own time windows (the field's, the word offers') on KeyClock: the uptime the touches count, or a test's clock
/// as it moves it. Holds nothing; Rust reads it within its call on the main thread, so it never calls back into Rust.
final class RustClock: KeyClockPort, @unchecked Sendable {
    /// Given once, for the process: the field Rust makes anew at each fieldEnd reads it still.
    static let given: Void = keyClock(port: RustClock())

    func nowMs() -> Int64 { KeyClock.now() }
}
