import UIKit

/// A field as the keyboard's document proxy shows it: its text and selection (UTF-16), its traits, and the news UIKit
/// tells the controller after each change, as FieldNewsTable has it for the field's kind. No marked text: the keyboard
/// never sets any. Held to a real proxy by ProxyCases.
final class FakeProxy: NSObject, UITextDocumentProxy {
    let kind: FieldNewsTable.Kind
    private(set) var text: String
    /// The cursor, or the selection, in UTF-16 units.
    private(set) var selection: NSRange
    private(set) var documentIdentifier = UUID()
    weak var controller: UIInputViewController?
    /// What the empty field shows, as a UI test reads its value.
    var placeholder = "在这里打字"
    /// The keyboard's own calls, in order.
    private(set) var calls: [String] = []
    /// The test app's `-sendAt`: the field cleared 100 ms after its text first reads so (a message sent).
    var sendAt: String?

    /// A web page's field that holds so many UTF-16 units and tells nothing of what it refuses: the proxy shows that as
    /// taken till a move of the cursor, told first as the proxy was before it, then as the page has it.
    var room: Int? {
        didSet { page = room.map { _ in (text, selection) } }
    }
    /// An app that keeps the cursor where it is, telling nothing of a move asked for.
    var holdsCursor = false
    /// What the page has, where it may be other than what the proxy shows.
    private var page: (text: String, selection: NSRange)?

    var keyboardType: UIKeyboardType = .default
    var returnKeyType: UIReturnKeyType = .default
    var autocapitalizationType: UITextAutocapitalizationType = .sentences
    var autocorrectionType: UITextAutocorrectionType = .default
    var spellCheckingType: UITextSpellCheckingType = .default
    var isSecureTextEntry: Bool {
        get {
            asked += 1
            return secret
        }
        set { secret = newValue }
    }
    private var secret = false
    /// How often the keyboard read the text or whether it is secret: never between textWillChange and textDidChange,
    /// where the real one may crash.
    private(set) var asked = 0
    /// The app does not say whether the field is secret: the trait is not answered at all.
    var secretUnsaid = false
    var textContentType: UITextContentType!

    init(kind: FieldNewsTable.Kind, text: String = "") {
        self.kind = kind
        self.text = text
        selection = NSRange(location: text.utf16.count, length: 0)
        super.init()
        traitsAsMeasured()
    }

    private func traitsAsMeasured() {
        let t = FieldNewsTable.traits[kind] ?? .init()
        textContentType = t.content.map(UITextContentType.init(rawValue:))
        keyboardType = UIKeyboardType(rawValue: t.keyboard) ?? .default
        returnKeyType = UIReturnKeyType(rawValue: t.returnKey) ?? .default
        autocapitalizationType = UITextAutocapitalizationType(rawValue: t.capitals) ?? .sentences
        autocorrectionType = t.corrects ? .default : .no
        isSecureTextEntry = t.secret ?? false
    }

    override func responds(to selector: Selector!) -> Bool {
        if secretUnsaid, selector == #selector(getter: UITextInputTraits.isSecureTextEntry) { return false }
        return super.responds(to: selector)
    }

    /// The value a UI test reads off the field.
    var value: String {
        let there = page?.text ?? text
        return there.isEmpty ? placeholder : there
    }

    // MARK: what the keyboard reads

    private var units: [UInt16] { Array(text.utf16) }

    private func string(_ r: Range<Int>) -> String { String(decoding: units[r], as: UTF16.self) }

    var documentContextBeforeInput: String? {
        asked += 1
        let end = selection.location
        let reach = FieldNewsTable.reach[kind]?.before
        // nothing there is nil, not "", as ProxyCases found
        return end == 0 ? nil : string(max(0, end - (reach ?? end))..<end)
    }

    var documentContextAfterInput: String? {
        asked += 1
        let start = selection.location + selection.length
        let reach = FieldNewsTable.reach[kind]?.after
        let n = units.count
        return start == n ? nil : string(start..<min(n, start + (reach ?? n)))
    }

    var selectedText: String? { selection.length == 0 ? nil : string(selection.location..<selection.location + selection.length) }

    var documentInputMode: UITextInputMode? { nil }

    var hasText: Bool { !text.isEmpty }

    // MARK: the keyboard's edits

    func insertText(_ s: String) {
        calls.append("insert \(s)")
        onPage { if text.utf16.count + s.utf16.count <= room ?? .max { replace(selection, with: s) } }
        replace(selection, with: s)
        tell(.keyboardInsert)
        sent()
    }

    func deleteBackward() {
        calls.append("delete")
        onPage { erase() }
        erase()
        tell(.keyboardDelete)
        sent()
    }

    private func erase() {
        if selection.length > 0 {
            replace(selection, with: "")
        } else if selection.location > 0 {
            // one character as Swift counts them (a grapheme cluster): what ProxyCases hold the real one to
            let before = string(0..<selection.location)
            let last = before.last.map { String($0).utf16.count } ?? 1
            replace(NSRange(location: selection.location - last, length: last), with: "")
        }
    }

    /// [act] done to what the page has.
    private func onPage(_ act: () -> Void) {
        guard let there = page else { return }
        let shown = (text, selection)
        (text, selection) = there
        act()
        page = (text, selection)
        (text, selection) = shown
    }

    private func sent() {
        guard let at = sendAt, text.lowercased() == at else { return }
        sendAt = nil
        _ = KeyClock.after(0.1) { [weak self] in self?.appSets("") }
    }

    func adjustTextPosition(byCharacterOffset offset: Int) {
        calls.append("move \(offset)")
        if holdsCursor { return }
        let shown = (text, selection)
        onPage { stepOnPage(offset) }
        step(offset)
        guard page != nil else { return tell(.keyboardMove) }
        for old in [true, false] {
            DispatchQueue.main.async { [weak self] in
                guard let self, let page = self.page else { return }
                self.controller?.textWillChange(nil)
                (self.text, self.selection) = old ? shown : page
                self.controller?.textDidChange(nil)
            }
        }
    }

    /// A page's cursor goes by characters (an emoji is one), a native field's by UTF-16 units (testWebMoves).
    private func stepOnPage(_ offset: Int) {
        let all = text as NSString, end = selection.location + selection.length
        let on = offset > 0 ? all.substring(from: end) : all.substring(to: selection.location)
        guard abs(offset) <= on.count else { return }
        let units = (offset > 0 ? on.prefix(offset) : on.suffix(-offset)).utf16.count
        step(offset > 0 ? units : -units)
    }

    private func step(_ offset: Int) {
        // in UTF-16 units, and a move past either end not made at all: what ProxyCases found the real one does
        let to = selection.location + (offset > 0 ? selection.length : 0) + offset
        if (0...text.utf16.count).contains(to) { selection = NSRange(location: to, length: 0) }
    }

    func setMarkedText(_ markedText: String?, selectedRange: NSRange) {
        preconditionFailure("the keyboard sets no marked text")
    }

    func unmarkText() {
        preconditionFailure("the keyboard sets no marked text")
    }

    private func replace(_ r: NSRange, with s: String) {
        text = (text as NSString).replacingCharacters(in: r, with: s)
        selection = NSRange(location: r.location + s.utf16.count, length: 0)
    }

    // MARK: what the app does to it

    /// The app sets its text (a chat's send), the cursor at the end.
    func appSets(_ s: String) {
        text = s
        selection = NSRange(location: s.utf16.count, length: 0)
        tell(.appText)
    }

    /// A tap in the field puts the cursor at [at] (UTF-16).
    func tapCursor(at: Int) {
        selection = NSRange(location: min(max(0, at), text.utf16.count), length: 0)
        tell(.tapCursor)
    }

    /// The user selects [r] (UTF-16).
    func select(_ r: NSRange) {
        selection = r
        tell(.appSelection)
    }

    /// Another field of the same kind: another document.
    func another(text: String = "") {
        traitsAsMeasured()
        self.text = text
        selection = NSRange(location: text.utf16.count, length: 0)
        documentIdentifier = UUID()
        (room, holdsCursor) = (nil, false)
    }

    /// What UIKit tells after [act], later on the main queue, as the table says.
    func tell(_ act: FieldNewsTable.Act) {
        guard let news = FieldNewsTable.news[kind]?[act].map({ $0.map(\.upperBound) }), news != [0, 0, 0] else { return }
        DispatchQueue.main.async { [weak self] in
            guard let c = self?.controller else { return }
            for _ in 0..<news[0] { c.textWillChange(nil) }
            for _ in 0..<news[1] { c.textDidChange(nil) }
            for _ in 0..<news[2] { c.selectionDidChange(nil) }
        }
    }
}
