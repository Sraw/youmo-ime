import SwiftUI
import XCTest
@testable import Youmo

/// Themes in the app: what is checked, drawn and made before the keyboard draws one, and the page's work, one at a time.
final class ThemesTests: XCTestCase {
    private var dir: URL!
    private var settings: UserDefaults!

    override func setUpWithError() throws {
        dir = FileManager.default.temporaryDirectory.appendingPathComponent("themes-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        settings = try XCTUnwrap(UserDefaults(suiteName: "themes-test"))
        settings.removePersistentDomain(forName: "themes-test")
    }

    override func tearDown() {
        settings.removePersistentDomain(forName: "themes-test")
        try? FileManager.default.removeItem(at: dir)
    }

    private func image(_ w: Int, _ h: Int) throws -> Data {
        let g = try XCTUnwrap(Bitmaps.canvas(w, h))
        g.setFillColor(CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 0.5))
        g.fill(CGRect(x: 0, y: 0, width: w, height: h))
        return try XCTUnwrap(g.makeImage().flatMap(ThemePrep.encoded))
    }

    /// The built-in pixel theme with more in it, as a theme's directory.
    private func theme(_ more: String, font: String = "", files: [String: Data]) throws {
        let pixel = try XCTUnwrap(builtInThemeText(id: "pixel"))
        let first = try XCTUnwrap(pixel.range(of: "<style"))
        let text = pixel.replacingCharacters(in: first, with: font + "<style").replacingOccurrences(of: "</theme>", with: more + "</theme>")
        try text.write(to: dir.appendingPathComponent("theme.xml"), atomically: true, encoding: .utf8)
        for (name, data) in files { try data.write(to: dir.appendingPathComponent(name)) }
    }

    func testImagesAreCopiedSmallerAndKeepTheirOwnSize() throws {
        try theme("<style select=\"key.space\" fill=\"image(k.png, 10 10 10 10)\"/>", files: ["k.png": image(1000, 500)])
        try ThemePrep.run(dir)
        XCTAssertEqual(Bitmaps.size(dir.appendingPathComponent(themeCopyName(i: 0)).path), CGSize(width: 600, height: 300))
        let id = "aaaaaaaaaaaaaaaa"
        let themes = Themes(home: dir.path)
        let at = dir.appendingPathComponent("themes/\(id)")
        try FileManager.default.createDirectory(at: at, withIntermediateDirectories: true)
        for f in ["theme.xml", "k.png", ".drawn"] {
            try FileManager.default.copyItem(at: dir.appendingPathComponent(f), to: at.appendingPathComponent(f))
        }
        let shown = themes.shown(slots: ThemeSlots(follow: true, light: "user:\(id)", dark: nil, normal: nil), systemDark: false)
        XCTAssertTrue(shown.user)
        XCTAssertEqual(shown.copies["k.png"]?.width, 1000, "the insets are in the theme's own pixels")
    }

    func testATooHeavyThemeIsRefused() throws {
        // a key's image of a skin
        let image = 162.0 * 180 * 4
        XCTAssertEqual(try ThemePrep.fit(Array(repeating: image, count: 35)), 1)
        XCTAssertLessThan(try ThemePrep.fit(Array(repeating: image, count: 36)), 1)
        XCTAssertGreaterThanOrEqual(try ThemePrep.fit(Array(repeating: image, count: 224)), ThemePrep.leastScale)
        XCTAssertThrowsError(try ThemePrep.fit(Array(repeating: image, count: 225)))
    }

    func testAFontThatDoesNotOpenIsRefused() throws {
        let style = "<style select=\"key.space\" font=\"f\"/>", font = "<font name=\"f\" src=\"f.ttf\"/>"
        for bad in [Data("wOF2 and more".utf8), Data([0, 1, 0, 0, 0, 9, 1, 2, 3]), Data()] {
            try theme(style, font: font, files: ["f.ttf": bad])
            XCTAssertThrowsError(try ThemePrep.run(dir)) { XCTAssertEqual("\($0)", "字体文件读不了：f.ttf") }
            XCTAssertFalse(FileManager.default.fileExists(atPath: dir.appendingPathComponent(".drawn/ready").path))
        }
    }

    /// Of a theme's two versions only one's images are in memory: the larger set is held to the budget, not their sum.
    func testALightAndADarkSetOfImagesAreNotAddedUp() throws {
        let k = "fill=\"image(d.png, 10 10 10 10)\"", n = "fill=\"image(n.png, 10 10 10 10)\""
        // 600 px square is 1.4 MB: three are over the budget, two are not
        let more = "<style select=\"key.space\" \(k)/><style select=\"@dark key.space\" \(n)/>"
            + "<style select=\"key.enter\" fill=\"image(b.png, 10 10 10 10)\"/>"
        try theme(more, files: ["d.png": image(600, 600), "n.png": image(600, 600), "b.png": image(600, 600)])
        try ThemePrep.run(dir)
        for i in 0..<3 {
            XCTAssertEqual(Bitmaps.size(dir.appendingPathComponent(themeCopyName(i: UInt32(i))).path), CGSize(width: 600, height: 600))
        }
    }

    /// Drawn before it is ready: what the keyboard could not draw never is.
    func testAThemeTheKeyboardCannotDrawIsRefused() throws {
        try theme("", files: [:])
        XCTAssertNoThrow(try ThemePrep.run(dir))
        let source = try XCTUnwrap(ThemeSource.read(dir, dark: false))
        XCTAssertThrowsError(try ThemeDrawing(source).draw("no board", to: CALayer()))
        var bad = source
        bad.text = "<theme"
        XCTAssertThrowsError(try ThemeDrawing(bad).tryAll())
        for board in ThemeDrawing.boards {
            let layer = CALayer()
            layer.frame = CGRect(origin: .zero, size: ThemeDrawing.size)
            try ThemeDrawing(source).draw(board, to: layer)
            XCTAssertGreaterThan(layer.sublayers?.count ?? 0, 10, board)
        }
    }

    /// A key of no board, or not on the one named, would have an empty card for its long press.
    func testEveryKeyWithALongPressIsOnItsBoard() throws {
        try theme("", files: [:])
        let drawing = ThemeDrawing(try XCTUnwrap(ThemeSource.read(dir, dark: false)))
        let keys = SwipeEditor(now: SwipeKeysView.read(), undo: nil, boards: ["luan17", "stroke"], layouts: []).tabs().flatMap(\.keys)
        XCTAssertGreaterThan(keys.filter { $0.hasPrefix("fn/") }.count, 5, "\(keys)")
        for key in Set(keys) where longPressBoard(slotKey: key) != nil {
            let shown = try drawing.keyboard(of: key, width: 390).scene.keys.compactMap(\.shortcut)
            XCTAssertTrue(shown.contains(key), "\(key) not among \(shown)")
        }
    }

    func testACardThatEndedTheAppIsNotDrawnAgain() throws {
        try theme("", files: [:])
        var source = try XCTUnwrap(ThemeSource.read(dir, dark: false))
        source.key = "a@1"
        let first = ThemeCardView(drawGuard: ThemeGuard.cards(home: dir.path))
        first.show(source)
        XCTAssertTrue(first.isDrawn)
        // drawn, it left no mark; then the app ends in the middle of drawing
        XCTAssertFalse(ThemeGuard.cards(home: dir.path).stopped(key: "a@1"))
        _ = ThemeGuard.cards(home: dir.path).begin(key: "a@1", landscape: false)
        let next = ThemeCardView(drawGuard: ThemeGuard.cards(home: dir.path))
        next.show(source)
        XCTAssertFalse(next.isDrawn)
        source.key = "a@2"
        next.show(source)
        XCTAssertTrue(next.isDrawn, "imported anew")
    }

    /// One bitmap of a sticker whatever the size it is drawn; short of memory, only what a layer shows is kept.
    func testImagesAreKeptOnceAndLetGoOfWhenMemoryIsShort() throws {
        let k = "<style select=\"key.space\" fill=\"image(k.png, 1 1 1 1)\"/><style select=\"qwerty/q\" sticker=\"s.png\"/>"
        try theme(k, files: ["k.png": image(30, 30), "s.png": image(150, 150)])
        try ThemePrep.run(dir)
        let source = try XCTUnwrap(ThemeSource.read(dir, dark: false))
        let copies = ["k.png": ThemeDrawn(path: themeCopyName(i: 0), width: 30, height: 30),
                      "s.png": ThemeDrawn(path: themeCopyName(i: 1), width: 150, height: 150)]
        let files = ThemeFiles(SceneTheme(text: source.text, dark: false, systemLight: [:], systemDark: [:], filesIn: source.filesIn),
                               copies: copies)
        let at = try XCTUnwrap(source.filesIn)
        let layer = CALayer()
        try autoreleasepool {
            let one = try XCTUnwrap(files.fitted(at + "s.png")).image
            XCTAssertTrue(one === files.fitted(at + "s.png")?.image)
            XCTAssertEqual(one.width, 150)
            layer.contents = one
            XCTAssertNotNil(files.image(at + "k.png"))
        }
        XCTAssertEqual(files.imagesDrawn, 2)
        autoreleasepool { files.letGoOfUnshown() }
        XCTAssertEqual(files.imagesDrawn, 1)
        XCTAssertTrue(files.fitted(at + "s.png")?.image === layer.contents as AnyObject)
    }

    // MARK: the page's work

    /// A `.theme` file of the pixel theme under [name].
    private func file(_ name: String, named: String? = nil) throws -> URL {
        let home = dir.appendingPathComponent("made")
        let at = home.appendingPathComponent("themes/\(name)")
        try FileManager.default.createDirectory(at: at, withIntermediateDirectories: true)
        let text = try XCTUnwrap(builtInThemeText(id: "pixel")).replacingOccurrences(of: "name=\"pixel\"", with: "name=\"\(named ?? name)\"")
        try text.write(to: at.appendingPathComponent("theme.xml"), atomically: true, encoding: .utf8)
        let out = dir.appendingPathComponent("\(name).theme")
        try Themes(home: home.path).export(id: name, out: out.path)
        return out
    }

    private func wait(_ what: String, _ f: @escaping () -> Bool) {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in f() }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 20), .completed, what)
    }

    private func model() -> (ThemeModel, Themes) {
        let themes = Themes(home: dir.appendingPathComponent("home").path)
        return (ThemeModel(themes: themes, settings: settings), themes)
    }

    func testTwoFilesAreAskedAboutOneAfterTheOther() throws {
        let (m, themes) = model()
        settings.set("suya#dark", forKey: ThemeStore.darkKey)
        // before the page's own start, as a file opened from elsewhere may be
        m.open(try file("one"))
        m.open(try file("two"))
        wait("the first") { m.opened?.name == "one" }
        m.giveUp(try XCTUnwrap(m.opened))
        wait("the second") { m.opened?.name == "two" }
        m.place(try XCTUnwrap(m.opened))
        wait("placed") { !m.reading }
        XCTAssertEqual(try themes.list().map(\.name), ["two"])
        XCTAssertEqual(settings.string(forKey: ThemeStore.darkKey), "suya#dark", "the user's choice stays")
        XCTAssertNil(settings.string(forKey: ThemeStore.lightKey))
        let left = try FileManager.default.contentsOfDirectory(atPath: dir.appendingPathComponent("home/themes").path)
        XCTAssertEqual(left, ["two"], "what was given up is gone")
    }

    /// Asked with its picture: a version drawn for each it has.
    func testAnImportIsAskedWithItsPicture() throws {
        let (m, _) = model()
        m.open(try file("one"))
        wait("asked") { m.opened != nil }
        let o = try XCTUnwrap(m.opened)
        XCTAssertEqual(m.openedLooks.map(\.dark), [false, true])
        for s in m.openedLooks { XCTAssertTrue(s.text.contains("name=\"one\"")) }
        XCTAssertFalse(o.layouts, "no layouts to ask about")
    }

    /// 信息 is what the theme's file says; what a card shows beside the name is said with it.
    func testACardTellsOfItsTheme() throws {
        let (m, _) = model()
        m.open(try file("one"))
        wait("asked") { m.opened != nil }
        m.place(try XCTUnwrap(m.opened))
        wait("placed") { !m.reading && !m.cards.filter(\.user).isEmpty }
        let one = try XCTUnwrap(m.cards.first { $0.user })
        XCTAssertTrue(one.info.contains("主题格式"), one.info)
        XCTAssertTrue(one.exportable)
        XCTAssertEqual(m.notes(one), [])
        var other = one
        (other.light, other.dark) = (true, false)
        XCTAssertEqual(m.notes(other), ["无深色"])
        (other.light, other.dark) = (false, true)
        XCTAssertEqual(m.notes(other), ["无浅色"])
        other.usable = false
        XCTAssertEqual(m.notes(other).first, "这一版用不了")
    }

    /// Imported anew the theme in use stays in use, as the new file has it; deleted, light and dark are the app's own again.
    func testTheThemeInUseImportedAnewThenDeleted() throws {
        let (m, themes) = model()
        let take = { [self] (f: URL) in
            m.open(f)
            wait("asked") { m.opened != nil }
            m.place(try XCTUnwrap(m.opened))
            wait("placed") { !m.reading && m.cards.contains { $0.user } }
        }
        try take(try file("one"))
        m.pick(try XCTUnwrap(m.cards.first { $0.user }), systemDark: true)
        for dark in [false, true] { XCTAssertEqual(m.shown(dark: dark)?.id, "one") }
        let old = try XCTUnwrap(m.shown(dark: true)?.key)
        // another file of the same name
        let again = dir.appendingPathComponent("made/themes/one/theme.xml")
        let text = try String(contentsOf: again, encoding: .utf8).replacingOccurrences(of: "</theme>", with: "<!-- 2 --></theme>")
        try text.write(to: again, atomically: true, encoding: .utf8)
        let second = dir.appendingPathComponent("second.theme")
        try Themes(home: dir.appendingPathComponent("made").path).export(id: "one", out: second.path)
        try take(second)
        XCTAssertEqual(m.cards.filter(\.user).count, 1)
        let kept = try String(contentsOf: dir.appendingPathComponent("home/themes/one/theme.xml"), encoding: .utf8)
        XCTAssertTrue(kept.contains("<!-- 2 -->"), "the old one kept")
        for dark in [false, true] {
            XCTAssertEqual(m.shown(dark: dark)?.id, "one")
            // what the keyboard tells one drawn before by
            XCTAssertNotEqual(m.shown(dark: dark)?.key, old)
        }
        m.delete(try XCTUnwrap(m.cards.first { $0.user }))
        wait("deleted") { !m.reading && !m.cards.contains { $0.user } }
        XCTAssertNil(m.message)
        XCTAssertEqual(try themes.list().count, 0)
        for key in ThemeStore.slotKeys { XCTAssertNil(settings.string(forKey: key), key) }
        for dark in [false, true] { XCTAssertEqual(m.shown(dark: dark)?.user, false) }
    }

    func testADeletionWhileAFileIsReadWaits() throws {
        let (m, themes) = model()
        m.open(try file("one"))
        wait("the first") { m.opened != nil }
        m.place(try XCTUnwrap(m.opened))
        wait("placed") { !m.reading && m.cards.contains { $0.id == "one" } }
        m.open(try file("two"))
        m.delete(try XCTUnwrap(m.cards.first { $0.id == "one" }))
        m.open(try file("three"))
        XCTAssertTrue(m.busy)
        wait("the second") { m.opened?.name == "two" }
        m.place(try XCTUnwrap(m.opened))
        wait("the third") { m.opened?.name == "three" }
        m.place(try XCTUnwrap(m.opened))
        wait("placed") { !m.reading }
        XCTAssertNil(m.message)
        XCTAssertEqual(Set(try themes.list().map(\.name)), ["two", "three"])
    }

    /// The settings go back only once the user was told, and the theme can be picked again.
    func testAThemeThatEndedTheKeyboardIsToldOfFirst() throws {
        let (m, themes) = model()
        m.open(try file("one", named: "夜 one"))
        wait("read") { m.opened != nil }
        m.place(try XCTUnwrap(m.opened))
        wait("placed") { m.cards.contains { $0.name == "夜 one" && $0.usable } }
        m.pick(try XCTUnwrap(m.cards.first { $0.name == "夜 one" }), systemDark: false)
        let key = try XCTUnwrap(m.shown(dark: false)).key
        let id = themeKeyId(key: key)
        XCTAssertNotEqual(id, "夜 one")
        let home = dir.appendingPathComponent("home").path
        for _ in 0..<2 {
            XCTAssertEqual(m.shown(dark: false)?.id, id, "one end may be the system's doing")
            _ = ThemeGuard.keyboard(home: home, own: home + "-own").begin(key: key, landscape: false)
        }
        _ = ThemeGuard.keyboard(home: home, own: home + "-own")
        XCTAssertEqual(m.shown(dark: false)?.id, "pixel")
        XCTAssertNotNil(settings.string(forKey: ThemeStore.lightKey))
        // as the app starts, its list not read yet
        let next = ThemeModel(themes: themes, settings: settings)
        next.lookForEnded()
        XCTAssertEqual(next.endedSaid, "主题 夜 one 上次显示时出错，已换回默认主题")
        next.settleEnded()
        XCTAssertNil(settings.string(forKey: ThemeStore.lightKey))
        XCTAssertTrue(themes.ended().isEmpty)
        m.pick(try XCTUnwrap(m.cards.first { $0.name == "夜 one" }), systemDark: false)
        XCTAssertEqual(m.shown(dark: false)?.id, id)
    }

    /// A keyboard without 允许完全访问 marks in its own directory, and stops the theme all the same.
    func testAThemeIsStoppedWhereTheGroupTakesNoMarks() throws {
        let (m, themes) = model()
        m.open(try file("one"))
        wait("read") { m.opened != nil }
        m.place(try XCTUnwrap(m.opened))
        wait("placed") { m.cards.contains { $0.name == "one" && $0.usable } }
        m.pick(try XCTUnwrap(m.cards.first { $0.name == "one" }), systemDark: false)
        let key = try XCTUnwrap(m.shown(dark: false)).key
        let home = dir.appendingPathComponent("home").path, own = home + "-own"
        let access = { (mode: Int) in try FileManager.default.setAttributes([.posixPermissions: mode], ofItemAtPath: home) }
        try access(0o555)
        defer { try? access(0o755) }
        for _ in 0..<2 { _ = ThemeGuard.keyboard(home: home, own: own).begin(key: key, landscape: false) }
        let shown = {
            Themes.keyboard(home: home, own: own).shown(slots: ThemeStore.slots(self.settings), systemDark: false).id
        }
        XCTAssertEqual(shown(), themeKeyId(key: key), "one end may be the system's doing")
        _ = ThemeGuard.keyboard(home: home, own: own)
        XCTAssertEqual(shown(), "pixel")
        XCTAssertTrue(themes.ended().isEmpty)
        // turned on: the app is told
        try access(0o755)
        _ = ThemeGuard.keyboard(home: home, own: own)
        XCTAssertEqual(themes.ended(), [key])
    }

    /// Imported anew before the user was told: that copy is not the one that ended, so nothing is said or changed.
    func testAThemeImportedAnewAfterItEndedIsLetGoUnsaid() throws {
        let (m, themes) = model()
        m.open(try file("one"))
        wait("read") { m.opened != nil }
        m.place(try XCTUnwrap(m.opened))
        wait("placed") { m.cards.contains { $0.name == "one" && $0.usable } }
        m.pick(try XCTUnwrap(m.cards.first { $0.name == "one" }), systemDark: false)
        let key = try XCTUnwrap(m.shown(dark: false)).key
        let home = dir.appendingPathComponent("home").path
        for _ in 0..<2 { _ = ThemeGuard.keyboard(home: home, own: home + "-own").begin(key: key, landscape: false) }
        _ = ThemeGuard.keyboard(home: home, own: home + "-own")
        XCTAssertEqual(themes.ended(), [key])
        // a later stamp than the first copy's
        Thread.sleep(forTimeInterval: 0.01)
        m.open(try file("again", named: "one"))
        wait("read again") { m.opened != nil }
        m.place(try XCTUnwrap(m.opened))
        wait("placed again") { !m.reading }
        XCTAssertNotEqual(try themes.list().map(\.key), [key])
        let next = ThemeModel(themes: themes, settings: settings)
        next.lookForEnded()
        XCTAssertTrue(next.ended.isEmpty)
        XCTAssertTrue(themes.ended().isEmpty, "let go")
        XCTAssertEqual(m.shown(dark: false)?.id, themeKeyId(key: key), "the new copy stays chosen")
    }

    /// `baidu_skin` of uat/scripts/14-settings.py: an orange key image on a blue panel.
    /// A theme's boards join 布局's list as the user's, once.
    func testAThemesBoardsBecomeTheUsersLayouts() throws {
        let file = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "boards", withExtension: "theme"))
        let themes = Themes(home: dir.path)
        let take = { () throws -> [String] in
            let o = try themes.open(path: file.path, name: "boards.theme", codec: SkinCodec())
            XCTAssertTrue(o.layouts && o.said.contains("这个主题带 1 个布局"), o.said)
            try ThemePrep.run(URL(fileURLWithPath: o.dir))
            return try themes.place(dir: o.dir, layouts: o.layouts)
        }
        let ids = try take()
        XCTAssertEqual(ids.count, 1)
        XCTAssertEqual(try take(), ids, "its own replaced")
        let cards = try LayoutPage(home: dir.path, stored: [:]).cards()
        XCTAssertEqual(cards.filter { $0.id == ids[0] }.count, 1, "\(cards.map(\.id))")
    }

    /// 跟随系统深色模式 turned off, the keyboard stays in the theme it was showing, whichever was last tapped.
    // @Uat("ST-36")
    func testTheThemeShownStaysWhenTheSystemIsFollowedNoMore() throws {
        let name = UUID().uuidString
        let settings = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { settings.removePersistentDomain(forName: name) }
        for dark in [false, true] {
            let m = ThemeModel(themes: Themes(home: dir.path), settings: settings)
            let both = builtInThemes().filter { $0.light && $0.dark }.map(\.id)
            let picked = { themePicked(id: $0, user: false, light: true, dark: true) }
            m.set([ThemeStore.followKey: true, ThemeStore.lightKey: picked(both[0]).light, ThemeStore.darkKey: picked(both[1]).dark,
                   ThemeStore.normalKey: picked(both[2]).light])
            let was = try XCTUnwrap(m.shown(dark: dark))
            m.follow(false, systemDark: dark)
            XCTAssertEqual(m.shown(dark: dark)?.id, was.id)
            XCTAssertEqual(m.shown(dark: dark)?.dark, was.dark)
        }
    }

    // @Uat("ST-83")
    func testAnImportedThemeStaysInTheVersionChosen() throws {
        let (m, _) = model()
        m.open(try file("one"))
        wait("asked") { m.opened != nil }
        m.place(try XCTUnwrap(m.opened))
        wait("placed") { !m.reading && m.cards.contains { $0.user } }
        let card = try XCTUnwrap(m.cards.first { $0.user })
        // as 0.8.0 left it: it follows the system
        settings.set(false, forKey: ThemeStore.followKey)
        settings.set("user:one#dark", forKey: ThemeStore.normalKey)
        m.set([:])
        for dark in [false, true] {
            XCTAssertEqual(m.shown(dark: dark)?.dark, dark)
            XCTAssertNil(m.version(systemDark: dark))
            XCTAssertEqual(m.startDark(card, systemDark: dark), dark)
        }
        // 版本 in the page, then the card
        m.pick(card, systemDark: true)
        m.pick(card, systemDark: m.startDark(card, systemDark: false))
        for dark in [false, true] {
            XCTAssertEqual(m.shown(dark: dark)?.dark, true)
            XCTAssertEqual(m.version(systemDark: dark), true)
        }
        let other = try XCTUnwrap(m.cards.first { $0.id == "suya" })
        XCTAssertFalse(m.startDark(other, systemDark: false))
        m.follow(true, systemDark: false)
        m.pick(card, systemDark: false)
        for dark in [false, true] {
            XCTAssertEqual(m.shown(dark: dark)?.id, "one")
            XCTAssertEqual(m.shown(dark: dark)?.dark, dark)
        }
        m.delete(card)
        wait("deleted") { !m.reading && !m.cards.contains { $0.user } }
        for key in ThemeStore.slotKeys { XCTAssertNil(settings.object(forKey: key + "_kept"), key) }
    }

    /// 版本 on the page: neither for an imported theme 0.8.0 chose, so that a tap on either is a choice.
    // @Uat("ST-83")
    func testTheVersionRowOfAThemeThatFollowsHasNoneChosen() throws {
        let m = ThemeModel.shared, s = try XCTUnwrap(Shared.settings)
        let keys = [ThemeStore.followKey] + ThemeStore.slotKeys.flatMap { [$0, $0 + "_kept"] }
        let before = keys.map { ($0, s.object(forKey: $0)) }
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        let window = UIWindow(windowScene: scene)
        window.frame = window.screen.bounds
        m.open(try file("versions"))
        wait("asked") { m.opened != nil }
        m.place(try XCTUnwrap(m.opened))
        wait("placed") { !m.reading && m.cards.contains { $0.id == "versions" } }
        let card = try XCTUnwrap(m.cards.first { $0.id == "versions" })
        defer {
            window.isHidden = true
            window.rootViewController = nil
            m.delete(card)
            wait("deleted") { !m.reading }
            for (k, v) in before { s.set(v, forKey: k) }
            m.set([:])
        }
        s.set(false, forKey: ThemeStore.followKey)
        s.set("user:versions#dark", forKey: ThemeStore.normalKey)
        s.removeObject(forKey: ThemeStore.normalKept)
        m.set([:])
        window.rootViewController = UIHostingController(rootView: NavigationView { ThemesView() }.navigationViewStyle(.stack))
        window.isHidden = false
        func row(_ v: UIView) -> UISegmentedControl? { v as? UISegmentedControl ?? v.subviews.lazy.compactMap(row).first }
        wait("the row") { row(window) != nil }
        let version = try XCTUnwrap(row(window))
        XCTAssertEqual(version.selectedSegmentIndex, UISegmentedControl.noSegment)
        // the one the system shows now
        let now = version.traitCollection.userInterfaceStyle == .dark ? 1 : 0
        version.selectedSegmentIndex = now
        version.sendActions(for: .valueChanged)
        wait("chosen") { s.bool(forKey: ThemeStore.normalKept) }
        XCTAssertEqual(s.string(forKey: ThemeStore.normalKey), now == 1 ? "user:versions#dark" : "user:versions#light")
        wait("shown") { row(window)?.selectedSegmentIndex == now }
        m.pick(try XCTUnwrap(m.cards.first { $0.id == "suya" }), systemDark: true)
        wait("a built-in's") { row(window)?.selectedSegmentIndex == 1 }
    }

    // @Uat("ST-101")
    func testASkinOfAnotherAppIsImported() throws {
        let skin = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "uat-skin", withExtension: "bds"))
        let themes = Themes(home: dir.path)
        let o = try themes.open(path: skin.path, name: "uat-skin.bds", codec: SkinCodec())
        XCTAssertEqual(o.name, "UAT 皮肤")
        XCTAssertTrue(o.said.contains("作者：uat"), o.said)
        XCTAssertTrue(o.said.contains("从别的输入法的皮肤转换而来。以下没有转过来：\n· 按键的位置和大小"), o.said)
        try ThemePrep.run(URL(fileURLWithPath: o.dir))
        XCTAssertFalse(o.layouts, "a skin's keys stay with it")
        XCTAssertEqual(try themes.place(dir: o.dir, layouts: o.layouts), [])
        XCTAssertEqual(try themes.list().map(\.drawn), [true])
        let shown = themes.shown(slots: ThemeSlots(follow: true, light: "user:\(o.id)", dark: nil, normal: nil), systemDark: false)
        XCTAssertFalse(shown.copies.isEmpty, "the key's image")
        XCTAssertThrowsError(try themes.open(path: skin.path, name: "uat-skin.txt", codec: SkinCodec()))
    }

    // @Uat("ST-734")
    func testASkinLetGoLeavesNothing() throws {
        let skin = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "uat-skin", withExtension: "bds"))
        let themes = Themes(home: dir.path)
        let files = { FileManager.default.enumerator(atPath: self.dir.path)?.compactMap { $0 as? String }.filter { !$0.hasSuffix("themes") } ?? [] }
        let before = files()
        let codec = SkinCodec()
        codec.leave()
        XCTAssertThrowsError(try themes.open(path: skin.path, name: "uat-skin.bds", codec: codec))
        XCTAssertEqual(files(), before)
        XCTAssertEqual(try themes.open(path: skin.path, name: "uat-skin.bds", codec: SkinCodec()).name, "UAT 皮肤")
    }

    /// The page left ends what was picked on it, and nothing another app gave.
    // @Uat("ST-734")
    func testAPageLeftEndsItsOwnImportsAlone() throws {
        let skin = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "uat-skin", withExtension: "bds"))
        let (m, _) = model()
        let page = SkinCodec()
        page.leave()
        m.open(skin, codec: page)
        m.open(skin)
        wait("the other app's") { m.opened != nil }
        XCTAssertNil(m.message)
        m.giveUp(try XCTUnwrap(m.opened))
        wait("given up") { !m.reading }
        XCTAssertNil(m.opened)
    }

    /// An encrypted Sogou skin is refused as such: this build holds neither Sogou's key nor its cipher.
    // @Uat("ST-406")
    func testAnEncryptedSogouSkinIsRefused() throws {
        let skin = dir.appendingPathComponent("a.ssf")
        try (Data("Skin".utf8) + Data([1, 0, 0, 0]) + Data(repeating: 7, count: 32)).write(to: skin)
        let themes = Themes(home: dir.path)
        XCTAssertThrowsError(try themes.open(path: skin.path, name: "a.ssf", codec: SkinCodec())) {
            guard case TypingError.Failed(let message) = $0 else { return XCTFail("\($0)") }
            XCTAssertEqual(message, "这个搜狗皮肤是加密的，导入不了：请换一个皮肤")
        }
        XCTAssertEqual(try themes.list().count, 0)
    }

    func testTheSkinCodec() throws {
        let codec = SkinCodec()
        // two pixels, the first half seen through
        let png = Data(base64Encoded: "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAAEUlEQVR4nGP4z8DQwPCf4T8ADn0Dfur2k8AAAAAASUVORK5CYII=")!
        let back = try XCTUnwrap(codec.image(bytes: png, most: 2))
        XCTAssertEqual([back.width, back.height], [2, 1])
        XCTAssertEqual([UInt8](back.rgba), [255, 0, 0, 128, 0, 255, 0, 255])
        XCTAssertNil(codec.image(bytes: png, most: 1))
        XCTAssertNil(codec.image(bytes: Data("no image".utf8), most: 100))
    }

    /// A path's points, one list a part (a move or line 1, a quadratic 2, a cubic 3).
    private func parts(_ d: String) -> [[CGPoint]] {
        let p = CGMutablePath()
        SvgPath.add(d, to: p)
        var out: [[CGPoint]] = []
        p.applyWithBlock { e in
            let n: Int
            switch e.pointee.type {
            case .moveToPoint, .addLineToPoint: n = 1
            case .addQuadCurveToPoint: n = 2
            case .addCurveToPoint: n = 3
            default: n = 0
            }
            out.append((0..<n).map { e.pointee.points[$0] })
        }
        return out
    }

    func testAShorthandCurveReflectsOnlyItsOwnKind() {
        let at = { (x: CGFloat, y: CGFloat) in CGPoint(x: x, y: y) }
        // S after Q, T after C: the first control point is the current point
        XCTAssertEqual(parts("M0 0 Q5 5 10 0 S20 0 30 0").last, [at(10, 0), at(20, 0), at(30, 0)])
        XCTAssertEqual(parts("M0 0 C0 5 10 5 10 0 T20 0").last, [at(10, 0), at(20, 0)])
        // S after C, T after Q: reflected
        XCTAssertEqual(parts("M0 0 C0 5 10 5 10 0 S20 -5 20 0").last, [at(10, -5), at(20, -5), at(20, 0)])
        XCTAssertEqual(parts("M0 0 Q5 5 10 0 T20 0").last, [at(15, -5), at(20, 0)])
    }
}
