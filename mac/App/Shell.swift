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
        let program: String
        // the field's name, and that of the client it has now
        let name: String
        var own: String
        // the last one given for it: macOS may make another at any key, and the older ones reach nothing
        var client: Client
        var kind: MacField
        // the text underlined in the program
        var marked = ""
        var caret: Area?
        // it was asked for before anything was marked
        var looked = false
        // let go with a word in it, which the engine takes to have been ended by the program
        var cut = false
        // the window was above the line of this composition
        var over = false
        // let go, perhaps for another field: nothing goes in by the clock
        var away = false
    }
    private var typing: Typing?
    // no engine serves any more, and what the user was told of that beside what is typed
    private(set) var failed: String?
    private var told: String?
    private var inserting = false
    // the last key, or the last click known of
    private var acted: Int64 = 0
    // it stays while the user types on
    private var telling = false
    private var lines: [MacMenuLine] = []
    // what was last put up or taken away, by which a word said for a moment knows it is still there
    private var shows = 0
    private let measure = PainterMeasure()
    // there is a talk, asked after by the clock; and the asking due last
    private var talking = false, asking = 0

    init(engine: Engine? = nil, around: Around = Around(), window: CandidateWindow = CandidateWindow()) {
        self.engine = engine
        self.around = around
        self.window = window
        window.did = { [weak self] in self?.did($0) }
    }

    func key(_ event: NSEvent, _ client: Client) -> Bool { key(Press(event), client) }

    func key(_ press: Press, _ client: Client) -> Bool {
        entered(client)
        guard let engine, var key = macKey(press: press, held: press.modifier ? around.flags() : 0) else { return false }
        look(again: client)
        if typing?.kind.secret == true { return false }
        moved(client)
        // zoomed with the key and let go before the clock came to it
        if talking, press.modifier, around.wheeledAt() > acted { speak() }
        guard isCurrent(client) else { return false }
        acted = max(acted, around.now())
        let kind = typing?.kind, marked = typing?.marked
        if talking, let last = engine.lastWords(key: key) {
            // the field may have become another in that time, or a click have left the underlined words in it as text
            look(again: client)
            guard isCurrent(client), typing?.kind.secret == false else { return false }
            if typing?.kind == kind, typing?.marked == marked { show(last, client) }
            guard isCurrent(client) else { return false }
            // macOS times the next event after the wait: a Shift tapped is a tap still
            key.timeMs = around.now()
        }
        // Spotlight tells where the line is only while nothing is marked
        if typing?.looked == false, !key.up, !press.modifier {
            guard finds(client), around.kind(client) == typing?.kind else { return false }
            typing?.looked = true
        }
        var before: String?
        // a password's, a terminal's or an unknown program's text is not even asked for
        if let kind = typing?.kind, !kind.secret, !kind.private, kind.program == .ordinary, engine.reads(key: key) {
            before = around.before(client)
            // the letter is its program's, as nothing is composed there
            guard isCurrent(client), around.kind(client) == typing?.kind else { return false }
        }
        let shown = engine.key(key: key, before: before)
        speaks(shown)
        // a modifier let go may say a word; another key does nothing then, and a window is not laid out twice for each
        if !key.up || press.modifier || changes(shown) { show(shown, client) }
        if shown.taken { told = nil } else if !key.up { tell(client) }
        // a modifier is the program's too, whatever its tap did
        return shown.taken && !press.modifier
    }

    func entered(_ client: Client) {
        let program = client.bundleIdentifier() ?? "", own = around.name(client)
        // macOS may make a client anew in the middle of a word: another field would have nothing marked
        if let typing, typing.own != own, typing.program == program, !typing.marked.isEmpty,
           client.markedRange().length == typing.marked.utf16.count, self.typing?.own == typing.own {
            self.typing?.own = own
        }
        act(fields.entered(program: program, name: name(own)), client, program, own)
        typing?.client = client
        if typing?.away == true {
            typing?.away = false
            if talking { ask(after: 1) }
        }
        let cut = typing?.cut == true
        typing?.cut = false
        // a talk goes on after what was left
        if let engine, cut, !talking {
            let shown = engine.clicked()
            speaks(shown)
            if changes(shown) { show(shown, client) }
        }
    }

    /// The session of a field may end and begin again: it is known to be left only once it does not come back.
    func letGo(_ client: Client) {
        guard let wait = fields.letGo(program: client.bundleIdentifier() ?? "", name: name(around.name(client)),
                                      nowMs: around.now()) else { return }
        typing?.away = true
        // once another field has the keyboard, letters put in here would take it from that one
        if typing?.marked.isEmpty == false {
            putIn(client)
            typing?.cut = true
        }
        around.after(Double(wait) / 1000) { [weak self] in
            guard let self else { return }
            act(fields.passed(nowMs: around.now()), nil)
        }
    }

    // the field a client is of; the one its field had before is of none
    private func name(_ own: String) -> String {
        guard let typing else { return own }
        return typing.own == own ? typing.name : typing.name == own ? own + "-" : own
    }

    /// The system or the program ends the composition: it goes in as the letters typed. Of a field left it comes late.
    func finish(_ client: Client) {
        guard !inserting, isCurrent(client) else { return }
        close(client)
        moved(client)
    }

    // macOS runs an activation, which may be another field's, inside the wait for any answer of a client's
    private func isCurrent(_ client: Client) -> Bool {
        fields.isCurrent(program: client.bundleIdentifier() ?? "", name: name(around.name(client)))
    }

    // A text view tells of no click, and macOS ends the composition for one as for anything else: a click since the last
    // key moved the cursor, and what is typed next is a new word
    private func moved(_ client: Client) {
        guard let engine, typing?.marked.isEmpty == true, around.clickedAt() > acted else { return }
        acted = around.now()
        let shown = engine.clicked()
        speaks(shown)
        if changes(shown) { show(shown, client) }
    }

    // Asked by the clock for as long as there is a talk: the microphone closes by itself where nobody does.
    private func speaks(_ shown: MacShown) {
        guard let ms = shown.againMs else { return }
        talking = true
        ask(after: ms)
    }

    private func ask(after ms: UInt32) {
        asking += 1
        let this = asking
        around.after(Double(ms) / 1000) { [weak self] in
            if self?.asking == this { self?.speak() }
        }
    }

    private func speak() {
        guard let engine, let client = typing?.client, typing?.away == false else { return }
        look(again: client)
        guard isCurrent(client), typing?.kind.secret == false else { return talking = false }
        let clicked = around.clickedAt() > acted, wheeled = around.wheeledAt() > acted
        if clicked || wheeled { acted = around.now() }
        guard let shown = clicked ? engine.clicked() : engine.speak(flags: around.flags(), wheeled: wheeled) else { return talking = false }
        speaks(shown)
        if changes(shown) || !shown.same { show(shown, client) }
    }

    private func close(_ client: Client) {
        guard typing?.marked.isEmpty == false || window.shown else { return }
        putIn(client)
    }

    /// The process ends, on whatever thread: what is composed goes in first, unless the program is busy.
    func end() {
        let last = { if let client = self.typing?.client { self.close(client) } }
        if Thread.isMainThread { return last() }
        let done = DispatchSemaphore(value: 0)
        DispatchQueue.main.async {
            last()
            done.signal()
        }
        // longer than a key waits for a talk's last words
        _ = done.wait(timeout: .now() + 2.5)
    }

    /// Told on the engine's thread.
    func ended(_ text: String) {
        DispatchQueue.main.async {
            self.failed = text
            self.told = nil
        }
    }

    /// macOS ends a composition clicked out of only for an input method that hears of no clicks.
    func clicked(at point: NSPoint, _ client: Client) {
        if isCurrent(client), typing?.marked.isEmpty == false {
            var inside = ObjCBool(false)
            _ = client.characterIndex(for: point, tracking: IMKLocationToOffsetMappingMode(kIMKNearestBoundaryMode), inMarkedRange: &inside)
            if !inside.boolValue { close(client) }
        }
        guard let engine, let here = typing?.client else { return }
        acted = around.now()
        let shown = engine.clicked()
        speaks(shown)
        if changes(shown) { show(shown, here) }
    }

    private func did(_ did: MacDid) {
        acted = around.now()
        guard let client = typing?.client else { return }
        let kind = typing?.kind
        look(again: client)
        // what was composed went in as its letters
        guard isCurrent(client), typing?.kind == kind, let shown = engine?.mouse(did: did) else { return }
        speaks(shown)
        show(shown, client)
    }

    private func act(_ acts: [Act], _ client: Client?, _ program: String = "", _ own: String = "") {
        for act in acts {
            switch act {
            case .leave:
                if let left = typing?.client { putIn(left) }
                typing = nil
                if client == nil { engine?.focus(field: nil, kind: MacField(secret: false, private: false, program: .unknown)) }
            case let .enter(field):
                guard let client else { continue }
                let kind = around.kind(client)
                typing = Typing(program: program, name: name(own), own: own, client: client, kind: kind)
                talking = false
                engine?.focus(field: field, kind: kind)
            }
        }
    }

    // secure input goes on and off with no word of it
    private func look(again client: Client) {
        let kind = around.kind(client)
        guard kind != typing?.kind, let field = fields.current() else { return }
        putIn(client)
        typing?.kind = kind
        engine?.focus(field: field, kind: kind)
    }

    private static let anywhere = NSRange(location: NSNotFound, length: NSNotFound)

    // what is composed ends as its letters, and nothing stays over it
    private func putIn(_ client: Client) {
        let letters = engine?.finish() ?? ""
        // letters not underlined yet are there where the field is left from inside an insertion
        let left = letters.isEmpty ? typing?.marked ?? "" : letters
        if !left.isEmpty { insert(left, client) }
        typing?.looked = false
        hide()
    }

    // a program may end the composition, or go to another field, from inside this very call
    @discardableResult
    private func insert(_ text: String, _ client: Client, then: () -> Bool = { true }) -> Bool {
        typing?.marked = ""
        inserting = true
        defer { inserting = false }
        client.insertText(text, replacementRange: Self.anywhere)
        return then()
    }

    private func changes(_ shown: MacShown) -> Bool {
        !shown.put.isEmpty || shown.preedit != typing?.marked ?? "" || shown.window != window.shown
    }

    private func show(_ shown: MacShown, _ client: Client) {
        let composed = typing?.marked.isEmpty == false
        if !shown.put.isEmpty {
            let goes = insert(shown.put, client) {
                // the same key began the next word, further on; ended before it is marked, it would be put in twice
                shown.preedit.isEmpty ? isCurrent(client) : finds(client)
            }
            guard goes else { return }
        }
        // an empty one told where there was none is an edit all the same to some programs
        if !shown.preedit.isEmpty || typing?.marked.isEmpty == false {
            let text = NSAttributedString(string: shown.preedit, attributes: [.underlineStyle: NSUnderlineStyle.single.rawValue])
            typing?.marked = shown.preedit
            client.setMarkedText(text, selectionRange: NSRange(location: Int(shown.cursor), length: 0), replacementRange: Self.anywhere)
        }
        // the next word may be elsewhere
        if composed, shown.preedit.isEmpty { typing?.looked = false }
        guard shown.window else { return telling ? () : hide() }
        place(client) { [typing, measure, engine] line, screen, scale in
            engine?.window(line: line, width: screen.width, height: screen.height, scale: scale, over: typing?.over ?? false, measure: measure)
        }
        if shown.passesMs > 0 { passes(after: shown.passesMs) }
    }

    // why nothing is typed with the engine, once, at the first key that would have been
    private func tell(_ client: Client) {
        let silence = failed == nil ? engine?.silence() : nil
        guard let text = failed ?? (silence?.long == true ? silence?.text : nil), text != told else { return }
        told = text
        say(text, client)
    }

    /// Beside what is typed, where something is.
    func say(_ text: String) {
        if let client = typing?.client { say(text, client) }
    }

    private func say(_ text: String, _ client: Client) {
        place(client) { [measure] line, screen, scale in
            macNotice(text: text, line: line, width: screen.width, height: screen.height, scale: scale, measure: measure)
        }
        telling = window.shown
        passes(after: macNoticeMs())
    }

    private func hide() {
        shows += 1
        telling = false
        typing?.over = false
        window.hide()
    }

    private func passes(after ms: UInt32) {
        let this = shows
        around.after(Double(ms) / 1000) { [weak self] in
            if self?.shows == this { self?.hide() }
        }
    }

    private static func line(_ client: Client, at index: Int = 0) -> Area {
        var line = NSRect.zero
        _ = client.attributes(forCharacterIndex: index, lineHeightRectangle: &line)
        return Area(line)
    }

    // Where the line is while nothing is marked; false: another field was entered meanwhile.
    private func finds(_ client: Client) -> Bool {
        let caret = Self.line(client)
        guard isCurrent(client) else { return false }
        if macSpot(caret: caret, last: nil, window: nil, displays: around.displays()) != nil { typing?.caret = caret }
        return true
    }

    /// From the line what is composed begins in to the one it ends in, where the field broke it.
    private func lines(_ client: Client) -> Area {
        let first = Self.line(client)
        guard let length = typing?.marked.utf16.count, length > 1 else { return first }
        let last = Self.line(client, at: length - 1), down = first.y - last.y
        guard last.height > 0, down >= first.height / 2, down <= 10 * first.height else { return first }
        return Area(x: first.x, y: last.y, width: first.width, height: down + first.height)
    }

    private func place(_ client: Client, _ lay: (Spot, CGSize, Double) -> MacWindow?) {
        let caret = lines(client)
        let level = Int(client.windowLevel())
        // after the last wait: another field may be entered in one, or what is composed ended
        guard isCurrent(client) else { return }
        let displays = around.displays()
        // believed: on some screen by itself
        let sure = macSpot(caret: caret, last: nil, window: nil, displays: displays)
        if sure != nil { typing?.caret = caret }
        // every window on the screen is listed to find the front one: only where nothing else says where
        guard let spot = sure ?? macSpot(caret: caret, last: typing?.caret, window: nil, displays: displays)
            ?? macSpot(caret: caret, last: nil, window: around.frontWindow(), displays: displays) else { return hide() }
        let display = displays[Int(spot.display)]
        let size = CGSize(width: display.room.width * display.scale, height: display.room.height * display.scale)
        guard let laid = lay(spot, size, display.scale), case let .scene(scene) = try? SceneBytes.read(laid.scene) else { return hide() }
        typing?.over = laid.over
        telling = false
        shows += 1
        window.show(scene, laid, on: display, over: level)
    }

    func copy(_ text: String) -> Bool { around.copy(text) }

    // MARK: the system's menu of the input method

    private static let retry = "retry"

    func menu(for target: AnyObject, action: Selector) -> NSMenu {
        lines = failed == nil ? engine?.menu() ?? [] : []
        if lines.isEmpty {
            let why = failed ?? engine?.silence()?.text ?? "引擎出错了，打不了中文。点「重试」"
            lines = [MacMenuLine(id: "", label: why, checked: false), MacMenuLine(id: Self.retry, label: "重试", checked: false)]
        }
        let menu = NSMenu()
        menu.autoenablesItems = false
        for (at, line) in lines.enumerated() {
            if line.id.isEmpty, line.label.isEmpty {
                menu.addItem(.separator())
                continue
            }
            let item = NSMenuItem(title: line.label, action: action, keyEquivalent: "")
            item.target = target
            item.tag = at
            item.isEnabled = !line.id.isEmpty
            item.state = line.checked ? .on : .off
            menu.addItem(item)
        }
        return menu
    }

    func chosen(_ tag: Int) {
        guard lines.indices.contains(tag) else { return }
        // the system starts it again at the next field
        if lines[tag].id == Self.retry { return around.quit() }
        guard let engine else { return }
        if let client = typing?.client { look(again: client) }
        let shown = engine.menuPick(id: lines[tag].id)
        speaks(shown)
        if let client = typing?.client { show(shown, client) }
    }
}

/// What the shell asks of the machine.
class Around {
    /// On the engine's thread.
    func copy(_ text: String) -> Bool {
        NSPasteboard.general.clearContents()
        return NSPasteboard.general.setString(text, forType: .string)
    }

    private static var names = 0
    private static var named: UInt8 = 0

    /// `uniqueClientIdentifierString` is another one at every call: the object alone is a field's own, by a number it
    /// carries, as another object may come to be where it was.
    func name(_ client: Client) -> String {
        if let name = objc_getAssociatedObject(client, &Self.named) as? String { return name }
        Self.names += 1
        let name = String(Self.names)
        objc_setAssociatedObject(client, &Self.named, name, .OBJC_ASSOCIATION_RETAIN)
        return name
    }

    func now() -> Int64 { Int64(ProcessInfo.processInfo.systemUptime * 1000) }

    /// When a button of the mouse last went down, in any program.
    func clickedAt() -> Int64 {
        let since = [CGEventType.leftMouseDown, .rightMouseDown].map { CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: $0) }
        return now() - Self.ms(ago: since.min()!)
    }

    /// Of a button never pressed it may be told as any number there is.
    static func ms(ago seconds: Double) -> Int64 { seconds < 1e9 ? Int64(seconds * 1000) : 1_000_000_000_000 }

    /// When the wheel was last turned, in any program.
    func wheeledAt() -> Int64 { now() - Self.ms(ago: CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: .scrollWheel)) }

    /// The modifiers held now, as an event has them.
    func flags() -> UInt64 { CGEventSource.flagsState(.combinedSessionState).rawValue }

    func after(_ seconds: Double, _ work: @escaping () -> Void) {
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds, execute: work)
    }

    func displays() -> [Display] { NSScreen.screens.map { Display(area: Area($0.frame), room: Area($0.visibleFrame), scale: $0.backingScaleFactor) } }

    func quit() { exit(0) }

    // when a program was slow
    private var slow: [String: Int64] = [:]
    private static let waitMs: Int64 = 30, againMs: Int64 = 60_000

    /// The text before the cursor, asked for at the first letter of a word alone. nil: the program tells none. The key waits
    /// for it, as a client is only to be called on the main thread; so a program that was slow is not asked again for a minute.
    func before(_ client: Client) -> String? {
        let program = client.bundleIdentifier() ?? ""
        let start = now()
        if let since = slow[program], start - since < Self.againMs { return nil }
        let late = { self.now() - start > Self.waitMs }
        let at = client.selectedRange()
        let text = late() ? nil : Self.text(client, before: at.location)
        slow[program] = late() ? now() : nil
        return text
    }

    // no more than 64 UTF-16 units before the cursor or the selection
    private static func text(_ client: Client, before at: Int) -> String? {
        guard at != NSNotFound, at >= 0 else { return nil }
        let range = NSRange(location: max(0, at - 64), length: min(64, at))
        guard range.length > 0 else { return "" }
        guard let text = client.attributedSubstring(from: range)?.string as NSString? else { return nil }
        // begun inside an emoji, it may have the half of it, or all and be one longer: either is left out
        let half = text.length > 0 && UTF16.isTrailSurrogate(text.character(at: 0))
        let whole = range.location > 0 && text.length == range.length + 1 && UTF16.isLeadSurrogate(text.character(at: 0))
        // some give all they have whatever is asked for
        guard text.length <= range.length || whole else { return nil }
        return text.substring(from: half ? 1 : whole ? 2 : 0)
    }

    func kind(_ client: Client) -> MacField { macField(bundle: client.bundleIdentifier(), holder: holder()) }

    /// Who has secure input on.
    func holder() -> Holder {
        guard IsSecureEventInputEnabled() else { return .nobody }
        let session = CGSessionCopyCurrentDictionary() as? [String: Any]
        return (session?["kCGSSessionSecureInputPID"] as? Int32).map(Self.program) ?? .unnamed
    }

    static func program(_ pid: Int32) -> Holder {
        guard let app = NSRunningApplication(processIdentifier: pid) else { return .unnamed }
        return .program(bundle: app.bundleIdentifier, regular: app.activationPolicy == .regular,
                        front: pid == NSWorkspace.shared.frontmostApplication?.processIdentifier)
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
