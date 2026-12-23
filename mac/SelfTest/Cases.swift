import AppKit

/// `ends`: how it must have ended where the engine is to end it: its exit code, its lines with their times, and when.
struct Case {
    let name: String
    var ends: ((Int32, [(Double, String)], Double) -> Bool)?
    let run: (Child) -> Void
}

private let delete: UInt16 = 51, escape: UInt16 = 53
private let space: UInt16 = 49

private func pinyin(_ more: String = "") -> String { #"{"input_methods": ["engine-pinyin", "keyboard-us"]\#(more)}"# }

let cases: [Case] = [
    Case(name: "import") { c in
        c.up(120)
        equal(c.put("nihao "), "你好", "nihao")
        c.wait(3)
    },

    // M1
    Case(name: "types") { c in
        c.up()
        equal(c.put("nihao "), "你好", "nihao")
        equal(c.put("jintiantianqizhenbucuo "), "今天天气真不错", "a sentence")
        equal(c.put("ni,"), "你，", "a mark ends it")
        c.hands.type("nihao")
        equal(c.field.marked, "ni hao", "composed")
        check(c.window.shown && (c.window.panel?.frame.width ?? 0) > 60, "a window: \(c.window.panel?.frame ?? .zero)")
        c.hands.tap(escape)
        equal(c.field.marked, "", "Esc")
        check(!c.window.shown, "no window")
        c.hands.type("nihao")
        c.hands.tap(delete)
        equal(c.field.marked, "ni ha", "Backspace")
        equal(c.put { check(c.hands.tap(8, .command), "⌘C is the program's") }, "niha", "and puts in the letters")
        check(!c.window.shown, "no window")
    },
    Case(name: "stall") { c in
        c.up()
        c.hands.type("ni")
        macFaultStall(ms: 5000)
        c.hands.took = []
        c.hands.type("hao")
        let took = c.hands.took
        check(took[0] < 200, "the first key waits \(Int(took[0])) ms")
        check(took.dropFirst().allSatisfy { $0 < 200 }, "and the ones after \(took.dropFirst().map { Int($0) }) ms")
        equal(c.field.text, "nihao", "every letter")
        c.wait(6)
        equal(c.field.text, "nihao", "and none again")
        equal(c.field.marked, "", "nothing composed")
        c.hands.type(" ")
        c.up()
        equal(c.put("nihao "), "你好", "typed with again")
    },
    Case(name: "crash", ends: { code, lines, ended in
        guard code == 1, let last = lines.last, last.1.hasPrefix("crashed") else { return false }
        return ended - last.0 < 1
    }) { c in
        c.up()
        // one that served a minute is started again by the system
        c.wait(61)
        c.hands.type("ni")
        macFaultPanic()
        c.hands.type("hao")
        check(c.field.text == "nihao", "every letter: \(c.field.text)")
        c.hands.type(" ")
        if wrong > 0 { return }
        say("crashed")
        c.wait(5)
        check(false, "the process is still there")
    },
    Case(name: "crash-early") { c in
        c.up()
        c.hands.type("ni")
        macFaultPanic()
        c.hands.type("hao ")
        equal(c.field.text, "nihao ", "every letter")
        c.up()
        equal(c.put("nihao "), "你好", "the engine started again")
        check(YoumoController.shell.failed == nil, "nobody told")
        macFaultPanic()
        equal(c.put("ni"), "ni", "the second time")
        c.wait(2)
        check(YoumoController.shell.failed != nil, "told: \(YoumoController.shell.failed ?? "nothing")")
        equal(c.put("hao "), "hao ", "letters are the program's")
        check(c.window.shown, "said beside them")
        let menu = YoumoController().menu()!
        equal(menu.items.last?.title, "重试", "the menu")
        YoumoController().chosen(menu.items.last)
        equal(c.around.quits, 1, "starts it again")
    },
    // the process ends with an engine that ended in the middle of a word
    Case(name: "exit", ends: { code, lines, _ in code == 1 && lines.last?.1 == "put ni" }) { c in
        c.up()
        c.wait(61)
        c.field.onInsert = { say("put \($0)") }
        c.hands.type("ni")
        macFaultPanic()
        // at its next look round, with no key to answer
        YoumoController.shell.engine?.focus(field: 99, kind: MacField(secret: false, private: false, program: .ordinary))
        c.wait(5)
    },
    Case(name: "shift") { c in
        c.up()
        equal(c.put("nihao "), "你好", "中")
        c.hands.shift()
        check(c.window.shown, "said beside the cursor")
        equal(c.put("nihao "), "nihao ", "英")
        c.hands.shift()
        c.wait(2)
        check(!c.window.shown, "gone after a moment")
        equal(c.put("nihao "), "你好", "中 again")
        equal(c.put { c.hands.type("A") ; c.hands.tap(36) }, "A", "a Shift with a letter is no tap")
        equal(c.put("nihao "), "你好", "still 中")
    },
]
