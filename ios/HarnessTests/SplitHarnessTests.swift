import UIKit
import XCTest

/// 分体 with the screen turned: the letters in halves, what docks at a side and what goes beside it.
final class SplitHarnessTests: UatHarnessCase {
    private var keys: SceneView { h.controller.keys }
    private var split: SplitKeyboard { keys.split! }
    private var width: CGFloat { split.bounds.width }
    private var bar: CandidateBar {
        func find(_ v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(find).first }
        return find(h.controller.view)!
    }

    private func turn(_ to: UIInterfaceOrientationMask) throws {
        guard #available(iOS 16, *) else { return XCTFail("no turning from within before iOS 16") }
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let wide = to != .portrait
        func turned() -> Bool { (scene.screen.bounds.width > scene.screen.bounds.height) == wide }
        guard !turned() else { return }
        scene.windows.first?.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations()
        scene.requestGeometryUpdate(.iOS(interfaceOrientations: to))
        let end = Date().addingTimeInterval(10)
        while !turned(), Date() < end { RunLoop.current.run(until: Date().addingTimeInterval(0.05)) }
        XCTAssertTrue(turned(), "the host did not turn")
        RunLoop.current.run(until: Date().addingTimeInterval(0.6))
    }

    override func setUpWithError() throws {
        try super.setUpWithError()
        try turn(.landscapeRight)
    }

    override func tearDownWithError() throws {
        try super.tearDownWithError()
        try turn(.portrait)
    }

    private func frame(_ key: String) -> CGRect { app.buttons["key-\(key)"].frame }
    // the room between the two halves
    private var middle: CGFloat { frame("y").minX - frame("t").maxX }

    // as the app leaves it for the keyboard's next showing
    private func put(_ key: String, _ value: String?) {
        h.hide()
        if let value { h.settings.set(value, forKey: key) } else { h.settings.removeObject(forKey: key) }
        h.show()
    }

    /// The folders' row over a low panel goes up with the cards, ＋ with it.
    // @Uat("TB-439")
    func testTheFoldersRowSideways() throws {
        let long = String(repeating: "很长的分类名", count: 3)
        try manyFolders(long)
        app.buttons["clip-folder-\(long)"].tap()
        XCTAssertTrue(app.buttons["clip-folder-new"].isHittable)
        try shot("clip-folders-landscape")
        hold(app.descendants(matching: 0)["clip-0"].firstMatch)
        app.buttons["clip-act-MoveTo"].tap()
        try shot("clip-folders-landscape-targets")
        app.buttons["clip-to-New"].tap()
        let list = try XCTUnwrap(h.elements().first { ($0.object as? UIView)?.accessibilityIdentifier == "clip-cards" }?.object as? UICollectionView)
        let row = app.buttons["clip-folder-\(long)"].frame.minY - app.buttons["clip-folder-new"].frame.minY
        list.contentOffset.y = list.contentSize.height - list.bounds.height
        h.settle()
        XCTAssertEqual(app.buttons["clip-folder-\(long)"].frame.minY - app.buttons["clip-folder-new"].frame.minY, row, "one row still")
    }

    /// Nothing stored: in halves sideways, as on Android; each half types; 普通 is one block.
    // @Uat("LS-01", "LS-03")
    func testTheLettersGoInTwoHalvesSidewaysAndBothType() throws {
        try launch()
        XCTAssertGreaterThan(middle, 60, "not in halves")
        XCTAssertEqual(keys.frame, split.bounds, "the letters stay where they are")
        XCTAssertNil(split.side)
        type("nihao")
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5))
        app.buttons["key-space"].tap()
        wait("你好")
        try launch(options: "keyboard_style_landscape=NORMAL,keyboard_style_landscape_under=NORMAL")
        XCTAssertLessThan(middle, 20, "普通 is one block")
    }

    /// Upright nothing is split till chosen, and then the letters alone: no room for a side.
    // @Uat("LS-24", "LS-24a", "LS-39")
    func testUprightItSplitsOnlyWhereChosen() throws {
        try launch()
        XCTAssertGreaterThan(middle, 60, "sideways")
        try turn(.portrait)
        try launch()
        XCTAssertLessThan(middle, 20)
        let whole = frame("t").width
        for board in ["Number", "Symbol"] {
            keys.board = board
            h.settle()
            XCTAssertEqual(keys.frame, split.bounds, board)
            XCTAssertFalse(app.buttons["split-dock-move"].exists)
        }
        try launch(options: "keyboard_style_portrait=SPLIT,keyboard_style_portrait_under=SPLIT")
        XCTAssertGreaterThan(middle, 20, "分体 chosen")
        XCTAssertLessThan(frame("t").width, whole)
        keys.board = "Number"
        h.settle()
        XCTAssertEqual(keys.frame, split.bounds, "the numbers over the whole width")
        XCTAssertFalse(app.buttons["split-dock-move"].exists)
    }

    /// The nine keys at the right with the number pad beside them, both typing; ← moves them over and is kept.
    // @Uat("LS-60", "LS-63")
    func testTheNineKeysDockWithTheNumberPadAndTheArrowMovesThem() throws {
        try launch(nine: true)
        XCTAssertEqual(keys.frame.maxX, width, accuracy: 1)
        XCTAssertLessThan(keys.frame.width, width * 0.6)
        let side = try XCTUnwrap(split.side, "no number pad")
        XCTAssertEqual(side.frame.minX, 0)
        XCTAssertLessThan(side.frame.maxX, keys.frame.minX)
        XCTAssertEqual(bar.beside.left, keys.frame.minX, accuracy: 1, "the bar over the keys")
        let seven = try XCTUnwrap(side.scene?.keys.first { $0.id == "7" }).bounds, s = side.scale
        let at = side.convert(CGPoint(x: (seven.left + seven.right) / 2 / s, y: (seven.top + seven.bottom) / 2 / s), to: h.window)
        h.touches([[(at.x, at.y, 0), (at.x, at.y, 0.05)]])
        wait("7")
        let arrow = app.buttons["split-dock-move"]
        XCTAssertEqual(arrow.label, "移到左边")
        XCTAssertTrue(arrow.frame.minX >= side.frame.maxX && arrow.frame.maxX <= keys.frame.minX, "between the two: \(arrow.frame)")
        arrow.tap()
        XCTAssertEqual(h.settings.string(forKey: "split_dock"), "Left")
        XCTAssertEqual(keys.frame.minX, 0)
        XCTAssertEqual(split.side?.frame.maxX ?? 0, width, accuracy: 1)
        XCTAssertEqual(app.buttons["split-dock-move"].label, "移到右边")
        h.hide()
        h.show()
        XCTAssertEqual(keys.frame.minX, 0, "kept")
    }

    /// 每个键盘单独设置: the nine keys split alone, the 26 keys one block.
    // @Uat("LS-84")
    func testTheNineKeysAloneSplit() throws {
        let normal = "keyboard_style_landscape=NORMAL,keyboard_style_landscape_under=NORMAL"
        try launch(nine: true, options: normal)
        XCTAssertEqual(keys.frame, split.bounds)
        put("board_styles", "landscape SPLIT nine")
        XCTAssertLessThan(keys.frame.width, width * 0.6)
        XCTAssertNotNil(split.side)
        try launch(options: normal)
        XCTAssertLessThan(middle, 20, "the 26 keys stay one block")
    }

    /// A table on 18, 14 and nine keys docks as those keys do and goes by their own style; on the 26 keys by theirs.
    // @Uat("LS-64", "LS-84")
    func testATablesKeysDockAndGoByTheirBoardsOwn() throws {
        let normal = "keyboard_style_landscape=NORMAL,keyboard_style_landscape_under=NORMAL"
        for (keyboard, board, first) in [("Keys18", "k18", "r1c1"), ("Keys14", "k14", "r1c1"), ("NineKeys", "nine", "2")] {
            try launch(methods: "engine-wubi,keyboard-us", options: "wubi_keyboard=\(keyboard)", key: "key-\(first)")
            XCTAssertLessThan(keys.frame.width, width * 0.6, keyboard)
            XCTAssertNotNil(split.side, keyboard)
            try launch(methods: "engine-wubi,keyboard-us", options: "wubi_keyboard=\(keyboard),\(normal)", key: "key-\(first)")
            XCTAssertEqual(keys.frame, split.bounds, keyboard)
            put("board_styles", "landscape SPLIT \(board)")
            XCTAssertLessThan(keys.frame.width, width * 0.6, keyboard)
            XCTAssertNotNil(split.side, keyboard)
        }
        try launch(methods: "engine-wubi,keyboard-us", options: "wubi_keyboard=Full,\(normal)", key: "key-q")
        put("board_styles", "landscape SPLIT nine")
        XCTAssertLessThan(middle, 20, "the 26 keys stay one block")
    }

    /// 宽屏时窄键盘旁边's other two, and no second scene where nothing is beside the keys.
    // @Uat("LS-64", "LS-65")
    func testSymbolColumnsOrNothingBesideTheNineKeys() throws {
        try launch(nine: true)
        put("wide_side", "Columns")
        XCTAssertEqual(keys.frame.midX, width / 2, accuracy: 1.5, "centred")
        XCTAssertFalse(app.buttons["split-dock-move"].exists, "nothing to move")
        let side = try XCTUnwrap(split.side)
        XCTAssertTrue(side.frame.minX < keys.frame.minX && side.frame.maxX > keys.frame.maxX)
        let comma = try XCTUnwrap(side.scene?.keys.first { $0.id == "comma" }).bounds, s = side.scale
        let at = side.convert(CGPoint(x: (comma.left + comma.right) / 2 / s, y: (comma.top + comma.bottom) / 2 / s), to: h.window)
        XCTAssertLessThan(at.x, keys.convert(keys.bounds, to: h.window).minX)
        h.touches([[(at.x, at.y, 0), (at.x, at.y, 0.05)]])
        wait("，")
        put("wide_side", "None")
        XCTAssertNil(split.side)
        XCTAssertEqual(keys.frame.maxX, width, accuracy: 1)
        XCTAssertTrue(app.buttons["split-dock-move"].exists)
    }

    /// The boards over split letters go to the side, 铺满 keeps them whole; those over letters of one block stay whole.
    // @Uat("LS-14", "LS-16", "LS-17", "LS-18", "LS-19", "LS-22", "LS-85")
    func testThePanelsFollowTheLettersTheyWereOpenedFrom() throws {
        try launch()
        for board in ["Number", "Symbol", "Emoji"] {
            keys.board = board
            h.settle()
            XCTAssertLessThan(keys.frame.width, width * 0.6, board)
            XCTAssertNil(split.side, "nothing beside \(board)")
        }
        keys.board = "Text"
        h.settle()
        XCTAssertEqual(keys.frame, split.bounds, "the letters whole again")
        XCTAssertEqual(bar.beside.left, 0)
        h.settings.set("Full", forKey: "split_dock")
        keys.board = "Number"
        h.settle()
        XCTAssertEqual(keys.frame, split.bounds, "铺满")
        h.settings.removeObject(forKey: "split_dock")
        keys.board = "Text"
        h.settle()
        h.controller.panels.open("clipboard")
        h.settle()
        XCTAssertLessThan(keys.frame.width, width * 0.6, "the clipboard at the side")
        h.controller.panels.close()
        h.settle()
        XCTAssertEqual(keys.frame, split.bounds)
        keys.board = "Number"
        h.settle()
        XCTAssertLessThan(keys.frame.width, width * 0.6)
        more()
        XCTAssertEqual(keys.frame, split.bounds, "⋯ over the whole width")
        app.buttons["more-close"].tap()
        keys.board = "Text"
        put("board_styles", "landscape NORMAL qwerty")
        XCTAssertLessThan(middle, 20, "the 26 keys' own 普通")
        keys.board = "Symbol"
        h.settle()
        XCTAssertEqual(keys.frame, split.bounds, "over letters of one block")
    }

    /// The whole list of candidates over split letters keeps the width; over the nine keys it is as they are.
    func testTheWholeListIsAsWideAsTheKeysUnderIt() throws {
        for nine in [false, true] {
            try launch(nine: nine)
            type(nine ? "64" : "ni")
            XCTAssertTrue(app.buttons["expand"].waitForExistence(timeout: 5), "\(nine): \(fieldText())")
            app.buttons["expand"].tap()
            h.settle()
            XCTAssertTrue(keys.board.hasPrefix("Expanded"), keys.board)
            XCTAssertEqual(keys.frame.width < width * 0.6, nine)
        }
    }

    /// Each keyboard's own style over the general one, an imported layout's by its id and on-split.
    // @Uat("LS-87")
    func testAnImportedLayoutGoesByItsOwnStyle() throws {
        let file = try XCTUnwrap(Bundle(for: KeyboardHarness.self).url(forResource: "qwerty", withExtension: "xml"))
        let built = try String(contentsOf: file, encoding: .utf8)
        try launch()
        let layouts = h.home.appendingPathComponent("layouts", isDirectory: true)
        try FileManager.default.createDirectory(at: layouts, withIntermediateDirectories: true)
        let head = try XCTUnwrap(built.range(of: "id=\"qwerty\" name=\"[^\"]*\"", options: .regularExpression))
        for (id, on) in [("halves", "split"), ("one", "side")] {
            var text = built
            text.replaceSubrange(head, with: "id=\"\(id)\" name=\"我的\" based-on=\"qwerty\"")
            text = text.replacingOccurrences(of: "on-split=\"split\"", with: "on-split=\"\(on)\"")
            try text.write(to: layouts.appendingPathComponent("\(id).xml"), atomically: true, encoding: .utf8)
        }
        try launch(options: "pinyin_keyboard=Custom,pinyin_keyboard_layout=halves")
        XCTAssertGreaterThan(middle, 60)
        put("board_styles", "landscape NORMAL halves")
        XCTAssertLessThan(middle, 20, "its own 普通")
        try launch(options: "pinyin_keyboard=Custom,pinyin_keyboard_layout=one")
        XCTAssertLessThan(keys.frame.width, width * 0.6, "docked, as its on-split says")
        XCTAssertNotNil(split.side)
    }

    /// 单手模式 from a split goes over it and back to it.
    // @Uat("LS-41", "LS-43", "LS-86")
    func testOneHandedGoesBackToTheSplit() throws {
        try launch(nine: true)
        keys.hands.toggle()
        h.settle()
        XCTAssertEqual(keys.frame, split.bounds)
        XCTAssertNil(split.side)
        XCTAssertEqual(keys.hands.dock, "right")
        XCTAssertGreaterThan(bar.beside.left, 56, "the bar over the keys")
        keys.hands.toggle()
        h.settle()
        XCTAssertEqual(h.settings.string(forKey: "keyboard_style_landscape"), "SPLIT")
        XCTAssertEqual(keys.hands.dock, "full")
        XCTAssertLessThan(keys.frame.width, width * 0.6, "docked again")
        XCTAssertEqual(bar.beside.left, keys.frame.minX, accuracy: 1)
        // what is being spelt stays through both turns, and the upright style is left alone
        try launch()
        type("ni")
        for one in [true, false] {
            keys.hands.toggle()
            h.settle()
            XCTAssertEqual(keys.hands.dock == "right", one)
            XCTAssertEqual(middle > 60, !one)
            XCTAssertTrue(candidate("你").exists)
        }
        XCTAssertNil(h.settings.string(forKey: "keyboard_style_portrait"))
        // a style of its own for the nine keys: one hand is for all of them, and each goes back to its own
        try launch(nine: true, options: "keyboard_style_landscape=NORMAL,keyboard_style_landscape_under=NORMAL")
        put("board_styles", "landscape SPLIT nine")
        keys.hands.toggle()
        h.settle()
        XCTAssertNil(split.side)
        XCTAssertEqual(keys.hands.dock, "right")
        app.buttons["key-lang"].tap()
        XCTAssertEqual(keys.hands.dock, "right", "English too")
        keys.hands.toggle()
        h.settle()
        XCTAssertEqual(keys.hands.dock, "full")
        XCTAssertEqual(keys.frame, split.bounds)
        XCTAssertLessThan(middle, 20, "English one block")
        app.buttons["key-lang"].tap()
        XCTAssertLessThan(keys.frame.width, width * 0.6, "the nine keys split")
    }

    private func nodes(_ id: String) -> [KeyNode] { (keys.scene?.keys ?? []).filter { $0.id == id }.sorted { $0.bounds.left < $1.bounds.left } }

    private func tap(_ node: KeyNode, of view: SceneView) {
        let b = node.bounds, s = view.scale
        let at = view.convert(CGPoint(x: (b.left + b.right) / 2 / s, y: (b.top + b.bottom) / 2 / s), to: h.window)
        h.touches([[(at.x, at.y, 0), (at.x, at.y, 0.05)]])
    }

    private func group(_ letters: String) -> String { keys.scene?.keys.first { $0.label?.uppercased() == letters }?.id ?? "none \(letters)" }

    /// G and V are in both halves and type the same; a swipe and a held key are as ever; an address has its own keys.
    // @Uat("LS-04", "LS-05", "LS-13", "LS-28")
    func testTheHalvesTypeAsTheWholeDoes() throws {
        try launch(methods: "keyboard-us,engine-pinyin")
        for id in ["g", "v"] {
            XCTAssertEqual(nodes(id).count, 2, id)
            for node in nodes(id) { tap(node, of: keys) }
        }
        XCTAssertTrue(candidate("Ggvv").waitForExistence(timeout: 5), app.debugDescription)
        try launch()
        swipe("o", 0, -40)
        pick("Q", on: "q")
        wait("9Q")
        h.otherField { $0.keyboardType = .URL }
        XCTAssertTrue(app.buttons["key-/"].exists || app.buttons["key-slash"].exists, app.debugDescription)
        app.buttons["key-domain"].tap()
        wait(".com")
        h.otherField { $0.keyboardType = .default }
        type("nihao")
        first("你好")
        XCTAssertEqual(bar.beside.left, 0)
        XCTAssertEqual(bar.beside.right, 0)
    }

    /// 微软双拼: no ; key in halves, the row is filled, and L's list spells ing with it; with nothing typed it is ；.
    // @Uat("LS-29")
    func testShuangpinsIngIsOnLInHalves() throws {
        try launch(methods: "engine-shuangpin,keyboard-us", options: "ShuangpinProfile=MS", key: "key-x")
        XCTAssertGreaterThan(middle, 60)
        XCTAssertTrue(nodes("semicolon").isEmpty)
        XCTAssertEqual(frame("l").maxX, frame("p").maxX, accuracy: 2, "the row is filled")
        app.buttons["key-x"].tap()
        try pickSemicolon()
        XCTAssertTrue(candidate("性").waitForExistence(timeout: 5), "\(fieldText()), \(preedit)")
        XCTAssertEqual(fieldText(), h.proxy.placeholder)
        h.otherField()
        try pickSemicolon()
        wait("；")
        // a list of the user's types what they put there
        h.hide()
        h.settings.set("@2\nfull/l\tset\t*\tl\t;", forKey: "key_lists")
        h.show()
        h.otherField()
        app.buttons["key-x"].tap()
        try pickSemicolon()
        XCTAssertTrue(h.until { fieldText().hasSuffix("；") }, "\(fieldText()), \(preedit)")
    }

    private func pickSemicolon() throws {
        let labels = list("l").labels
        pick(try XCTUnwrap(labels.first { ";；".contains($0) }, "\(labels)"), on: "l")
    }

    /// The 14 and the 18 keys whole at a side, their code and syllables with them.
    // @Uat("LS-30", "LS-31")
    func testTheFourteenAndEighteenKeysDock() throws {
        for (options, methods, taps) in [("pinyin_keyboard=Keys14", "engine-pinyin,keyboard-us", ["BN", "UI"]),
                                         ("ShuangpinProfile=Ziranma,shuangpin_keyboard=Keys18", "engine-shuangpin,keyboard-us", ["BN", "IO"])] {
            try launch(methods: methods, options: options, key: "key-lang")
            XCTAssertLessThan(keys.frame.width, width * 0.6, options)
            XCTAssertEqual(keys.frame.maxX, width, accuracy: 1)
            XCTAssertNotNil(split.side)
            for g in taps { app.buttons["key-" + group(g)].tap() }
            let syllable = app.buttons["code-syllable-0"]
            XCTAssertTrue(syllable.waitForExistence(timeout: 5), options)
            XCTAssertGreaterThanOrEqual(syllable.frame.minX, keys.convert(keys.bounds, to: h.window).minX - 1, "over the keys")
            keys.hands.toggle()
            h.settle()
            XCTAssertEqual(keys.hands.dock, "right")
            XCTAssertNil(split.side)
        }
    }

    /// 你好 on the docked nine keys; the numbers' side is kept over a turn; 铺满 has nothing beside; the setting works at once.
    // @Uat("LS-09", "LS-15", "LS-20", "LS-25", "LS-66", "LS-83")
    func testTheDockIsKeptAndFollowsTheSettings() throws {
        try launch(nine: true)
        type("64426")
        first("你好")
        app.buttons["key-space"].tap()
        wait("你好")
        put("split_dock", "Left")
        XCTAssertEqual(keys.frame.minX, 0)
        XCTAssertEqual(split.side?.frame.maxX ?? 0, width, accuracy: 1)
        put("split_dock", "Full")
        XCTAssertEqual(keys.frame, split.bounds)
        XCTAssertNil(split.side)
        XCTAssertFalse(app.buttons["split-dock-move"].exists)
        put("split_dock", nil)
        try launch()
        h.otherField { $0.keyboardType = .numberPad }
        XCTAssertTrue(keys.board.hasPrefix("Number"), keys.board)
        XCTAssertEqual(keys.frame.maxX, width, accuracy: 1)
        XCTAssertLessThan(keys.frame.width, width * 0.6)
        XCTAssertEqual(bar.beside.left, keys.frame.minX, accuracy: 1)
        app.buttons["split-dock-move"].tap()
        XCTAssertEqual(keys.frame.minX, 0)
        h.otherField { $0.keyboardType = .default }
        XCTAssertGreaterThan(middle, 60)
        try turn(.portrait)
        h.settle()
        try turn(.landscapeRight)
        keys.board = "Number"
        h.settle()
        XCTAssertEqual(keys.frame.minX, 0, "still at the left")
        keys.board = "Text"
        h.hide()
        h.settings.set("NORMAL", forKey: "keyboard_style_landscape")
        h.settings.set("NORMAL", forKey: "keyboard_style_landscape_under")
        h.show()
        XCTAssertLessThan(middle, 20, "one block, with no new process")
    }

    /// An item held in the pad's column opens its menu over it; the change shows at once. It goes with the arrow and a turn.
    func testThePadsColumnHasItsMenu() throws {
        try launch(nine: true)
        func labels() -> [String] {
            ["+", "-", "*", "/"].filter { app.buttons["scroll-\($0)"].exists }.sorted { app.buttons["scroll-\($0)"].frame.minY < app.buttons["scroll-\($1)"].frame.minY }
        }
        let was = labels()
        XCTAssertEqual(was.count, 4)
        app.buttons["scroll-*"].press(forDuration: 0.6)
        XCTAssertTrue(app.buttons["column-menu-front"].exists, app.debugDescription)
        XCTAssertLessThan(app.buttons["column-menu-front"].frame.maxX, keys.convert(keys.bounds, to: h.window).minX, "over the pad")
        app.buttons["column-menu-front"].tap()
        h.settle()
        XCTAssertEqual(labels().first, "*", "moved from \(was)")
        app.buttons["undo-act"].tap()
        XCTAssertEqual(labels(), was)
        app.buttons["scroll--"].press(forDuration: 0.6)
        app.buttons["split-dock-move"].tap()
        h.settle()
        XCTAssertFalse(app.buttons["column-menu-front"].exists, "the arrow")
        app.buttons["scroll--"].press(forDuration: 0.6)
        XCTAssertTrue(app.buttons["column-menu-front"].exists)
        try turn(.portrait)
        h.settle()
        XCTAssertNil(split.side)
        XCTAssertFalse(app.buttons["column-menu-front"].exists, "the turn")
        XCTAssertEqual(keys.frame, split.bounds)
    }

    /// 快捷输入 open through a turn: over the whole width each way, the keys where they belong once it goes.
    func testAPageOpenThroughATurn() throws {
        try turn(.portrait)
        try launch(nine: true)
        h.settings.set(true, forKey: KeyboardPanels.quickListKey)
        h.controller.panels.act("quick_input")
        h.advance(0.3)
        let list = try XCTUnwrap(h.find("quick-list") as? UIView)
        for way in [UIInterfaceOrientationMask.landscapeRight, .portrait, .landscapeRight] {
            try turn(way)
            h.settle()
            XCTAssertEqual(keys.frame, split.bounds)
            XCTAssertEqual(list.frame.width, width, accuracy: 1)
            XCTAssertNil(split.side)
        }
        app.buttons["quick-list-back"].tap()
        h.settle()
        XCTAssertLessThan(keys.frame.width, width * 0.6)
        XCTAssertNotNil(split.side)
    }

    /// Turned to one hand and back, the keys move over the whole keyboard from where they were docked, and not where
    /// they stay at that side.
    func testOneHandMovesFromTheDock() throws {
        try launch(nine: true, options: "disable_animation=false")
        var moves: [(was: LayerMotion.Span, now: LayerMotion.Span)] = []
        let slid = keys.hands.slid
        keys.hands.slid = { slid?($0, $1, $2); moves.append(($1, $2)) }
        keys.hands.toggle()
        keys.hands.toggle()
        XCTAssertTrue(moves.isEmpty, "at the right all along: \(moves)")
        put("split_dock", "Left")
        // shown again it is another view
        let again = keys.hands.slid
        keys.hands.slid = { again?($0, $1, $2); moves.append(($1, $2)) }
        let docked = keys.frame.width
        keys.hands.toggle()
        let out = try XCTUnwrap(moves.last)
        XCTAssertEqual(out.was, LayerMotion.Span(left: 0, width: docked))
        XCTAssertEqual(out.now.left + out.now.width, width, accuracy: 1)
        h.advance(1)
        func still(_ l: CALayer) {
            l.removeAllAnimations()
            l.sublayers?.forEach(still)
        }
        still(keys.layer)
        keys.hands.toggle()
        let back = try XCTUnwrap(moves.last)
        XCTAssertEqual(moves.count, 2)
        XCTAssertEqual(back.was.left, out.now.left, accuracy: 1, "from where it was, not off the screen")
        XCTAssertEqual(back.now, LayerMotion.Span(left: 0, width: docked))
    }

    /// A glide goes over the gap between the halves.
    func testAGlideCrossesTheGap() throws {
        try launch(options: "key_drawing=Glide")
        XCTAssertGreaterThan(middle, 60)
        for (letters, word) in [("nihao", "你好"), ("women", "我们")] {
            h.otherField()
            h.touches([glideLine(letters)])
            first(word)
        }
    }

    /// At its tallest sideways the keyboard still leaves the app its lines, and the rows stay high enough to hit.
    // @Uat("LS-27")
    func testTheTallestSidewaysLeavesTheAppRoom() throws {
        func tall(_ percent: Int) throws -> CGFloat {
            try launch()
            h.hide()
            h.settings.set(false, forKey: "keyboard_height_follow_theme")
            h.settings.set(percent, forKey: "keyboard_height_percent_landscape")
            h.show()
            return keys.convert(keys.bounds, to: h.window).height + bar.frame.height
        }
        let usual = try tall(49), tallest = try tall(90)
        XCTAssertGreaterThan(tallest, usual)
        XCTAssertLessThanOrEqual(tallest, UIScreen.main.bounds.height - 120)
        XCTAssertGreaterThanOrEqual(frame("a").minY - frame("q").minY, 36)
    }

    /// A theme's wide-pad.xml takes the place of the app's number pad.
    // @Uat("LS-70")
    func testAThemesOwnNumberPad() throws {
        func side(_ id: String) throws -> CGFloat {
            let b = try XCTUnwrap(split.side?.scene?.keys.first { $0.id == id }).bounds
            return CGFloat(b.right - b.left)
        }
        try launch(nine: true)
        XCTAssertEqual(try side("5"), try side("6"), accuracy: 2)
        let dir = h.home.appendingPathComponent("test-themes/boards", isDirectory: true)
        try FileManager.default.createDirectory(at: dir.appendingPathComponent("layouts"), withIntermediateDirectories: true)
        let pixel = try XCTUnwrap(ThemeSource.builtIn("pixel", dark: false, packs: nil))
        try pixel.text.write(to: dir.appendingPathComponent("theme.xml"), atomically: true, encoding: .utf8)
        let pad = try XCTUnwrap(builtInLayoutText(id: "wide-pad"))
        XCTAssertTrue(pad.contains("id=\"5\""))
        try pad.replacingOccurrences(of: "id=\"5\"", with: "id=\"5\" width=\"14\"")
            .write(to: dir.appendingPathComponent("layouts/wide-pad.xml"), atomically: true, encoding: .utf8)
        // the keyboard stays up, as when the system goes dark
        h.settings.set("boards", forKey: Shared.testThemeKey)
        keys.themeChanged()
        h.settle()
        XCTAssertLessThan(try side("5"), try side("6") * 0.7)
        h.settings.removeObject(forKey: Shared.testThemeKey)
        keys.themeChanged()
        h.settle()
        XCTAssertEqual(try side("5"), try side("6"), accuracy: 2, "the app's again")
    }
}
