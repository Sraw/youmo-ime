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

    private func faces(under v: UIView) -> [CandidateFace] {
        (v as? CandidateFace).map { [$0] } ?? v.subviews.flatMap { faces(under: $0) }
    }

    /// 首选加底色: the bar's block set and drawn under the first candidate alone.
    // @Uat("KB-341")
    func testTheFirstBlockIsUnderTheFirstCandidate() throws {
        try launch()
        typed("nihao")
        XCTAssertNil(bar?.block, "pixel fills no first candidate of its own")
        try launch(options: "candidate_first_block=true")
        typed("nihao")
        XCTAssertNotNil(bar?.block)
        func filled(_ id: String) -> Bool {
            (view(id)?.layer.sublayers ?? []).contains { ($0 as? CAShapeLayer)?.fillColor != nil }
        }
        XCTAssertTrue(filled("cand-0"), "no block drawn under cand-0")
        XCTAssertFalse(filled("cand-1"), "a block under cand-1")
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
