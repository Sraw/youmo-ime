import AppKit

extension Press {
    init(_ event: NSEvent) {
        let modifier = event.type == .flagsChanged
        // what is typed is asked for without Ctrl and ⌘, under which some layouts type others
        func typed(_ flags: NSEvent.ModifierFlags) -> String { modifier ? "" : event.characters(byApplyingModifiers: flags) ?? "" }
        self.init(code: event.keyCode, flags: UInt64(event.modifierFlags.rawValue), modifier: modifier, up: event.type == .keyUp,
                  repeat: !modifier && event.isARepeat, typed: typed(event.modifierFlags.intersection([.shift, .capsLock, .option])),
                  plain: typed([]), timeMs: Int64(event.timestamp * 1000))
    }
}
