/// The finger whose key is held, by its touch. A second finger down lets the first one's key go as if lifted, so two
/// thumbs typing over each other type both keys in the order pressed (Android's and HarmonyOS's Fingers); the first
/// finger's later moves and lift are then nobody's.
struct Fingers<Id: Equatable> {
    private var held: Id?

    /// A finger down: true if another finger still held a key, to be let go first.
    mutating func down(_ id: Id) -> Bool {
        let earlier = held != nil && held != id
        held = id
        return earlier
    }

    func holds(_ id: Id) -> Bool { held == id }

    /// A finger up: true if it held the key.
    mutating func up(_ id: Id) -> Bool {
        guard held == id else { return false }
        held = nil
        return true
    }

    /// Every finger gone (a cancel, the field's end): true if one held a key.
    mutating func cancel() -> Bool {
        defer { held = nil }
        return held != nil
    }
}
