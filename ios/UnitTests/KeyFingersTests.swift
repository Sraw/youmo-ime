import XCTest

/// The fingers handed to the rules, their acts done and their timer (KeyFingers.swift), with rules that only write down.
final class KeyFingersTests: XCTestCase {
    private final class Rules: TouchRules {
        var calls: [String] = []
        var acts: [String] = []
        var wakeAt: Int64 = -1
        static func point(id: Int32, x: Float, y: Float) -> String { "\(id):\(Int(x))" }
        private func told(_ call: String) -> Int64 {
            calls.append(call)
            return acts.isEmpty ? wakeAt : -2
        }
        func setLive(live: Int) { calls.append("live \(live)") }
        func down(id: Int32, x: Float, y: Float, fingers: [Int32], time: Int64, now: Int64) -> Int64 { told("down \(id) of \(fingers)") }
        func moved(id: Int32, x: Float, y: Float, time: Int64, now: Int64) -> Int64 { told("moved \(id)") }
        func movedAll(fingers: [String], past: [String], time: Int64, now: Int64) -> Int64 { told("moved \(fingers) past \(past)") }
        func up(id: Int32, x: Float, y: Float, time: Int64, now: Int64) -> Int64 { told("up \(id)") }
        func lost(id: Int32, now: Int64) -> Int64 { told("lost \(id)") }
        func cancel(now: Int64) -> Int64 { told("cancel") }
        func wake(now: Int64) -> Int64 { told("wake") }
        func take() -> (acts: [String], wakeAt: Int64) {
            defer { acts = [] }
            return (acts, wakeAt)
        }
        func took() -> String {
            defer { calls = [] }
            return calls.joined(separator: "; ")
        }
    }

    private let rules = Rules()
    private var live = 1
    private var done: [String] = []
    private var touching: [Bool] = []
    private var timer: (ms: Int64, f: () -> Void)?
    private var timers = 0
    private var doing: (String) -> Void = { _ in }
    private let a = NSObject(), b = NSObject(), c = NSObject()

    private lazy var fingers = KeyFingers<Rules>(rules, live: { self.live }, act: {
        self.done.append($0)
        self.doing($0)
    }, touching: { self.touching.append($0) }, later: { ms, f in
        self.timers += 1
        self.timer = (ms, f)
        return { self.timer = nil }
    }, now: { 1000 })

    private func down(_ t: NSObject, _ all: NSObject...) {
        fingers.down(ObjectIdentifier(t), x: 1, y: 2, time: 990, down: Set((all + [t]).map { ObjectIdentifier($0) }))
    }

    private func up(_ t: NSObject) { fingers.up(ObjectIdentifier(t), x: 1, y: 2, time: 995) }

    func testEachFingerKeepsItsNumberTillItLifts() {
        down(a)
        down(b, a)
        up(a)
        down(c, b)
        up(b)
        up(c)
        XCTAssertEqual(rules.took(), "live 1; down 0 of [0]; down 1 of [0, 1]; up 0; down 0 of [1, 0]; up 1; up 0")
        XCTAssertEqual(touching, [true, false])
        // lifted already
        up(b)
        fingers.moved(ObjectIdentifier(a), x: 1, y: 1, time: 1)
        fingers.lost(ObjectIdentifier(c))
        fingers.cancel()
        XCTAssertEqual(rules.took(), "")
    }

    func testALiftUnseenIsGoneAtTheNextTouch() {
        down(a)
        down(b)
        XCTAssertEqual(rules.took(), "live 1; down 0 of [0]; down 0 of [0]")
        up(a)
        XCTAssertEqual(rules.took(), "")
    }

    func testOneCallAnEvent() {
        down(a)
        down(b, a)
        _ = rules.took()
        fingers.moved(ObjectIdentifier(a), x: 5, y: 1, time: 1)
        fingers.moved([.init(touch: ObjectIdentifier(a), x: 9, y: 1, past: [(7, 1), (8, 1)]),
                       .init(touch: ObjectIdentifier(b), x: 3, y: 1), .init(touch: ObjectIdentifier(c), x: 4, y: 1)], time: 2)
        live = 2
        fingers.lost(ObjectIdentifier(a))
        XCTAssertEqual(rules.took(), #"moved 0; moved ["0:9", "1:3"] past ["0:7", "0:8"]; live 2; lost 0"#)
        XCTAssertEqual(touching, [true])
        fingers.cancel()
        XCTAssertEqual(touching, [true, false])
    }

    func testTheTimerIsSetAnewOnlyForAnotherTime() {
        rules.wakeAt = 1300
        down(a)
        for _ in 0..<5 { fingers.moved(ObjectIdentifier(a), x: 1, y: 1, time: 1) }
        XCTAssertEqual(timers, 1)
        XCTAssertEqual(timer?.ms, 300)
        rules.acts = ["again"]
        rules.wakeAt = 1350
        timer?.f()
        XCTAssertEqual(done, ["again"])
        XCTAssertEqual(timer?.ms, 350)
        rules.wakeAt = -1
        fingers.cancel()
        XCTAssertNil(timer)
    }

    /// A quick short stroke held after the last lift (youmo-board's BoardTouch): its timer runs with no finger down and
    /// wakes the rules, which send it; a field's end (letGo's cancel) asks them to drop it and stops the timer.
    func testAHeldStrokesTimerOutlivesTheLiftAndALetGoDropsIt() {
        down(a)
        rules.wakeAt = 1150
        up(a)
        XCTAssertEqual(timer?.ms, 150)
        XCTAssertEqual(touching, [true, false])
        _ = rules.took()
        rules.acts = ["stroke"]
        rules.wakeAt = -1
        timer?.f()
        XCTAssertEqual(rules.took(), "wake")
        XCTAssertEqual(done, ["stroke"])
        down(a)
        rules.wakeAt = 1150
        up(a)
        _ = rules.took()
        rules.wakeAt = -1
        fingers.cancel()
        XCTAssertEqual(rules.took(), "cancel")
        XCTAssertNil(timer)
        XCTAssertEqual(done, ["stroke"])
    }

    /// A screen reader's actions: asked with the settings told first and no finger in it; the one picked run as a
    /// finger's call is, what the rules answer acted on.
    func testAScreenReadersActionsAreAskedThenRun() {
        live = 3
        XCTAssertEqual(fingers.asked { r -> String in
            r.calls.append("actions")
            return "listed"
        }, "listed")
        XCTAssertEqual(rules.took(), "live 3; actions")
        rules.acts = ["command"]
        fingers.run { r, now in
            r.calls.append("run at \(now)")
            return -2
        }
        XCTAssertEqual(rules.took(), "run at 1000")
        XCTAssertEqual(done, ["command"])
        XCTAssertEqual(touching, [])
        XCTAssertNil(timer)
    }

    /// A key that changes the board lets every finger go in the middle of the acts: no timer of before is left.
    func testLetGoInAnAct() {
        rules.acts = ["board", "after"]
        rules.wakeAt = 1300
        doing = { if $0 == "board" {
            self.rules.wakeAt = -1
            self.fingers.cancel()
        } }
        down(a)
        XCTAssertEqual(done, ["board", "after"])
        XCTAssertNil(timer)
        XCTAssertEqual(touching, [true, false])
    }
}
