import UIKit
import XCTest

/// The UI tests' words over the harness: `app.buttons["key-n"].tap()`, `field`, `launch(...)` as TypingUITests has
/// them, so a test moved here reads as it did there and keeps its assertions. Waiting is on the keyboard's own clock.
class HarnessCase: XCTestCase {
    var h: KeyboardHarness!
    // not optional: a message's app.debugDescription would be the Optional's
    var app: HApp { HApp(h) }

    override func setUp() {
        continueAfterFailure = false
    }

    override func tearDown() {
        // what the keyboard did to the field, for a failure's log
        if let h, (testRun?.failureCount ?? 0) > 0 { print("field calls: \(h.proxy.calls.suffix(40))") }
        h?.tearDown()
        h = nil
        super.tearDown()
    }

    /// [check] of each of [rows], those after a wrong one too; then one failure that names the wrong ones.
    func eachRow<Row>(_ rows: [Row], _ name: (Row) -> String = { "\($0)" }, file: StaticString = #filePath, line: UInt = #line,
                      _ check: (Row) throws -> Void) throws {
        var wrong: [String] = []
        continueAfterFailure = true
        defer { continueAfterFailure = false }
        for row in rows {
            let before = testRun?.failureCount ?? 0
            do { try check(row) } catch where !(error is XCTSkip) { XCTFail("\(name(row)): \(error)", file: file, line: line) }
            if (testRun?.failureCount ?? 0) > before { wrong.append(name(row)) }
        }
        continueAfterFailure = false
        XCTAssertEqual(wrong, [], "the rows that are wrong", file: file, line: line)
    }

    /// A harness on a field of [kind] with [text], the keyboard not shown yet.
    func harness(_ kind: FieldNewsTable.Kind = .swiftui, text: String = "", pack: Bool = true) throws {
        h?.tearDown()
        h = try KeyboardHarness(field: kind, text: text, pack: pack)
    }

    /// As TypingUITests.launch: the settings its launch arguments write, then our keyboard in the field on the first of
    /// [methods].
    func launch(level: String? = nil, _ more: [String] = [], nine: Bool = false, methods: String = "engine-pinyin,keyboard-us",
                options: String = "", key: String? = nil) throws {
        var args = more + ["-pinyinKeyboard", nine ? "NineKeys" : "Full", "-inputMethods", methods, "-engineOptions", options]
        if let level { args += ["-modelLevel", level] }
        let text = value(of: "-text", in: args) ?? ""
        // launched again: a new process on the settings kept, the field as the app starts it
        if h == nil { try harness(text: text) } else { h.relaunched(text: text) }
        try h.settings.asTheApp { try written(args) }
        h.show()
        XCTAssertTrue(app.buttons["key-space"].waitForExistence(timeout: 5), app.debugDescription)
        let first = String(methods.split(separator: ",")[0])
        for _ in 0..<9 where method != names[first] { app.buttons["key-lang"].tap() }
        XCTAssertEqual(method, names[first])
        XCTAssertTrue(app.buttons[key ?? (nine ? "key-6" : "key-n")].waitForExistence(timeout: 5), app.debugDescription)
    }

    /// The notice is one line of the bar's: smaller, not cut.
    func assertNoticeWhole(line: UInt = #line) {
        guard let said = label("notice", in: h.window), let text = said.text else { return XCTFail("no notice", line: line) }
        let width = text.size(withAttributes: [.font: UIFont.systemFont(ofSize: 14)]).width
        XCTAssertLessThanOrEqual(width * (said.adjustsFontSizeToFitWidth ? said.minimumScaleFactor : 1), said.bounds.width, line: line)
    }

    func label(_ id: String, in view: UIView) -> UILabel? {
        if let l = view as? UILabel, l.accessibilityIdentifier == id { return l }
        return view.subviews.lazy.compactMap { self.label(id, in: $0) }.first
    }

    let names = ["engine-pinyin": "拼音", "engine-shuangpin": "双拼", "engine-wubi": "五笔", "engine-wubipinyin": "五笔拼音",
                 "engine-cangjie": "仓颉", "engine-ziranma": "自然码", "engine-erbi": "二笔", "engine-stroke": "笔画",
                 "keyboard-us": "英文"]

    /// The input method's name, on Space.
    var method: String {
        String(app.buttons["key-space"].label.split(whereSeparator: { " ，".contains($0) }).last ?? "")
    }

    private func value(of name: String, in args: [String]) -> String? {
        args.firstIndex(of: name).flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil }
    }

    /// What YoumoApp.init and the test page write for these launch arguments, into the harness's settings and field.
    private func written(_ args: [String]) throws {
        let s = h.settings
        var i = 0
        while i < args.count {
            let name = args[i], v = i + 1 < args.count ? args[i + 1] : ""
            i += 2
            switch name {
            case "-modelLevel": s.set(v.capitalized, forKey: Shared.modelLevelKey)
            case "-pinyinKeyboard": s.set(v, forKey: Shared.pinyinKeyboardKey)
            case "-inputMethods": s.set(InputMethod.json(v.split(separator: ",").map(String.init)), forKey: InputMethod.listKey)
            case "-engineOptions":
                let keyboards = ["shuangpin_keyboard", "english_keyboard", "t9_multi_tap", "t9_english_typing", "toolbar_buttons"]
                    + SizeKeys.all
                for k in settingKeys(engine: true) + ["key_drawing", "key_swipes", "key_lists", "scroll_lists", "two_finger_gestures"] + keyboards
                where k != Shared.modelLevelKey {
                    s.removeObject(forKey: k)
                }
                for o in v.split(separator: ",") {
                    let pair = o.split(separator: "=", maxSplits: 1).map(String.init)
                    if pair.count == 2 {
                        s.set(Bool(pair[1].lowercased()) ?? pair[1].replacingOccurrences(of: "\\n", with: "\n") as Any, forKey: pair[0])
                    }
                }
            case "-nineLetters": s.set(v, forKey: "t9_letters")
            case "-testSwitchKey": s.set(v == "YES", forKey: Shared.testSwitchKey)
            case "-text": break
            case "-fieldKeyboard": h.proxy.keyboardType = v == "email" ? .emailAddress : .default
            case "-fieldCaps":
                h.proxy.autocapitalizationType = v == "never" ? .none : .sentences
                // as the app's: the field's capitals no longer turn 句首自动大写 off
                if v == "never" { s.set(false, forKey: Shared.englishAutoCapsKey) }
            case "-submitLabel":
                h.proxy.returnKeyType = ["go": .go, "search": .search, "send": .send, "next": .next, "done": .done][v] ?? .default
            case "-testTheme":
                let from = URL(fileURLWithPath: ProcessInfo.processInfo.environment["YOUMO_THEMES"] ?? "").appendingPathComponent(v)
                let to = h.home.appendingPathComponent("test-themes/\(v)", isDirectory: true)
                try FileManager.default.createDirectory(at: to.deletingLastPathComponent(), withIntermediateDirectories: true)
                try FileManager.default.copyItem(at: from, to: to)
                s.set(v, forKey: Shared.testThemeKey)
            case "-codeField", "-testPanels", "-fieldTests": break
            case "-sendAt": h.proxy.sendAt = v
            case "-fillClips":
                // TestPanelFields' fill: that many of 最近, the clipboard's settings as installed
                let n = Int(v) ?? 0
                for key in [ClipSettings.limitKey, ClipSettings.pageKey, ClipSettings.onKey] { s.removeObject(forKey: key) }
                PasteMarks.seen = UIPasteboard.general.changeCount
                let dir = h.home.appendingPathComponent("clipboard")
                let clips: [[String: Any]] = (0..<n).map {
                    ["id": $0 + 1, "text": "第 \($0) 条 " + String(repeating: "剪贴板里的一段文字 clip ", count: 1 + $0 % 12),
                     "favorite": false, "time": $0 + 1]
                }
                try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
                try JSONSerialization.data(withJSONObject: ["v": 1, "next": n + 1, "clips": clips] as [String: Any])
                    .write(to: dir.appendingPathComponent("clips.json"), options: .atomic)
                if n > 3 { s.set(ClipSettings.unlimited, forKey: ClipSettings.limitKey) }
            case "-testAddresses":
                let book = h.home.appendingPathComponent("addresses", isDirectory: true)
                try putAddressData(dir: book.path, data: AddressData(counts: "", addresses: v), merge: false)
            default: XCTFail("the harness does not know the launch argument \(name)")
            }
        }
    }

    func at(_ key: String) -> CGPoint {
        let f = app.buttons["key-" + key].frame
        return CGPoint(x: f.midX, y: f.midY)
    }

    func glideLine(_ word: String) -> KeyboardHarness.TimedFinger {
        var line: KeyboardHarness.TimedFinger = []
        let keys = word.map { at(String($0)) }
        for (p, q) in zip(keys, keys.dropFirst()) {
            for i in 0..<12 {
                let s = CGFloat(i) / 12
                line.append((p.x + (q.x - p.x) * s, p.y + (q.y - p.y) * s, Double(line.count) * 0.016))
            }
        }
        line.append((keys[keys.count - 1].x, keys[keys.count - 1].y, Double(line.count) * 0.016))
        return line
    }

    func type(_ letters: String) {
        for c in letters { app.buttons["key-\(c)"].tap() }
    }

    /// A long press a gesture recognizer sees, which no touch of the harness reaches: a candidate's, a list's row, a clip's.
    func hold(_ e: HElement) {
        guard let o = e.object as? UIView else { return XCTFail("nothing to hold:\n\(app.debugDescription)") }
        // into sight first, as for a tap
        if !h.reaches(o), let list = sequence(first: o, next: \.superview).first(where: { $0 is UIScrollView }) as? UIScrollView {
            list.scrollRectToVisible(o.convert(o.bounds, to: list), animated: false)
            h.settle()
        }
        guard h.reaches(o) else {
            let f = h.frame(of: o), hit = h.window.hitTest(CGPoint(x: f.midX, y: f.midY), with: nil)
            return XCTFail("\(o) at \(f) is not where a finger reaches it: \(hit.map { "\($0)" } ?? "nothing") is")
        }
        let g = HeldPress(on: o)
        var v: UIResponder? = o
        while let r = v {
            for s in ["pressed:", "press:", "held:"].map(NSSelectorFromString) where r.responds(to: s) {
                _ = r.perform(s, with: g)
                h.settle()
                return h.advance(0.3)
            }
            v = r.next
        }
        XCTFail("\(o) takes no long press")
    }

    private final class HeldPress: UILongPressGestureRecognizer {
        private let on: UIView

        init(on: UIView) {
            self.on = on
            super.init(target: nil, action: nil)
        }

        override var view: UIView? { on }
        override var state: UIGestureRecognizer.State {
            get { .began }
            set {}
        }

        override func location(in v: UIView?) -> CGPoint { on.convert(CGPoint(x: on.bounds.midX, y: on.bounds.midY), to: v) }
    }

    /// The window into the run's SHOTS_DIR; nothing where it has none.
    func shot(_ name: String) throws {
        guard let to = ProcessInfo.processInfo.environment["SHOTS_DIR"], !to.isEmpty else { return }
        let w = try XCTUnwrap(h.window)
        let png = UIGraphicsImageRenderer(bounds: w.bounds).pngData { _ in w.drawHierarchy(in: w.bounds, afterScreenUpdates: true) }
        try png.write(to: URL(fileURLWithPath: to).appendingPathComponent("\(name).png"))
    }

    /// 收藏 open, with twenty folders and one named [long], three favourites in it.
    func manyFolders(_ long: String) throws {
        try launch(["-testPanels", "YES", "-fillClips", "3"])
        let clips = try XCTUnwrap(ClipStore.clips)
        for f in (1...19).map(String.init) + [long] { XCTAssertEqual(try clips.newFolder(name: f, keep: nil, now: 1).said, "made") }
        for _ in 0..<18 { _ = try clips.moveFolder(name: long, by: -1) }
        for c in try clips.list(favorites: false, mask: true) { _ = try clips.favoriteTo(id: c.id, folder: long, now: 5) }
        h.settings.set("Favorites", forKey: ClipSettings.pageKey)
        h.controller.panels.act("clipboard")
        XCTAssertTrue(app.buttons["clip-folder-new"].waitForExistence(timeout: 5), app.debugDescription)
    }

    /// The candidate shown as [text].
    func candidate(_ text: String) -> HElement {
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'cand-' AND label == %@", text)).firstMatch
    }

    /// What a page offers, the keyboard draws: each of [offered] picked, and the board then drawn (`Keys18 Pinyin18`). For
    /// every setting that picks a keyboard or a layout, beside youmo-platforms' test, which sees no screen.
    func drawn(_ offered: [String], pick: (String) -> Void) -> [String] {
        offered.map { value in
            pick(value)
            h.settle()
            return "\(value) \(h.controller.keys.shownBoard)"
        }
    }

    var field: HElement { app.field }

    func fieldText() -> String { h.proxy.value }

    var preedit: String { app.staticTexts["preedit"].label }

    /// The UI tests' screenshot steps: none taken here (a test checked by its pictures stays a UI test), but the system's
    /// look switched where sim-test.sh switches it.
    func step(_ name: String) {
        if name.hasSuffix("-dark") { h.window.overrideUserInterfaceStyle = .dark }
        if name.hasSuffix("-light") { h.window.overrideUserInterfaceStyle = .light }
        h.settle()
    }

    func stepWhile(_ name: String, _ action: () -> Void) { action() }

    /// XCTWaiter's answer for [expectations], waited for on the keyboard's clock.
    func waiter(_ expectations: [Expect], timeout: TimeInterval) -> XCTWaiter.Result {
        h.until(timeout) { expectations.allSatisfy { $0.predicate.evaluate(with: $0.object) } } ? .completed : .timedOut
    }

    /// The keyboard's time on by [s] (a UI test's sleep).
    func sleep(_ s: TimeInterval) { h.advance(s) }
}

/// XCTNSPredicateExpectation's two halves.
struct Expect {
    let predicate: NSPredicate
    let object: Any?

    init(predicate: NSPredicate, object: Any?) {
        self.predicate = predicate
        self.object = object
    }
}

/// XCUIApplication's queries, over the keyboard's views.
final class HApp {
    let h: KeyboardHarness

    init(_ h: KeyboardHarness) { self.h = h }

    var buttons: HQuery { HQuery(h, kind: .button) }
    var staticTexts: HQuery { HQuery(h, kind: .staticText) }
    var cells: HQuery { HQuery(h, kind: .cell) }
    var otherElements: HQuery { HQuery(h) }
    var collectionViews: HQuery { HQuery(h, kind: .collectionView) }
    var scrollViews: HQuery { HQuery(h, kind: .scrollView) }
    var images: HQuery { HQuery(h, kind: .image) }

    var field: HElement { HElement(h, field: true) }

    var frame: CGRect { h.window.frame }

    func descendants(matching: Any) -> HQuery { HQuery(h) }

    func coordinate(withNormalizedOffset v: CGVector) -> HCoordinate {
        HCoordinate(h, CGPoint(x: frame.width * v.dx, y: frame.height * v.dy))
    }

    var debugDescription: String {
        h.elements().map { e in "\(e.id) \(HElement(h, bound: e.object, id: e.id).labelRead)" }.joined(separator: "\n")
    }
}

final class HQuery {
    private let h: KeyboardHarness
    private let kind: ElementKind
    private let filter: NSPredicate?
    // under this one alone
    private let within: (() -> NSObject?)?

    init(_ h: KeyboardHarness, kind: ElementKind = .any, filter: NSPredicate? = nil, within: (() -> NSObject?)? = nil) {
        self.h = h
        self.kind = kind
        self.filter = filter
        self.within = within
    }

    /// By identifier, or by label where none has it, as XCUIElementQuery's subscript finds a text.
    subscript(id: String) -> HElement {
        guard within != nil || filter != nil else { return HElement(h, id: id, kind: kind) }
        return matching(NSPredicate(format: "identifier == %@ OR label == %@", id, id)).firstMatch
    }

    func matching(_ p: NSPredicate) -> HQuery {
        let both = filter.map { NSCompoundPredicate(andPredicateWithSubpredicates: [$0, p]) } ?? p
        return HQuery(h, kind: kind, filter: both, within: within)
    }

    func matching(identifier: String) -> HQuery { matching(NSPredicate(format: "identifier == %@", identifier)) }

    private static func all(_ h: KeyboardHarness, _ kind: ElementKind, _ within: (() -> NSObject?)?) -> [(id: String, object: NSObject)] {
        let all = h.elements().filter { kind.has($0.object) }
        guard let within else { return all }
        guard let root = within() as? UIView else { return [] }
        return all.filter { e in
            if let v = e.object as? UIView { return v !== root && v.isDescendant(of: root) }
            return ((e.object as? UIAccessibilityElement)?.accessibilityContainer as? UIView)?.isDescendant(of: root) ?? false
        }
    }

    private var found: [(id: String, object: NSObject)] {
        Self.all(h, kind, within).filter { e in filter?.evaluate(with: HElement(h, bound: e.object, id: e.id)) ?? true }
    }

    var count: Int { found.count }

    var firstMatch: HElement {
        let h = h, kind = kind, filter = filter, within = within
        return HElement(h) { Self.all(h, kind, within).first { filter?.evaluate(with: HElement(h, bound: $0.object, id: $0.id)) ?? true } }
    }

    func element(boundBy i: Int) -> HElement {
        let all = found
        return HElement(h) { all.indices.contains(i) ? all[i] : nil }
    }

    var allElementsBoundByIndex: [HElement] { found.map { HElement(h, bound: $0.object, id: $0.id) } }
}

/// An XCUIElement over the harness: found anew at each use, as XCTest's are.
@objcMembers
final class HElement: NSObject {
    private let h: KeyboardHarness
    // the element with the identifier it was found by: an accessibility element's own reads empty out of VoiceOver
    private let resolve: () -> (id: String, object: NSObject)?
    private var isField = false
    // what it was asked by, for a failure's message
    private var asked = ""

    init(_ h: KeyboardHarness, id: String, kind: ElementKind = .any) {
        self.h = h
        resolve = { h.find(id, kind).map { (id, $0) } }
        asked = id
    }

    init(_ h: KeyboardHarness, bound: NSObject, id: String) {
        self.h = h
        // held: the scene makes its accessibility elements anew at each read, so a weak one is gone at once
        resolve = { (id, bound) }
    }

    init(_ h: KeyboardHarness, _ resolve: @escaping () -> (id: String, object: NSObject)?) {
        self.h = h
        self.resolve = resolve
    }

    init(_ h: KeyboardHarness, field: Bool) {
        self.h = h
        resolve = { ("field", h.proxy) }
        isField = field
    }

    fileprivate var object: NSObject? { resolve()?.object }

    /// The element for a test's own read: one not there fails the test, as XCUIElement's does, so a read of nothing
    /// cannot pass for an empty label or an unselected button. A predicate's reads come by [value(forKey:)] instead.
    private func there(_ what: String) -> Bool {
        if isField || object != nil { return true }
        if h.until(1, { object != nil }) { return true }
        XCTFail("no \(asked.isEmpty ? "element" : asked) to read \(what) of:\n\(HApp(h).debugDescription)")
        return false
    }

    // waiting reads elements not there yet, again and again: these answer as nothing there, never fail
    override func value(forKey key: String) -> Any? {
        switch key {
        case "label": return labelRead
        case "value": return valueRead
        case "isSelected": return selectedRead
        case "isEnabled": return enabledRead
        case "isHittable": return hittableRead
        case "identifier": return resolve()?.id ?? ""
        default: return super.value(forKey: key)
        }
    }

    var exists: Bool { isField || object != nil }

    var identifier: String { there("its identifier") ? resolve()?.id ?? "" : "" }

    var label: String { there("its label") ? labelRead : "" }

    var value: Any? { there("its value") ? valueRead : nil }

    var isSelected: Bool { there("whether selected") && selectedRead }

    var isEnabled: Bool { there("whether enabled") && enabledRead }

    var isHittable: Bool { there("whether hittable") && hittableRead }

    var frame: CGRect { there("its frame") ? frameRead : .null }

    fileprivate var labelRead: String {
        if isField { return h.proxy.value }
        guard let o = object else { return "" }
        if let l = o.accessibilityLabel, !l.isEmpty { return l }
        // UIKit fills these from the text only with accessibility running, as XCTest has it
        if let l = o as? UILabel { return l.text ?? "" }
        if let b = o as? UIButton { return b.currentTitle ?? b.configuration?.title ?? "" }
        return ""
    }

    private var valueRead: Any? {
        if isField { return h.proxy.value }
        if let o = object, let v = o.accessibilityValue, !v.isEmpty { return v }
        return nil
    }

    private var selectedRead: Bool {
        guard let o = object else { return false }
        if let c = o as? UIControl, c.isSelected { return true }
        return o.accessibilityTraits.contains(.selected)
    }

    private var enabledRead: Bool {
        guard let o = object else { return false }
        if let c = o as? UIControl { return c.isEnabled }
        return !o.accessibilityTraits.contains(.notEnabled)
    }

    /// On the screen and not under another view: a tap at its middle reaches it.
    private var hittableRead: Bool {
        if isField { return true }
        guard let o = object else { return false }
        return h.reaches(o)
    }

    private var frameRead: CGRect { object.map(h.frame) ?? .null }

    var firstMatch: HElement { self }

    var placeholderValue: String? { isField ? h.proxy.placeholder : nil }

    var cells: HQuery { HQuery(h, kind: .cell, within: { [resolve] in resolve()?.object }) }

    var buttons: HQuery { HQuery(h, kind: .button, within: { [resolve] in resolve()?.object }) }

    func coordinate(withNormalizedOffset v: CGVector) -> HCoordinate {
        if isField { return HCoordinate(h, field: v.dx) }
        let f = frame
        return HCoordinate(h, CGPoint(x: f.minX + f.width * v.dx, y: f.minY + f.height * v.dy))
    }

    /// A list scrolled a page on: UIKit's own pan is not faked, its end is.
    func swipeUp(velocity: HVelocity) {
        guard let list = object as? UIScrollView else { return swipeUp() }
        let most = max(0, list.contentSize.height + list.adjustedContentInset.bottom - list.bounds.height)
        let page = list.bounds.height * (velocity == .fast ? 3 : 1)
        list.setContentOffset(CGPoint(x: list.contentOffset.x, y: min(most, list.contentOffset.y + page)), animated: false)
        list.delegate?.scrollViewDidEndDecelerating?(list)
        h.settle()
        h.advance(0.3)
    }

    func tap() {
        guard let o = object else { return XCTFail("no \(asked) to tap:\n\(HApp(h).debugDescription)") }
        h.tap(o)
    }

    /// A press as a finger's, held [s]: a button's held as UIKit tells it, the keys' through the scene.
    func press(forDuration s: TimeInterval) {
        guard let o = object else { return XCTFail("no \(asked) to press:\n\(HApp(h).debugDescription)") }
        h.tap(o, held: s)
    }

    func waitForExistence(timeout: TimeInterval) -> Bool { h.until(timeout) { exists } }

    func waitForNonExistence(timeout: TimeInterval) -> Bool { h.until(timeout) { !exists } }

    func swipeUp() { swipe(dx: 0, dy: -60) }
    func swipeDown() { swipe(dx: 0, dy: 60) }
    func swipeLeft() { swipe(dx: -60, dy: 0) }
    func swipeRight() { swipe(dx: 60, dy: 0) }

    private func swipe(dx: CGFloat, dy: CGFloat) {
        let f = frame
        h.drag(from: CGPoint(x: f.midX, y: f.midY), to: CGPoint(x: f.midX + dx, y: f.midY + dy), hold: 0.02, move: 0.1)
        h.advance(0.3)
    }
}

/// XCUIGestureVelocity's three, in points a second.
enum HVelocity {
    case `default`, fast, slow

    var points: CGFloat {
        switch self {
        case .default: return 1000
        case .fast: return 3000
        case .slow: return 300
        }
    }
}

/// XCUICoordinate over the harness: a place in the window's points, or in the field by how far along it is.
final class HCoordinate {
    private let h: KeyboardHarness
    let point: CGPoint
    // along the field, 0 its start, 1 its end: the cursor put by a tap there
    private let along: CGFloat?

    init(_ h: KeyboardHarness, _ point: CGPoint) {
        self.h = h
        self.point = point
        along = nil
    }

    init(_ h: KeyboardHarness, field along: CGFloat) {
        self.h = h
        point = .zero
        self.along = along
    }

    func withOffset(_ v: CGVector) -> HCoordinate { HCoordinate(h, CGPoint(x: point.x + v.dx, y: point.y + v.dy)) }

    func tap() {
        if let along {
            // a short text's start or past its end, as the UI tests tap; in between is a glyph's place, not faked
            guard along <= 0.05 || along >= 0.9 else { return XCTFail("the harness puts the cursor at the field's start or end only, not at \(along)") }
            let n = h.proxy.text.utf16.count
            h.proxy.tapCursor(at: along > 0.5 ? n : 0)
            h.settle()
            h.advance(0.3)
            return
        }
        h.touches([[(point.x, point.y, 0), (point.x, point.y, 0.06)]])
        h.advance(0.3)
    }

    func press(forDuration d: TimeInterval) {
        h.touches([[(point.x, point.y, 0), (point.x, point.y, d)]])
        h.advance(0.3)
    }

    /// XCUICoordinate's press(forDuration:thenDragTo:withVelocity:thenHoldForDuration:).
    func press(forDuration d: TimeInterval, thenDragTo to: HCoordinate, withVelocity v: HVelocity = .default,
               thenHoldForDuration hold: TimeInterval = 0) {
        let move = max(0.03, Double(hypot(to.point.x - point.x, to.point.y - point.y) / v.points))
        h.drag(from: point, to: to.point, hold: d, move: move, after: hold)
        h.advance(0.3)
    }
}
