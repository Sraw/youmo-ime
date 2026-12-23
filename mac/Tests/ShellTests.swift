import AppKit
import InputMethodKit
import XCTest

/// The program's own text is never read: some programs hang where it is at every key.
func XCTFailRead() { XCTFail("the program's text was read") }

/// Keys as macOS gives them, a new controller for every one: what a controller kept would be lost.
final class ShellTests: XCTestCase {
    private var engine = FakeEngine(), around = FakeAround(), field = FakeField()
    private var fixture: Laid!

    override func setUpWithError() throws {
        let file = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "window", withExtension: "scene"))
        fixture = Laid(scene: try Data(contentsOf: file), left: 600, top: 972, margin: 16)
        engine = FakeEngine()
        around = FakeAround()
        field = FakeField()
        engine.laid = fixture
        let window = CandidateWindow()
        window.order = { _, _ in }
        YoumoController.shell = Shell(engine: engine, around: around, window: window)
    }

    private var shell: Shell { YoumoController.shell }

    private func event(_ type: NSEvent.EventType, _ code: UInt16, _ typed: String, _ flags: NSEvent.ModifierFlags) -> NSEvent {
        NSEvent.keyEvent(with: type, location: .zero, modifierFlags: flags, timestamp: 1, windowNumber: 0, context: nil,
                         characters: typed, charactersIgnoringModifiers: typed, isARepeat: false, keyCode: code)!
    }

    @discardableResult
    private func press(_ code: UInt16, _ typed: String = "", _ flags: NSEvent.ModifierFlags = [], type: NSEvent.EventType = .keyDown,
                       in other: FakeField? = nil) -> Bool {
        YoumoController().handle(event(type, code, typed, flags), client: other ?? field)
    }

    // by a US layout's places, which this Mac has
    private static let codes: [Character: UInt16] = ["n": 45, "i": 34, "h": 4, "a": 0, "o": 31, " ": 49]
    private func type(_ text: String, in other: FakeField? = nil) -> [Bool] {
        text.map { press(Self.codes[$0]!, String($0), in: other) }
    }

    func testWhatIsTypedIsComposedInTheProgramAndPutIn() {
        XCTAssertEqual(type("nihao "), [true, true, true, true, true, true])
        XCTAssertEqual(field.text, "你好")
        XCTAssertEqual(field.marked, "")
        XCTAssertEqual(field.said, ["mark n|1", "mark ni|2", "mark nih|3", "mark niha|4", "mark nihao|5", "insert 你好"])
        XCTAssertEqual(engine.said.first, "focus 1")
    }

    func testASessionEndedAndBegunAtEveryKeyLosesNothing() {
        for c in "nihao" {
            YoumoController().activateServer(field)
            _ = type(String(c))
            YoumoController().deactivateServer(field)
            around.pass(40)
        }
        XCTAssertEqual(field.marked, "nihao")
        _ = type(" ")
        around.pass(1000)
        XCTAssertEqual(field.text, "你好")
        XCTAssertEqual(engine.said.filter { !$0.hasPrefix("key") }, ["focus 1"])
    }

    func testAFieldLeftHasItsLettersAndTheNextBeginsAnew() {
        _ = type("ni")
        let other = FakeField()
        other.program = "com.apple.Safari"
        YoumoController().activateServer(other)
        XCTAssertEqual(field.text, "ni")
        XCTAssertEqual(other.said, [])
        XCTAssertFalse(shell.window.shown)
        _ = type("hao", in: other)
        XCTAssertEqual(other.marked, "hao")
        YoumoController().deactivateServer(field)
        around.pass(1000)
        XCTAssertEqual(other.marked, "hao", "the first one's late word")
        YoumoController().deactivateServer(other)
        around.pass(1000)
        XCTAssertEqual(other.text, "hao")
        XCTAssertEqual(engine.said.filter { !$0.hasPrefix("key") }, ["focus 1", "focus 2", "focus none"])
    }

    func testAnEngineThatDoesNotAnswerLosesNoLetter() {
        _ = type("ni")
        engine.answers = false
        XCTAssertEqual(type("hao"), [false, false, false], "the program's own")
        XCTAssertEqual(field.said.suffix(1), ["insert ni"], "once, and nothing typed for it again")
        engine.answers = true
        XCTAssertEqual(type("ni"), [true, true])
    }

    func testWithNoEngineEveryKeyIsTheProgramsAndItsTextUntouched() {
        YoumoController.shell = Shell(around: around)
        XCTAssertEqual(type("nihao "), Array(repeating: false, count: 6))
        XCTAssertEqual(field.said, [])
    }

    func testAShiftIsHeardAndIsStillThePrograms() {
        XCTAssertFalse(press(56, "", .shift, type: .flagsChanged))
        XCTAssertFalse(press(56, "", [], type: .flagsChanged))
        XCTAssertEqual(type("ni"), [false, false], "英")
        XCTAssertEqual(field.said, [])
        press(56, "", .shift, type: .flagsChanged)
        press(56, "", [], type: .flagsChanged)
        XCTAssertEqual(type("ni"), [true, true])
    }

    func testAPasswordsKeysAreNotTheEngines() {
        _ = type("ni")
        around.held = .front
        let heard = engine.said.filter { $0.hasPrefix("key") }.count
        XCTAssertEqual(type("hao"), [false, false, false])
        XCTAssertEqual(engine.said.filter { $0.hasPrefix("key") }.count, heard)
        XCTAssertEqual(field.text, "ni")
        around.held = .behind
        XCTAssertEqual(type("n"), [true])
        XCTAssertEqual(engine.said.filter { $0.hasPrefix("focus") }, ["focus 1", "focus 1 secret private", "focus 1 private"])
    }

    func testAClickOutOfTheCompositionPutsItIn() {
        let click = NSEvent.mouseEvent(with: .leftMouseDown, location: .zero, modifierFlags: [], timestamp: 1, windowNumber: 0,
                                       context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!
        XCTAssertFalse(YoumoController().handle(click, client: field))
        XCTAssertEqual(field.said, [], "nothing composed")
        _ = type("ni")
        field.insideMarked = true
        XCTAssertFalse(YoumoController().handle(click, client: field))
        XCTAssertEqual(field.marked, "ni")
        field.insideMarked = false
        XCTAssertFalse(YoumoController().handle(click, client: field))
        XCTAssertEqual(field.text, "ni")
        XCTAssertEqual(engine.said.last, "reset 1")
        YoumoController().commitComposition(field)
        XCTAssertEqual(field.text, "ni")
    }

    func testEventsAskedForWithNoSender() {
        XCTAssertEqual(YoumoController().recognizedEvents(nil), Int(YoumoController.events.rawValue))
    }

    func testTheWindowIsAskedForAtTheCaretAndPutUpUnderIt() throws {
        _ = type("n")
        let asked = try XCTUnwrap(engine.asked)
        XCTAssertEqual(asked.line, Spot(display: 0, left: 600, top: 928, right: 602, bottom: 964))
        XCTAssertEqual(asked.screen, CGSize(width: 3024, height: 1964))
        let panel = try XCTUnwrap(shell.window.panel)
        XCTAssertTrue(shell.window.shown)
        // 673 by 66 px at 600, 972, with 16 px round it
        XCTAssertEqual(panel.frame, NSRect(x: 292, y: 982 - (972 - 16 + 98) / 2, width: 353, height: 49))
        XCTAssertEqual(panel.level.rawValue, 26)
        field.caret = .zero
        _ = type("i")
        XCTAssertEqual(engine.asked?.line.left, 600, "where it was")
        _ = type("hao ")
        XCTAssertFalse(shell.window.shown)
        XCTAssertTrue(shell.window.panel === panel)
        shell.window.hide()
        XCTAssertTrue(shell.window.panel === panel, "one for the process")
    }
}
