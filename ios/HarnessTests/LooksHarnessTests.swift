import UIKit
import XCTest

/// 大小与样式's looks, Dynamic Type and the system's dark read off the keyboard's own views and scene, where the UI
/// tests only have pictures.
final class LooksHarnessTests: HarnessCase {
    private func view(_ id: String) -> UIView? { h.find(id) as? UIView }

    private var bar: CandidateBar? {
        sequence(first: view("preedit"), next: { $0?.superview }).lazy.compactMap { $0 as? CandidateBar }.first
    }

    private func typed(_ letters: String) {
        type(letters)
        XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
    }

    private func labels(under v: UIView) -> [UILabel] {
        v.subviews.flatMap { s -> [UILabel] in
            if s.isHidden || s.alpha < 0.01 { return [] }
            return (s as? UILabel).map { [$0] } ?? labels(under: s)
        }
    }

    // its text, at the smallest size the label may shrink to, within its bounds
    private func fits(_ l: UILabel) -> Bool {
        guard let text = l.text, !text.isEmpty, let font = l.font else { return true }
        let scale = l.adjustsFontSizeToFitWidth ? l.minimumScaleFactor : 1
        let small = font.withSize(font.pointSize * (scale > 0 ? scale : 1))
        let wide = l.numberOfLines == 1 ? CGFloat.greatestFiniteMagnitude : l.bounds.width
        let need = (text as NSString).boundingRect(with: CGSize(width: wide, height: .greatestFiniteMagnitude),
                                                   options: [.usesLineFragmentOrigin], attributes: [.font: small], context: nil)
        return need.width <= l.bounds.width + 0.5 && need.height <= l.bounds.height + 0.5
    }

    /// At the largest accessibility text size the expanded page's words and hints and the bar's candidates are whole.
    func testTheExpandedCandidatesFitAtTheLargestTextSize() throws {
        try launch()
        if #available(iOS 17, *) {
            h.window.traitOverrides.preferredContentSizeCategory = .accessibilityExtraExtraExtraLarge
        } else {
            throw XCTSkip("trait overrides of a window: iOS 17")
        }
        h.settle()
        typed("nihao")
        for i in 0..<12 {
            guard let face = view("cand-\(i)") as? CandidateFace, face.bounds.width > 0 else { continue }
            XCTAssertLessThanOrEqual(face.intrinsicContentSize.width, face.bounds.width + 0.5, "cand-\(i) cut")
        }
        app.buttons["expand"].tap()
        XCTAssertTrue(app.descendants(matching: 0).matching(identifier: "expanded").firstMatch.waitForExistence(timeout: 5),
                      app.debugDescription)
        let page = try XCTUnwrap(view("expanded")?.superview)
        XCTAssertEqual(page.traitCollection.preferredContentSizeCategory, .accessibilityExtraExtraExtraLarge)
        for l in labels(under: page) { XCTAssertTrue(fits(l), "cut at AX5: \(l.text ?? "") in \(l.bounds) at \(l.font.pointSize) pt") }
        let faces = faces(under: page)
        XCTAssertFalse(faces.isEmpty, "no candidates on the page")
        // short words: none drawn smaller to fit its cell
        for f in faces {
            XCTAssertLessThanOrEqual(f.intrinsicContentSize.width, (f.superview?.bounds.width ?? 0) + 0.5, f.accessibilityLabel ?? "")
        }
    }

    /// A panel's words follow the system's text size: never under their own, and no larger than the panel holds.
    func testAPanelsWordsFollowTheSystemsTextSize() {
        func size(_ c: UIContentSizeCategory) -> CGFloat { UIFont.panel(16, .regular, UITraitCollection(preferredContentSizeCategory: c)).pointSize }
        XCTAssertEqual(size(.extraSmall), 16)
        XCTAssertEqual(size(.large), 16)
        XCTAssertGreaterThan(size(.extraExtraExtraLarge), 18)
        XCTAssertEqual(size(.accessibilityExtraExtraExtraLarge), 16 * 1.45, accuracy: 0.01)
    }

    /// ⋯'s cells and the line under them are whole in the largest text, nothing half under 关闭.
    func testTheMorePanelIsWholeInTheLargestText() throws {
        UIFont.panelTraits = UITraitCollection(preferredContentSizeCategory: .accessibilityExtraExtraExtraLarge)
        defer { UIFont.panelTraits = nil }
        try launch()
        app.buttons["bar-menu"].tap()
        app.buttons["bar-more"].tap()
        XCTAssertTrue(app.buttons["more-close"].waitForExistence(timeout: 5), app.debugDescription)
        h.settle()
        let scroll = try XCTUnwrap(view("more-panel")?.subviews.compactMap { $0 as? UIScrollView }.first)
        XCTAssertLessThanOrEqual(scroll.contentSize.height, scroll.bounds.height + 0.5)
    }

    /// A held bar button's menu shows all its lines, 取消 whole under them.
    func testAHeldBarButtonsLinesAllShow() throws {
        try launch(["-testPanels", "YES"])
        app.buttons["bar-menu"].tap()
        app.buttons["bar-clipboard"].press(forDuration: 1)
        XCTAssertTrue(app.buttons["toolbar-menu-cancel"].waitForExistence(timeout: 5), app.debugDescription)
        h.settle()
        let cancel = try XCTUnwrap(view("toolbar-menu-cancel")), menu = try XCTUnwrap(cancel.superview)
        XCTAssertGreaterThanOrEqual(cancel.bounds.height, cancel.intrinsicContentSize.height - 0.5)
        XCTAssertTrue(menu.bounds.contains(cancel.frame), "\(cancel.frame) in \(menu.bounds)")
        let last = try XCTUnwrap(view("toolbar-settings"))
        XCTAssertLessThanOrEqual(last.convert(last.bounds, to: menu).maxY, cancel.frame.minY)
    }

    private func faces(under v: UIView) -> [CandidateFace] {
        (v as? CandidateFace).map { [$0] } ?? v.subviews.flatMap { faces(under: $0) }
    }

    /// 首选加底色: the bar's block set and drawn under the first candidate alone.
    // @Uat("KB-341")
    func testTheFirstBlockIsUnderTheFirstCandidate() throws {
        try launch()
        typed("nihao")
        XCTAssertNil(bar?.theme.bar?.first.fill, "pixel fills no first candidate of its own")
        try launch(options: "candidate_first_block=true")
        typed("nihao")
        XCTAssertNotNil(bar?.theme.bar?.first.fill)
        func filled(_ id: String) -> Bool {
            (view(id)?.layer.sublayers ?? []).contains { ($0 as? CAShapeLayer)?.fillColor != nil }
        }
        XCTAssertTrue(filled("cand-0"), "no block drawn under cand-0")
        XCTAssertFalse(filled("cand-1"), "a block under cand-1")
    }

    private static let styles = """
    <style select="candidate" fill="#112233" radius="4dp" padding="0 9dp" gap="6dp" label-style="number"/>
    <style select="candidate:first" color="#ff0000"/><style select="candidate comment" color="#0000ff"/>
    <style select="preedit" color="#00ff00" cursor-color="#ff0000"/>
    <style select="toolbar" fill="#445566"/><style select="editing" fill="#778899" radius="3dp"/>
    <style select="picker:selected categories" fill="#0a0b0c" color="#fafbfc"/>
    <style select="side-button" fill="#abcdef"/><style select="@landscape preedit" color="#010203"/>
    <icon name="backspace" src="own.svg"/><icon name="toolbar-expand" src="own.svg"/><icon name="toolbar-collapse" src="own.svg"/>
    """
    private static let svg = """
    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#ff0000" d="M2,2h20v20h-20z"/></svg>
    """

    // the bar on pixel, or on it with [styles]
    private func dressed(_ styled: Bool) throws -> CandidateBar {
        if h == nil { try harness() }
        let dir = h.home.appendingPathComponent("test-themes/dressed", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let pixel = try XCTUnwrap(builtInThemeText(id: "pixel"))
        try pixel.replacingOccurrences(of: "</theme>", with: Self.styles + "</theme>")
            .write(to: dir.appendingPathComponent("theme.xml"), atomically: true, encoding: .utf8)
        try Self.svg.write(to: dir.appendingPathComponent("own.svg"), atomically: true, encoding: .utf8)
        try launch(options: styled ? "testTheme=dressed" : "")
        h.controller?.panels.act("one_handed")
        h.settle()
        return try XCTUnwrap(bar)
    }

    private func codeColors(_ bar: CandidateBar, _ s: Typing.Shown) throws -> [UIColor] {
        bar.show(s)
        let text = try XCTUnwrap((view("preedit") as? UILabel)?.attributedText)
        return (0..<text.length).map { text.attribute(.foregroundColor, at: $0, effectiveRange: nil) as? UIColor ?? (view("preedit") as? UILabel)?.textColor ?? .clear }
    }

    /// What a theme writes for the candidates, the code, the buttons and the panels is drawn; one that writes nothing has
    /// the first word as the others, and a corrected piece of the code paler all the same.
    // @Uat("TB-447", "PY-183")
    func testTheThemesStylesReachTheBarAndThePanels() throws {
        var typed = Typing.Shown.empty
        (typed.preedit, typed.code, typed.cursor, typed.corrected) = ("nihoa", "ni|hoa", 2, [2...4])
        (typed.candidates, typed.lead) = (["你好", "你"], 0)
        func face(_ i: Int) throws -> CandidateFace.Look { try XCTUnwrap(view("cand-\(i)") as? CandidateFace).look }

        var bar = try dressed(false)
        var code = try codeColors(bar, typed)
        XCTAssertEqual(code[3], code[5])
        XCTAssertNotEqual(code[0], code[3], "the corrected piece paler")
        XCTAssertEqual(code[0], code[2], "the cursor in the code's colour")
        XCTAssertEqual(try codeColors(bar, typed), code)
        // its first letters: the label's own colour is read off them once shown
        var first = typed
        (first.preedit, first.code, first.cursor, first.corrected) = ("zhonguo", "zhonguo", -1, [0...3])
        let once = try codeColors(bar, first)
        XCTAssertNotEqual(once[0], once[4])
        XCTAssertEqual(once[4], code[0])
        XCTAssertEqual(try codeColors(bar, first), once, "the next key's")
        let code0 = try XCTUnwrap(view("preedit")), keys = try XCTUnwrap(h.controller?.keys), free = bar.beside.left + bar.beside.right
        bar.layoutIfNeeded()
        XCTAssertGreaterThan(free, 0)
        XCTAssertGreaterThanOrEqual(code0.convert(code0.bounds, to: keys).minX, bar.beside.left, "over the keys, one-handed")
        XCTAssertLessThanOrEqual(code0.convert(code0.bounds, to: keys).maxX, keys.bounds.width - bar.beside.right)
        XCTAssertEqual(try face(0), try face(1), "no accent of its own")
        XCTAssertNil(try face(0).fill)
        XCTAssertNil(try XCTUnwrap(view("one-handed-exit") as? ToolButton).ground.fill)

        bar = try dressed(true)
        XCTAssertEqual((view("bar-menu") as? ToolButton)?.ground.fill, 0xff445566)
        XCTAssertEqual((view("bar-menu") as? UIButton)?.image(for: .normal)?.renderingMode, .alwaysOriginal, "the theme's icon")
        XCTAssertEqual((view("bar-hide") as? UIButton)?.image(for: .normal)?.renderingMode, .alwaysTemplate, "the app's")
        XCTAssertEqual((view("one-handed-exit") as? ToolButton)?.ground.fill, 0xffabcdef)
        code = try codeColors(bar, typed)
        XCTAssertEqual([0, 2, 3].map { code[$0] }, [0xff00ff00, 0xffff0000, 0xff0000ff].map { UIColor(argb: $0) })
        XCTAssertEqual(try face(0).color, UIColor(argb: 0xffff0000))
        XCTAssertNotEqual(try face(1).color, UIColor(argb: 0xffff0000))
        XCTAssertEqual(try face(1).fill, UIColor(argb: 0xff112233))
        XCTAssertEqual(try [face(0).label, face(1).label], ["1", "2"])
        XCTAssertEqual(try face(1).padding, [9, 9])

        h.controller?.panels.act("clipboard")
        h.settle()
        let recent = try XCTUnwrap(view("clip-recent") as? UIButton), kept = try XCTUnwrap(view("clip-favorites") as? UIButton)
        XCTAssertEqual(recent.backgroundColor, UIColor(argb: 0xff0a0b0c))
        XCTAssertEqual(recent.titleColor(for: .normal), UIColor(argb: 0xfffafbfc))
        XCTAssertNil(kept.backgroundColor)

        let edit = TextEditPanel(look: PanelLook(colors: [:], theme: bar.theme), clipboard: {}, closed: {})
        edit.frame = CGRect(x: 0, y: 0, width: 300, height: 200)
        edit.layoutIfNeeded()
        func button(_ v: UIView, _ id: String) -> UIButton? {
            v.accessibilityIdentifier == id ? v as? UIButton : v.subviews.lazy.compactMap { button($0, id) }.first
        }
        let back = try XCTUnwrap(button(edit, "edit-backspace")), copy = try XCTUnwrap(button(edit, "edit-copy"))
        XCTAssertNotNil(back.image(for: .normal))
        XCTAssertEqual(copy.backgroundColor, UIColor(argb: 0xff778899))
        XCTAssertEqual(copy.layer.cornerRadius, 3)
    }

    /// Each button's icon as large as the theme has it, in its own middle; ⌄ and the slots stay where they are.
    // @Uat("TB-445")
    func testEachToolbarIconHasItsOwnSize() throws {
        // the code row over the toolbar leaves it 29 pt, where the app's own 24 is the largest; filled, all 44
        for (fills, large) in [(false, 24.0), (true, 33.0)] {
            try launch(options: "toolbar_fills_code_row=\(fills)")
            let bar = try XCTUnwrap(self.bar)
            XCTAssertTrue(h.until(5) { bar.rowHeight > 0 }, "the keyboard is not placed")
            func shown(_ id: String) throws -> (icon: CGFloat, frame: CGRect) {
                let b = try XCTUnwrap(view(id) as? UIButton, id)
                return (try XCTUnwrap(b.image(for: .normal)).size.width, b.frame)
            }
            let ids = try XCTUnwrap(view("toolbar")).subviews.compactMap { ($0 as? UIButton)?.accessibilityIdentifier }
            XCTAssertGreaterThan(ids.count, 1)
            let before = try ids.map { try shown($0) }
            XCTAssertEqual(Set(before.map(\.icon)), [24])
            bar.iconSizes = BarIconSizes(all: 80, own: ["toolbar-expand": 140, "toolbar-collapse": 140, "candidates-expand": 90],
                                         icon: 0xff112233, onIcon: 0xff445566)
            view("toolbar")?.layoutIfNeeded()
            XCTAssertEqual((view("bar-menu") as? UIButton)?.tintColor, UIColor(argb: 0xff112233), "the theme's icon-color")
            for (id, was) in zip(ids, before) {
                let now = try shown(id)
                XCTAssertEqual(now.icon, id == "bar-menu" ? large : 19, "\(id) \(fills)")
                XCTAssertEqual(now.frame, was.frame, id)
            }
            typed("nihao")
            XCTAssertEqual(try shown("expand").icon, 21)
        }
        XCTAssertEqual(barIconSide(side: 24, percent: 140, cell: 32, row: 44), 26, "a narrow slot")
        XCTAssertEqual(barIconSide(side: 24, percent: 100, cell: 28, row: 44), 24, "the app's own size is not cut")
        XCTAssertEqual(barIconSide(side: 24, percent: 140, cell: 44, row: 32), 26, "a low bar")
    }

    /// No border, loose spacing and round corners reach the scene: key q narrower and shaped otherwise.
    // @Uat("KB-341")
    func testTheKeyStyleReachesTheScene() throws {
        try launch()
        XCTAssertNil(h.controller.keys.keyStyleJson)
        let plain = try qKey()
        // each alone: one that did nothing is not hidden by another's change
        try launch(options: "key_border_choice=Off")
        let json = try XCTUnwrap(h.controller.keys.keyStyleJson)
        XCTAssertTrue(json.contains(#""flat":true"#), json)
        XCTAssertNotEqual(try qKey().faces, plain.faces, "no border")
        try launch(options: "key_h_spacing_choice=Loose")
        XCTAssertNotEqual(try qKey().shape, plain.shape, "loose spacing")
        try launch(options: "key_radius_choice=Round")
        XCTAssertNotEqual(try qKey().shape, plain.shape, "round corners")
    }

    // the key node under key-q's middle: its frame there is its cell's, the shape what is drawn
    private func qKey() throws -> (shape: String, faces: String) {
        let keys = h.controller.keys
        let f = app.buttons["key-q"].frame, s = keys.scale
        let mid = keys.convert(CGPoint(x: f.midX, y: f.midY), from: nil)
        let node = try XCTUnwrap(keys.scene?.keys.first { k in
            let b = k.bounds
            return CGRect(x: b.left / s, y: b.top / s, width: b.width / s, height: b.height / s).contains(mid)
        })
        return (String(describing: node.shape), String(describing: node.faces))
    }

    /// 注音 beside the characters: the bar as tall as plain; 拼音 over them: taller.
    // @Uat("KB-341")
    func testZhuyinKeepsTheBarsHeight() throws {
        try launch()
        typed("nihao")
        let plain = try XCTUnwrap(bar).bounds.height
        try launch(options: "CandidateReading=Zhuyin")
        typed("nihao")
        XCTAssertEqual(try XCTUnwrap(bar).bounds.height, plain, accuracy: 0.5)
        try launch(options: "CandidateReading=Pinyin")
        typed("nihao")
        XCTAssertGreaterThan(try XCTUnwrap(bar).bounds.height, plain + 5)
    }

    /// ⌄'s list goes on from the first candidate not in view on the bar, however many the bar's page holds past its edge.
    // @Uat("MN-80")
    func testTheExpandedListStartsAfterTheCandidatesInView() throws {
        for most in ["Four", "Auto"] {
            try launch(options: "candidate_bar_count=\(most)")
            typed("nihao")
            let words = (0..<20).map { app.buttons["cand-\($0)"] }.filter(\.exists)
            let edge = try XCTUnwrap(sequence(first: view("cand-0"), next: { $0?.superview }).lazy.compactMap { $0 as? UIScrollView }.first)
            let right = edge.convert(edge.bounds, to: nil).maxX
            let seen = words.prefix { $0.frame.maxX <= right + 0.5 }.count
            if most == "Four" { XCTAssertEqual(seen, 4) }
            XCTAssertLessThan(seen, words.count, "\(most): a page longer than the bar")
            let next = words[seen].label
            app.buttons["expand"].tap()
            XCTAssertTrue(app.cells["expanded-0"].waitForExistence(timeout: 5), app.debugDescription)
            XCTAssertEqual(app.cells["expanded-0"].label, next, most)
        }
    }

    /// 嵌在键盘里: the code row its own taller line in the keyboard over the candidates, the bar taller by it; floating
    /// (nothing can be drawn over the app) a thin line the candidates give up all but a little of.
    // @Uat("KB-341")
    func testAnEmbeddedCodeRowIsALineOfItsOwn() throws {
        try launch()
        typed("nihao")
        let floating = try rows(), floatBar = try XCTUnwrap(bar)
        let thin = floatBar.codeHeight, floatHeight = floatBar.bounds.height
        try launch(options: "code_row_style=Embedded")
        typed("nihao")
        let embedded = try rows(), embedBar = try XCTUnwrap(bar)
        XCTAssertGreaterThan(embedBar.codeHeight, thin)
        XCTAssertEqual(embedded.code.height, embedBar.codeHeight, accuracy: 0.5)
        XCTAssertGreaterThan(embedBar.bounds.height, floatHeight + embedBar.codeHeight - thin, "the candidates' line kept whole")
        XCTAssertLessThanOrEqual(embedded.code.maxY, embedded.first.minY + 0.5, "embedded: over the candidates, apart")
        XCTAssertTrue(embedded.keyboard.contains(embedded.code), "\(embedded.code) out of \(embedded.keyboard)")
        XCTAssertTrue(floating.keyboard.contains(floating.code), "\(floating.code) out of \(floating.keyboard)")
    }

    /// Nothing typed, the toolbar is on the candidates' line, or with 工具栏占满编码行 on in the middle of the code's too;
    /// ⌄ is beside the candidates and the bar as tall either way.
    // @Uat("ST-574")
    func testTheToolbarFillsTheEmptyCodeRowWhereAsked() throws {
        let rows = ["Floating", "Embedded"].flatMap { row in [false, true].map { (row, $0) } }
        try eachRow(rows) { row, fills in
            let said = "\(row) \(fills)"
            try launch(options: "code_row_style=\(row),toolbar_fills_code_row=\(fills)")
            let shown = try XCTUnwrap(bar), whole = h.frame(of: shown)
            let middle = whole.midY + (fills ? 0 : shown.codeHeight / 2)
            let icon = { (id: String) in
                self.h.frame(of: try XCTUnwrap((self.view(id) as? UIButton)?.imageView, "\(said) \(id)")).midY
            }
            for id in ["bar-menu", "bar-hide"] { XCTAssertEqual(try icon(id), middle, accuracy: 0.5, "\(said) \(id)") }
            let menu = try XCTUnwrap(view("bar-menu"))
            let over = CGPoint(x: menu.convert(menu.bounds, to: shown).midX, y: 2)
            XCTAssertTrue(shown.hitTest(over, with: nil) === menu, "\(said): over the icon is the button's too")
            step("fills-\(row)-\(fills)-idle")
            app.buttons["bar-menu"].tap()
            h.settle()
            step("fills-\(row)-\(fills)-open")
            app.buttons["bar-menu"].tap()
            typed("nihao")
            XCTAssertNil(menu.window, said)
            XCTAssertEqual(h.frame(of: shown), whole, said)
            XCTAssertEqual(try icon("expand"), h.frame(of: try XCTUnwrap(view("cand-0"))).midY, accuracy: 1, said)
            step("fills-\(row)-\(fills)-typing")
            for _ in 0..<5 { app.buttons["key-backspace"].tap() }
            XCTAssertTrue(h.until(5) { self.view("bar-menu")?.window != nil }, said)
            h.settle()
            XCTAssertEqual(try icon("bar-menu"), middle, accuracy: 0.5, said)
        }
    }

    /// What the idle bar offers over its buttons, and predictions in their place, are on the candidates' line, 工具栏占满编码行
    /// on or not; the empty code row over an offer is its to tap, and no swipe that opens the toolbar begins there. The
    /// suggestions beside the folded toolbar go where its buttons do. Put away, the buttons are where the switch has them.
    // @Uat("ST-574")
    func testWhatStandsForTheToolbarStaysOnTheCandidatesLine() throws {
        let rows = [("sum", "calculation"), ("covering", "address-0"), ("beside", "address-0"), ("predictions", "cand-0")]
            .flatMap { row in [false, true].map { (row.0, row.1, $0) } }
        try eachRow(rows) { what, id, fills in
            try harness()
            let options = "toolbar_fills_code_row=\(fills)"
            if id == "address-0" {
                try launch(["-fieldKeyboard", "email"], methods: "keyboard-us,engine-pinyin", options: options, key: "key-y")
            } else {
                try launch(options: options)
            }
            if what == "covering" {
                h.hide()
                h.settings.set("cursor_move,|,emoji,clipboard,hide", forKey: ToolbarWorks.key)
                h.settings.set(false, forKey: ToolbarWorks.expandKey)
                h.settings.set(true, forKey: ToolbarWorks.evenKey)
                h.show()
            }
            if what == "beside", app.buttons["bar-menu"].label == "隐藏工具栏" { app.buttons["bar-menu"].tap() }
            if what == "sum" {
                h.otherField(text: "3+")
                app.buttons["key-numbers"].tap()
                app.buttons["key-3"].tap()
            }
            if what == "predictions" {
                typed("nihao")
                app.buttons["key-space"].tap()
                XCTAssertTrue(app.buttons["drop-predictions"].waitForExistence(timeout: 5), app.debugDescription)
            }
            XCTAssertTrue(app.buttons[id].waitForExistence(timeout: 5), app.debugDescription)
            h.settle()
            let shown = try XCTUnwrap(bar), whole = h.frame(of: shown)
            let line = whole.midY + shown.codeHeight / 2, buttons = fills ? whole.midY : line
            let icon = { self.h.frame(of: try XCTUnwrap((self.view("bar-hide") as? UIButton)?.imageView)).midY }
            let offer = try XCTUnwrap(view(id))
            XCTAssertEqual(h.frame(of: offer).midY, what == "beside" ? buttons : line, accuracy: 1, "the offer")
            if what != "predictions" {
                XCTAssertEqual(try icon(), what == "beside" ? buttons : line, accuracy: 0.5, "the button beside it")
                let over = CGPoint(x: offer.convert(offer.bounds, to: shown).midX, y: 2)
                XCTAssertTrue(shown.hitTest(over, with: nil) === offer, "over the offer: \(String(describing: shown.hitTest(over, with: nil)))")
            }
            if id == "address-0" {
                let toolbar = try XCTUnwrap(view("toolbar") as? Toolbar)
                XCTAssertFalse(try begins(toolbar, at: offer.convert(offer.bounds, to: toolbar).midX), "a swipe over the suggestions")
                let end = try XCTUnwrap(view("bar-hide"))
                XCTAssertTrue(try begins(toolbar, at: end.convert(end.bounds, to: toolbar).midX), "a swipe over the buttons")
            }
            app.buttons[what == "predictions" ? "drop-predictions" : "bar-menu"].tap()
            XCTAssertTrue(h.until(5) { !self.app.buttons[id].exists && self.view("bar-hide")?.window != nil }, app.debugDescription)
            h.settle()
            XCTAssertEqual(try icon(), buttons, accuracy: 0.5, "put away")
        }
    }

    /// A sideways pan with its finger 2 pt under the toolbar's top: whether the toolbar's swipe begins.
    private func begins(_ toolbar: Toolbar, at x: CGFloat) throws -> Bool {
        let pan = try XCTUnwrap(toolbar.gestureRecognizers?.first { $0 is UIPanGestureRecognizer })
        object_setClass(pan, PanAt.self)
        PanAt.at = CGPoint(x: x, y: 2)
        return toolbar.gestureRecognizerShouldBegin(pan)
    }

    /// A pet in the bar is level with the toolbar's icons, 工具栏占满编码行 on or not, with ⌄ and the candidates while
    /// something is typed.
    // @Uat("ST-574")
    func testAPetInTheBarIsLevelWithWhatIsBesideIt() throws {
        let rows = ["fx-above", "fx-bar"].flatMap { theme in [false, true].map { (theme, $0) } }
        try eachRow(rows) { theme, fills in
            try harness()
            try launch(["-testTheme", theme], options: "keyboard_motion=true,disable_animation=false,toolbar_fills_code_row=\(fills)")
            XCTAssertTrue(h.until { self.view("pet") != nil }, app.debugDescription)
            h.settle()
            func found(_ v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(found).first }
            let root = try XCTUnwrap(self.h.controller.view), bar = try XCTUnwrap(found(root))
            let level = { (id: String) in
                let pet = self.h.frame(of: try XCTUnwrap(self.view("pet"))), beside = try XCTUnwrap(self.view(id))
                let middle = self.h.frame(of: ((beside as? UIButton)?.imageView as UIView?) ?? beside).midY
                XCTAssertEqual(pet.midY, middle, accuracy: 1, "beside \(id)")
                let line = bar.level
                XCTAssertLessThanOrEqual(pet.height, line.height - 3.5, "beside \(id)")
            }
            try level("bar-hide")
            typed("nihao")
            h.settle()
            try level("expand")
            for _ in 0..<5 { app.buttons["key-backspace"].tap() }
            XCTAssertTrue(h.until(5) { self.view("bar-hide")?.window != nil })
            h.settle()
            try level("bar-hide")
        }
    }

    /// One-handed, a pet stands over the keys, on whichever side they are.
    func testAPetIsOverTheKeysOneHanded() throws {
        try eachRow(["fx-above", "fx-bar"]) { theme in
            try harness()
            try launch(["-testTheme", theme], options: "keyboard_motion=true,disable_animation=false")
            XCTAssertTrue(h.until { self.view("pet") != nil }, app.debugDescription)
            h.controller?.panels.act("one_handed")
            for side in 0..<2 {
                h.settle()
                let shown = try XCTUnwrap(bar), all = h.frame(of: shown), pet = h.frame(of: try XCTUnwrap(view("pet")))
                XCTAssertGreaterThan(shown.beside.left + shown.beside.right, 0)
                XCTAssertGreaterThanOrEqual(pet.minX, all.minX + shown.beside.left - 1, "\(side)")
                XCTAssertLessThanOrEqual(pet.maxX, all.maxX - shown.beside.right + 1, "\(side)")
                app.buttons["one-handed-move"].tap()
            }
        }
    }

    private func rows() throws -> (code: CGRect, first: CGRect, keyboard: CGRect) {
        let code = try XCTUnwrap(view("preedit")), first = try XCTUnwrap(view("cand-0"))
        let root = try XCTUnwrap(h.controller.view)
        return (h.frame(of: code), h.frame(of: first), h.frame(of: root))
    }

    /// The system turned dark: the scene built anew in the theme's dark, and light again after.
    func testTheKeysAreRebuiltInTheDark() throws {
        try launch()
        let keys = h.controller.keys
        XCTAssertEqual(keys.sceneTheme?.dark, false)
        let light = String(describing: keys.scene?.base)
        step("l1-dark")
        XCTAssertTrue(h.until(5) { keys.sceneTheme?.dark == true }, "not dark")
        XCTAssertNotEqual(String(describing: keys.scene?.base), light, "the keys not drawn anew")
        step("l2-light")
        XCTAssertTrue(h.until(5) { keys.sceneTheme?.dark == false }, "not light again")
        XCTAssertEqual(String(describing: keys.scene?.base), light)
    }
}

/// A pan as it begins at [at], moved sideways.
private final class PanAt: UIPanGestureRecognizer {
    static var at = CGPoint.zero
    override func location(in view: UIView?) -> CGPoint { Self.at }
    override func translation(in view: UIView?) -> CGPoint { CGPoint(x: 40, y: 0) }
}
