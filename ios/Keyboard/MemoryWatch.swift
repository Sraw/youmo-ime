/// What a keyboard short of memory lets go of, before the system ends it: what the engine can build again, then the
/// large sentence model (HIGH runs as MEDIUM), each once in a process by what is left and never taken back, so it does
/// not go back and forth. Told what is left after each key ([note]); asked between words ([look]), so a word's
/// candidates do not change under it. By what is left alone, nothing is done while it is not known (the simulator); the
/// system's warning acts whether it is known or not: the large model goes unless it is known to fit, and every warning
/// rebuilds.
struct MemoryWatch {
    /// What is to be left before the limit, and what the large model takes beside it (HIGH less MEDIUM is 2 MB on the
    /// simulator, and some for its runs).
    static let reserve: UInt64 = 3 << 20, largeModel: UInt64 = 3 << 20

    enum Act {
        /// The engine is closed and opened again, at the same level.
        case rebuild
        /// The large model is no longer run; an engine that loaded it is opened again.
        case small
    }

    /// HIGH runs as MEDIUM for the rest of the process's life.
    private(set) var small = false
    private var rebuilt = false
    private var warned = false
    // the least left since the last look: a model loads in the middle of a word
    private var least: UInt64?

    /// [left] bytes before the limit; 0: not known.
    mutating func note(_ left: UInt64) {
        if left > 0 { least = min(least ?? left, left) }
    }

    /// The system's warning, which may be about the whole device.
    mutating func warn() { warned = true }

    /// [high]: the level set; [loaded]: this engine has the large model.
    mutating func look(high: Bool, loaded: Bool) -> Act? {
        defer {
            least = nil
            warned = false
        }
        let large = high && !small
        let fits = least.map { $0 >= Self.reserve + Self.largeModel }
        if large, warned ? fits != true : !loaded && fits == false {
            small = true
            return .small
        }
        if warned { return .rebuild }
        guard let least, least < Self.reserve else { return nil }
        if !rebuilt {
            rebuilt = true
            return .rebuild
        }
        guard large else { return nil }
        small = true
        return .small
    }
}
