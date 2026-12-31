import AppKit
import Carbon

/// A layout of the system's, read and never selected.
struct Layout {
    private let data: Data

    init(_ id: String) {
        let filter = [kTISPropertyInputSourceID as String: "com.apple.keylayout.\(id)"] as CFDictionary
        let all = TISCreateInputSourceList(filter, true)?.takeRetainedValue() as? [TISInputSource] ?? []
        guard let one = all.first, let at = TISGetInputSourceProperty(one, kTISPropertyUnicodeKeyLayoutData) else {
            fatalError("no layout \(id)")
        }
        data = Unmanaged<CFData>.fromOpaque(at).takeUnretainedValue() as Data
    }

    /// What a key types there; empty for a dead one.
    func typed(_ code: UInt16, _ flags: NSEvent.ModifierFlags) -> String {
        var held: UInt32 = 0
        if flags.contains(.shift) { held |= UInt32(shiftKey) }
        if flags.contains(.option) { held |= UInt32(optionKey) }
        if flags.contains(.capsLock) { held |= UInt32(alphaLock) }
        return data.withUnsafeBytes { raw in
            var dead: UInt32 = 0, length = 0
            var out = [UniChar](repeating: 0, count: 8)
            let layout = raw.bindMemory(to: UCKeyboardLayout.self).baseAddress!
            UCKeyTranslate(layout, code, UInt16(kUCKeyActionDown), held >> 8, UInt32(LMGetKbdType()), 0, &dead, out.count, &length, &out)
            return dead != 0 ? "" : String(utf16CodeUnits: out, count: length)
        }
    }

    /// The key, and whether with Shift, that types `c`.
    func key(for c: Character) -> (UInt16, Bool) {
        for shift in [false, true] {
            // the keypad types digits too
            for code in 0 ..< UInt16(51) where typed(code, shift ? .shift : []) == String(c) { return (code, shift) }
        }
        fatalError("no key for \(c)")
    }
}

/// The user at a keyboard with `layout`, and the program: what the input method does not take is typed there.
final class Hands {
    var field: FakeField
    var layout: Layout
    var clock = ProcessInfo.processInfo.systemUptime
    /// How long each key took the input method, in ms.
    var took: [Double] = []

    init(_ field: FakeField, _ layout: Layout) {
        self.field = field
        self.layout = layout
    }

    // which side: the left one's bits of IOKit's
    private static let sides: [(NSEvent.ModifierFlags, UInt16, UInt)] = [(.shift, 56, 0x2), (.control, 59, 0x1), (.option, 58, 0x20), (.command, 55, 0x8)]

    private func send(_ press: Press) -> Bool {
        // macOS may make another at any key
        let controller = YoumoController()
        let start = DispatchTime.now().uptimeNanoseconds
        let taken = controller.handle(press, client: field)
        if !press.modifier, !press.up { took.append(Double(DispatchTime.now().uptimeNanoseconds - start) / 1e6) }
        return taken
    }

    private func press(_ code: UInt16, _ flags: NSEvent.ModifierFlags, up: Bool) -> Press {
        clock += 0.02
        let own = flags.isDisjoint(with: [.command, .control])
        return Press(code: code, flags: UInt64(flags.rawValue), modifier: false, up: up, repeat: false,
                     typed: layout.typed(code, own ? flags : flags.subtracting([.command, .control])), plain: layout.typed(code, []),
                     timeMs: Int64(clock * 1000))
    }

    /// A key with modifiers held, each going down and up by itself, the last one down the first up. Whether the program got the key.
    @discardableResult
    func tap(_ code: UInt16, _ flags: NSEvent.ModifierFlags = [], firstUp: Bool = false, meanwhile: () -> Void = {}) -> Bool {
        var held = NSEvent.ModifierFlags(), bits: UInt = 0
        func modifier(_ side: (NSEvent.ModifierFlags, UInt16, UInt), down: Bool) {
            // as macOS times one that comes after a wait
            clock = max(clock + 0.02, ProcessInfo.processInfo.systemUptime)
            if down { held.insert(side.0); bits |= side.2 } else { held.remove(side.0); bits &= ~side.2 }
            _ = send(Press(code: side.1, flags: UInt64(held.rawValue | bits), modifier: true, up: false, repeat: false, typed: "", plain: "",
                           timeMs: Int64(clock * 1000)))
        }
        let sides = Self.sides.filter { flags.contains($0.0) }
        sides.forEach { modifier($0, down: true) }
        meanwhile()
        let taken = code == Self.none || send(press(code, flags, up: false))
        if !taken, flags.isDisjoint(with: [.command, .control]) { field.typed(layout.typed(code, flags), code) }
        if code != Self.none { _ = send(press(code, flags, up: true)) }
        (firstUp ? sides : sides.reversed()).forEach { modifier($0, down: false) }
        return !taken
    }

    static let none = UInt16.max
    func shift() { tap(Self.none, .shift) }

    func type(_ text: String) {
        for c in text {
            let (code, shift) = c == " " ? (49, false) : layout.key(for: c)
            tap(code, shift ? .shift : [])
        }
    }
}
