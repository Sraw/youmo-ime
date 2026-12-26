import UIKit
import XCTest

/// What comes, goes and moves over the keys: the popups, 单手模式's switch, a symbol's variants and the pet. Each motion is
/// read off its layer: the system plays it on a clock the tests do not move.
final class MotionHarnessTests: UatHarnessCase {
    private var touches: SceneTouches { h.controller.keys.touches }
    private let on = "keyboard_motion=true,disable_animation=false,popup_on_key_press=true"

    /// fx-above with popups that move, its styles read by the next keyboard.
    private func moving(_ options: String, _ more: [String] = []) throws {
        try launch(["-testTheme", "fx-above"] + more, options: options)
        let xml = h.home.appendingPathComponent("test-themes/fx-above/theme.xml")
        let text = try String(contentsOf: xml, encoding: .utf8)
        if !text.contains("select=\"preview\"") {
            let styles = "  <style select=\"preview\" appear=\"rise 100ms\" transition=\"100ms ease-out\"/>\n"
                + "  <style select=\"popup\" appear=\"scale 100ms\" transition=\"100ms ease-out\"/>\n"
            try text.replacingOccurrences(of: "  <icon ", with: styles + "  <icon ", options: [], range: text.range(of: "  <icon "))
                .write(to: xml, atomically: true, encoding: .utf8)
        }
        h.hide()
        h.show()
        XCTAssertTrue(app.buttons["key-space"].waitForExistence(timeout: 5))
    }

    /// The fields the last popup's layer comes from: its scale and its way up.
    private var from: (scale: CGFloat, y: CGFloat)? {
        guard let layer = h.controller.keys.popLayer.sublayers?.last,
              let all = layer.animation(forKey: "youmoMotion") as? CAAnimationGroup,
              let t = all.animations?.compactMap({ $0 as? CABasicAnimation }).first(where: { $0.keyPath == "transform" })?.fromValue as? CATransform3D
        else { return nil }
        return (t.m11, t.m42)
    }

    // @Uat("MN-103")
    func testABubbleRisesInFadesOutAndNeverWaitsForTheLast() throws {
        try moving(on)
        h.advance(1)
        let q = at("q"), w = at("w"), e = at("e")
        var seen: [String] = []
        func note(_ at: TimeInterval) {
            _ = KeyClock.after(at) {
                let l = self.touches.leavingPops
                seen.append("\(self.touches.shownBubbles) \(l.staying) \(l.fading) \(self.from.map { "\($0.scale) \($0.y)" } ?? "still")")
            }
        }
        note(0.01)
        note(0.16)
        note(0.18)
        note(0.21)
        note(0.6)
        // q for 150 ms, then w and, sooner than the motion takes, e
        h.touches([[(q.x, q.y, 0), (q.x, q.y, 0.15)], [(w.x, w.y, 0.17), (w.x, w.y, 0.25)], [(e.x, e.y, 0.2), (e.x, e.y, 0.26)]])
        h.advance(1)
        XCTAssertEqual(seen, ["1 0 0 1.0 12.0", "0 0 1 still", "1 0 0 1.0 12.0", "2 0 0 still", "0 0 0 still"])
        XCTAssertTrue((h.controller.keys.popLayer.sublayers ?? []).isEmpty, "a layer left over")
    }

    // @Uat("MN-103")
    func testALongPressGrowsOutOfItsKeyAndStillnessTakesItAtOnce() throws {
        let rows: [(name: String, options: String, scale: CGFloat?, fades: Int)] = [
            ("the theme's", on, 0.6, 1), ("the app's", on.replacingOccurrences(of: "motion=true", with: "motion=false"), 0.9, 0),
            ("关闭动画", on.replacingOccurrences(of: "animation=false", with: "animation=true"), nil, 0),
        ]
        try eachRow(rows, { $0.name }) { row in
            try harness()
            try moving(row.options)
            h.advance(1)
            let q = at("q")
            var scale: CGFloat?, up = false, fades = -1
            _ = KeyClock.after(0.9) {
                up = self.touches.shownPopup != nil
                scale = self.from?.scale
            }
            _ = KeyClock.after(1.02) { fades = self.touches.leavingPops.fading }
            h.touches([[(q.x, q.y, 0), (q.x, q.y, 1)]])
            h.advance(0.5)
            XCTAssertTrue(up)
            XCTAssertEqual(scale ?? 0, row.scale ?? 0, accuracy: 0.001)
            XCTAssertEqual(fades, row.fades)
            XCTAssertTrue((h.controller.keys.popLayer.sublayers ?? []).isEmpty, "a layer left over")
        }
    }

    /// The keys' layers move from where they were, the scene drawn once for it; animation off, they are there at once.
    // @Uat("MN-104")
    func testTheOneHandedKeysSlideOverAndWidenBack() throws {
        func turns(_ still: Bool) throws -> [String] {
            try harness()
            try launch(options: "disable_animation=\(still)")
            let keys = h.controller.keys
            func how() -> String {
                guard let l = keys.layer.sublayers?.flatMap({ [$0] + ($0.sublayers ?? []) }).first(where: LayerMotion.moving),
                      let all = l.animation(forKey: "youmoMotion") as? CAAnimationGroup,
                      let t = (all.animations?.first as? CABasicAnimation)?.fromValue as? CATransform3D else { return "still" }
                l.removeAllAnimations()
                return "\(t.m11 == 1 ? "slides" : "widens") \(t.m41 < 0 ? "from the left" : "from the right")"
            }
            var all: [String] = []
            for turn in ["one_handed", "move", "one_handed", "one_handed"] {
                if turn == "move" { app.buttons["one-handed-move"].tap() } else { h.controller.panels.act(turn) }
                all.append("\(keys.hands.dock): \(how())")
                h.settle()
            }
            return all
        }
        let first = try turns(false)
        XCTAssertEqual(first.count, 4)
        XCTAssertTrue(first[0].hasPrefix("right") || first[0].hasPrefix("left"), "\(first)")
        XCTAssertTrue(first[1].contains("slides from the \(first[1].hasPrefix("left") ? "right" : "left")"), "\(first)")
        XCTAssertTrue(first[2].hasPrefix("full: widens"), "\(first)")
        XCTAssertTrue(try turns(true).allSatisfy { $0.hasSuffix("still") })
    }

    /// Held, a symbol gives its other widths and its kin; let go on one, it is typed and the letters are back.
    // @Uat("PAN-111")
    func testASymbolHeldGivesItsVariants() throws {
        try launch()
        app.buttons["key-symbols"].tap()
        app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'category-' AND label == '英文'")).firstMatch.tap()
        let grid = try XCTUnwrap(h.find("symbols") as? UIView), keys = h.controller.keys
        XCTAssertTrue(app.buttons["symbol-,"].exists, app.debugDescription)
        func held(_ s: String) throws -> [String] {
            let v = try XCTUnwrap(h.find("symbol-\(s)") as? UIView)
            keys.symbolHeld(at: v.convert(CGPoint(x: v.bounds.midX, y: v.bounds.midY), to: grid))
            return touches.shownPopup?.labels ?? []
        }
        let labels = try held(",")
        XCTAssertEqual(labels, symbolPopup(symbol: ","))
        XCTAssertFalse(labels.isEmpty)
        let picked = try XCTUnwrap(touches.shownPopup?.picked)
        keys.symbolLet(go: false)
        XCTAssertNil(touches.shownPopup)
        XCTAssertEqual(fieldText(), empty, "cut short")
        XCTAssertTrue(app.buttons["symbol-,"].exists, "still open")
        _ = try held(",")
        keys.symbolLet(go: true)
        wait(labels[picked])
        XCTAssertTrue(app.buttons["key-q"].exists, "back at the letters")
        // the recently used are picked, not held
        app.buttons["key-symbols"].tap()
        let again = labels[picked]
        XCTAssertTrue(app.buttons["symbol-\(again)"].exists, app.debugDescription)
        XCTAssertFalse(symbolPopup(symbol: again).isEmpty, "one with variants of its own")
        XCTAssertEqual(try held(again), [])
    }

    /// Under a panel the pet is gone and its waiting tap with it; back, it is there.
    // @Uat("MN-105")
    func testThePetIsAwayWhileAPanelIsOpen() throws {
        try launch(["-testTheme", "fx-above"], options: on + ",pet_actions=@1\\ntap\tselect_all\\ndouble\tundo")
        XCTAssertTrue(h.until { self.h.controller.pet != nil }, app.debugDescription)
        h.settle()
        let pet = try XCTUnwrap(h.controller.pet)
        XCTAssertFalse(pet.isHidden)
        let panels = h.controller.panels, board = h.controller.keys.board
        for panel in ["clipboard", "cursor_move", Toolbar.more, "emoji"] {
            panels.act(panel)
            h.settle()
            XCTAssertTrue(pet.isHidden, panel)
            switch panel {
            case Toolbar.more: panels.act(panel)
            case "emoji": h.controller.keys.board = board
            case "cursor_move": app.buttons["edit-back"].tap()
            default: panels.close()
            }
            h.settle()
            XCTAssertFalse(pet.isHidden, "after \(panel)")
        }
        // a tap waiting for a second one is not run over the panel
        var ran = 0
        let run = pet.command
        pet.command = { ran += 1; run($0) }
        h.advance(1)
        pet.tapped()
        panels.act(Toolbar.more)
        h.advance(1)
        XCTAssertEqual(ran, 0)
    }

    /// A finger as the recognizer is told of it: no test is given a UITouch.
    private final class Finger: UITouch {
        let on: UIView
        init(_ on: UIView) {
            self.on = on
            super.init()
        }
        override var view: UIView? { on }
        override var phase: UITouch.Phase { .began }
    }

    private final class Down: UIEvent {
        let finger: UITouch
        init(_ finger: UITouch) {
            self.finger = finger
            super.init()
        }
        override func touches(for gesture: UIGestureRecognizer) -> Set<UITouch>? { [finger] }
    }

    /// The pet's waiting tap opens 数字键盘 as a letter's key goes down: the finger is the letter's, let go of as the board
    /// changes, and types nothing on the new one.
    // @Uat("MN-105")
    func testATapThatChangesTheBoardLeavesTheFingerToTheOldOne() throws {
        try launch(["-testTheme", "fx-above", "-text", "abc"], methods: "keyboard-us",
                   options: on + ",pet_actions=@1\\ntap\tnumber_pad\\ndouble\tundo")
        XCTAssertTrue(h.until { self.h.controller.pet != nil }, app.debugDescription)
        h.advance(1)
        let pet = try XCTUnwrap(h.controller.pet), keys = h.controller.keys, x = at("x")
        pet.tapped()
        let touch = Finger(keys)
        // the window's order: its recognizers, then the view touched
        h.controller.tapFeel.touchesBegan([touch], with: Down(touch))
        XCTAssertEqual(keys.board, "Text", "before the keys have the finger")
        let id = ObjectIdentifier(touch), place = keys.convert(x, from: nil)
        func finger() -> SceneFinger { SceneFinger(id: id, at: place, time: Double(h.clock.now()) / 1000) }
        keys.touches.began([finger()], down: [id])
        h.advance(0.01)
        XCTAssertEqual(keys.board, "Number")
        h.advance(0.05)
        keys.touches.ended([finger()])
        h.advance(1)
        XCTAssertEqual(fieldText(), "abc")
        XCTAssertEqual(keys.board, "Number")
    }

    /// A finger still down as the keyboard goes does not keep the pet from the next tap.
    // @Uat("MN-105")
    func testAFingerDownAsTheKeyboardGoesIsForgotten() throws {
        try launch(["-testTheme", "fx-above", "-text", "abc"], options: on + ",pet_actions=@1\\ntap\tselect_all")
        XCTAssertTrue(h.until { self.h.controller.pet != nil }, app.debugDescription)
        h.advance(1)
        let pet = try XCTUnwrap(h.controller.pet)
        var ran = 0
        pet.command = { _ in ran += 1 }
        pet.otherFinger(true, others: 1)
        pet.shown(false)
        pet.shown(true)
        h.advance(1)
        pet.tapped()
        h.advance(1)
        XCTAssertEqual(ran, 1)
    }

    /// Let go while it grows, a popup fades at the size it has.
    // @Uat("MN-103")
    func testAPopupLetGoWhileItComesKeepsItsSize() throws {
        try launch()
        let layer = CALayer()
        layer.frame = CGRect(x: 0, y: 0, width: 50, height: 50)
        func now(_ f: () -> Void) {
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            f()
            CATransaction.commit()
        }
        let m = PopupMove(ms: 4000, scale: 0.6, riseDp: 0, curve: [0, 0, 1, 1])
        now {
            h.window.layer.addSublayer(layer)
            LayerMotion.come(layer, m, about: .zero)
        }
        defer { layer.removeFromSuperlayer() }
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.5))
        now { LayerMotion.go(layer, m) }
        XCTAssertGreaterThan(layer.transform.m11, 0.6)
        XCTAssertLessThan(layer.transform.m11, 0.95)
        XCTAssertEqual(layer.opacity, 0)
    }

    /// A key pressed within the time of a second tap runs the first before it types.
    // @Uat("MN-105")
    func testAKeyRunsThePetsWaitingTapFirst() throws {
        try launch(["-testTheme", "fx-above", "-text", "abc"], methods: "keyboard-us",
                   options: on + ",pet_actions=@1\\ntap\tselect_all\\ndouble\tundo")
        XCTAssertTrue(h.until { self.h.controller.pet != nil }, app.debugDescription)
        h.advance(1)
        let pet = try XCTUnwrap(h.controller.pet)
        var ran: [String] = []
        let run = pet.command
        pet.command = { ran.append("\($0) at \(self.fieldText())"); run($0) }
        pet.tapped()
        XCTAssertEqual(ran, [], "waits for a second")
        app.buttons["key-x"].tap()
        XCTAssertEqual(ran.count, 1)
        XCTAssertTrue(ran[0].hasSuffix("at abc"), "\(ran)")
        h.advance(1)
        XCTAssertEqual(ran.count, 1, "once")
    }
}
