import SwiftUI
import XCTest
@testable import Youmo

/// 按键字符和快捷键: what is told of a swipe the keys have no room for, and 使用变量's help.
final class SwipeFatesTests: XCTestCase {
    private static let screen = CGSize(width: 393, height: 852)
    private let first = SwipeWay(kind: "first", text: "", variables: false, command: "", key: "a", asText: false, label: nil)
    private var was: [String: Any?] = [:]

    override func setUp() {
        for key in [InputMethod.listKey, "keyboard_height_percent", "keyboard_height_percent_landscape", "keyboard_height_follow_theme", "Wubi/KeyLabels",
                    "keyboard_style_portrait"] {
            was[key] = Shared.settings?.object(forKey: key)
        }
    }

    override func tearDown() {
        for (key, value) in was { Shared.settings?.set(value ?? nil, forKey: key) }
    }

    private func seen(_ swipes: String, methods: [String]) throws -> KeyboardsSeen {
        Shared.settings?.set(InputMethod.json(methods), forKey: InputMethod.listKey)
        let settings = SwipeSettings(swipes: swipes, lists: nil, up: true, down: true, upAt: "TopRight", downAt: "TopLeft",
                                     scroll: "", pet: "")
        return try XCTUnwrap(SwipeFates.made(settings, swipes: swipes, screen: Self.screen, below: [34, 21], dark: false))
    }

    // @Uat("ST-106")
    func testALongSwipeTextIsSaidToHaveNoRoom() throws {
        let long = "@1\tfirst-up\nfull/j.down\ttext:现在怎么样了\nfull/j.down.label\t现在怎么样了现在怎么样了\nfull/k.down\ttext:好"
        let seen = try seen(long, methods: [InputMethod.pinyin])
        let note = try XCTUnwrap(seen.note(name: "full/j", up: false), "drawn as set")
        XCTAssertNil(note.on, "one keyboard: not named")
        XCTAssertTrue(["画不下", "竖拿"].contains { SwipeFates.said(note).hasPrefix($0) }, SwipeFates.said(note))
        XCTAssertNil(seen.note(name: "full/k", up: false), "one character has room")
        XCTAssertNil(seen.note(name: "full/j", up: true))
    }

    // @Uat("ST-106")
    func testATablesRootsHaveTheRoom() throws {
        Shared.settings?.set("Roots", forKey: "Wubi/KeyLabels")
        let seen = try seen("@1\tfirst-up\nfull/j.down\ttext:好", methods: [InputMethod.wubi, InputMethod.pinyin])
        let note = try XCTUnwrap(seen.note(name: "full/j", up: false))
        XCTAssertEqual(SwipeFates.said(note), "全键盘（五笔）：字根占了位置，键上不显示（滑动照常有效）")
    }

    /// At 紧凑 the keys show names, and the ways set as names' keys do.
    // @Uat("ST-106")
    func testRootsAtCompactLeaveTheWaysDrawn() throws {
        Shared.settings?.set("Roots", forKey: "Wubi/KeyLabels")
        Shared.settings?.set(false, forKey: "keyboard_height_follow_theme")
        Shared.settings?.set(20, forKey: "keyboard_height_percent")
        Shared.settings?.set(34, forKey: "keyboard_height_percent_landscape")
        let notes = try ["Roots", "Names"].map { labels in
            Shared.settings?.set(labels, forKey: "Wubi/KeyLabels")
            return try seen("@1\tfirst-up\nfull/j.down\ttext:好", methods: [InputMethod.wubi]).note(name: "full/j", up: false)
        }
        XCTAssertNotEqual(notes[0]?.roots, true)
        XCTAssertEqual(notes[0], notes[1])
    }

    // @Uat("ST-106")
    func testOnlyAWayTheUserSetIsToldOf() {
        let settings = SwipeSettings(swipes: "@1\tfirst-up\nfull/j.down\ttext:好", lists: nil, up: true, down: true,
                                     upAt: "TopRight", downAt: "TopLeft", scroll: "", pet: "")
        let editor = SwipeEditor(now: settings, undo: nil, boards: [], layouts: [])
        let set = editor.tabs().flatMap(\.keys).flatMap { k in [true, false].filter { editor.isSet(slotKey: k, up: $0) }.map { "\(k) \($0)" } }
        XCTAssertEqual(set, ["full/j false"])
        let way = { (t: String) in SwipeWay(kind: "text", text: t, variables: false, command: "", key: "a", asText: false, label: nil) }
        XCTAssertEqual(editor.wouldSet(slotKey: "full/k", up: way("好"), down: first), [true, true])
    }

    // @Uat("ST-106")
    func testOneHandsNarrowerKeysAreTheOnesTold() throws {
        let note = { (n: Int) in
            let text = String(repeating: "好", count: n)
            return try self.seen("@1\tfirst-up\nfull/j.down\ttext:\(text)", methods: [InputMethod.pinyin]).note(name: "full/j", up: false)?.upright
        }
        Shared.settings?.set("NORMAL", forKey: "keyboard_style_portrait")
        let whole = try (1...5).map(note)
        Shared.settings?.set("ONE_HANDED", forKey: "keyboard_style_portrait")
        XCTAssertNotEqual(try (1...5).map(note), whole)
    }

    func testEachWayOfHavingNoRoomIsSaidAsOnAndroid() {
        let said = { SwipeFates.said(SwipeFateNote(on: $2, upright: $0, turned: $1, roots: false)) }
        XCTAssertEqual(said(.sign, .sign, nil), "画不下，键上显示为图标")
        XCTAssertEqual(said(.dropped, .dropped, "九键"), "九键：画不下，键上不显示（滑动照常有效）")
        XCTAssertEqual(said(.shortened(text: "现…"), nil, nil), "竖拿显示为「现…」，横拿照常显示")
    }

    // @Uat("ST-125")
    func testVariablesAreListedPreviewedAndTheirMistakesTold() {
        let rows = textVariables(clock: 20_261_225_134_502)
        XCTAssertEqual(rows.count, TextVariableList.words.count)
        XCTAssertEqual(rows.first?.written, "${year}")
        let named = Dictionary(uniqueKeysWithValues: zip(rows.map(\.written), TextVariableList.words))
        XCTAssertEqual([named["${second}"], named["${ampm_cn}"], named["${lunar_day_cn}"]], ["秒", "上午还是下午", "农历日"])
        let filled = textFilledIn(text: "$month月$day日", clock: 20_261_225_134_502, item: true)
        XCTAssertEqual(TextVariableHelp.now(filled), "现在打出：12月25日")
        XCTAssertEqual(TextVariableHelp.problems(filled), [])
        let wrong = textFilledIn(text: "$yaer", clock: 20_261_225_134_502, item: true)
        XCTAssertEqual(TextVariableHelp.now(wrong), "现在什么也打不出")
        XCTAssertEqual(TextVariableHelp.problems(wrong), ["不认识 $yaer，会被去掉；要打出 $ 就写 $$"])
        XCTAssertEqual(TextVariableHelp.problems(textFilledIn(text: "$5", clock: 20_261_225_134_502, item: false)),
                       ["$5 会原样打出；要打出 $ 就写 $$"])
    }

    // @Uat("ST-125")
    func testAVariableGoesWhereTheCursorIs() {
        XCTAssertEqual(TextVariableHelp.inserting("${year}", into: "今年", at: NSRange(location: 1, length: 0)), "今${year}年")
        XCTAssertEqual(TextVariableHelp.inserting("${year}", into: "今年", at: NSRange(location: 1, length: 1)), "今${year}")
        XCTAssertEqual(TextVariableHelp.inserting("${year}", into: "今年", at: nil), "今年${year}")
        XCTAssertEqual(TextVariableHelp.inserting("${year}", into: "今", at: NSRange(location: 4, length: 0)), "今${year}")
    }

    // @Uat("ST-692")
    func testAColumnTakesATextOfVariables() {
        let editor = SwipeEditor(now: SwipeKeysView.read(), undo: nil, boards: [], layouts: [])
        let list = editor.scrollEditor(id: "number")
        XCTAssertFalse(list.items().contains { $0.mark == "v" })
        _ = list.add(text: "$year年 $month月", mark: "v")
        XCTAssertTrue(editor.saveScroll(id: "number", editor: list))
        XCTAssertTrue(editor.settings().scroll.hasPrefix("@2\n"))
        let again = editor.scrollEditor(id: "number")
        XCTAssertEqual(again.items().last?.text, "$year年 $month月")
        XCTAssertEqual(again.items().last?.mark, "v")
    }

    // @Uat("ST-360")
    func testLuan17AndStrokesHaveTabsWhileTypedOn() {
        let editor = SwipeEditor(now: SwipeKeysView.read(), undo: nil, boards: ["luan17", "stroke"], layouts: [])
        XCTAssertEqual(editor.tabs().map(SwipeKeysView.title).suffix(3), ["乱序17", "笔画", "功能键"])
    }
}
