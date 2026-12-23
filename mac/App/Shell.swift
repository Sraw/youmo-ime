import AppKit
import Carbon
import InputMethodKit

/// The one of the process between macOS and the engine: what a controller would keep if it lived.
final class Shell {
    private let fields = Fields()
    private let around: Around
    var engine: Engine?
    let window: CandidateWindow

    private struct Typing {
        let client: Client
        var kind: MacField
        // the text underlined in the program
        var marked = ""
        var caret: Area?
    }
    private var typing: Typing?

    init(engine: Engine? = nil, around: Around = Around(), window: CandidateWindow = CandidateWindow()) {
        self.engine = engine
        self.around = around
        self.window = window
    }

    func key(_ event: NSEvent, _ client: Client) -> Bool {
        entered(client)
        guard let engine, let field = fields.current(), let key = macKey(press: Press(event)) else { return false }
        look(again: client)
        if typing?.kind.secret == true { return false }
        guard let shown = engine.key(key, field: field) else {
            // the engine drops its own when it answers no more
            putIn(client)
            window.hide()
            return false
        }
        show(shown, client)
        // a modifier is the program's too, whatever its tap did
        return shown.taken && event.type != .flagsChanged
    }

    func entered(_ client: Client) {
        act(fields.entered(program: client.bundleIdentifier() ?? "", name: client.uniqueClientIdentifierString() ?? ""), client)
    }

    func letGo(_ client: Client) {
        window.hide()
        guard let wait = fields.letGo(program: client.bundleIdentifier() ?? "", name: client.uniqueClientIdentifierString() ?? "",
                                      nowMs: around.now()) else { return }
        around.after(Double(wait) / 1000) { [weak self] in
            guard let self else { return }
            act(fields.passed(nowMs: around.now()), nil)
        }
    }

    /// The system or the program ends the composition: it goes in as it is.
    func finish(_ client: Client) {
        guard typing?.marked.isEmpty == false else { return }
        putIn(client)
        window.hide()
        if let field = fields.current() { engine?.reset(field: field) }
    }

    /// macOS ends a composition clicked out of only for an input method that hears of no clicks.
    func clicked(at point: NSPoint, _ client: Client) {
        guard typing?.marked.isEmpty == false else { return }
        var inside = ObjCBool(false)
        _ = client.characterIndex(for: point, tracking: IMKLocationToOffsetMappingMode(kIMKNearestBoundaryMode), inMarkedRange: &inside)
        if !inside.boolValue { finish(client) }
    }

    private func act(_ acts: [Act], _ client: Client?) {
        for act in acts {
            switch act {
            case .leave:
                if let left = typing?.client { putIn(left) }
                typing = nil
                window.hide()
                if client == nil { _ = engine?.focus(nil, MacField(secret: false, private: false, program: .unknown)) }
            case let .enter(field):
                guard let client else { continue }
                let kind = around.kind(client)
                typing = Typing(client: client, kind: kind)
                _ = engine?.focus(field, kind)
            }
        }
    }

    // secure input goes on and off with no word of it
    private func look(again client: Client) {
        let kind = around.kind(client)
        guard kind != typing?.kind, let field = fields.current() else { return }
        if kind.secret { putIn(client); window.hide() }
        typing?.kind = kind
        _ = engine?.focus(field, kind)
    }

    private static let anywhere = NSRange(location: NSNotFound, length: NSNotFound)

    private func putIn(_ client: Client) {
        guard let marked = typing?.marked, !marked.isEmpty else { return }
        client.insertText(marked, replacementRange: Self.anywhere)
        typing?.marked = ""
    }

    private func show(_ shown: Shown, _ client: Client) {
        if !shown.commit.isEmpty {
            client.insertText(shown.commit, replacementRange: Self.anywhere)
            typing?.marked = ""
        }
        // an empty one told where there was none is an edit all the same to some programs
        if !shown.preedit.isEmpty || typing?.marked.isEmpty == false {
            let text = NSAttributedString(string: shown.preedit, attributes: [.underlineStyle: NSUnderlineStyle.single.rawValue])
            client.setMarkedText(text, selectionRange: NSRange(location: shown.cursor, length: 0), replacementRange: Self.anywhere)
            typing?.marked = shown.preedit
        }
        if shown.window { showWindow(client) } else { window.hide() }
    }

    private func showWindow(_ client: Client) {
        var line = NSRect.zero
        _ = client.attributes(forCharacterIndex: 0, lineHeightRectangle: &line)
        let displays = around.displays()
        let caret = Area(line)
        guard let engine, let spot = macSpot(caret: caret, last: typing?.caret, window: around.frontWindow(), displays: displays) else {
            window.hide()
            return
        }
        // believed: on some screen by itself
        if macSpot(caret: caret, last: nil, window: nil, displays: displays) != nil { typing?.caret = caret }
        let display = displays[Int(spot.display)]
        let size = CGSize(width: display.area.width * display.scale, height: display.area.height * display.scale)
        guard let laid = engine.window(line: spot, screen: size, scale: display.scale, measure: WindowPainter.size),
              case let .scene(scene) = try? SceneBytes.read(laid.scene) else {
            window.hide()
            return
        }
        window.show(scene, laid, on: display, over: Int(client.windowLevel()))
    }
}

/// What the shell asks of the machine.
class Around {
    func now() -> Int64 { Int64(ProcessInfo.processInfo.systemUptime * 1000) }

    func after(_ seconds: Double, _ work: @escaping () -> Void) {
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds, execute: work)
    }

    func displays() -> [Display] { NSScreen.screens.map { Display(area: Area($0.frame), scale: $0.backingScaleFactor) } }

    func kind(_ client: Client) -> MacField { macField(bundle: client.bundleIdentifier(), secure: secure()) }

    func secure() -> Secure {
        guard IsSecureEventInputEnabled() else { return .off }
        let session = CGSessionCopyCurrentDictionary() as? [String: Any]
        guard let holder = session?["kCGSSessionSecureInputPID"] as? Int32 else { return .someone }
        return holder == NSWorkspace.shared.frontmostApplication?.processIdentifier ? .front : .behind
    }

    /// The front program's front window. Its bounds are told without leave to record the screen.
    func frontWindow() -> Area? {
        guard let front = NSWorkspace.shared.frontmostApplication?.processIdentifier, let main = NSScreen.screens.first,
              let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]],
              let its = all.first(where: { $0[kCGWindowOwnerPID as String] as? Int32 == front && $0[kCGWindowLayer as String] as? Int == 0 }),
              let bounds = its[kCGWindowBounds as String] as? NSDictionary, let r = CGRect(dictionaryRepresentation: bounds)
        else { return nil }
        return Area(x: r.minX, y: main.frame.maxY - r.maxY, width: r.width, height: r.height)
    }
}

extension Area {
    init(_ r: NSRect) { self.init(x: r.minX, y: r.minY, width: r.width, height: r.height) }
}
