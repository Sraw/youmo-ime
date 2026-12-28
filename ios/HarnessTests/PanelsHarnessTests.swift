import XCTest

/// The clipboard panel's and 用我的输入习惯's keyboard halves (PanelsUITests', TypingUITests'), in the harness.
final class PanelsHarnessTests: HarnessCase {
    /// Opened as the user does, from the idle bar: 联想 put away, the toolbar open.
    private func panel(_ name: String) {
        if app.buttons["drop-predictions"].exists { app.buttons["drop-predictions"].tap() }
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        app.buttons["bar-\(name)"].tap()
    }

    private func cell(_ id: String) -> HElement { app.descendants(matching: 0)[id].firstMatch }

    private var notice: String { app.staticTexts["notice"].waitForExistence(timeout: 3) ? app.staticTexts["notice"].label : "" }

    /// A copy marked secret is kept as dots, said so to VoiceOver, and typed by a tap; nothing is kept of a file's (the password's field: testClipboardPrivate's
    /// XCUITest; what ours does in one: ClipTakeTests).
    // @From("testClipboardPrivate")
    func testClipboardPrivate() throws {
        try launch(["-testPanels", "YES", "-fillClips", "0"])
        // what TestPanelFields' 复制文件 and 复制保密的 copy
        UIPasteboard.general.items = [["public.file-url": URL(fileURLWithPath: "/tmp/a.png")]]
        panel("clipboard")
        XCTAssertTrue(cell("clip-empty").waitForExistence(timeout: 5))
        app.buttons["clip-paste"].tap()
        XCTAssertEqual(notice, "剪贴板里没有文字")
        app.buttons["clip-back"].tap()
        panel("clipboard")
        XCTAssertFalse(cell("clip-0").waitForExistence(timeout: 2), "a file kept")
        app.buttons["clip-back"].tap()

        UIPasteboard.general.items = [["public.utf8-plain-text": "hush", "org.nspasteboard.ConcealedType": Data()]]
        panel("clipboard")
        XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(cell("clip-0").label, "敏感内容，已隐藏")
        XCTAssertFalse(h.elements().contains { ($0.object as? UILabel)?.text?.contains("hush") == true }, "drawn")
        let clips = try XCTUnwrap(ClipStore.clips)
        XCTAssertEqual(try clips.list(favorites: false, mask: true).map(\.sensitive), [true])
        cell("clip-0").tap()
        until("hush typed") { self.fieldText() == "hush" }
        h.settings.asTheApp { h.settings.set(false, forKey: ClipSettings.masksKey) }
        panel("clipboard")
        XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(cell("clip-0").label, "hush", "隐藏敏感信息 off")
    }

    /// 存为快速输入 of a clip, from the cards and from a search's hit: as it is, once; undone by 撤销.
    // @Uat("TB-470")
    func testAClipIsSavedAsAQuickPhrase() throws {
        try launch(["-testPanels", "YES", "-fillClips", "0"])
        let book = try QuickPhrases(host: XCTUnwrap(ClipStore.host))
        UIPasteboard.general.string = "gongyuan 三点\n门口见 "
        panel("clipboard")
        XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 5), app.debugDescription)
        func save(_ id: String) {
            hold(cell(id))
            app.buttons["clip-act-SaveQuickPhrase"].tap()
        }
        save("clip-0")
        XCTAssertEqual(notice, "已存为快速输入")
        XCTAssertEqual(try book.list().entries.map(\.content), ["gongyuan 三点\n门口见 "])
        app.buttons["undo"].tap()
        XCTAssertEqual(try book.list().entries, [])
        app.buttons["clip-search"].tap()
        for c in "gong" { app.buttons["clip-key-\(c)"].tap() }
        XCTAssertTrue(cell("clip-hit-0").waitForExistence(timeout: 5), app.debugDescription)
        save("clip-hit-0")
        XCTAssertEqual(notice, "已存为快速输入")
        save("clip-hit-0")
        XCTAssertEqual(notice, "快速输入里已经有这一条")
        XCTAssertEqual(try book.list().entries.count, 1)
    }

    /// 剪贴板 at the right of 文本编辑's row opens it in its place.
    // @Uat("TB-471")
    func testTheEditPanelOpensTheClipboard() throws {
        try launch(["-testPanels", "YES", "-fillClips", "2"])
        h.controller.panels.act("cursor_move")
        XCTAssertTrue(app.buttons["edit-back"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["edit-clipboard"].tap()
        XCTAssertTrue(cell("clip-0").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(app.buttons["edit-back"].exists)
        app.buttons["clip-back"].tap()
        XCTAssertTrue(app.buttons["key-n"].isHittable)
    }

    /// The symbol panel's lock and the emoji page shown last are the same in the next process.
    // @Uat("PAN-190")
    func testTheLockAndTheEmojiPageAreKept() throws {
        try launch()
        app.buttons["key-symbols"].tap()
        app.buttons["key-lock"].tap()
        h.controller.panels.openKaomoji()
        XCTAssertEqual(h.controller.keys.board, "Emoticon")
        h.relaunch()
        app.buttons["key-symbols"].tap()
        XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5), app.debugDescription)
        app.buttons["category-ascii"].tap()
        for _ in 0..<2 { app.buttons["symbol-@"].tap() }
        XCTAssertEqual(fieldText(), "@@", "locked still")
        app.buttons["key-lock"].tap()
        h.controller.panels.act("emoji")
        XCTAssertEqual(h.controller.keys.board, "Emoticon")
        h.controller.keys.board = "Emoji"
        h.relaunch()
        app.buttons["key-symbols"].tap()
        app.buttons["category-ascii"].tap()
        app.buttons["symbol-@"].tap()
        XCTAssertNotEqual(h.controller.keys.board, "Symbol", "unlocked")
        h.controller.panels.act("emoji")
        XCTAssertEqual(h.controller.keys.board, "Emoji")
        // a restored value of another board's
        h.settings.set("Symbol", forKey: "last_picker_type")
        XCTAssertEqual(EmojiPanel.last, "Emoji")
    }

    private func until(_ what: String, line: UInt = #line, _ done: () -> Bool) {
        XCTAssertTrue(h.until(5, done), "\(what): \(app.debugDescription)", line: line)
    }

    /// The row over the cards: each kind its own, 全部 again with the last of one.
    // @Uat("TB-430")
    func testClipKinds() throws {
        try launch(["-testPanels", "YES", "-fillClips", "0"])
        let clips = try XCTUnwrap(ClipStore.clips)
        for (i, text) in ["SF0000000000012", "https://example.com/a", "张三 13800000002 小熊路18号", "明天见"].enumerated() {
            _ = try clips.add(text: text, now: Int64(i + 1), limit: 50)
        }
        panel("clipboard")
        XCTAssertTrue(app.buttons["clip-kind-1"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(app.buttons["clip-kind-1"].label, "筛选：号码")
        app.buttons["clip-kind-1"].tap()
        XCTAssertTrue(cell("clip-1").exists)
        XCTAssertFalse(cell("clip-2").exists, "all still shown")
        app.buttons["clip-kind-2"].tap()
        XCTAssertEqual(cell("clip-0").label, "https://example.com/a")
        // the clear's sheet turned down: the row there still
        app.buttons["clip-clear"].tap()
        app.buttons["clip-clear-cancel"].tap()
        XCTAssertTrue(app.buttons["clip-kind-2"].exists)
        XCTAssertFalse(cell("clip-1").exists, "all shown again")
        // the last link gone: all of them
        let link = try XCTUnwrap(clips.list(favorites: false, mask: true).first { $0.shown.hasPrefix("https") })
        _ = try clips.deleteRecent(id: link.id)
        app.buttons["clip-favorites"].tap()
        app.buttons["clip-recent"].tap()
        XCTAssertTrue(cell("clip-2").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertFalse(app.buttons["clip-kind-2"].exists)
    }

    /// 最近 of [texts], the last copied first, and 收藏's [folders].
    private func clips(_ texts: [String], folders: [String] = []) throws -> Clips {
        try launch(["-testPanels", "YES", "-fillClips", "0"])
        let clips = try XCTUnwrap(ClipStore.clips)
        for (i, text) in texts.enumerated() { _ = try clips.add(text: text, now: Int64(i + 1), limit: 50) }
        for f in folders { XCTAssertEqual(try clips.newFolder(name: f, keep: nil, now: 1).said, "made") }
        return clips
    }

    /// What cannot be done now is said by its cause, with nothing of clearing but where the clips do not read.
    // @Uat("PR-152")
    func testAClipboardBusyIsNotToBeCleared() throws {
        let clips = try clips(["明天见"])
        let dir = h.home.appendingPathComponent("clipboard")
        let lock = open(dir.appendingPathComponent(".lock").path, O_CREAT | O_RDWR, 0o600)
        XCTAssertEqual(flock(lock, LOCK_EX | LOCK_NB), 0)
        try Data(#"{"v":1,"items":[{"text":"公园","time":1}]}"#.utf8).write(to: dir.appendingPathComponent("favorites-to-merge.json"))
        XCTAssertEqual(ClipStore.restored(clips), "上次恢复的收藏还没放进来：剪贴板正忙，过一会儿再试")
        close(lock)
        XCTAssertNil(ClipStore.restored(clips))
        XCTAssertEqual(try clips.favorites().map(\.text), ["公园"])
        try Data("{".utf8).write(to: dir.appendingPathComponent("clips.json"))
        let panel = ClipboardPanel(colors: [:], look: nil, host: KeyboardViewController.clipboardHost(h.controller))
        func all(_ v: UIView) -> [UIView] { [v] + v.subviews.flatMap(all) }
        XCTAssertTrue(all(panel).contains { $0.accessibilityIdentifier == "clip-unread" })
    }

    private func view(_ id: String) -> UIView? { h.elements().first { ($0.object as? UIView)?.accessibilityIdentifier == id }?.object as? UIView }

    /// The row's buttons as drawn, left to right.
    private var row: [String] {
        guard let stack = view("clip-kinds")?.subviews.compactMap({ $0 as? UIStackView }).first else { return [] }
        return stack.arrangedSubviews.compactMap { ($0 as? UIButton)?.title(for: .normal) } + (app.buttons["clip-folder-new"].exists ? ["＋"] : [])
    }

    /// The lines of the menu open, the ticked with ✓.
    private var menu: [String] {
        func all(_ v: UIView) -> [UIView] { [v] + v.subviews.flatMap(all) }
        return view("clip-sheet").map(all)?.compactMap { $0 as? UIButton }.map { ($0.title(for: .normal) ?? "") + ($0.image(for: .normal) == nil ? "" : "✓") } ?? []
    }

    private func pick(_ id: String, _ lines: String...) {
        hold(cell(id))
        for l in lines { app.buttons[l].tap() }
    }

    private func into(_ folder: String, _ clips: Clips) throws -> [String] {
        try clips.list(favorites: true, mask: false).filter { $0.folder == folder }.map(\.shown)
    }

    /// 收藏到… of one of 最近, each folder shown alone, 移到分类, 未分类 and 取消收藏's undo.
    // @Uat("TB-435", "TB-437")
    func testAClipIsKeptIntoAFolderAndMoves() throws {
        let clips = try clips(["明天见", "https://example.com/a", "13800000001"], folders: ["工作", "家"])
        panel("clipboard")
        XCTAssertTrue(cell("clip-2").waitForExistence(timeout: 5), app.debugDescription)
        until("the kinds") { self.row == ["全部", "号码", "链接"] }
        hold(cell("clip-2"))
        XCTAssertEqual(Array(menu.prefix(3)), ["收藏", "收藏到… ▸", "切词"])
        app.buttons["clip-act-FavoriteTo"].tap()
        XCTAssertEqual(menu, ["工作", "家", "新建分类"])
        app.buttons["clip-to-工作"].tap()
        XCTAssertEqual(notice, "已收藏到「工作」")
        pick("clip-1", "clip-act-FavoriteTo", "clip-to-家")
        XCTAssertEqual(notice, "已收藏到「家」")
        pick("clip-0", "clip-act-Favorite")
        XCTAssertEqual(notice, "已收藏")
        app.buttons["clip-favorites"].tap()
        until("the row") { self.row == ["全部", "工作", "家", "号码", "链接", "＋"] }
        XCTAssertTrue(cell("clip-2").exists)
        app.buttons["clip-folder-工作"].tap()
        XCTAssertEqual(cell("clip-0").label, "明天见")
        XCTAssertFalse(cell("clip-1").exists)
        app.buttons["clip-kind-1"].tap()
        XCTAssertEqual(cell("clip-0").label, "13800000001")
        app.buttons["clip-folder-工作"].tap()

        // moved out of the folder shown, which stays shown
        hold(cell("clip-0"))
        XCTAssertEqual(Array(menu.prefix(2)), ["取消收藏", "移到分类 ▸"])
        XCTAssertEqual(app.buttons["clip-act-MoveTo"].label, "移到分类")
        app.buttons["clip-act-MoveTo"].tap()
        XCTAssertEqual(menu, ["未分类", "工作✓", "家", "新建分类"])
        app.buttons["clip-to-家"].tap()
        XCTAssertEqual(notice, "已移到「家」")
        XCTAssertTrue(app.buttons["clip-folder-工作"].isSelected)
        XCTAssertEqual(cell("clip-empty-folder").label, "这个分类里还没有收藏")
        app.buttons["clip-folder-家"].tap()
        XCTAssertEqual(cell("clip-1").label, "明天见", "its place kept")
        pick("clip-1", "clip-act-MoveTo", "clip-to-Out")
        XCTAssertEqual(notice, "已移出分类")
        XCTAssertEqual(try into("家", clips), ["https://example.com/a"])
        // one kept already moves
        app.buttons["clip-recent"].tap()
        XCTAssertEqual(row, ["全部", "号码", "链接"])
        pick("clip-2", "clip-act-FavoriteTo", "clip-to-工作")
        XCTAssertEqual(notice, "已移到「工作」")
        app.buttons["clip-favorites"].tap()
        XCTAssertTrue(app.buttons["clip-kind-0"].isSelected, "全部 again")
        app.buttons["clip-folder-工作"].tap()
        pick("clip-0", "clip-act-Unfavorite")
        XCTAssertTrue(cell("clip-empty-folder").exists)
        app.buttons["undo"].tap()
        until("back in it") { self.cell("clip-0").label == "明天见" }
        // renamed in the app as the menu is open: said, the row as it is now, and nothing moved
        pick("clip-0", "clip-act-MoveTo")
        XCTAssertEqual(try clips.renameFolder(old: "家", name: "家里").said, "renamed")
        app.buttons["clip-to-家"].tap()
        XCTAssertEqual(notice, "没有这个分类了")
        XCTAssertEqual(row, ["全部", "工作", "家里", "号码", "链接", "＋"])
        XCTAssertEqual(try into("工作", clips), ["明天见"])
        // a menu left by a tap beside it does nothing
        pick("clip-0", "clip-act-MoveTo")
        closeMenu()
        XCTAssertNil(view("clip-sheet"))
        XCTAssertEqual(try into("工作", clips), ["明天见"])
    }

    /// No folder: one tap keeps, and the row is 全部 and ＋. The keyboard cannot type a name: it says where to.
    // @Uat("TB-436")
    func testWithNoFolderATapKeepsAndANameIsForTheApp() throws {
        let clips = try clips(["明天见", "后天见"])
        panel("clipboard")
        XCTAssertTrue(cell("clip-1").waitForExistence(timeout: 5), app.debugDescription)
        pick("clip-1", "clip-act-Favorite")
        XCTAssertEqual(notice, "已收藏")
        hold(cell("clip-0"))
        app.buttons["clip-act-FavoriteTo"].tap()
        XCTAssertEqual(menu, ["新建分类"])
        app.buttons["clip-to-New"].tap()
        XCTAssertEqual(notice, "在幽默输入法 App 的「剪贴板」里新建分类")
        XCTAssertEqual(try clips.list(favorites: true, mask: true).count, 1)
        app.buttons["clip-favorites"].tap()
        XCTAssertEqual(row, ["全部", "＋"])
        // folders with nothing kept still have their row
        XCTAssertEqual(try clips.newFolder(name: "工作", keep: nil, now: 1).said, "made")
        let id = try XCTUnwrap(clips.list(favorites: true, mask: true).first).id
        _ = try clips.unfavorite(id: id, now: 3, keeps: true)
        app.buttons["clip-back"].tap()
        panel("clipboard")
        XCTAssertTrue(cell("clip-no-favorites").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(row, ["全部", "工作", "＋"])
        app.buttons["clip-folder-工作"].tap()
        XCTAssertEqual(cell("clip-empty-folder").label, "这个分类里还没有收藏")
        app.buttons["clip-folder-new"].tap()
        XCTAssertEqual(notice, "在幽默输入法 App 的「剪贴板」里新建分类")
    }

    /// Nothing kept: 全部 and ＋ over the hint, and neither moves as the first favourite comes and the last goes.
    // @Uat("TB-455")
    func testAFolderIsMadeBeforeAnyFavourite() throws {
        let clips = try clips(["明天见"])
        h.settings.set("Favorites", forKey: ClipSettings.pageKey)
        panel("clipboard")
        XCTAssertTrue(cell("clip-no-favorites").waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(row, ["全部", "＋"])
        XCTAssertTrue(app.buttons["clip-kind-0"].isSelected)
        if #available(iOS 26, *) {
            let of = try XCTUnwrap(sequence(first: view("clip-kind-0"), next: { $0?.superview }).lazy.compactMap { $0 as? UIScrollView }.first)
            XCTAssertTrue(of.topEdgeEffect.isHidden && of.leftEdgeEffect.isHidden, "全部 blurred at its edge")
        }
        func places() -> [CGRect] { ["clip-kind-0", "clip-folder-new"].map { app.buttons[$0].frame } }
        let first = places()
        app.buttons["clip-folder-new"].tap()
        XCTAssertEqual(notice, "在幽默输入法 App 的「剪贴板」里新建分类")
        // made in the app
        XCTAssertEqual(try clips.newFolder(name: "工作", keep: nil, now: 1).said, "made")
        app.buttons["clip-recent"].tap()
        XCTAssertEqual(row, [], "最近 has its row for kinds alone")
        pick("clip-0", "clip-act-FavoriteTo", "clip-to-工作")
        app.buttons["clip-favorites"].tap()
        XCTAssertEqual(row, ["全部", "工作", "＋"])
        XCTAssertEqual(places(), first)
        pick("clip-0", "clip-act-Unfavorite")
        XCTAssertTrue(cell("clip-no-favorites").exists)
        XCTAssertEqual(places(), first)
        app.buttons["clip-folder-工作"].tap()
        XCTAssertEqual(cell("clip-empty-folder").label, "这个分类里还没有收藏")
        hold(cell("clip-folder-工作"))
        XCTAssertEqual(menu, ["改名", "删除分类"])
        app.buttons["clip-folder-act-Delete"].tap()
        XCTAssertEqual(row, ["全部", "＋"])
        XCTAssertTrue(cell("clip-no-favorites").exists)

        for style in [UIUserInterfaceStyle.light, .dark] { try nothingKeptShot(style == .dark ? "dark" : "light", style) }
        // its longest hint
        h.settings.set(0, forKey: ClipSettings.limitKey)
        UIFont.panelTraits = UITraitCollection(preferredContentSizeCategory: .accessibilityExtraExtraExtraLarge)
        defer { UIFont.panelTraits = nil }
        try nothingKeptShot("huge", .light)
    }

    private func nothingKeptShot(_ name: String, _ style: UIUserInterfaceStyle) throws {
        app.buttons["clip-back"].tap()
        h.window.overrideUserInterfaceStyle = style
        h.settle()
        h.controller.panels.act("clipboard")
        XCTAssertTrue(cell("clip-no-favorites").waitForExistence(timeout: 5), app.debugDescription)
        try shot("clip-nothing-kept-\(name)")
        let hint = try XCTUnwrap(view("clip-no-favorites")?.superview), panel = try XCTUnwrap(view("clipboard"))
        let box = hint.convert(hint.bounds, to: panel)
        XCTAssertGreaterThanOrEqual(box.minY, 36, "\(name): over the row")
        XCTAssertLessThanOrEqual(box.maxY, panel.bounds.maxY, "\(name): cut")
    }

    /// A folder held: moved, renamed only in the app, deleted and put back with what was in it but for one moved since.
    // @Uat("TB-438", "TB-441")
    func testAFolderHeldIsMovedAndDeleted() throws {
        let clips = try clips(["甲", "乙"], folders: ["一", "二", "三"])
        for c in try clips.list(favorites: false, mask: true) { _ = try clips.favoriteTo(id: c.id, folder: "二", now: 5) }
        h.settings.set("Favorites", forKey: ClipSettings.pageKey)
        panel("clipboard")
        XCTAssertTrue(app.buttons["clip-folder-二"].waitForExistence(timeout: 5), app.debugDescription)
        for (f, lines) in [("一", ["改名", "右移", "删除分类"]), ("二", ["改名", "左移", "右移", "删除分类"]), ("三", ["改名", "左移", "删除分类"])] {
            hold(cell("clip-folder-\(f)"))
            XCTAssertEqual(menu, lines, f)
            closeMenu()
        }
        pick("clip-folder-二", "clip-folder-act-Left")
        XCTAssertEqual(row, ["全部", "二", "一", "三", "＋"])
        for _ in 0..<2 { pick("clip-folder-二", "clip-folder-act-Right") }
        XCTAssertEqual(row, ["全部", "一", "三", "二", "＋"])
        app.buttons["clip-folder-二"].tap()
        pick("clip-folder-二", "clip-folder-act-Rename")
        XCTAssertEqual(notice, "在幽默输入法 App 的「剪贴板」里改名")
        // the app's rename, seen as the panel reads again: all of them, as that folder is gone
        XCTAssertEqual(try clips.renameFolder(old: "二", name: "第二").said, "renamed")
        app.buttons["clip-recent"].tap()
        app.buttons["clip-favorites"].tap()
        app.buttons["clip-folder-第二"].tap()
        XCTAssertTrue(cell("clip-1").exists)

        pick("clip-folder-第二", "clip-folder-act-Delete")
        XCTAssertEqual(notice, "已删除分类「第二」，内容还在收藏里")
        XCTAssertTrue(app.buttons["clip-kind-0"].isSelected)
        XCTAssertTrue(cell("clip-1").exists)
        XCTAssertEqual(row, ["全部", "一", "三", "＋"])
        app.buttons["undo"].tap()
        until("back") { self.row == ["全部", "一", "三", "第二", "＋"] }
        XCTAssertEqual(try into("第二", clips).count, 2)
        pick("clip-folder-第二", "clip-folder-act-Delete")
        let moved = try XCTUnwrap(clips.list(favorites: true, mask: true).first)
        _ = try clips.setFolder(id: moved.id, folder: "一")
        app.buttons["undo"].tap()
        until("back again") { self.row.contains("第二") }
        XCTAssertEqual(try into("一", clips), [moved.shown])
        XCTAssertEqual(try into("第二", clips).count, 1)
        // gone meanwhile: said; one at the end already only stays
        hold(cell("clip-folder-三"))
        _ = try clips.deleteFolder(name: "三")
        app.buttons["clip-folder-act-Left"].tap()
        XCTAssertEqual(notice, "没有这个分类了")
        XCTAssertEqual(row, ["全部", "一", "第二", "＋"])
        pick("clip-folder-第二", "clip-folder-act-Delete")
        try clips.clear(now: 9)
        app.buttons["undo"].tap()
        XCTAssertEqual(notice, "已经撤销不了了")
        XCTAssertEqual(try clips.folders(), [])
    }

    /// The ticked line is told by what it is, not by its name.
    // @Uat("TB-437")
    func testFoldersNamedAsTheMenusOwnLinesAreTickedAlone() throws {
        let clips = try clips(["甲"], folders: ["New", "Out"])
        let id = try XCTUnwrap(clips.list(favorites: false, mask: true).first).id
        _ = try clips.favorite(id: id, now: 2)
        h.settings.set("Favorites", forKey: ClipSettings.pageKey)
        panel("clipboard")
        for (folder, lines) in [("", ["未分类✓", "New", "Out", "新建分类"]), ("New", ["未分类", "New✓", "Out", "新建分类"]),
                                ("Out", ["未分类", "New", "Out✓", "新建分类"])] {
            _ = try clips.setFolder(id: id, folder: folder)
            app.buttons["clip-recent"].tap()
            app.buttons["clip-favorites"].tap()
            pick("clip-0", "clip-act-MoveTo")
            XCTAssertEqual(menu, lines)
            closeMenu()
        }
    }

    /// What was copied is read as the panel opens; the folder chosen meanwhile, deleted in the app, is not looked into still.
    // @Uat("TB-438")
    func testACopyReadShowsTheFoldersAsTheyAre() throws {
        let clips = try clips(["甲"], folders: ["一", "二"])
        let id = try XCTUnwrap(clips.list(favorites: false, mask: true).first).id
        _ = try clips.favorite(id: id, now: 2)
        h.settings.set("Favorites", forKey: ClipSettings.pageKey)
        UIPasteboard.general.string = "刚复制的"
        // no tap of the harness's till the end: each waits, and the read would be done
        h.controller.panels.act("clipboard")
        (view("clip-folder-一") as? UIButton)?.sendActions(for: .primaryActionTriggered)
        XCTAssertNotNil(view("clip-empty-folder"), "the folder chosen")
        XCTAssertNil(try clips.list(favorites: false, mask: true).first { $0.shown == "刚复制的" }, "read already")
        _ = try clips.deleteFolder(name: "一")
        until("the copy kept") { (try? clips.list(favorites: false, mask: true).contains { $0.shown == "刚复制的" }) == true }
        until("the row as it is") { self.row == ["全部", "二", "＋"] }
        XCTAssertTrue(app.buttons["clip-kind-0"].isSelected)
        XCTAssertEqual(cell("clip-0").label, "甲")
    }

    /// A menu is as wide as its lines, the ticked one too, in the largest text.
    // @Uat("TB-439")
    func testTheMenusLinesAreWholeInTheLargestText() throws {
        UIFont.panelTraits = UITraitCollection(preferredContentSizeCategory: .accessibilityExtraExtraExtraLarge)
        defer { UIFont.panelTraits = nil }
        let name = "八个字的分类名字", clips = try clips(["甲"], folders: [name])
        let id = try XCTUnwrap(clips.list(favorites: false, mask: true).first).id
        _ = try clips.favoriteTo(id: id, folder: name, now: 2)
        h.settings.set("Favorites", forKey: ClipSettings.pageKey)
        panel("clipboard")
        func whole(_ lines: Int) throws {
            func all(_ v: UIView) -> [UIView] { [v] + v.subviews.flatMap(all) }
            let buttons = all(try XCTUnwrap(view("clip-sheet"))).compactMap { $0 as? UIButton }
            XCTAssertGreaterThanOrEqual(buttons.count, lines)
            for b in buttons {
                let l = try XCTUnwrap(b.titleLabel)
                XCTAssertGreaterThanOrEqual(l.bounds.width + 0.5, l.intrinsicContentSize.width, "\(l.text ?? "") cut")
            }
        }
        hold(cell("clip-0"))
        try whole(5)
        app.buttons["clip-act-MoveTo"].tap()
        XCTAssertEqual(menu, ["未分类", name + "✓", "新建分类"])
        try whole(3)
        closeMenu()
        hold(cell("clip-folder-\(name)"))
        try whole(2)
    }

    private func closeMenu() {
        (view("clip-sheet") as? UIControl)?.sendActions(for: .touchUpInside)
        h.settle()
    }

    /// Too low for the row and a card, the row goes up with the cards, ＋ with it.
    // @Uat("TB-439")
    func testTheFoldersRowGoesUpInALowPanel() throws {
        try manyFolders("长")
        let none = {}
        let low = ClipboardPanel(colors: [:], look: nil, host: ClipboardPanel.Host(
            type: { _, _ in }, say: { _, _ in }, sayOnce: { _ in }, close: none, share: { _, _ in }, changed: none, phrases: none, turn: { _ in },
            password: { false }, learned: { true }, newline: none, forgets: none, buzzes: none, engine: { nil }))
        let box = UIView(frame: CGRect(x: 0, y: 0, width: 375, height: 80))
        low.frame = box.bounds
        box.addSubview(low)
        box.layoutIfNeeded()
        low.layoutSubviews()
        func all(_ v: UIView) -> [UIView] { [v] + v.subviews.flatMap(all) }
        func top(_ id: String) throws -> CGFloat {
            let v = try XCTUnwrap(all(low).first { $0.accessibilityIdentifier == id })
            return v.convert(v.bounds, to: low).minY
        }
        let list = try XCTUnwrap(all(low).first { $0.accessibilityIdentifier == "clip-cards" } as? UICollectionView)
        XCTAssertEqual(try [top("clip-folder-1"), top("clip-folder-new")], [0, 0])
        XCTAssertGreaterThan(list.contentSize.height, 80)
        list.contentOffset.y += 30
        XCTAssertEqual(try [top("clip-folder-1"), top("clip-folder-new")], [-30, -30])
    }

    /// Dots in a folder too; a search's hit moves; what VoiceOver says.
    // @Uat("TB-440")
    func testFoldersOfSecretsInTheSearchAndSaid() throws {
        let clips = try clips(["明天见"], folders: ["工作", "家"])
        _ = try clips.take(text: "hunter2", sensitive: true, now: 9, limit: 50)
        panel("clipboard")
        XCTAssertTrue(cell("clip-1").waitForExistence(timeout: 5), app.debugDescription)
        let said = (view("clip-1")?.accessibilityCustomActions ?? []).map(\.name)
        XCTAssertTrue(said.contains("收藏到…"), "\(said)")
        pick("clip-0", "clip-act-FavoriteTo", "clip-to-工作")
        XCTAssertEqual(notice, "已收藏到「工作」（敏感内容不进备份）")
        pick("clip-1", "clip-act-FavoriteTo", "clip-to-工作")
        app.buttons["clip-favorites"].tap()
        app.buttons["clip-folder-工作"].tap()
        XCTAssertEqual(cell("clip-1").label, "敏感内容，已隐藏")
        XCTAssertEqual(app.buttons["clip-folder-工作"].label, "筛选：工作")
        XCTAssertTrue(app.buttons["clip-folder-工作"].isSelected)
        XCTAssertEqual(app.buttons["clip-folder-new"].label, "新建分类")
        XCTAssertEqual(view("clip-folder-工作")?.accessibilityCustomActions?.map(\.name), ["改名、移动或删除"])

        app.buttons["clip-recent"].tap()
        app.buttons["clip-search"].tap()
        for c in "mingtian" { app.buttons["clip-key-\(c)"].tap() }
        XCTAssertTrue(cell("clip-hit-0").waitForExistence(timeout: 5), app.debugDescription)
        until("starred") { self.cell("clip-hit-0").label.hasSuffix("，收藏") }
        pick("clip-hit-0", "clip-act-MoveTo")
        XCTAssertEqual(menu, ["未分类", "工作✓", "家", "新建分类"])
        app.buttons["clip-to-家"].tap()
        XCTAssertEqual(notice, "已移到「家」")
        XCTAssertEqual(try into("家", clips), ["明天见"])
        XCTAssertTrue(cell("clip-hit-0").waitForExistence(timeout: 5), "the search stays")
    }

    /// Twenty folders: ＋ stays at the end, the chosen is in sight, a long name cut, the menu scrolls; and as it looks.
    // @Uat("TB-439")
    func testManyFolders() throws {
        let long = String(repeating: "很长的分类名", count: 3)
        try manyFolders(long)
        // slid away from the one chosen, 全部: a menu opened and closed leaves it there
        let slid = try XCTUnwrap(view("clip-kinds") as? UIScrollView)
        slid.contentOffset.x = slid.contentSize.width - slid.bounds.width
        let at = slid.contentOffset.x
        XCTAssertGreaterThan(at, 100)
        hold(cell("clip-folder-19"))
        closeMenu()
        XCTAssertEqual(try XCTUnwrap(view("clip-kinds") as? UIScrollView).contentOffset.x, at, accuracy: 0.5)
        for style in [UIUserInterfaceStyle.light, .dark] { try foldersShots(style == .dark ? "dark" : "light", style, long) }
        let wide = try XCTUnwrap(view("clipboard")).bounds.width
        app.buttons["clip-back"].tap()
        h.controller.panels.act("one_handed")
        h.settle()
        XCTAssertNotEqual(h.controller.keys.hands.dock, "full")
        h.controller.panels.act("clipboard")
        // a panel lies over the keys at the whole width, one-handed too
        XCTAssertEqual(try XCTUnwrap(view("clipboard")).bounds.width, wide)
        try foldersShots("one-hand", .light, long)
        app.buttons["clip-back"].tap()
        h.controller.panels.act("one_handed")
        h.settle()
        h.controller.panels.act("clipboard")
        UIFont.panelTraits = UITraitCollection(preferredContentSizeCategory: .accessibilityExtraExtraExtraLarge)
        defer { UIFont.panelTraits = nil }
        try foldersShots("huge", .light, long)
    }

    private func foldersShots(_ name: String, _ style: UIUserInterfaceStyle, _ long: String) throws {
        app.buttons["clip-back"].tap()
        h.window.overrideUserInterfaceStyle = style
        h.settle()
        h.controller.panels.act("clipboard")
        XCTAssertTrue(app.buttons["clip-folder-new"].waitForExistence(timeout: 5), app.debugDescription)
        let plus = app.buttons["clip-folder-new"].frame
        app.buttons["clip-folder-19"].tap()
        XCTAssertEqual(app.buttons["clip-folder-new"].frame, plus)
        XCTAssertLessThanOrEqual(app.buttons["clip-folder-19"].frame.maxX, plus.minX + 1, "\(name): the chosen out of sight")
        XCTAssertGreaterThan(app.buttons["clip-folder-19"].frame.minX, 0)
        try shot("clip-folders-\(name)-empty")
        app.buttons["clip-folder-\(long)"].tap()
        XCTAssertEqual(app.buttons["clip-folder-\(long)"].frame.width, 152, accuracy: 0.5, "\(name): cut at 120")
        for b in view("clip-kinds")?.subviews.compactMap({ $0 as? UIStackView }).first?.arrangedSubviews.compactMap({ $0 as? UIButton }) ?? []
        where b.title(for: .normal) != long {
            let l = try XCTUnwrap(b.titleLabel)
            XCTAssertGreaterThanOrEqual(l.bounds.width + 0.5, l.intrinsicContentSize.width, "\(name): \(l.text ?? "") cut")
        }
        try shot("clip-folders-\(name)")
        pick("clip-0")
        try shot("clip-folders-\(name)-menu")
        app.buttons["clip-act-MoveTo"].tap()
        try shot("clip-folders-\(name)-targets")
        closeMenu()
        pick("clip-folder-\(long)")
        try shot("clip-folders-\(name)-folder")
        closeMenu()
    }

    /// 用我的输入习惯 off: neither the user's words, 固定首位 and phrases nor the symbol panel's 最近, all there again once it
    /// is on; what is blocked is blocked in both (the pages that add the word, turn it and clear: testHabits' XCUITest).
    // @From("testHabits")
    // @Uat("PR-17")
    func testHabits() throws {
        func recent() -> Bool {
            app.buttons["key-symbols"].tap()
            XCTAssertTrue(app.buttons["category-ascii"].waitForExistence(timeout: 5))
            let there = app.buttons["category-recent"].exists
            app.buttons["category-ascii"].tap()
            app.buttons["symbol-@"].tap()
            return there
        }
        try launch()
        // the word put as 我加的词's page puts it, through an engine on the store the keyboard let go of
        h.hide()
        let store = try XCTUnwrap(Shared.learningDir())
        let engine = try Keyboard.onStore(data: try XCTUnwrap(Shared.pack).path, userDir: store.path, offsetMs: Shared.offsetMs,
                                          lockWaitMs: Shared.appLockWaitMs, clearing: false)
        XCTAssertEqual(try engine.putWord(text: "莫猴键", pinyin: "", block: false), .done)
        XCTAssertEqual(try engine.putWord(text: "是", pinyin: "", block: true), .done)
        _ = try engine.close(timeoutMs: 5000)
        try WordText.phrases.write("dz,1=北京市海淀区\n", in: h.home)
        h.show()
        _ = recent()
        type("shi")
        let shown = Typing.shared.candidates(from: 0, count: 5).map(\.text), own = shown[0], pinned = shown[4]
        let pin = try XCTUnwrap(Typing.shared.menu(4, pinned, paged: false, learning: true).first { $0.label == "固定首位" })
        XCTAssertNotNil(Typing.shared.menuAct(pin.id))
        for _ in 0..<3 { app.buttons["key-backspace"].tap() }
        for on in [false, true] {
            // as 词库's switch writes it, read at the next showing
            h.hide()
            h.settings.set(on, forKey: Shared.useHabitsKey)
            h.show()
            type("mohoujian")
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 5))
            XCTAssertEqual(candidate("莫猴键").exists, on)
            for _ in 0..<9 { app.buttons["key-backspace"].tap() }
            type("shi")
            XCTAssertEqual(app.buttons["cand-0"].label, on ? pinned : own)
            XCTAssertFalse(Typing.shared.candidates(from: 0, count: 100).contains { $0.text == "是" }, "blocked, \(on)")
            for _ in 0..<3 { app.buttons["key-backspace"].tap() }
            type("dz")
            XCTAssertEqual(candidate("北京市海淀区").exists, on)
            for _ in 0..<2 { app.buttons["key-backspace"].tap() }
            XCTAssertEqual(recent(), on)
        }
    }

    /// Gone at once and from the app's file, with nothing to take it back by, as on Android.
    // @Uat("WD-43")
    func testAHeldPhraseOrCommonWordIsDeletedFromItsList() throws {
        try launch()
        h.hide()
        try WordText.phrases.write("dz,1=上海市\nyx,1=邮箱\n", in: h.home)
        try WordText.commonWords.write("# youmo-common-words 1\n米字旁[mi'zi'pang]\t米\t糸\n", in: h.home)
        h.show()
        for (keys, word, line, said) in [("dz", "上海市", "从自定义短语中删除", "已从自定义短语中删除「上海市」"),
                                         ("mzp", "糸", "从常用词中删除", "已从常用词中删除「糸」")] {
            type(keys)
            hold(candidate(word))
            app.buttons["menu-\(line)"].tap()
            XCTAssertEqual(app.staticTexts["notice"].label, said)
            XCTAssertFalse(candidate(word).exists, word)
            for _ in keys { app.buttons["key-backspace"].tap() }
        }
        XCTAssertEqual(try WordText.phrases.read(in: h.home), "yx,1=邮箱\n")
        XCTAssertEqual(try WordText.commonWords.read(in: h.home), "# youmo-common-words 1\n米字旁[mi'zi'pang]\t米\n")
        // the lists told anew at the next showing
        h.hide()
        h.show()
        type("dz")
        XCTAssertFalse(candidate("上海市").exists)
    }

    // 他, then dl's second candidate and 吗, and [back] done to them twice: whether dl gives that one first after 他 then
    private func learnt(hidden: Bool = false, _ back: (String) -> Void) -> Bool {
        var word = ""
        for n in 0..<2 {
            h.otherField(text: "他") { $0.hidesAfter = hidden }
            h.advance(0.6)
            type("dl")
            if n == 0 { word = app.buttons["cand-1"].label }
            candidate(word).tap()
            type("ma")
            candidate("吗").tap()
            h.advance(0.6)
            back(word)
        }
        h.otherField(text: "他") { $0.hidesAfter = false }
        type("dl")
        return app.buttons["cand-0"].label == word
    }

    private func moves(_ f: () -> Void) {
        f()
        h.settle()
        h.advance(0.3)
    }

    // @Uat("PY-64")
    func testWhatFollowsNotShownIsNotTakenForDeleted() throws {
        try launch()
        XCTAssertTrue(learnt(hidden: true) { _ in
            moves { h.proxy.tapCursor(at: 1) }
            type("d")
            app.buttons["key-backspace"].tap()
        })
    }

    // @Uat("PY-64")
    func testBackspacesAfterASelectionsAreCounted() throws {
        try launch()
        XCTAssertFalse(learnt { word in
            moves { h.proxy.select(NSRange(location: 1 + word.utf16.count, length: 1)) }
            for _ in 0...word.count { app.buttons["key-backspace"].tap() }
            XCTAssertEqual(h.proxy.text, "他")
        })
    }

    // @Uat("PY-64")
    func testAWordGoneBackToAndTypedAgainIsLearnedAsChosenThere() throws {
        try launch()
        func first() -> String {
            h.otherField(text: "他")
            type("dl")
            let word = app.buttons["cand-0"].label
            for _ in 0..<2 { app.buttons["key-backspace"].tap() }
            return word
        }
        let wrong = first()
        XCTAssertNotEqual(wrong, "点了")
        for _ in 0..<2 {
            h.otherField(text: "他")
            h.advance(0.6)
            type("dl")
            candidate(wrong).tap()
            type("ma")
            candidate("吗").tap()
            h.advance(0.6)
            h.proxy.tapCursor(at: 1 + wrong.utf16.count)
            h.settle()
            h.advance(0.3)
            for _ in wrong { app.buttons["key-backspace"].tap() }
            type("dianle")
            candidate("点了").tap()
            XCTAssertEqual(h.proxy.text, "他点了吗")
        }
        XCTAssertEqual(first(), "点了")
    }

    /// The host app ended with a panel open, which tells the keyboard nothing: UIKit keeps the controller's root view, so
    /// what is in it has to go with the controller, or every such end leaves a panel behind (a full clipboard's search is
    /// 10 MB, and the system ends a keyboard at 77).
    func testHostEndedLeavesNothingInTheKeptView() throws {
        // UIKit's own views in it, as many whatever was open
        var own: Int?
        for open in ["", "clipboard", "search", "quick list", "toolbar menu"] {
            let clipboards = ClipboardPanel.alive
            weak var controller: KeyboardViewController?
            let root: UIView? = try autoreleasepool {
                try launch(["-testPanels", "YES", "-fillClips", "8"])
                h.settings.set(true, forKey: KeyboardPanels.quickListKey)
                if open != "" { app.buttons["bar-menu"].tap() }
                switch open {
                case "clipboard", "search":
                    app.buttons["bar-clipboard"].tap()
                    XCTAssertTrue(app.buttons["clip-search"].waitForExistence(timeout: 5), app.debugDescription)
                    if open == "search" {
                        app.buttons["clip-search"].tap()
                        for c in "clip" { app.buttons["clip-key-\(c)"].tap() }
                    }
                    XCTAssertEqual(ClipboardPanel.alive, clipboards + 1, open)
                case "quick list":
                    app.buttons["bar-more"].tap()
                    app.buttons["more-quick_input"].tap()
                    XCTAssertTrue(app.buttons["quick-list-back"].waitForExistence(timeout: 5), app.debugDescription)
                case "toolbar menu":
                    app.buttons["bar-clipboard"].press(forDuration: 1)
                    XCTAssertTrue(app.buttons["toolbar-left"].waitForExistence(timeout: 5), app.debugDescription)
                default: break
                }
                controller = h.controller
                return h.hostEnded()
            }
            for _ in 0..<20 where controller != nil { autoreleasepool { h.settle() } }
            XCTAssertNil(controller, "open: \(open)")
            let kept = try XCTUnwrap(root), left = kept.subviews
            kept.removeFromSuperview()
            XCTAssertEqual(left.count, own ?? left.count, "open: \(open), left: \(left.map { $0.accessibilityIdentifier ?? "-" })")
            own = own ?? left.count
            XCTAssertEqual(ClipboardPanel.alive, clipboards, "open: \(open)")
        }
    }

    /// A panel over the keys leaves VoiceOver none of them, its own 返回 and tabs in the bar all the same.
    // @Uat("AX-41")
    func testThePanelsKeysAreNotRead() throws {
        try launch(["-testPanels", "YES", "-fillClips", "1"])
        h.settings.set(true, forKey: KeyboardPanels.quickListKey)
        let keys = try XCTUnwrap(h.controller.keys)
        XCTAssertFalse(keys.accessibilityElementsHidden)
        for (command, back) in [("clipboard", "clip-back"), ("cursor_move", "edit-back"), ("quick_input", "quick-list-back")] {
            h.controller.panels.act(command)
            XCTAssertTrue(app.buttons[back].waitForExistence(timeout: 5), app.debugDescription)
            XCTAssertTrue(keys.accessibilityElementsHidden, command)
            app.buttons[back].tap()
            XCTAssertFalse(keys.accessibilityElementsHidden, command)
        }
    }

    /// On keys as low as an iPhone SE's, ⋯'s 关闭 is in sight and a held candidate's lines are whole.
    // @Uat("TB-380")
    func testPanelsFitLowKeys() { panelsFitLowKeys() }

    // @Uat("TB-380")
    func testPanelsFitLowKeysInTheLargestText() {
        UIFont.panelTraits = UITraitCollection(preferredContentSizeCategory: .accessibilityExtraExtraExtraLarge)
        defer { UIFont.panelTraits = nil }
        panelsFitLowKeys()
    }

    /// ⋯'s rows are lower where that shows all of them, each name whole in one line; else as ever and scrolled.
    // @Uat("TB-487")
    func testMoresRowsAreLowerWhereThatShowsThemAll() throws {
        let names = Toolbar.names.values.sorted()
        // three rows in the usual keys, one more; two and three on its side
        for (count, high, lower) in [(8, 258, false), (12, 258, true), (17, 258, false), (17, 420, true), (8, 190, true), (12, 190, false)] {
            let cells = (0..<count).map { MorePanel.Cell(key: "\($0)", name: $0 == 0 ? "不用我的输入习惯" : names[$0 % names.count], icon: "edit", on: $0 % 2 == 0, act: {}) }
            let p = MorePanel(cells, look: PanelLook(), saved: true, held: { _ in }, closed: {})
            p.frame = CGRect(x: 0, y: 0, width: 375, height: high)
            let box = UIView(frame: p.frame)
            box.addSubview(p)
            box.layoutIfNeeded()
            p.setNeedsLayout()
            box.layoutIfNeeded()
            func all(_ v: UIView) -> [UIView] { [v] + v.subviews.flatMap(all) }
            let scroll = try XCTUnwrap(p.subviews.compactMap { $0 as? UIScrollView }.first), said = "\(count) in \(high)"
            let b = try XCTUnwrap(all(p).first { $0.accessibilityIdentifier == "more-0" } as? UIButton)
            XCTAssertEqual(b.bounds.height < 72, lower, "\(said): \(b.bounds.height)")
            XCTAssertEqual(scroll.contentSize.height > scroll.bounds.height + 0.5, count > 8 && !lower, "\(said): \(scroll.contentSize.height) in \(scroll.bounds.height)")
            XCTAssertTrue(scroll.touchesShouldCancel(in: b), "a finger on a button does not scroll")
            for case let c as UIButton in all(p) where lower && c.accessibilityIdentifier?.hasPrefix("more-") == true && c.accessibilityIdentifier != "more-close" {
                let l = try XCTUnwrap(c.titleLabel)
                XCTAssertLessThan(l.bounds.height, 1.5 * l.font.lineHeight + 4, "\(said): \(l.text ?? "") in two lines")
                XCTAssertTrue(c.bounds.insetBy(dx: -0.5, dy: -0.5).contains(l.convert(l.bounds, to: c)), "\(said): \(l.text ?? "") past its cell")
            }
        }
    }

    private func panelsFitLowKeys() {
        let look = PanelLook()
        let room = CGRect(x: 0, y: 0, width: 375, height: 216)
        func lay(_ v: UIView) -> UIView {
            let box = UIView(frame: room)
            v.frame = room
            box.addSubview(v)
            box.layoutIfNeeded()
            return v
        }
        func all(_ v: UIView) -> [UIView] { [v] + v.subviews.flatMap(all) }
        var closed = false
        let names = (Set(Toolbar.names.values).subtracting(Toolbar.toggles.values).sorted() + Toolbar.toggles.values.sorted() + ["恢复我的输入习惯"])
        XCTAssertTrue(names.contains("不用我的输入习惯"))
        let cells = names.enumerated().map { i, n in MorePanel.Cell(key: "\(i)", name: n, icon: "edit", on: i % 2 == 0, act: {}) }
        for saved in [true, false] {
            let p = MorePanel(cells, look: look, saved: saved, held: { _ in }, closed: {})
            func line(_ v: UIView) -> UILabel? {
                v.accessibilityIdentifier == "more-not-saved" ? v as? UILabel : v.subviews.lazy.compactMap(line).first
            }
            XCTAssertEqual(line(p)?.text?.hasPrefix("学到的词现在没在保存") ?? false, !saved)
        }
        let more = lay(MorePanel(cells, look: look, saved: true, held: { _ in }, closed: { closed = true }))
        let close = all(more).first { $0.accessibilityIdentifier == "more-close" } as? UIButton
        let f = close.map { $0.convert($0.bounds, to: more) } ?? .null
        XCTAssertTrue(room.contains(f), "关闭 at \(f)")
        XCTAssertGreaterThanOrEqual(f.height, 44)
        close?.sendActions(for: .primaryActionTriggered)
        XCTAssertTrue(closed)
        for (i, name) in names.enumerated() {
            guard let b = all(more).first(where: { $0.accessibilityIdentifier == "more-\(i)" }) as? UIButton, let l = b.titleLabel else {
                XCTFail(name)
                continue
            }
            let need = (name as NSString).boundingRect(with: CGSize(width: l.bounds.width + 0.5, height: .greatestFiniteMagnitude),
                                                       options: .usesLineFragmentOrigin, attributes: [.font: UIFont.panel(12)], context: nil).height
            XCTAssertLessThanOrEqual(need, l.bounds.height + 1, "\(name) cut")
            // more would be over the icon
            XCTAssertLessThanOrEqual(l.bounds.height, 2 * UIFont.panel(12).lineHeight + 1, "\(name) in over two lines")
            XCTAssertTrue(b.bounds.insetBy(dx: -0.5, dy: -0.5).contains(l.convert(l.bounds, to: b)), "\(name) at \(l.frame) out of \(b.bounds)")
        }
        let scroll = all(more).compactMap { $0 as? UIScrollView }.first
        XCTAssertGreaterThan(scroll?.contentSize.height ?? 0, scroll?.bounds.height ?? 999, "its cells scroll")

        let lines = (0..<5).map { HeldLine(id: $0, label: "第 \($0) 行", enabled: true, listed: false, then: []) }
        let menu = lay(CandidateMenu("你好", lines, card: nil, look: look, act: { _ in }, carded: { _ in nil }, closed: {}))
        let last = all(menu).first { $0.accessibilityIdentifier == "menu-第 4 行" }
        let g = last.map { $0.convert($0.bounds, to: menu) } ?? .null
        XCTAssertTrue(room.contains(g), "the last line at \(g)")
        XCTAssertGreaterThanOrEqual(g.height, 34)
    }
}
