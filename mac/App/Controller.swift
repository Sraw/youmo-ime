import AppKit
import InputMethodKit

typealias Client = IMKTextInput & NSObjectProtocol

/// What macOS makes for a field, and may make anew at any key: it keeps nothing, and takes the client from each call,
/// as `self.client()` is another one than the sender in a controller made by hand.
@objc(YoumoController) final class YoumoController: IMKInputController {
    static var shell = Shell()

    static let events: NSEvent.EventTypeMask = [.keyDown, .keyUp, .flagsChanged, .leftMouseDown, .rightMouseDown]

    override func recognizedEvents(_: Any!) -> Int { Int(Self.events.rawValue) }

    /// A key as read off an event.
    func handle(_ press: Press, client: Client) -> Bool { Self.shell.key(press, client) }

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event, let client = sender as? Client else { return false }
        switch event.type {
        case .keyDown, .keyUp, .flagsChanged: return Self.shell.key(event, client)
        case .leftMouseDown, .rightMouseDown: Self.shell.clicked(at: NSEvent.mouseLocation, client)
        default: break
        }
        return false
    }

    override func activateServer(_ sender: Any!) {
        if let client = sender as? Client { Self.shell.entered(client) }
    }

    override func deactivateServer(_ sender: Any!) {
        if let client = sender as? Client { Self.shell.letGo(client) }
    }

    override func commitComposition(_ sender: Any!) {
        if let client = sender as? Client { Self.shell.finish(client) }
    }

    override func menu() -> NSMenu! { Self.shell.menu(for: self, action: #selector(chosen(_:))) }

    /// macOS gives the item inside a dictionary.
    @objc func chosen(_ sender: Any!) {
        let item = sender as? NSMenuItem ?? (sender as? [String: Any])?[kIMKCommandMenuItemName] as? NSMenuItem
        if let item { Self.shell.chosen(item.tag) }
    }
}
