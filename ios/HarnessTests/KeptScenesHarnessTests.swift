import UIKit
import XCTest

/// The keys as drawn from a scene kept (KeptScenes) and as made anew.
final class KeptScenesHarnessTests: HarnessCase {
    private var keys: SceneView { h.controller.keys }

    private func drawn() -> String {
        guard let s = keys.scene else { return "none" }
        return "\(s.width) \(s.height) \(s.base)\n" + s.keys.map {
            "\($0.id) \($0.label ?? "") \($0.a11y) \($0.bounds) \($0.ops(pressed: false)) \($0.ops(pressed: true))"
        }.joined(separator: "\n") + "\(s.slots.map { "\($0.kind) \($0.bounds) \($0.ops)" })"
    }

    // nothing kept, all of it made again
    private func anew() -> String {
        keys.memoryShort()
        keys.statesChanged()
        return drawn()
    }

    func testWhateverTheKeysAreDrawnOfMakesThemAnew() throws {
        try launch(options: "key_swipes=full/a.up\ttext:早安")
        let first = drawn()
        XCTAssertEqual(anew(), first)
        let window = h.window
        var height: NSLayoutConstraint?
        // not the second of two quick taps
        let shift = { self.h.advance(1); self.app.buttons["key-shift"].tap() }
        let changes: [(String, () -> Void, () -> Void)] = [
            ("typing", { self.keys.composing = true }, { self.keys.composing = false }),
            ("Shift", shift, shift),
            ("dark", { window.overrideUserInterfaceStyle = .dark; self.h.layout() }, { window.overrideUserInterfaceStyle = .light; self.h.layout() }),
            ("return key", { self.keys.returnKey = .search }, { self.keys.returnKey = .default }),
            ("board", { self.keys.board = "Number" }, { self.keys.board = "Text" }),
            ("language", { self.app.buttons["key-lang"].tap() }, { self.app.buttons["key-lang"].tap() }),
            ("marks", { self.keys.punctuation[","] = "!" }, { self.keys.punctuation[","] = "，" }),
            ("compact", { self.keys.compact = true }, { self.keys.compact = false }),
            ("one hand", { self.keys.oneHanded = "left" }, { self.keys.oneHanded = "full" }),
            ("letters", { self.keys.letterCase = "upper" }, { self.keys.letterCase = "shift" }),
            ("key style", { self.keys.keyStyleJson = #"{"radiusDp":20}"# }, { self.keys.keyStyleJson = nil }),
            ("corners", { self.keys.touches.settings.keySwipes += "\nfull/s.up\ttext:晚安" },
             { self.keys.touches.settings.keySwipes = self.keys.touches.settings.keySwipes.replacingOccurrences(of: "\nfull/s.up\ttext:晚安", with: "") }),
            ("size", { height = self.keys.superview!.heightAnchor.constraint(equalToConstant: self.keys.bounds.height + 24); height!.isActive = true; self.h.layout() },
             { height!.isActive = false; self.h.layout() }),
        ]
        try eachRow(changes, { $0.0 }) { name, there, back in
            for _ in 0..<2 {
                there()
                let other = drawn()
                XCTAssertNotEqual(other, first, name)
                let made = keys.counts.made
                back()
                XCTAssertEqual(drawn(), first, name)
                XCTAssertEqual(keys.counts.made, made, "\(name): made again")
                there()
                XCTAssertEqual(drawn(), other, name)
                XCTAssertEqual(anew(), other, name)
                back()
            }
            XCTAssertEqual(anew(), first, name)
        }
    }

    // a word before and a word after the minute turned: the corner is the minute's
    func testAScenesTimeIsNow() throws {
        try launch(options: "key_swipes=full/a.up\tvtext:$minute")
        let first = drawn()
        for _ in 0..<3 {
            for c in ["n", "i", "space"] { app.buttons["key-\(c)"].tap() }
            XCTAssertEqual(anew(), drawn())
            h.advance(61)
            XCTAssertNotEqual(drawn(), first)
        }
        app.buttons["key-n"].tap()
        XCTAssertEqual(drawn(), anew())
    }

    func testAWordAndASwitchMakeNothingTwice() throws {
        try launch()
        func find(_ v: UIView) -> CandidateBar? { v as? CandidateBar ?? v.subviews.lazy.compactMap(find).first }
        let bar = try XCTUnwrap(find(h.window))
        let word = { for c in ["n", "i", "space"] { self.app.buttons["key-\(c)"].tap() } }
        word()
        let (made, looks) = (keys.counts.made, bar.looks)
        word()
        XCTAssertEqual(keys.counts.made, made)
        XCTAssertEqual(bar.looks, looks)
        for _ in 0..<2 {
            let built = keys.counts.built
            app.buttons["key-lang"].tap()
            XCTAssertEqual(keys.counts.built, built + 1)
        }
        XCTAssertEqual(bar.looks, looks)
        h.window.overrideUserInterfaceStyle = .dark
        h.layout()
        XCTAssertEqual(bar.looks, looks + 1)
    }

    func testAMemoryWarningReachesTheNumberRow() throws {
        try launch()
        h.otherField { $0.isSecureTextEntry = true }
        app.buttons["bar-number_row"].tap()
        func find(_ v: UIView) -> Toolbar? { v as? Toolbar ?? v.subviews.lazy.compactMap(find).first }
        let row = try XCTUnwrap(find(h.window)?.row)
        let made = row.counts.made
        row.statesChanged()
        XCTAssertEqual(row.counts.made, made)
        h.controller.didReceiveMemoryWarning()
        row.statesChanged()
        XCTAssertEqual(row.counts.made, made + 1)
        PetView.lowMemory = false
    }
}
