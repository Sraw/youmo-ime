import AppKit
import InputMethodKit

/// A program's field, with what was done to it in order.
final class FakeField: NSObject, IMKTextInput {
    var program: String? = "com.apple.TextEdit"
    var name = "field"
    var text = "", marked = ""
    var said: [String] = []
    var caret = NSRect(x: 300, y: 500, width: 1, height: 18)
    var insideMarked = false

    private func string(_ s: Any!) -> String { (s as? NSAttributedString)?.string ?? s as? String ?? "" }
    func insertText(_ s: Any!, replacementRange _: NSRange) {
        said.append("insert \(string(s))")
        text += string(s)
        marked = ""
    }
    func setMarkedText(_ s: Any!, selectionRange: NSRange, replacementRange _: NSRange) {
        said.append("mark \(string(s))|\(selectionRange.location)")
        marked = string(s)
    }
    func selectedRange() -> NSRange { NSRange(location: text.utf16.count, length: 0) }
    func markedRange() -> NSRange { NSRange(location: text.utf16.count, length: marked.utf16.count) }
    func attributedSubstring(from _: NSRange) -> NSAttributedString! { XCTFailRead(); return nil }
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
    var laid: Laid?
    var asked: (line: Spot, screen: CGSize, scale: Double)?

    func key(_ key: MacKey, field: UInt32) -> Shown? {
        guard answers else { composed = ""; return nil }
        said.append("key \(key.sym) \(field)")
        if key.sym == 0xFFE1, key.up { chinese.toggle() }
        let plain = !key.up && key.states == 0
        if chinese, plain, (0x61...0x7A).contains(key.sym) {
            composed.unicodeScalars.append(Unicode.Scalar(UInt32(key.sym))!)
            return Shown(taken: true, preedit: composed, cursor: composed.count, window: true)
        }
        if plain, key.sym == 0x20, !composed.isEmpty {
            composed = ""
            return Shown(taken: true, commit: "你好")
        }
        return Shown(preedit: composed, cursor: composed.count, window: !composed.isEmpty)
    }

    func focus(_ field: UInt32?, _ kind: MacField) -> Shown? {
        composed = ""
        said.append("focus \(field.map(String.init) ?? "none")\(kind.secret ? " secret" : "")\(kind.private ? " private" : "")")
        return Shown()
    }

    func reset(field: UInt32) {
        composed = ""
        said.append("reset \(field)")
    }

    func window(line: Spot, screen: CGSize, scale: Double, measure _: @escaping (Lacking) -> SceneSize) -> Laid? {
        asked = (line, screen, scale)
        return laid
    }
}

/// One 2x screen, a clock moved by hand.
final class FakeAround: Around {
    var time: Int64 = 0
    var held = Secure.off
    var front: Area? = Area(x: 100, y: 90, width: 800, height: 600)
    private var waiting: [(at: Int64, work: () -> Void)] = []

    override func now() -> Int64 { time }
    override func after(_ seconds: Double, _ work: @escaping () -> Void) { waiting.append((time + Int64(seconds * 1000), work)) }
    override func displays() -> [Display] { [Display(area: Area(x: 0, y: 0, width: 1512, height: 982), scale: 2)] }
    override func secure() -> Secure { held }
    override func frontWindow() -> Area? { front }

    func pass(_ ms: Int64) {
        time += ms
        let due = waiting.filter { $0.at <= time }
        waiting.removeAll { $0.at <= time }
        due.forEach { $0.work() }
    }
}
