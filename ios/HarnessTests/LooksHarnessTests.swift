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
