import AppKit
import InputMethodKit
import XCTest

/// The program's text is read in one way alone, once a word: some programs hang where it is at every key.
func XCTFailRead() { XCTFail("the program's text was read some other way") }

/// Keys as macOS gives them, a new controller for every one: what a controller kept would be lost.
final class ShellTests: XCTestCase {
    private var engine = FakeEngine(), around = FakeAround(), field = FakeField()
    private var fixture: MacWindow!

    override func setUpWithError() throws {
        let file = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "window", withExtension: "scene"))
        fixture = MacWindow(scene: try Data(contentsOf: file), left: 600, top: 972, margin: 16, over: false)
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

    func testASessionEndedAndBegunAgainIsTheSameField() {
        for _ in 0..<3 {
            _ = type("nihao ")
            YoumoController().deactivateServer(field)
            around.pass(40)
            YoumoController().activateServer(field)
        }
        around.pass(1000)
        XCTAssertEqual(field.text, "你好你好你好")
        XCTAssertEqual(engine.said.filter { !$0.hasPrefix("key") }, ["focus 1"])
    }

    func testASessionEndedInTheMiddleOfAWordAndBegunAgainIsHeardOn() {
        _ = type("ni")
        YoumoController().deactivateServer(field)
        around.pass(5)
        YoumoController().activateServer(field)
        XCTAssertEqual(type("hao "), [true, true, true, true])
        XCTAssertEqual(field.text, "ni你好")
        XCTAssertEqual(engine.said.filter { $0 == "clicked" }.count, 1)
        XCTAssertEqual(engine.said.filter { $0.hasPrefix("focus") }, ["focus 1"])
    }

    func testAMouseNeverClickedIsLongAgo() {
        for since in [Double.infinity, .greatestFiniteMagnitude, .nan] { XCTAssertEqual(Around.ms(ago: since), 1_000_000_000_000) }
        XCTAssertEqual(Around.ms(ago: 1.5), 1500)
    }

    func testAnObjectWhereAnotherWasIsAnotherField() {
        let real = Around()
        XCTAssertEqual(real.name(field), real.name(field))
        var names = Set<String>()
        for _ in 0..<200 { autoreleasepool { _ = names.insert(real.name(FakeField())) } }
        XCTAssertEqual(names.count, 200)
    }

    func testAFieldEnteredAsAnotherIsAskedWhatIsMarkedIsNotTakenForIt() {
        _ = type("ni")
        let anew = FakeField(), other = FakeField()
        anew.marked = "ni"
        anew.during = { [unowned anew] in
            guard $0 == "marked" else { return }
            anew.during = { _ in }
            YoumoController().activateServer(other)
        }
        YoumoController().activateServer(anew)
        XCTAssertEqual(engine.said.filter { $0.hasPrefix("focus") }, ["focus 1", "focus 2", "focus 3"])
    }

    // later it would take the keyboard back from the field entered
    func testAFieldLetGoHasItsLettersAtOnce() {
        _ = type("ni")
        YoumoController().deactivateServer(field)
        XCTAssertEqual(field.said.last, "insert ni")
        XCTAssertFalse(shell.window.shown)
        let (other, said) = (FakeField(), field.said)
        YoumoController().activateServer(other)
        _ = type("hao ", in: other)
        around.pass(1000)
        XCTAssertEqual(field.said, said)
        XCTAssertEqual(other.text, "你好")
    }

    func testAClickNoProgramTellsOfBeginsANewWord() {
        _ = type("ni")
        (around.time, around.click) = (500, 400)
        YoumoController().commitComposition(field)
        XCTAssertEqual(engine.said.suffix(2), ["finish", "clicked"])
        around.time = 600
        _ = type("ni ")
        XCTAssertEqual(engine.said.filter { $0 == "clicked" }.count, 1, "told of once")
        (around.time, around.click) = (900, 800)
        _ = type("n")
        XCTAssertEqual(engine.said.filter { $0 == "clicked" }.count, 2, "with nothing composed too")
        (around.time, around.click) = (1200, 1100)
        _ = type("i")
        XCTAssertEqual(engine.said.filter { $0 == "clicked" }.count, 2, "what is composed goes on")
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
        XCTAssertFalse(shell.window.shown)
        XCTAssertEqual(engine.said.filter { !$0.hasPrefix("key") }, ["focus 1", "finish", "focus 2", "finish", "focus none"])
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
        around.held = .program(bundle: field.program, regular: true, front: true)
        let heard = engine.said.filter { $0.hasPrefix("key") }.count
        XCTAssertEqual(type("hao"), [false, false, false])
        XCTAssertEqual(engine.said.filter { $0.hasPrefix("key") }.count, heard)
        XCTAssertEqual(field.text, "ni")
        around.held = .program(bundle: "com.apple.Safari", regular: true, front: false)
        XCTAssertEqual(type("n"), [true])
        XCTAssertEqual(engine.said.filter { $0.hasPrefix("focus") }, ["focus 1", "focus 1 secret private", "focus 1 private"])
    }

    func testAClickOutOfTheCompositionPutsItIn() {
        let click = NSEvent.mouseEvent(with: .leftMouseDown, location: .zero, modifierFlags: [], timestamp: 1, windowNumber: 0,
                                       context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!
        YoumoController().activateServer(field)
        XCTAssertFalse(YoumoController().handle(click, client: field))
        XCTAssertEqual(field.said, [], "nothing composed")
        XCTAssertEqual(engine.said.last, "clicked", "a Shift held is no tap all the same")
        _ = type("ni")
        field.insideMarked = true
        XCTAssertFalse(YoumoController().handle(click, client: field))
        XCTAssertEqual(field.marked, "ni")
        field.insideMarked = false
        XCTAssertFalse(YoumoController().handle(click, client: field))
        XCTAssertEqual(field.text, "ni")
        XCTAssertEqual(engine.said.suffix(2), ["finish", "clicked"])
        YoumoController().commitComposition(field)
        XCTAssertEqual(field.text, "ni")
    }

    func testALateWordOfAFieldLeftEndsNothingInTheNext() {
        let other = FakeField()
        other.name = "other"
        _ = type("ni")
        _ = type("hao", in: other)
        XCTAssertEqual(field.text, "ni")
        YoumoController().commitComposition(field)
        XCTAssertEqual(field.text, "ni")
        XCTAssertEqual(other.marked, "hao")
        YoumoController().commitComposition(other)
        XCTAssertEqual(other.text, "hao")
    }

    func testAWordOfTheProgramsFromInsideAnInsertionPutsNothingInTwice() {
        // some end the composition as text comes, or move to another field
        func once(_ does: @escaping () -> Void) {
            field.onInsert = { [field] _ in
                field.onInsert = { _ in }
                does()
            }
        }
        once { [field] in YoumoController().commitComposition(field) }
        _ = type("ni")
        YoumoController().commitComposition(field)
        XCTAssertEqual(field.text, "ni")
        let other = FakeField()
        other.name = "other"
        once { YoumoController().activateServer(other) }
        // the rest of a word ended is the program's
        _ = engine.clicked()
        _ = type("ni")
        YoumoController().commitComposition(field)
        XCTAssertEqual(field.text, "nini")
        // the rest of what is composed stays, where a part of it went in
        once { [field] in YoumoController().commitComposition(field) }
        _ = engine.clicked()
        _ = type("nihao")
        engine.part = true
        _ = type(" ")
        XCTAssertEqual(field.text, "nini你")
        _ = type("n")
        XCTAssertEqual(field.marked, "haon")
        YoumoController().commitComposition(field)
        XCTAssertEqual(field.text, "nini你haon")
    }

    func testAFieldsLettersGoToTheClientItHasNow() {
        _ = type("ni")
        let again = FakeField()
        again.marked = "ni"
        YoumoController().activateServer(again)
        YoumoController().deactivateServer(field)
        around.pass(1000)
        XCTAssertEqual(field.text + again.text, "", "the one it had before is let go late")
        YoumoController().deactivateServer(again)
        around.pass(1000)
        XCTAssertEqual(field.text, "")
        XCTAssertEqual(again.text, "ni")
    }

    func testAnotherFieldOfTheSameProgramGetsNothingOfTheFirst() {
        _ = type("ni")
        let other = FakeField()
        YoumoController().deactivateServer(field)
        YoumoController().activateServer(other)
        _ = type("hao", in: other)
        XCTAssertEqual(field.text, "ni")
        XCTAssertEqual(other.marked, "hao")
    }

    func testAFieldThatTellsItsLineOnlyWhileNothingIsMarkedHasTheWindowThere() {
        field.shy = true
        field.caret = NSRect(x: 498, y: 730, width: 1, height: 38)
        _ = type("ni")
        XCTAssertEqual(engine.asked?.0.left, 498 * 2)
        XCTAssertEqual(around.listed, 0)
    }

    func testTheNextWordOfAFieldThatTellsItsLineThenAloneHasTheWindowWhereItIsNow() {
        field.shy = true
        field.caret = NSRect(x: 498, y: 730, width: 1, height: 38)
        _ = type("nihao ")
        field.caret.origin.x = 560
        _ = type("ni")
        XCTAssertEqual(engine.asked?.0.left, 560 * 2)
    }

    func testAKeyThatEndsAWordAndBeginsAnotherHasTheWindowWhereTheOtherBegins() {
        field.shy = true
        field.caret = NSRect(x: 498, y: 730, width: 1, height: 38)
        engine.part = true
        _ = type("nihao")
        field.during = { [unowned field] in if $0 == "insert" { field.caret.origin.x = 520 } }
        _ = type(" ")
        XCTAssertEqual(field.marked, "hao")
        XCTAssertEqual(engine.asked?.0.left, 520 * 2)
    }

    func testACompositionEndedWhileTheNextWordsPlaceIsAskedForPutsItsLettersInOnce() {
        engine.part = true
        _ = type("nihao")
        var put = false
        field.during = { [field] in
            if $0 == "insert" { put = true }
            guard $0 == "line", put else { return }
            field.during = { _ in }
            YoumoController().commitComposition(field)
        }
        _ = type(" ")
        XCTAssertEqual((field.text + field.marked).components(separatedBy: "hao").count, 2, "\(field.text)|\(field.marked)")
        XCTAssertEqual(engine.composed, field.marked, "both know of it, or neither")
    }

    func testAWordOverTwoLinesHasTheWindowBesideBoth() {
        field.wraps = (3, NSRect(x: 100, y: 478, width: 1, height: 18))
        _ = type("nih")
        XCTAssertEqual(engine.asked?.line, Spot(display: 0, left: 600, top: 928, right: 602, bottom: 964))
        _ = type("a")
        XCTAssertEqual(engine.asked?.line, Spot(display: 0, left: 600, top: 928, right: 602, bottom: 1008))
        engine.back = true
        _ = type("a")
        XCTAssertEqual(engine.asked?.line, Spot(display: 0, left: 600, top: 928, right: 602, bottom: 1008), "the cursor before the word")
        engine.back = false
        // some tell of the character after as of none, or of one far away
        for other in [NSRect.zero, NSRect(x: 0, y: 0, width: 1, height: 18), NSRect(x: 0, y: 900, width: 1, height: 18)] {
            field.wraps?.line = other
            _ = type("o")
            XCTAssertEqual(engine.asked?.line, Spot(display: 0, left: 600, top: 928, right: 602, bottom: 964), "\(other)")
        }
    }

    func testAProcessThatIsNoProgramOfItsOwnIsNoneThatIsBehind() {
        let own = Around.program(getpid())
        if case let .program(_, regular, _) = own { XCTAssertFalse(regular, "a test's process") }
        XCTAssertEqual(Around.program(1), .unnamed, "launchd")
    }

    func testAWindowIsLaidOutOnceAKeyAndTheScreensWindowsAreListedOnlyForACaretUnknown() {
        _ = type("ni")
        for code: UInt16 in [45, 34] { press(code, "", type: .keyUp) }
        XCTAssertEqual(engine.layouts, 2)
        XCTAssertEqual(around.listed, 0)
        field.caret = .zero
        _ = type("h")
        XCTAssertEqual(around.listed, 0, "it is where it was")
        let blind = FakeField()
        blind.name = "blind"
        blind.caret = .zero
        _ = type("n", in: blind)
        XCTAssertEqual(around.listed, 1)
        XCTAssertTrue(shell.window.shown)
        // a key let go for an engine that is gone gives the letters back all the same
        engine.answers = false
        press(45, "", type: .keyUp, in: blind)
        XCTAssertEqual(blind.text, "n")
        XCTAssertFalse(shell.window.shown)
    }

    func testAnEngineThatDoesNotAnswerIsToldOfOnceAndTheMenuHasWhatStartsItAgain() {
        engine.answers = false
        engine.silent = MacSilence(text: "没有反应", long: false)
        _ = type("n")
        XCTAssertFalse(shell.window.shown, "a moment")
        engine.silent?.long = true
        _ = type("n")
        XCTAssertTrue(shell.window.shown)
        around.pass(8000)
        _ = type("n")
        XCTAssertFalse(shell.window.shown, "once")
        XCTAssertEqual(YoumoController().menu()!.items.map(\.title), ["没有反应", "重试"])
        YoumoController().chosen(YoumoController().menu()!.items[1])
        XCTAssertTrue(around.ended)
        (engine.answers, engine.silent) = (true, nil)
        _ = type("n ")
        engine.answers = false
        engine.silent = MacSilence(text: "没有反应", long: true)
        _ = type("n")
        XCTAssertTrue(shell.window.shown, "another time")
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
        XCTAssertEqual(shell.window.picture?.frame, NSRect(x: 292, y: 982 - (972 - 16 + 98) / 2, width: 353, height: 49))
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

    func testTheTextBeforeTheCursorIsAskedForOnceAWordAndNoMoreThanSixtyFour() {
        field.text = String(repeating: "好", count: 70)
        _ = type("nihao ni")
        XCTAssertEqual(field.read, [NSRange(location: 6, length: 64), NSRange(location: 8, length: 64)])
        XCTAssertEqual(engine.before, [String(repeating: "好", count: 64), String(repeating: "好", count: 62) + "你好"])
        // one that says no more than its length, and one that gives all it has
        let silent = FakeField()
        (silent.name, silent.program) = ("silent", "org.example.silent")
        silent.text = "一"
        silent.tells = false
        _ = type("n", in: silent)
        let whole = FakeField()
        (whole.name, whole.program) = ("whole", "org.example.whole")
        whole.text = String(repeating: "一", count: 65)
        whole.tellsAll = true
        _ = type("n", in: whole)
        XCTAssertEqual(engine.before.suffix(2), [nil, nil])
        XCTAssertEqual(whole.marked, "n")
    }

    func testAnEmptyFieldIsToldAsOneAndOfASelectionWhatIsBeforeIt() {
        _ = type("ni ")
        XCTAssertEqual(engine.before, [""])
        XCTAssertEqual(field.read, [], "nothing to ask for")
        field.text = "今天天气"
        field.selected = NSRange(location: 2, length: 2)
        _ = type("n")
        XCTAssertEqual(engine.before.last, "今天")
        let nowhere = FakeField()
        nowhere.name = "nowhere"
        nowhere.selected = NSRange(location: NSNotFound, length: 0)
        _ = type("n", in: nowhere)
        XCTAssertEqual(engine.before.last, .some(nil))
        XCTAssertEqual(nowhere.read, [])
    }

    func testAnEmojiCutInTwoIsLeftOut() {
        // 65 units, so the range begins inside the emoji
        field.text = "😀" + String(repeating: "好", count: 63)
        _ = type("n")
        XCTAssertEqual(engine.before, [String(repeating: "好", count: 63)])
    }

    func testAFullTextFromItsStartIsNotWhatIsBeforeTheCursor() {
        field.tellsAll = true
        // one unit longer than what was asked for, the emoji first: all that is before the cursor, then what is after it too
        for (n, text, at, told) in [(0, "😀" + String(repeating: "好", count: 63), 65, String(repeating: "好", count: 63)), (1, "😀好", 2, nil)] {
            let one = FakeField()
            one.program = "org.example.\(n)"
            (one.tellsAll, one.text, one.selected) = (true, text, NSRange(location: at, length: 0))
            _ = type("n", in: one)
            XCTAssertEqual(engine.before.last, .some(told))
        }
    }

    private func timed(_ program: String) -> FakeField {
        let one = FakeField()
        (one.program, one.text) = (program, "今天")
        one.sleeps = { [around] in around.time += Int64(($0 * 1000).rounded()) }
        return one
    }

    func testAProgramSlowToSayWhereTheCursorIsIsNotAskedForTheText() {
        let slow = timed("com.microsoft.Word")
        slow.lateAt = 0.031
        XCTAssertEqual(type("ni ni ", in: slow), Array(repeating: true, count: 6))
        XCTAssertEqual(engine.before, [nil, nil])
        XCTAssertEqual([slow.asked, slow.read.count], [1, 0], "and not asked again")
        slow.lateAt = 0.030
        around.pass(59_999)
        _ = type("ni ", in: slow)
        XCTAssertEqual(slow.asked, 1)
        around.pass(1)
        _ = type("ni ni ", in: slow)
        XCTAssertEqual([slow.asked, slow.read.count], [3, 2], "30 ms is not slow")
        XCTAssertEqual(engine.before.last, "今天你好你好你好你好")
    }

    func testAProgramSlowWithItsTextIsAskedOnceAMinute() {
        let slow = timed("com.microsoft.Word")
        (slow.lateAt, slow.late) = (0.015, 0.016)
        _ = type("ni ni ", in: slow)
        slow.name += "+"
        _ = type("ni ", in: slow)
        XCTAssertEqual(slow.read.count, 1, "nor another field of it")
        XCTAssertEqual(engine.before, ["今天", nil, nil], "there by then, it is told")
        let other = timed("com.apple.Notes")
        _ = type("ni ni ", in: other)
        XCTAssertEqual(engine.before.suffix(2), ["今天", "今天你好"], "another program is asked")
        around.pass(60_000)
        _ = type("n", in: slow)
        XCTAssertEqual(slow.read.count, 2)
    }

    func testAFieldThatTellsNoneSilencesNoOther() {
        let one = timed("com.apple.Safari")
        one.selected = NSRange(location: NSNotFound, length: 0)
        _ = type("ni ", in: one)
        (one.name, one.selected, one.tells) = ("second", nil, false)
        _ = type("ni ", in: one)
        (one.name, one.tells) = ("third", true)
        _ = type("n", in: one)
        XCTAssertEqual(engine.before, [nil, nil, "今天你好你好"])
    }

    // macOS runs an activation inside the wait for a program's answer
    func testAnotherFieldEnteredWhileAProgramIsWaitedForGetsNothingOfTheKey() {
        for (call, taken, put) in [("cursor", false, ""), ("text", false, ""), ("mark", true, "n"), ("line", false, ""), ("level", true, "n")] {
            let (one, other) = (timed("com.apple.Notes"), timed("com.apple.Safari"))
            (one.name, other.name) = ("one \(call)", "other \(call)")
            one.during = {
                guard $0 == call else { return }
                one.during = { _ in }
                YoumoController().deactivateServer(one)
                YoumoController().activateServer(other)
            }
            engine.said = []
            XCTAssertEqual(type("n", in: one), [taken], call)
            XCTAssertEqual([one.marked, one.text], ["", "今天" + put], call)
            XCTAssertEqual(engine.said.last?.hasPrefix("focus"), true, "\(call): \(engine.said)")
            XCTAssertFalse(shell.window.shown, call)
            _ = type("n", in: other)
            XCTAssertEqual([other.marked, other.text], ["n", "今天"], call)
            _ = type(" ", in: other)
            XCTAssertEqual(other.text, "今天你好", call)
        }
    }

    func testWhyNothingIsTypedIsNotSaidWhereAnotherFieldIsEnteredMeanwhile() {
        engine.answers = false
        for call in ["line", "level", "none"] {
            let (one, other) = (timed("com.apple.Notes"), timed("com.apple.Safari"))
            (one.name, other.name) = ("one \(call)", "other \(call)")
            one.during = {
                guard $0 == call else { return }
                one.during = { _ in }
                YoumoController().activateServer(other)
            }
            shell.ended("坏了 \(call)")
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
            _ = type("n", in: one)
            XCTAssertEqual(shell.window.shown, call == "none", call)
        }
    }

    func testTheRestOfAWordGoesInWhereItsBeginningDid() {
        let (one, other) = (timed("com.apple.Notes"), timed("com.apple.Safari"))
        (one.name, other.name) = ("one", "other")
        _ = type("ni", in: one)
        engine.part = true
        one.during = {
            guard $0 == "insert" else { return }
            one.during = { _ in }
            YoumoController().activateServer(other)
        }
        XCTAssertEqual(type(" ", in: one), [true])
        XCTAssertEqual([one.text, one.marked, other.text, other.marked], ["今天你hao", "", "今天", ""])
        XCTAssertFalse(shell.window.shown)
    }

    func testAClickOnACandidatePutsItInTheFieldTypedIn() {
        _ = type("ni")
        shell.window.did(.turned(next: true))
        XCTAssertEqual([field.marked, field.text], ["ni", ""], "nothing came of it")
        shell.window.did(.clicked(page: 1, item: 1))
        XCTAssertEqual([field.marked, field.text], ["", "拟好"])
        XCTAssertFalse(shell.window.shown)
    }

    func testACompositionEndedInsideTheLastWaitLeavesNoWindow() {
        // the first key of a word asks for the line by itself
        for (call, last) in [("line", 2), ("level", 1)] {
            var asked = 0
            field.during = { [field] in
                asked += $0 == call ? 1 : 0
                guard $0 == call, asked == last else { return }
                field.during = { _ in }
                YoumoController().commitComposition(field)
            }
            _ = type("n")
            XCTAssertEqual(field.marked, "", call)
            XCTAssertFalse(shell.window.shown, call)
            _ = type(" ")
        }
    }

    func testAClickInAFieldTurnedIntoAPasswordPicksNothing() {
        engine.lines = [MacMenuLine(id: "x", label: "全角", checked: false)]
        for click in [{ self.shell.window.did(.clicked(page: 1, item: 1)) }, { _ = self.shell.menu(for: self, action: #selector(NSObject.isEqual(_:))); self.shell.chosen(0) }] {
            around.held = .nobody
            field.name += "+"
            field.text = ""
            _ = type("n")
            around.held = .program(bundle: "com.apple.TextEdit", regular: true, front: true)
            engine.said = []
            click()
            XCTAssertEqual([field.marked, field.text], ["", "n"])
            XCTAssertTrue(engine.said.contains { $0.contains(" secret") }, "\(engine.said)")
            XCTAssertFalse(engine.said.contains { $0.hasPrefix("clicked") })
            XCTAssertFalse(shell.window.shown)
        }
    }

    func testAClickAsAnotherFieldIsEnteredPicksNothingThere() {
        let other = FakeField()
        other.name = "other"
        _ = type("n")
        field.during = { [field] in
            guard $0 == "program" else { return }
            field.during = { _ in }
            YoumoController().activateServer(other)
        }
        engine.said = []
        shell.window.did(.clicked(page: 1, item: 1))
        XCTAssertEqual([field.marked, field.text, other.marked, other.text], ["", "n", "", ""])
        XCTAssertFalse(engine.said.contains { $0.hasPrefix("clicked") }, "\(engine.said)")
    }

    // a password asked for in the same field, as in a browser
    func testAFieldTurnedIntoAPasswordWhileItIsWaitedForGetsItsKeyItself() {
        field.during = { [around] _ in around.held = .program(bundle: "com.apple.TextEdit", regular: true, front: true) }
        XCTAssertEqual(type("n"), [false])
        XCTAssertFalse(engine.said.contains { $0.hasPrefix("key") })
    }

    func testTheTextOfAPasswordATerminalOrAnUnknownProgramIsNotEvenAskedFor() {
        let front = Holder.program(bundle: "com.apple.TextEdit", regular: true, front: true)
        let behind = Holder.program(bundle: "com.apple.Safari", regular: true, front: false)
        for (n, (program, held)) in [("com.apple.TextEdit", front), ("com.apple.TextEdit", behind), ("com.apple.Terminal", .nobody),
                                     (nil, .nobody), ("com.apple.SecurityAgent", .nobody)].enumerated() {
            let one = FakeField()
            (one.name, one.program, one.text) = ("\(n)", program, "今天")
            around.held = held
            _ = type("n", in: one)
            XCTAssertEqual([one.asked, one.read.count], [0, 0], "\(program ?? "none") \(held)")
        }
        XCTAssertTrue(engine.before.allSatisfy { $0 == nil })
        around.held = .nobody
        _ = type("n")
        XCTAssertEqual(field.asked, 1)
    }

    func testAWordSaidForAMomentGoesByItself() {
        for ms: UInt32 in [8000, 1500] {
            engine.tips = ms
            press(56, "", .shift, type: .flagsChanged)
            press(56, "", [], type: .flagsChanged)
            around.pass(Int64(ms) - 100)
            XCTAssertTrue(shell.window.shown, "\(ms)")
            around.pass(200)
            XCTAssertFalse(shell.window.shown, "\(ms)")
        }
        for _ in ["英", "中"] {
            press(56, "", .shift, type: .flagsChanged)
            press(56, "", [], type: .flagsChanged)
        }
        _ = type("ni")
        around.pass(5000)
        XCTAssertTrue(shell.window.shown, "the candidates' window is another")
    }

    func testAnEngineThatEndedIsToldOfOnceAndTheMenuHasWhatStartsItAgain() {
        engine.lines = [MacMenuLine(id: "wbx", label: "五笔", checked: true), MacMenuLine(id: "", label: "", checked: false),
                        MacMenuLine(id: "settings", label: "设置…", checked: false)]
        let menu = YoumoController().menu()!
        XCTAssertEqual(menu.items.map(\.title), ["五笔", "", "设置…"])
        XCTAssertEqual(menu.items[0].state, .on)
        YoumoController().chosen([kIMKCommandMenuItemName: menu.items[2]])
        XCTAssertEqual(engine.said.last, "menu settings")
        shell.say("nobody types")
        XCTAssertFalse(shell.window.shown)
        _ = type("ni")
        shell.say("没有装好")
        XCTAssertTrue(shell.window.shown)
        around.pass(8000)
        XCTAssertFalse(shell.window.shown)
        engine.answers = false
        shell.ended("打不了中文")
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        XCTAssertEqual(type("ni"), [false, false])
        XCTAssertTrue(shell.window.shown)
        around.pass(8000)
        XCTAssertFalse(shell.window.shown)
        _ = type("ni")
        XCTAssertFalse(shell.window.shown, "said once")
        let failed = YoumoController().menu()!
        XCTAssertEqual(failed.items.map(\.title), ["打不了中文", "重试"])
        XCTAssertEqual(failed.items.map(\.isEnabled), [false, true])
        XCTAssertFalse(around.ended)
        YoumoController().chosen([kIMKCommandMenuItemName: failed.items[1]])
        XCTAssertTrue(around.ended)
    }

    func testAProcessThatEndsPutsInWhatIsComposed() {
        _ = type("ni")
        let done = expectation(description: "over")
        Thread.detachNewThread { [shell] in
            shell.end()
            done.fulfill()
        }
        wait(for: [done], timeout: 5)
        XCTAssertEqual(field.text, "ni")
        XCTAssertEqual(field.marked, "")
    }

    // MARK: a talk, whose answers come by the clock

    private func says(_ put: String = "", _ preedit: String = "", more: Bool = true, same: Bool = false) -> MacShown {
        MacShown(taken: false, put: put, preedit: preedit, cursor: UInt32(preedit.utf16.count), window: false, passesMs: 0,
                 againMs: more ? 100 : nil, same: same)
    }

    private func voiceKey(down: Bool) { XCTAssertFalse(press(61, "", down ? .option : [], type: .flagsChanged)) }

    private var asked: Int { engine.said.filter { $0 == "speak" }.count }

    func testWhatIsSaidIsUnderlinedAndGoesInByTheClock() {
        engine.spoken = [says("", "今天"), says("今天天气不错，", "hello w"), says("", "hello w", same: true), says("hello world", more: false)]
        voiceKey(down: true)
        XCTAssertEqual(asked, 0)
        for _ in 0..<4 { around.pass(100) }
        XCTAssertEqual(field.text, "今天天气不错，hello world")
        XCTAssertEqual(field.marked, "")
        XCTAssertEqual(field.said, ["mark 今天|2", "insert 今天天气不错，", "mark hello w|7", "insert hello world"], "nothing told twice")
        around.pass(1000)
        XCTAssertEqual(asked, 4, "over, nobody asks")
    }

    func testTheLastWordsGoInAheadOfTheKeyThatEndsTheTalk() {
        engine.spoken = [says("", "今天")]
        voiceKey(down: true)
        around.pass(100)
        engine.last = says("今天天气不错。", more: false)
        engine.meanwhile = { XCTAssertEqual(self.field.text, "") }
        XCTAssertFalse(press(36, "\r"), "Return is the program's")
        XCTAssertEqual(field.text, "今天天气不错。")
        XCTAssertEqual(field.marked, "")
        XCTAssertEqual(engine.said.suffix(2), ["last", "key 65293"])
    }

    func testAKeyIsTimedAfterItsWaitForTheLastWordsAsItsReleaseIs() {
        engine.spoken = [says("", "今天")]
        voiceKey(down: true)
        around.pass(100)
        engine.last = says("今天。", more: false)
        engine.meanwhile = { self.around.time += 700 }
        _ = press(56, "", .shift, type: .flagsChanged)
        XCTAssertEqual(engine.times.last, around.time)
        // no wait, its own time
        _ = press(36, "\r")
        XCTAssertNotEqual(engine.times.last, around.time)
    }

    func testWordsLeftInTheFieldWhileTheLastOnesAreWaitedForAreNotThereTwice() {
        engine.spoken = [says("", "今天")]
        voiceKey(down: true)
        around.pass(100)
        engine.last = says("今天天气不错。", more: false)
        engine.meanwhile = { YoumoController().commitComposition(self.field) }
        XCTAssertFalse(press(36, "\r"))
        XCTAssertEqual(field.text, "今天")
    }

    func testTheLastWordsGoIntoNoOtherFieldThanTheirOwn() {
        let next = FakeField()
        next.name = "next"
        for (name, turns) in [("secret", { self.around.held = .program(bundle: "com.apple.TextEdit", regular: true, front: true) }),
                              ("next", { YoumoController().activateServer(next) })] {
            engine.spoken = [says("", "今天")]
            voiceKey(down: true)
            around.pass(100)
            let before = field.text
            engine.last = says("今天天气不错。", more: false)
            engine.meanwhile = turns
            _ = press(36, "\r")
            XCTAssertFalse((field.text + next.text).contains("天气"), name)
            XCTAssertEqual(String(field.text.dropFirst(before.count)), "今天", "\(name): only what was underlined is there")
            around.held = .nobody
            engine.meanwhile = {}
            YoumoController().activateServer(field)
        }
    }

    func testAKeyInATalkLeavesOneAskingAtATime() {
        engine.spoken = Array(repeating: says("", "今"), count: 20)
        for down in [true, false, true, false] { voiceKey(down: down) }
        around.pass(100)
        XCTAssertEqual(asked, 1)
        around.pass(100)
        XCTAssertEqual(asked, 2)
    }

    func testAFieldLetGoGetsNothingByTheClock() {
        engine.spoken = [says("", "今天")] + Array(repeating: says("天气"), count: 20)
        voiceKey(down: true)
        around.pass(100)
        YoumoController().deactivateServer(field)
        let text = field.text, before = asked
        XCTAssertEqual(text, "今天", "what was underlined is there")
        for _ in 0..<20 { around.pass(100) }
        XCTAssertEqual(asked, before)
        XCTAssertEqual(field.text, text)
        // nor does the next one
        let next = FakeField()
        next.name = "next"
        YoumoController().activateServer(next)
        for _ in 0..<5 { around.pass(100) }
        XCTAssertEqual(field.text + next.text, text)
    }

    func testASessionBegunAgainGoesOnWithTheTalk() {
        engine.spoken = Array(repeating: says("", "今"), count: 20)
        voiceKey(down: true)
        around.pass(100)
        around.pass(90)
        let before = asked
        YoumoController().deactivateServer(field)
        around.pass(20)
        XCTAssertEqual(asked, before)
        YoumoController().activateServer(field)
        around.pass(10)
        XCTAssertEqual(asked, before + 1)
    }

    func testAFieldAfterATalkIsHeardOnAsAnyOther() {
        engine.spoken = Array(repeating: says("", "今"), count: 20)
        voiceKey(down: true)
        around.pass(90)
        YoumoController().deactivateServer(field)
        for _ in 0..<5 { around.pass(100) }
        let next = FakeField()
        next.name = "next"
        engine.spoken = []
        YoumoController().activateServer(next)
        _ = type("ni", in: next)
        let before = engine.said.filter { $0 == "clicked" }.count
        YoumoController().deactivateServer(next)
        around.pass(5)
        YoumoController().activateServer(next)
        XCTAssertEqual(engine.said.filter { $0 == "clicked" }.count, before + 1)
    }

    func testSecureInputEndsATalkWithNothingMore() {
        engine.spoken = [says("", "")] + Array(repeating: says("天气"), count: 20)
        voiceKey(down: true)
        around.pass(100)
        around.held = .program(bundle: "com.apple.TextEdit", regular: true, front: true)
        for _ in 0..<5 { around.pass(100) }
        XCTAssertEqual(asked, 1)
        XCTAssertEqual(field.text, "")
    }

    func testTheClickAndTheWheelOfAZoomAreToldBeforeTheKeyIsUp() {
        engine.spoken = Array(repeating: says(), count: 20)
        voiceKey(down: true)
        around.pass(40)
        around.wheel = around.time
        around.pass(10)
        voiceKey(down: false)
        XCTAssertEqual(engine.wheeled, [true])
        XCTAssertEqual(engine.said.suffix(2), ["speak", "key 65514"])
        voiceKey(down: true)
        around.pass(40)
        around.click = around.time
        around.pass(10)
        voiceKey(down: false)
        XCTAssertEqual(engine.said.suffix(2), ["clicked", "key 65514"])
    }

    func testAVoiceKeyTheSystemDoesNotHaveDownIsNone() {
        voiceKey(down: true)
        voiceKey(down: false)
        XCTAssertEqual(engine.said.filter { $0.hasPrefix("key") }, ["key 16777215", "key 65514"], "made up by the program")
        around.modifiers = 0x80040
        voiceKey(down: true)
        XCTAssertEqual(engine.said.filter { $0.hasPrefix("key") }.last, "key 65514")
    }

    func testTheModifiersHeldAreToldWithEveryAsking() {
        engine.spoken = Array(repeating: says(), count: 3)
        voiceKey(down: true)
        around.modifiers = 0x80040
        around.pass(100)
        around.modifiers = 0
        around.pass(100)
        XCTAssertEqual(engine.flags, [0x80040, 0])
    }
}
