import AppKit
import InputMethodKit

/// A program's field, with what was done to it in order.
class FakeField: NSObject, IMKTextInput {
    /// As InputMethodKit's own, which raises on any other thread and so ends the process.
    private static func onMain() { precondition(Thread.isMainThread, "a client called off the main thread") }

    var program: String? = "com.apple.TextEdit"
    /// Another one is another field in the same object.
    var name = "field"
    var text = "", marked = ""
    var said: [String] = []
    var caret = NSRect(x: 300, y: 500, width: 1, height: 18)
    /// It tells where its cursor is only while nothing is marked, as Spotlight does.
    var shy = false
    var insideMarked = false
    /// What macOS does inside the wait for the program's answer, by the name of the call; an activation comes there too.
    var during: (String) -> Void = { _ in }
    var sleeps: (Double) -> Void = { Thread.sleep(forTimeInterval: $0) }

    private func string(_ s: Any!) -> String { (s as? NSAttributedString)?.string ?? s as? String ?? "" }
    var onInsert: (String) -> Void = { _ in }
    func insertText(_ s: Any!, replacementRange _: NSRange) {
        Self.onMain()
        onInsert(string(s))
        said.append("insert \(string(s))")
        text += string(s)
        marked = ""
        during("insert")
    }
    /// A key the input method left to the program.
    func typed(_ s: String, _ code: UInt16) {
        if code == 51 { text = String(text.dropLast()) } else if (s.unicodeScalars.first?.value ?? 0) >= 0x20 { text += s }
    }
    func setMarkedText(_ s: Any!, selectionRange: NSRange, replacementRange _: NSRange) {
        Self.onMain()
        said.append("mark \(string(s))|\(selectionRange.location)")
        marked = string(s)
        during("mark")
    }
    /// Where the cursor or a selection is; its end otherwise.
    var selected: NSRange?
    func selectedRange() -> NSRange {
        Self.onMain()
        asked += 1
        sleeps(lateAt)
        during("cursor")
        return selected ?? NSRange(location: text.utf16.count, length: 0)
    }
    func markedRange() -> NSRange {
        Self.onMain()
        during("marked")
        if marked.isEmpty { return NSRange(location: NSNotFound, length: NSNotFound) }
        return NSRange(location: text.utf16.count, length: marked.utf16.count)
    }
    /// The program tells its text, all of it whatever is asked for where `tells` is more than the range.
    var tells = true, tellsAll = false
    var read: [NSRange] = []
    /// How long it takes to tell it, and where the cursor is, in seconds; how often it was asked for that.
    var late = 0.0, lateAt = 0.0
    var asked = 0
    func attributedSubstring(from range: NSRange) -> NSAttributedString! {
        Self.onMain()
        read.append(range)
        sleeps(late)
        during("text")
        guard tells else { return nil }
        return NSAttributedString(string: tellsAll ? text : (text as NSString).substring(with: range))
    }
    func length() -> Int {
        Self.onMain()
        XCTFailRead()
        return 0
    }
    func characterIndex(for _: NSPoint, tracking _: IMKLocationToOffsetMappingMode, inMarkedRange: UnsafeMutablePointer<ObjCBool>!) -> Int {
        Self.onMain()
        inMarkedRange?.pointee = ObjCBool(insideMarked)
        return 0
    }
    /// The character of what is marked that the field's next line begins with, and that line.
    var wraps: (at: Int, line: NSRect)?
    func attributes(forCharacterIndex index: Int, lineHeightRectangle: UnsafeMutablePointer<NSRect>!) -> [AnyHashable: Any]! {
        Self.onMain()
        lineHeightRectangle?.pointee = marked.isEmpty || !shy ? wraps.map { index >= $0.at ? $0.line : caret } ?? caret : .zero
        during("line")
        return [:]
    }
    func validAttributesForMarkedText() -> [Any]! {
        Self.onMain()
        return []
    }
    func overrideKeyboard(withKeyboardNamed _: String!) {
        Self.onMain()
    }
    func selectMode(_: String!) {
        Self.onMain()
    }
    func supportsUnicode() -> Bool {
        Self.onMain()
        return true
    }
    func bundleIdentifier() -> String! {
        Self.onMain()
        during("program")
        return program
    }
    func windowLevel() -> CGWindowLevel {
        Self.onMain()
        during("level")
        return 25
    }
    func supportsProperty(_: TSMDocumentPropertyTag) -> Bool {
        Self.onMain()
        return false
    }
    func uniqueClientIdentifierString() -> String! {
        Self.onMain()
        // as macOS 27 has it
        return UUID().uuidString
    }
    func string(from _: NSRange, actualRange _: NSRangePointer!) -> String! {
        Self.onMain()
        XCTFailRead()
        return nil
    }
    func firstRect(forCharacterRange _: NSRange, actualRange _: NSRangePointer!) -> NSRect {
        Self.onMain()
        return caret
    }
}

extension Display {
    /// One with neither Dock nor menu bar.
    init(area: Area, scale: Double) { self.init(area: area, room: area, scale: scale) }
}

extension PictureView {
    /// Its own drawing, as its window would have it.
    func image() -> NSBitmapImageRep {
        let image = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(bounds.width * scale), pixelsHigh: Int(bounds.height * scale), bitsPerSample: 8,
                                     samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
            .retagging(with: .sRGB)!
        image.size = bounds.size
        cacheDisplay(in: bounds, to: image)
        return image
    }
}

extension CandidateView {
    /// The middle of `what`; else where nothing is.
    func mouse(_ type: NSEvent.EventType, _ what: MacTarget?, flags: NSEvent.ModifierFlags = [], count: Int = 1) {
        var at = NSPoint(x: bounds.maxX - 1, y: bounds.maxY - 1)
        if let part = laid?.parts.first(where: { $0.what == what }) {
            at = NSPoint(x: (start.x + (part.left + part.right) / 2) / scale, y: (start.y + (part.top + part.bottom) / 2) / scale)
        } else { precondition(what == nil, "no \(what!)") }
        let event = NSEvent.mouseEvent(with: type, location: convert(at, to: nil), modifierFlags: flags, timestamp: 1, windowNumber: 0,
                                       context: nil, eventNumber: 0, clickCount: count, pressure: 1)!
        switch type {
        case .leftMouseDown: mouseDown(with: event)
        case .leftMouseUp: mouseUp(with: event)
        case .rightMouseDown: rightMouseDown(with: event)
        default: rightMouseUp(with: event)
        }
    }

    func click(_ what: MacTarget?, right: Bool = false, flags: NSEvent.ModifierFlags = [], count: Int = 1) {
        mouse(right ? .rightMouseDown : .leftMouseDown, what, flags: flags, count: count)
        mouse(right ? .rightMouseUp : .leftMouseUp, what, count: count)
    }

    func roll(_ by: Int32, precise: Bool = false, begins: Bool = false, momentum: Bool = false) {
        let event = CGEvent(scrollWheelEvent2Source: nil, units: precise ? .pixel : .line, wheelCount: 1, wheel1: by, wheel2: 0, wheel3: 0)!
        event.setIntegerValueField(.scrollWheelEventScrollPhase, value: momentum ? 0 : begins ? 1 : 2)
        event.setIntegerValueField(.scrollWheelEventMomentumPhase, value: momentum ? 2 : 0)
        scrollWheel(with: NSEvent(cgEvent: event)!)
    }
}

/// Composes letters as they come and puts in 你好 at a space; takes nothing else. Its own bookkeeping is what it was told.
final class FakeEngine: Engine {
    var composed = ""
    var chinese = true
    /// The rest of a word that was ended is the program's, until something else is heard.
    private var unheard = false
    var answers = true
    var said: [String] = []
    var laid: MacWindow?
    var asked: (line: Spot, screen: CGSize, scale: Double)?
    var before: [String?] = []
    /// How long what a Shift turned is said, in ms; 0: not at all.
    var tips: UInt32 = 0
    /// The cursor is before what is composed.
    var back = false
    /// The next space puts in 你 alone, and the rest stays composed.
    var part = false
    var lines: [MacMenuLine] = []

    private func shown(taken: Bool = false, put: String = "", window: Bool = false, passesMs: UInt32 = 0) -> MacShown {
        MacShown(taken: taken, put: put, preedit: composed, cursor: back ? 0 : UInt32(composed.count), window: window, passesMs: passesMs,
                 againMs: spoken.isEmpty ? nil : 100, same: false)
    }

    func key(key: MacKey, before: String?) -> MacShown {
        guard answers else {
            defer { unheard = false }
            return shown(put: finish())
        }
        said.append("key \(key.sym)")
        times.append(key.timeMs)
        if reads(key: key) { self.before.append(before) }
        if key.sym == 0xFFE1, key.up {
            chinese.toggle()
            return shown(window: tips > 0, passesMs: tips)
        }
        let plain = !key.up && key.states == 0, letter = (0x61...0x7A).contains(key.sym)
        if !key.up, !letter { unheard = false }
        if unheard, letter { return shown() }
        if chinese, plain, (0x61...0x7A).contains(key.sym) {
            composed.unicodeScalars.append(Unicode.Scalar(UInt32(key.sym))!)
            return shown(taken: true, window: true)
        }
        if plain, key.sym == 0x20, part {
            part = false
            composed = "hao"
            return shown(taken: true, put: "你", window: true)
        }
        if plain, key.sym == 0x20, !composed.isEmpty {
            composed = ""
            return shown(taken: true, put: "你好")
        }
        return shown(window: !composed.isEmpty)
    }

    func reads(key: MacKey) -> Bool { composed.isEmpty && !key.up && (0x61...0x7A).contains(key.sym) }

    func focus(field: UInt32?, kind: MacField) {
        composed = ""
        unheard = false
        said.append("focus \(field.map(String.init) ?? "none")\(kind.secret ? " secret" : "")\(kind.private ? " private" : "")")
    }

    func finish() -> String {
        defer { composed = "" }
        unheard = unheard || !composed.isEmpty
        if !composed.isEmpty { said.append("finish") }
        return composed
    }

    func clicked() -> MacShown {
        said.append("clicked")
        unheard = false
        return shown(window: !composed.isEmpty)
    }

    /// What a talk's next answers are, one an asking; the last one has no other after it.
    var spoken: [MacShown] = []
    var flags: [UInt64] = []
    var wheeled: [Bool] = []
    func speak(flags: UInt64, wheeled: Bool) -> MacShown? {
        said.append("speak")
        self.flags.append(flags)
        self.wheeled.append(wheeled)
        guard !spoken.isEmpty else { return nil }
        let shown = spoken.removeFirst()
        composed = shown.preedit
        return shown
    }

    /// What the next key has go in ahead of it, and what comes to pass in that time.
    var last: MacShown?
    var times: [Int64] = []
    var meanwhile: () -> Void = {}
    func lastWords(key _: MacKey) -> MacShown? {
        guard let last else { return nil }
        said.append("last")
        self.last = nil
        meanwhile()
        composed = last.preedit
        return last
    }

    var silent: MacSilence?
    func silence() -> MacSilence? { silent }

    var layouts = 0
    func window(line: Spot, width: Double, height: Double, scale: Double, over _: Bool, measure _: MacMeasure) -> MacWindow? {
        layouts += 1
        asked = (line, CGSize(width: width, height: height), scale)
        return composed.isEmpty && tips == 0 ? nil : laid
    }

    func menu() -> [MacMenuLine] { lines }

    func mouse(did: MacDid) -> MacShown? {
        said.append("\(did)")
        guard case .clicked = did, !composed.isEmpty else { return nil }
        composed = ""
        return shown(put: "拟好")
    }

    func menuPick(id: String) -> MacShown {
        said.append("menu \(id)")
        return shown()
    }
}

/// One 2x screen, a clock moved by hand.
final class FakeAround: Around {
    var time: Int64 = 0
    var held = Holder.nobody
    var listed = 0
    var front: Area? = Area(x: 100, y: 90, width: 800, height: 600)
    private var waiting: [(at: Int64, work: () -> Void)] = []

    var ended = false

    override func quit() { ended = true }
    override func name(_ client: Client) -> String { super.name(client) + ((client as? FakeField)?.name ?? "") }
    var click: Int64 = -1
    override func clickedAt() -> Int64 { click }
    var wheel: Int64 = -1
    override func wheeledAt() -> Int64 { wheel }
    var modifiers: UInt64 = 0
    override func flags() -> UInt64 { modifiers }
    override func now() -> Int64 { time }
    override func after(_ seconds: Double, _ work: @escaping () -> Void) { waiting.append((time + Int64(seconds * 1000), work)) }
    override func displays() -> [Display] { [Display(area: Area(x: 0, y: 0, width: 1512, height: 982), scale: 2)] }
    override func holder() -> Holder { held }
    override func frontWindow() -> Area? {
        listed += 1
        return front
    }

    func pass(_ ms: Int64) {
        time += ms
        let due = waiting.filter { $0.at <= time }
        waiting.removeAll { $0.at <= time }
        due.forEach { $0.work() }
    }
}
