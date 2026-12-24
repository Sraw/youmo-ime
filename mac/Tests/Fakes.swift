import AppKit
import InputMethodKit

/// A program's field, with what was done to it in order.
class FakeField: NSObject, IMKTextInput {
    var program: String? = "com.apple.TextEdit"
    var name = "field"
    var text = "", marked = ""
    var said: [String] = []
    var caret = NSRect(x: 300, y: 500, width: 1, height: 18)
    var insideMarked = false

    private func string(_ s: Any!) -> String { (s as? NSAttributedString)?.string ?? s as? String ?? "" }
    var onInsert: (String) -> Void = { _ in }
    func insertText(_ s: Any!, replacementRange _: NSRange) {
        onInsert(string(s))
        said.append("insert \(string(s))")
        text += string(s)
        marked = ""
    }
    /// A key the input method left to the program.
    func typed(_ s: String, _ code: UInt16) {
        if code == 51 { text = String(text.dropLast()) } else if (s.unicodeScalars.first?.value ?? 0) >= 0x20 { text += s }
    }
    func setMarkedText(_ s: Any!, selectionRange: NSRange, replacementRange _: NSRange) {
        said.append("mark \(string(s))|\(selectionRange.location)")
        marked = string(s)
    }
    /// Where the cursor or a selection is; its end otherwise.
    var selected: NSRange?
    func selectedRange() -> NSRange { selected ?? NSRange(location: text.utf16.count, length: 0) }
    func markedRange() -> NSRange { NSRange(location: text.utf16.count, length: marked.utf16.count) }
    /// The program tells its text, all of it whatever is asked for where `tells` is more than the range.
    var tells = true, tellsAll = false
    var read: [NSRange] = []
    /// How long it takes to tell it, in seconds.
    var late = 0.0
    func attributedSubstring(from range: NSRange) -> NSAttributedString! {
        read.append(range)
        Thread.sleep(forTimeInterval: late)
        guard tells else { return nil }
        return NSAttributedString(string: tellsAll ? text : (text as NSString).substring(with: range))
    }
    func length() -> Int { XCTFailRead(); return 0 }
    func characterIndex(for _: NSPoint, tracking _: IMKLocationToOffsetMappingMode, inMarkedRange: UnsafeMutablePointer<ObjCBool>!) -> Int {
        inMarkedRange?.pointee = ObjCBool(insideMarked)
        return 0
    }
    func attributes(forCharacterIndex _: Int, lineHeightRectangle: UnsafeMutablePointer<NSRect>!) -> [AnyHashable: Any]! {
        lineHeightRectangle?.pointee = caret
        return [:]
    }
    func validAttributesForMarkedText() -> [Any]! { [] }
    func overrideKeyboard(withKeyboardNamed _: String!) {}
    func selectMode(_: String!) {}
    func supportsUnicode() -> Bool { true }
    func bundleIdentifier() -> String! { program }
    func windowLevel() -> CGWindowLevel { 25 }
    func supportsProperty(_: TSMDocumentPropertyTag) -> Bool { false }
    func uniqueClientIdentifierString() -> String! { name }
    func string(from _: NSRange, actualRange _: NSRangePointer!) -> String! { XCTFailRead(); return nil }
    func firstRect(forCharacterRange _: NSRange, actualRange _: NSRangePointer!) -> NSRect { caret }
}

/// Composes letters as they come and puts in 你好 at a space; takes nothing else. Its own bookkeeping is what it was told.
final class FakeEngine: Engine {
    var composed = ""
    var chinese = true
    var answers = true
    var said: [String] = []
    var laid: MacWindow?
    var asked: (line: Spot, screen: CGSize, scale: Double)?
    var before: [String?] = []
    var tips = false
    /// The next space puts in 你 alone, and the rest stays composed.
    var part = false
    var lines: [MacMenuLine] = []

    private func shown(taken: Bool = false, put: String = "", window: Bool = false, passing: Bool = false) -> MacShown {
        MacShown(taken: taken, put: put, preedit: composed, cursor: UInt32(composed.count), window: window, passing: passing)
    }

    func key(key: MacKey, before: String?) -> MacShown {
        guard answers else { return shown(put: finish()) }
        said.append("key \(key.sym)")
        if reads(key: key) { self.before.append(before) }
        if key.sym == 0xFFE1, key.up {
            chinese.toggle()
            return shown(window: tips, passing: tips)
        }
        let plain = !key.up && key.states == 0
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
        said.append("focus \(field.map(String.init) ?? "none")\(kind.secret ? " secret" : "")\(kind.private ? " private" : "")")
    }

    func finish() -> String {
        defer { composed = "" }
        if !composed.isEmpty { said.append("finish") }
        return composed
    }

    func clicked() -> MacShown {
        said.append("clicked")
        return shown(window: !composed.isEmpty)
    }

    var silent: MacSilence?
    func silence() -> MacSilence? { silent }

    var layouts = 0
    func window(line: Spot, width: Double, height: Double, scale: Double, over _: Bool, measure _: MacMeasure) -> MacWindow? {
        layouts += 1
        asked = (line, CGSize(width: width, height: height), scale)
        return laid
    }

    func menu() -> [MacMenuLine] { lines }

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
