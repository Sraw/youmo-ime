import XCTest

/// A field's traits (FieldTraits.swift) and the document proxy left alone while UIKit changes it (ProxyTurn.swift).
final class FieldTests: XCTestCase {
    private final class Silent: NSObject, UITextInputTraits {}

    func testAFieldThatAnswersNothingIsPlainAndNotLearnedFrom() {
        let t = FieldTraits(Silent())
        XCTAssertFalse(t.learned)
        XCTAssertFalse(t.password, "every input method still types there")
        XCTAssertNil(t.content)
        XCTAssertEqual([t.keyboard.rawValue, t.returnKey.rawValue, t.capitals.rawValue], [0, 0, 0])
        XCTAssertEqual(t.kind, "text")
        XCTAssertFalse(t.code)
        XCTAssertFalse(t.number)
    }

    func testAFieldIsAsItSays() {
        let f = UITextField()
        XCTAssertTrue(FieldTraits(f).learned)
        f.isSecureTextEntry = true
        XCTAssertFalse(FieldTraits(f).learned)
        f.isSecureTextEntry = false
        for c in [UITextContentType.username, .password, .newPassword, .oneTimeCode, .creditCardNumber] {
            f.textContentType = c
            XCTAssertFalse(FieldTraits(f).learned, c.rawValue)
        }
        f.textContentType = .name
        f.keyboardType = .emailAddress
        XCTAssertTrue(FieldTraits(f).learned)
        XCTAssertEqual(FieldTraits(f).kind, "email")
        XCTAssertFalse(FieldTraits(f).password)
        f.keyboardType = .webSearch
        XCTAssertEqual(FieldTraits(f).kind, "url", "Safari's address bar, as a browser's on Android")
    }

    func testAPasswordANumberOrAPhoneIsTypedAsIs() {
        let f = UITextField()
        XCTAssertFalse(FieldTraits(f).typedAsIs)
        for k in [UIKeyboardType.numberPad, .decimalPad, .phonePad, .asciiCapableNumberPad] {
            f.keyboardType = k
            XCTAssertTrue(FieldTraits(f).typedAsIs, "\(k.rawValue)")
        }
        f.keyboardType = .numbersAndPunctuation
        XCTAssertFalse(FieldTraits(f).typedAsIs, "a full keyboard's field, Chinese typed in it")
        f.keyboardType = .emailAddress
        XCTAssertFalse(FieldTraits(f).typedAsIs, "an address's own rule leaves it alone")
        f.keyboardType = .default
        f.isSecureTextEntry = true
        XCTAssertTrue(FieldTraits(f).typedAsIs)
        f.isSecureTextEntry = false
        f.textContentType = .newPassword
        XCTAssertTrue(FieldTraits(f).typedAsIs)
        f.textContentType = .oneTimeCode
        XCTAssertTrue(FieldTraits(f).typedAsIs)
    }

    func testTheNumberBoardFirstWhereDigitsAreMostlyTyped() {
        let f = UITextField()
        XCTAssertFalse(FieldTraits(f).numbersFirst)
        for k in [UIKeyboardType.numberPad, .decimalPad, .phonePad, .asciiCapableNumberPad, .numbersAndPunctuation] {
            f.keyboardType = k
            XCTAssertTrue(FieldTraits(f).numbersFirst, "\(k.rawValue)")
        }
        XCTAssertFalse(FieldTraits(f).number, "words may still be typed and learned there")
        f.keyboardType = .emailAddress
        XCTAssertFalse(FieldTraits(f).numbersFirst)
    }

    // @Uat("EN-62")
    func testOnlyAPasswordAUrlOrAnEmailIsCode() {
        let f = UITextField()
        f.autocorrectionType = .no
        f.spellCheckingType = .no
        XCTAssertFalse(FieldTraits(f).code, "a chat box asking no corrections gets English's words and capitals")
        for c in [UITextContentType.username, .oneTimeCode] {
            f.textContentType = c
            XCTAssertFalse(FieldTraits(f).code, c.rawValue)
            XCTAssertEqual(FieldTraits(f).corrects, c != .oneTimeCode, c.rawValue)
        }
        for c in [UITextContentType.password, .newPassword] {
            f.textContentType = c
            XCTAssertTrue(FieldTraits(f).code, c.rawValue)
        }
        for k in [UIKeyboardType.numberPad, .decimalPad, .asciiCapableNumberPad, .numbersAndPunctuation] {
            let f = UITextField()
            f.keyboardType = k
            XCTAssertFalse(FieldTraits(f).code, "\(k.rawValue): English's words are offered in a number's")
        }
        for k in [UIKeyboardType.URL, .emailAddress, .webSearch] {
            let f = UITextField()
            f.keyboardType = k
            XCTAssertTrue(FieldTraits(f).code, "\(k.rawValue)")
        }
    }

    func testWhatAsksTheProxyWaitsInOrder() {
        let turn = ProxyTurn()
        var did: [Int] = []
        turn.run { did.append(1) }
        turn.willChange()
        turn.run { did.append(2); turn.run { did.append(4) } }
        turn.run { did.append(3) }
        XCTAssertEqual(did, [1])
        turn.didChange()
        XCTAssertEqual(did, [1], "the app's news first")
        turn.goOn()
        XCTAssertEqual(did, [1, 2, 3, 4])
        turn.run { did.append(5) }
        XCTAssertEqual(did.last, 5)
    }

    func testWhatWaitedForAFieldNowGoneIsNotDone() {
        let turn = ProxyTurn()
        var did: [Int] = []
        turn.willChange()
        turn.run { did.append(1) }
        turn.run(.backspace) { did.append(2) }
        turn.run(.key) { did.append(3) }
        turn.drop([.backspace])
        turn.didChange()
        turn.goOn()
        XCTAssertEqual(did, [1, 3])
    }

    func testAChangeThatNeverEndsLosesNoKey() {
        let turn = ProxyTurn(patience: 0.05)
        let typed = expectation(description: "typed")
        turn.willChange()
        turn.run { typed.fulfill() }
        wait(for: [typed], timeout: 2)
        XCTAssertFalse(turn.changing)
    }

    func testTheAppsChangeInsideTheShortWaitIsWaitedFor() {
        let turn = ProxyTurn(patience: 0.5)
        var did: [Int] = []
        turn.next(within: 0.02) { did.append(1) }
        XCTAssertFalse(turn.telling, "the keyboard's own wait")
        turn.willChange()
        XCTAssertTrue(turn.telling)
        let past = expectation(description: "past the short wait")
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { past.fulfill() }
        wait(for: [past], timeout: 2)
        XCTAssertEqual(did, [], "not between textWillChange and textDidChange")
        XCTAssertTrue(turn.changing)
        turn.didChange()
        turn.goOn()
        XCTAssertEqual(did, [1])
    }

    func testAChangeThatNeverEndsLooksForAnotherFieldBeforeTheKeys() {
        let turn = ProxyTurn(patience: 0.05)
        let done = expectation(description: "done")
        var order: [String] = []
        // as the controller does on another field: the ⌫ for the last one not done in it
        turn.lateChange = {
            order.append("looked")
            turn.drop([.backspace])
        }
        turn.willChange()
        turn.run(.backspace) { order.append("backspace") }
        turn.run(.key) {
            order.append("key")
            done.fulfill()
        }
        wait(for: [done], timeout: 2)
        XCTAssertEqual(order, ["looked", "key"])
    }

    // @Uat("ST-29")
    func testTheInspectorNamesWhatAFieldSays() {
        let f = UITextField()
        f.keyboardType = .URL
        f.returnKeyType = .search
        f.isSecureTextEntry = true
        f.text = "typed"
        let lines = FieldTraits.lines(f)
        func value(_ n: String) -> String? { lines.first { $0.name == n }?.value }
        XCTAssertEqual(value("keyboardType"), "URL (3)")
        XCTAssertEqual(value("returnKeyType"), "search (6)")
        XCTAssertEqual(value("isSecureTextEntry"), "true")
        XCTAssertFalse(lines.contains { $0.value.contains("typed") })
    }
}
