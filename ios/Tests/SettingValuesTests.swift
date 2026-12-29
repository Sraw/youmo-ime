import XCTest
@testable import Youmo

/// The settings as the pages store them and the keyboard's engine is told them.
final class SettingValuesTests: XCTestCase {
    private let suite = "SettingValuesTests"
    private var settings: UserDefaults!

    override func setUp() {
        settings = UserDefaults(suiteName: suite)
        settings.removePersistentDomain(forName: suite)
    }

    override func tearDown() {
        settings.removePersistentDomain(forName: suite)
    }

    func testStoredAsTheirKinds() {
        SettingValues.put("Prediction", .bool(on: false), in: settings)
        SettingValues.put("keyboard_long_press_delay", .int(number: 1), in: settings)
        SettingValues.put("ModelLevel", .text(text: "Low"), in: settings)
        // a number 1 and a true are told apart
        XCTAssertEqual(SettingValues.stored(in: settings), [
            "Prediction": .bool(on: false), "keyboard_long_press_delay": .int(number: 1), "ModelLevel": .text(text: "Low"),
        ])
        XCTAssertEqual(engineOptions(stored: SettingValues.stored(engine: true, in: settings)), ["Prediction": "False"])
    }

    // @Uat("ST-582")
    func testFuzzyEvenIsShownWhileAPairIsOn() {
        func row(_ stored: [String: SettingValue]) -> SettingRow? { settingRows(stored: stored, facts: [])["FuzzyEven"] }
        XCTAssertEqual(row([:])?.value, .bool(on: false))
        XCTAssertEqual(row(["FuzzyEven": .bool(on: true)])?.shown, false)
        let ticked = row(["FuzzyEven": .bool(on: true), "Fuzzy/IN_ING": .bool(on: true)])
        XCTAssertEqual(ticked?.shown, true)
        XCTAssertEqual(ticked?.value, .bool(on: true))
    }

    // @Uat("ST-681")
    func testTheTwoWaysIntoTheAuxCodeAreShownWithACodeTable() {
        let ways = ["AuxCodeButton", "AuxCodeDirect"]
        func rows(_ stored: [String: SettingValue]) -> [SettingRow] {
            let rows = settingRows(stored: stored, facts: [])
            return ways.compactMap { rows[$0] }
        }
        XCTAssertEqual(rows([:]).map(\.shown), [false, false])
        let chosen = rows(["AuxCode": .text(text: "Hexing")])
        XCTAssertEqual(chosen.map(\.shown), [true, true])
        XCTAssertEqual(chosen.map(\.value), [.bool(on: true), .bool(on: false)])
        let listed = SettingTexts.shared.flatMap(\.items).map(\.id)
        XCTAssertTrue(ways.allSatisfy(listed.contains), "\(listed)")
    }

    func testNowIsWhatIsStoredOrTheKeyboardsDefault() {
        XCTAssertEqual(SettingValues.now("Cangjie/KeyLabels", in: settings), .text(text: "Names"))
        XCTAssertEqual(["Wubi/Hint", "Cangjie/Hint"].map { SettingValues.now($0, in: settings) }, [.bool(on: true), .bool(on: false)])
        settings.set(true, forKey: "Cangjie/Hint")
        settings.set("Radicals", forKey: "Cangjie/KeyLabels")
        XCTAssertEqual(SettingValues.now("Cangjie/Hint", in: settings), .bool(on: true))
        XCTAssertEqual(SettingValues.now("Cangjie/KeyLabels", in: settings), .text(text: "Names"), "what the keyboard cannot take")
    }

    // @Uat("ST-599")
    func testEachCorrectionIsASwitchOfItsOwn() {
        guard case .noted(_, let flags)? = SettingTexts.shared.flatMap(\.items).first(where: { $0.id == "Corrections" })?.look else {
            return XCTFail("no 纠错")
        }
        XCTAssertEqual(flags.map(\.key), ["Fuzzy/NG_GN", "Fuzzy/KEY_TWICE", "Fuzzy/KEY_MISSED", "Fuzzy/KEYS_SWAPPED"])
        func on(_ stored: [String: SettingValue]) -> [Bool] {
            let rows = settingRows(stored: stored, facts: [])
            return flags.map { rows[$0.key]?.value == .bool(on: true) }
        }
        XCTAssertEqual(on([:]), [true, false, false, false])
        for (i, f) in flags.enumerated().dropFirst() {
            XCTAssertEqual(on([f.key: .bool(on: true)]), flags.indices.map { $0 == 0 || $0 == i })
        }
    }

    // @Uat("TBL-469")
    func testWholeSentencesTurnOffTheirOwnTablesCommits() {
        func live(_ sentence: Bool?) -> [Bool] {
            ["Wubi", "WubiPinyin", "Cangjie"].map { InputMethodSettings.commitsItself($0, sentence: $0 == "Wubi" ? sentence : nil, in: settings) }
        }
        XCTAssertEqual(live(nil), [true, true, true])
        XCTAssertEqual(live(true), [false, true, true], "as switched, before it is stored")
        SettingValues.put("Wubi/Sentence", .bool(on: true), in: settings)
        SettingValues.put("Wubi/TopOnNext", .bool(on: true), in: settings)
        XCTAssertEqual(live(nil), [false, true, true])
        XCTAssertEqual(settingRows(stored: SettingValues.stored(in: settings), facts: [])["Wubi/TopOnNext"]?.enabled, false)
        XCTAssertEqual(SettingValues.now("Wubi/TopOnNext", in: settings), .bool(on: true), "the value is kept")
        XCTAssertEqual(live(false), [true, true, true])
    }

    func testEveryRowIsASettingOfIos() {
        let rows = settingRows(stored: [:], facts: [])
        let pages = SettingTexts.shared + SettingTexts.keys + SettingTexts.sound + SettingTexts.clipboard + SettingTexts.look
        for item in pages.flatMap(\.items) {
            switch item.look {
            case .flags(_, let flags):
                for f in flags { XCTAssertEqual(rows[f.key]?.kind, .switch, f.key) }
            case .noted(_, let flags):
                for f in flags { XCTAssertEqual(rows[f.key]?.kind, .switch, f.key) }
            case .levels(let levels):
                XCTAssertTrue(levels.contains { .int(number: $0.number) == rows[item.id]?.value }, item.id)
            case .plain(let names):
                switch rows[item.id]?.kind {
                case .switch, .number: XCTAssertTrue(names.isEmpty, item.id)
                case .choice(let values):
                    XCTAssertTrue(names.allSatisfy { values.contains($0.value) }, item.id)
                    // 长按空格's default, 语音输入, is none of this phone's: 无 is shown, as it does
                    XCTAssertEqual(names.contains { .text(text: $0.value) == rows[item.id]?.value },
                                   item.id != "space_long_press_behavior", item.id)
                default: XCTFail("\(item.id) is no row")
                }
            case .level(let names):
                let now = levelShown(row: item.id, stored: [:])
                XCTAssertNotNil(now, item.id)
                XCTAssertLessThan(Int(now?.index ?? 99), names.count, item.id)
                XCTAssertEqual(levelPicked(row: item.id, index: UInt32(names.count)), [], "\(item.id): a name past its levels")
                XCTAssertFalse(levelPicked(row: item.id, index: UInt32(names.count - 1)).isEmpty, "\(item.id): fewer levels than names")
            // rows of several settings, by rules of their own (sizes_door, style_door)
            case .link, .bottom, .style: break
            }
        }
    }

    /// 自己调's slider dragged: what it would store is drawn, nothing stored yet.
    // @Uat("ST-402")
    func testABottomMarginTriedIsWhatItsWritesSay() {
        let style = SizeStyle(settings), below = [34.0, 21.0]
        let writes = bottomOwned(theme: nil, set: style.sizes, below: below, turned: false, to: 90)
        let tried = style.trying(writes)
        XCTAssertEqual(bottomShown(theme: nil, set: tried.sizes, below: below).from, [90, 21])
        XCTAssertNil(settings.object(forKey: "keyboard_bottom_padding"))
        for w in writes { if let v = w.value { SettingValues.put(w.key, v, in: settings) } }
        XCTAssertEqual(SizeStyle(settings), tried)
        XCTAssertEqual(style.trying(nil), style)
    }

    /// 工具栏占满编码行: off, and never greyed: whichever its height, the row is in the keyboard.
    func testTheToolbarFillsWhicheverTheCodeRow() {
        for row in ["Floating", "Embedded", "InField"] {
            let r = settingRows(stored: ["code_row_style": .text(text: row)], facts: [])["toolbar_fills_code_row"]
            XCTAssertEqual(r?.value, .bool(on: false), row)
            XCTAssertEqual(r?.enabled, true, row)
        }
    }

    /// 编码行: the two heights alone; 输入框里, from an Android phone's backup, shown as the one drawn for it, kept as it is.
    func testTheCodeRowsTwoHeights() throws {
        let item = try XCTUnwrap(SettingTexts.look.flatMap(\.items).first { $0.id == "code_row_style" })
        guard case .plain(let names) = item.look else { return XCTFail("no list") }
        XCTAssertEqual(names.map(\.name), ["矮一点", "高一点"])
        XCTAssertEqual(SettingItem.offered("Embedded", names), "Embedded")
        XCTAssertEqual(SettingItem.offered("InField", names), "Floating")
        SettingValues.put("code_row_style", .text(text: "InField"), in: settings)
        XCTAssertEqual(settingRows(stored: SettingValues.stored(in: settings), facts: [])["code_row_style"]?.value, .text(text: "InField"))
    }

    /// The room under the keyboard each way up is known however the app is held.
    func testTheRoomUnderTheKeyboardIsKnownTurned() {
        XCTAssertEqual(ScreenRoom.below(now: 34, landscape: false), [34, 21])
        XCTAssertEqual(ScreenRoom.below(now: 21, landscape: true), [34, 21])
        XCTAssertEqual(ScreenRoom.below(now: 0, landscape: true), [0, 0], "a home button")
    }
}
