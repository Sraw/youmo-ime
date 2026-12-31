import AppKit

/// `ends`: how it must have ended where the engine is to end it: its exit code, its lines with their times, and when.
struct Case {
    let name: String
    /// With no pack yet, as somebody has it who just installed.
    var bare = false
    /// From where the installer puts the app, on a [Disk] of the case's own.
    var installed = false
    var ends: ((Int32, [(Double, String)], Double) -> Bool)?
    /// What the case's folder is looked at for once its process has ended.
    var after: ((Parent, URL, Disk) -> Void)?
    let run: (Child) -> Void
}

private let delete: UInt16 = 51, escape: UInt16 = 53, quote: UInt16 = 39
private let backslash: UInt16 = 42, forward: UInt16 = 117, space: UInt16 = 49

private func pinyin(_ more: String = "") -> String { #"{"input_methods": ["engine-pinyin", "keyboard-us"]\#(more)}"# }

// a candidate of yishi picked as somebody would who wants it, wherever it is by then
func teach(_ c: Child) -> String {
    c.hands.type("yishi")
    let word = c.candidates().dropFirst(2).first ?? "?"
    for _ in 0 ..< 6 {
        guard let at = c.candidates().firstIndex(of: word) else { break }
        c.hands.type("\(at + 1)")
        c.hands.type("yishi")
    }
    c.hands.tap(escape)
    c.wait(4)
    return word
}

/// The strings [teach] types, in a field that must not teach; what is learned must be as it was.
private func teachesNothing(_ name: String, _ into: @escaping (Child) -> Void, types: Bool) -> Case {
    Case(name: name) { c in
        c.up()
        _ = c.put("nihao ")
        c.wait(4)
        let before = c.learned()
        check(!before.isEmpty, "something is kept")
        into(c)
        c.field.read = []
        let put = c.put("yishi3")
        check(types == (put != "yishi3"), "typed \(put)")
        // with no candidates the same keys
        if types { _ = teach(c) } else { for _ in 0 ..< 6 { c.hands.type("yishi1") }; c.wait(4) }
        let after = c.learned()
        check(c.field.read.isEmpty, "the text before the cursor not read")
        check(after == before, "nothing learned: \(before.filter { after[$0.key] != $0.value }.keys.sorted())")
    }
}

let cases: [Case] = typingCases + settingsCases + installedCases

private let typingCases: [Case] = [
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
        // the letters after the first are not even asked about; the space and the next word are
        c.hands.type("hao ma")
        let took = c.hands.took
        check(took[0] < 450, "the first key waits \(Int(took[0])) ms")
        check(took.dropFirst().allSatisfy { $0 < 100 }, "and the ones after do not: \(took.dropFirst().map { Int($0) }) ms")
        equal(c.field.text, "nihao ma", "every letter")
        equal(YoumoController().menu()!.items.last?.title, "重试", "the menu")
        c.wait(2.1)
        check(!c.window.shown, "nothing said yet")
        c.hands.type("a")
        check(c.window.shown, "said beside the letters")
        c.hands.tap(delete)
        c.wait(4)
        equal(c.field.text, "nihao ma", "and none again")
        equal(c.field.marked, "", "nothing composed")
        c.hands.type(" ")
        c.up()
        equal(c.put("nihao "), "你好", "typed with again")
    },
    Case(name: "crash", ends: { code, lines, ended in
        guard code == 0, let last = lines.last, last.1.hasPrefix("crashed") else { return false }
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
        let log = c.log()
        equal(log.filter { $0.contains("faults.rs:") }.count, 2, "where, each time, in the system's log: \(log)")
        equal(log.filter { $0.hasSuffix("Failed") }.count, 1, "and why there is no engine")
        check(!log.contains { $0.contains("ni") && $0.contains("hao") }, "nothing typed")
        equal(c.put("hao "), "hao ", "letters are the program's")
        check(c.window.shown, "said beside them")
        let menu = YoumoController().menu()!
        equal(menu.items.last?.title, "重试", "the menu")
        YoumoController().chosen(menu.items.last)
        equal(c.around.quits, 1, "starts it again")
    },
    // the menu waits in vain, and the next key finds an engine that has nothing
    Case(name: "between") { c in
        c.up()
        c.hands.type("ni")
        macFaultStall(ms: 1000)
        _ = YoumoController().menu()
        c.wait(3)
        c.hands.type("hao")
        equal(c.field.text, "nihao", "every letter")
        c.hands.type(" ")
        equal(c.put("nihao "), "你好", "typed with again")
    },
    Case(name: "break") { c in
        c.up()
        // what a process says as it goes ends up in the crash report
        let said = c.data.appendingPathComponent("stderr").path
        let file = open(said, O_CREAT | O_RDWR, 0o600), was = dup(2)
        dup2(file, 2)
        c.hands.type("nihao")
        macFaultBreak()
        c.hands.type("ma")
        fflush(stderr)
        dup2(was, 2)
        equal(c.field.text, "nihaoma", "every letter")
        c.hands.type(" ")
        equal(c.put("nihao "), "你好", "typed with again")
        let told = (try? String(contentsOfFile: said, encoding: .utf8)) ?? ""
        check(told.contains("panicked at") && !told.contains("hao"), "said: \(told)")
    },
    // the process ends with an engine that ended in the middle of a word, and not as one that died
    Case(name: "exit", ends: { code, lines, _ in code == 0 && lines.last?.1 == "put ni" }) { c in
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
        c.hands.type("ni")
        YoumoController().commitComposition(c.field)
        equal(c.put("A "), "A ", "one the engine does not get either")
        equal(c.put("nihao "), "你好", "and still 中")
        c.hands.tap(Hands.none, .shift) { c.click() }
        equal(c.put("nihao "), "你好", "nor is one with a click")
        c.hands.type("ni")
        c.field.insideMarked = true
        c.hands.tap(Hands.none, .shift) { c.click() }
        equal(c.field.marked, "ni", "nor one with a click in the composition, which stays")
        c.hands.tap(escape)
    },
    Case(name: "click") { c in
        c.up()
        equal(c.put { c.hands.type("ni"); c.click() }, "ni", "a click puts it in")
        equal(c.put("hao "), "好", "and the next word is one")
    },
    // the real process that listens, with made-up words: 今天天气不错，hello world，…
    Case(name: "voice") { c in
        c.up()
        func key(down: Bool) {
            c.around.modifiers = down ? 0x80040 : 0
            let press = Press(code: 61, flags: c.around.modifiers, modifier: true, up: false, repeat: false, typed: "", plain: "", timeMs: c.around.now())
            check(!YoumoController().handle(press, client: c.field), "the key is the program's")
        }
        func tap() {
            key(down: true)
            c.wait(0.08)
            key(down: false)
        }
        c.hands.type("nihao")
        tap()
        equal(c.field.text, "nihao", "what was typed goes in first")
        c.wait(1.2)
        check(c.window.shown, "said that it listens")
        check(!c.field.marked.isEmpty, "underlined as it is said: \(c.field.marked)")
        c.wait(3.2)
        check(c.field.text.hasPrefix("nihao今天天气不错，") && c.field.marked.contains("hello w"), "\(c.field.text)|\(c.field.marked)")
        let shown = c.field.text + c.field.marked
        tap()
        check(!c.field.marked.isEmpty, "waited for")
        c.wait(1.2)
        check(c.field.marked.isEmpty && c.field.text.hasPrefix(shown), "\(c.field.text)")
        let after = c.field.text
        c.wait(1)
        equal(c.field.text, after, "over")
        check(!c.window.shown, "and the window gone")

        let held = c.put {
            key(down: true)
            c.wait(2)
            equal(c.field.text, after, "nothing before the lift")
            // the lift never comes, only the system knows
            c.around.modifiers = 0
            c.wait(1.2)
        }
        check(!held.isEmpty && "今天天气不错，hello world，".hasPrefix(held), "let go unheard of: \(held)")

        tap()
        c.wait(1.5)
        let going = c.field.text + c.field.marked, began = c.around.now()
        c.hands.tap(36)
        let ended = c.field.text
        check(c.around.now() - began >= 400 && ended.hasPrefix(going) && c.field.marked.isEmpty, "Return waits for the last words: \(ended)")
        c.wait(1)
        equal(c.field.text, ended, "and nothing comes after it")
        tap()
        c.wait(1.5)
        c.hands.shift()
        c.hands.type("nihao ")
        check(c.field.text.hasSuffix("nihao "), "a Shift tapped that waited turns to English: \(c.field.text)")
        c.hands.shift()

        c.hands.type("nihao ")
        check(c.field.text.hasSuffix("你好"), "and typing is as before")
        let first = c.field, second = FakeField()
        second.name = "second"
        tap()
        c.wait(1.5)
        YoumoController().deactivateServer(first)
        let left = first.text
        c.hands.field = second
        YoumoController().activateServer(second)
        c.wait(2)
        equal(second.text + second.marked, "", "nothing in another field")
        equal(first.text, left, "nor more in the first")
    },
    // a field that is left by the system's order: macOS tells of the first one late, and may give another client
    Case(name: "fields") { c in
        c.up()
        let first = c.field, second = FakeField()
        second.name = "second"
        c.hands.type("ni")
        c.hands.field = second
        c.hands.type("hao")
        YoumoController().commitComposition(first)
        equal(first.text, "ni", "the first has its own letters")
        equal(second.marked, "hao", "the second is typed in still")
        let again = FakeField()
        again.marked = "hao"
        YoumoController().activateServer(again)
        YoumoController().deactivateServer(again)
        c.wait(0.5)
        equal(again.text + second.text, "hao", "put in once")
        equal(again.text, "hao", "by the client there is now")
    },

    // M2
    Case(name: "methods") { c in
        c.settings(#"{"input_methods": ["engine-shuangpin", "keyboard-us"], "ShuangpinProfile": "Ziranma"}"#)
        c.up()
        equal(c.put("nihk "), "你好", "双拼")
        c.settings(#"{"input_methods": ["engine-wubi", "keyboard-us"]}"#)
        equal(c.put("ggll"), "一", "五笔 86")
        c.settings(#"{"input_methods": ["engine-wubi", "keyboard-us"], "WubiVersion": "98"}"#)
        equal(c.put("ggll "), "一", "五笔 98")
        c.settings(#"{"input_methods": ["engine-cangjie", "keyboard-us"]}"#)
        equal(c.put("onf "), "你", "仓颉")
        c.settings(pinyin(#", "AuxCode": "Ziranma""#))
        equal(c.put("zhen`jv "), "镇", "辅码")
        let menu = YoumoController().menu()!
        check(menu.items.contains { $0.title.hasPrefix("设置") }, "the menu: \(menu.items.map(\.title))")
    },
    Case(name: "learns") { c in
        // the program that ranks it is another process
        c.field.program = "com.apple.Notes"
        c.up()
        let was = c.learned(), first = c.put("yishi ")
        let word = teach(c)
        check(word != first && word.count == 2, "taught \(word), not \(first)")
        check(c.learned() != was, "kept")
        equal(c.put("yishi "), word, "it is first")
        c.wait(4)
        let lines = c.again("first")
        check(lines.contains("first \(word)"), "after a new start: \(lines)")
    },
    Case(name: "first", ends: { _, _, _ in true }) { c in
        c.up()
        say("first \(c.put("yishi "))")
    },
    teachesNothing("password", { $0.around.held = .program(bundle: $0.field.program, regular: true, front: true) }, types: false),
    teachesNothing("panel", { $0.around.held = .program(bundle: $0.field.program, regular: true, front: false) }, types: false),
    teachesNothing("helper", { $0.around.held = .program(bundle: "com.apple.WebKit.WebContent", regular: false, front: false) }, types: false),
    teachesNothing("secure-behind", { $0.around.held = .program(bundle: "com.apple.Safari", regular: true, front: false) }, types: true),
    teachesNothing("terminal", { $0.field.program = "com.apple.Terminal" }, types: true),
    teachesNothing("unknown", { $0.field.program = nil }, types: true),
    teachesNothing("asking", { $0.field.program = "com.apple.SecurityAgent" }, types: false),
    Case(name: "shortcuts") { c in
        c.settings(#"{"input_methods": ["engine-pinyin", "engine-wubi", "keyboard-us"]}"#)
        c.up()
        equal(c.put { c.hands.type("ni"); c.hands.tap(quote, [.control, .shift]) }, "ni", "Ctrl+Shift+' puts ni in")
        check(c.window.shown, "and says which")
        equal(c.put("ggll"), "一", "五笔")
        c.hands.tap(quote, [.control, .shift])
        equal(c.put("ni"), "ni", "英文")
        c.hands.tap(quote, [.control, .shift])
        equal(c.put("nihao "), "你好", "拼音")
        c.hands.tap(47, .control)
        equal(c.put(","), ",", "Ctrl+.: English marks")
        c.hands.tap(47, .control)
        equal(c.put(","), "，", "and Chinese ones")
        c.hands.tap(3, [.control, .shift])
        equal(c.put("guojia "), "國家", "Ctrl+Shift+F")
        c.hands.tap(3, [.control, .shift])
        equal(c.put("guojia "), "国家", "and back")
        c.hands.tap(space, .shift)
        equal(c.put("1"), "１", "Shift+Space: wide")
        c.hands.tap(space, .shift)
        equal(c.put("1"), "1", "narrow")
        c.hands.tap(32, [.control, .shift])
        equal(c.put("4f60 "), "你", "Ctrl+Shift+U")
        c.hands.tap(backslash, [.control, .shift])
        check(c.window.shown, "Ctrl+Shift+\\: quick input")
        equal(c.put { c.hands.type("s"); c.hands.tap(escape) }, "", "which Esc leaves")
        c.hands.type("ni")
        c.hands.tap(forward, .shift)
        equal(c.field.marked, "ni", "Shift+Delete forgets, and stays")
        c.hands.tap(escape)
        check(c.hands.tap(forward, .shift), "with nothing composed it is the program's")
        c.settings(#"{"Prediction": true}"#)
        c.hands.type("nihao ")
        check(c.window.shown, "words that may follow")
        c.hands.tap(Hands.none, [.control, .option, .shift])
        check(c.window.shown, "Option held for a shortcut leaves them")
        c.hands.tap(Hands.none, [.control, .option], firstUp: true)
        check(c.window.shown, "and let go after the Ctrl")
        c.hands.tap(Hands.none, .option)
        check(!c.window.shown, "alone it goes to the program's menu")
    },
    Case(name: "layouts") { c in
        c.up()
        for (id, sentence) in [("French", "qiaozhuangwei"), ("German", "zhiyizhongyao"), ("Dvorak", "nihao"), ("DVORAK-QWERTYCMD", "nihao")] {
            c.hands.layout = Layout("US")
            let want = c.put(sentence + " ")
            c.hands.layout = Layout(id)
            equal(c.put(sentence + " "), want, "\(id): letters")
            equal(c.put("ni,"), "你，", "\(id): a mark")
            // by the place of the key, whatever is on it
            c.hands.tap(backslash, [.control, .shift])
            check(c.window.shown, "\(id): Ctrl+Shift+\\")
            c.hands.tap(escape)
            c.wait(0.1)
            // F by its letter
            let f = c.hands.layout.key(for: "f").0
            c.hands.tap(f, [.control, .shift])
            equal(c.put("guojia "), "國家", "\(id): Ctrl+Shift+F")
            c.hands.tap(f, [.control, .shift])
            let copy = c.hands.layout.key(for: "c").0
            c.hands.type("ni")
            equal(c.put { check(c.hands.tap(copy, .command), "\(id): ⌘C is the program's") }, "ni", "\(id): and ends what is composed")
        }
        // a French digit is typed with Shift, and picks
        c.hands.layout = Layout("French")
        let second = c.put { c.hands.type("ni"); c.hands.tap(19, .shift) }
        check(second.count == 1 && second != "你", "French: Shift+é picks the second, \(second)")
    },
    Case(name: "brackets") { c in
        c.up()
        // a mark is composed until it is chosen
        equal(c.put("ni] "), "你】", "] is no page")
        equal(c.put("ni[ "), "你【", "nor [")
        let first = c.put("ni1"), next = c.put { c.hands.type("ni="); c.hands.type("1") }
        check(next != first && next.count == 1, "= is: \(first), \(next)")
    },
    Case(name: "before") { c in
        c.up()
        func after(_ text: String, _ code: String) -> String {
            c.field.name += "+"
            YoumoController().activateServer(c.field)
            c.field.text = text
            return c.put(code + " ")
        }
        for (text, code, alone, there) in [("他在银行取", "qian", "前", "钱"), ("她眼睛里都是", "lei", "类", "泪"), ("他很会打", "qiu", "求", "球")] {
            equal(after("", code), alone, "\(code) alone")
            equal(after(text, code), there, "after \(text)")
        }
        let far = String(repeating: "钱", count: 100)
        equal(after(far, "qiu"), after(String(far.suffix(64)), "qiu"), "a long text as its end")
        equal(c.field.read.map(\.length).max(), 64, "no more than 64")
    },
    // in English every letter is the program's
    Case(name: "word-once") { c in
        c.up()
        c.field.text = "abc "
        func asked(_ keys: String, _ times: Int, _ does: () -> Void = {}) {
            does()
            c.field.asked = 0
            _ = c.put(keys)
            equal(c.field.asked, times, "asked at \(keys)")
        }
        asked("ni hao ", 2)
        asked("hello world ", 2) { c.hands.shift() }
        asked("he", 1)
        asked("ni", 1) { c.hands.shift() }
    },
    // a program slow to say where the cursor is, and one slow to tell its text
    Case(name: "slow") { c in
        c.up()
        for (program, at, late, first) in [("com.microsoft.Word", 0.2, 0.0, "前"), ("com.apple.Pages", 0.0, 0.2, "钱")] {
            c.field.program = program
            c.field.text = "他在银行取"
            (c.field.lateAt, c.field.late, c.field.read, c.hands.took) = (at, late, [], [])
            let put = c.put("qian qian ")
            check(put.hasPrefix(first) && put.count == 2, "\(program): \(put)")
            check(c.hands.took.filter { $0 > 100 }.count == 1, "one key held: \(c.hands.took.map { Int($0) }) ms")
            equal(c.field.read.count, at > 0 ? 0 : 1, "its text asked for")
        }
    },
    // words the model knows, as others are never a word before, read before the cursor and never typed
    Case(name: "unread") { c in
        c.field.program = "com.apple.Notes"
        let words = ["engine-pinyin": ["琥珀", "专"], "engine-wubi": ["琥珀", "专"], "keyboard-us": ["Wilhelmina"]]
        for (method, codes) in [("engine-pinyin", ["nihao ", "yishi1", "de "]), ("engine-wubi", ["ggll", "wqvb "]), ("keyboard-us", ["hello ", "world "])] {
            let english = method == "keyboard-us"
            c.settings(#"{"input_methods": ["\#(method)", "\#(english ? "engine-pinyin" : "keyboard-us")"], "EnglishSuggest": true}"#)
            // English composes nothing by which to see that it is there
            if english { equal(c.put("a "), "a ", "English") } else { c.up() }
            for word in words[method]! {
                for text in [word, english ? "my name is \(word) " : "他说" + word] {
                    for code in codes {
                        c.field.name += "+"
                        c.field.text = text
                        // and one after another
                        _ = c.put(code)
                        _ = c.put(code)
                    }
                }
            }
        }
        check(c.field.read.count > 20, "read \(c.field.read.count) times")
        c.wait(4)
        let kept = c.kept()
        for (word, there) in [("你好", true), ("hello", true), ("琥珀", false), ("专", false), ("Wilhelmina", false)] {
            let found = kept.filter { $0.1.range(of: Data(word.utf8)) != nil }.map(\.0)
            check(found.isEmpty != there, "\(word), \(there ? "typed" : "read"), is in \(found)")
        }
    },
    Case(name: "marks") { c in
        c.up()
        func at(_ program: String, _ does: () -> Void = {}) -> String {
            c.field.program = program
            does()
            return c.put(",")
        }
        let (terminal, iterm, notes) = ("com.apple.Terminal", "com.googlecode.iterm2", "com.apple.Notes")
        func turn() { c.hands.tap(47, .control) }
        equal([at(terminal), at(iterm), at(notes)], [",", ",", "，"], "as they come")
        _ = at(terminal, turn)
        equal([at(terminal), at(iterm), at(notes)], ["，", "，", "，"], "Ctrl+. in a terminal")
        _ = at(notes, turn)
        equal([at(terminal), at(iterm), at(notes)], ["，", "，", ","], "and in another program")
        c.wait(4)
        let lines = c.again("marks-again")
        check(lines.contains("marks ，,"), "after a new start: \(lines)")
    },
    Case(name: "marks-again", ends: { _, _, _ in true }) { c in
        c.field.program = "com.apple.Notes"
        c.up()
        let notes = c.put(",")
        c.field.program = "com.apple.Terminal"
        say("marks \(c.put(","))\(notes)")
    },

    // M3
    Case(name: "looks") { c in
        // the paper's and the first candidate's colours, off the drawing
        func colours(_ dark: Bool) -> [String] {
            (YoumoController.shell.engine as! MacEngine).dark(dark: dark)
            // a word composed keeps its own
            c.hands.type("a")
            c.hands.tap(escape)
            c.hands.type("nihao")
            defer { c.hands.tap(escape) }
            let image = c.picture.image(), (first, second) = (c.laid.parts[0], c.laid.parts[1])
            // the second is not chosen, and no word is in its corner
            return [(second.left + 3, second.top + 3), (first.left + 4, (first.top + first.bottom) / 2)].map { x, y in
                var rgb = [Int](repeating: 0, count: 4)
                image.getPixel(&rgb, atX: Int(x + c.picture.start.x), y: Int(y + c.picture.start.y))
                return String(format: "%02x%02x%02x", rgb[0], rgb[1], rgb[2])
            }
        }
        c.up()
        equal(colours(false), ["eeeeee", "5e97f6"], "light")
        equal(colours(true), ["2d2d2d", "5e97f6"], "dark")
        // as the theme's own file has them
        for (theme, paper, chosen) in [("dopamine#light", "3b2a7a", "e8336d"), ("neon-cyber", "0b0f1a", "ff2bd6"), ("paper#light", "efe5cc", "a8885a")] {
            c.settings(#"{"follow_system_dark_mode": false, "normal_mode_theme": "\#(theme)"}"#)
            equal(colours(true), [paper, chosen], theme)
        }
    },
    Case(name: "lines") { c in
        c.up()
        var texts: [String] = []
        func laid(_ json: String, _ code: String = "nihao") -> MacWindow {
            c.settings("{\(json)}")
            c.hands.tap(escape)
            c.hands.type(code)
            defer { c.hands.tap(escape) }
            texts = c.picture.scene!.base.compactMap { if case let .text(t) = $0 { t.text } else { nil } }
            return c.laid
        }
        func items(_ w: MacWindow) -> [MacPart] { w.parts.filter { if case .item = $0.what { true } else { false } } }
        func high(_ w: MacWindow) -> Double { items(w)[0].bottom - items(w)[0].top }
        let plain = laid("")
        check(Set(items(plain).map(\.top)).count == 1 && items(plain).count > 3, "side by side")
        let down = items(laid(#""candidates_window_orientation": "Vertical""#))
        check(zip(down, down.dropFirst()).allSatisfy { $0.bottom <= $1.top && $0.left == $1.left }, "one under another")
        check(high(laid(#""candidates_window_font_size": 20"#)) > high(plain) * 1.2, "larger")
        check(high(laid(#""CandidateReading": "Pinyin""#)) > high(plain) * 1.2, "with readings")
        let long = laid("", String(repeating: "nihaozhongguowoai", count: 6))
        check(Set(items(long).map(\.top)).count > 3, "long ones in rows")
        check(long.items.allSatisfy { texts.contains($0.name) }, "whole")
        check((long.parts.map(\.right).max() ?? 0) <= 52 * 14 * 2, "no wider than a line is read")
    },
    Case(name: "mouse") { c in
        c.up()
        c.hands.type("nihao")
        let page = c.laid.items.map(\.name)
        c.view.click(.next)
        let second = c.laid.items.map(\.name)
        check(second != page && !second.isEmpty, "the next page: \(second)")
        c.view.click(.previous)
        equal(c.laid.items.map(\.name), page, "back")
        c.view.roll(-1)
        equal(c.laid.items.map(\.name), second, "the wheel")
        c.view.roll(1)
        c.view.roll(1)
        equal(c.laid.items.map(\.name), page, "none before the first")
        equal(c.put { c.view.click(.item(at: 1)) }, page[1], "the second")
        equal(c.put { c.hands.type("nihao"); c.view.click(.item(at: 0)); if c.window.shown { c.view.click(.item(at: 0), count: 2) } }, "你好", "once")
        // a word begun after it is learned from as after a key's
        equal([c.field.marked, c.put("nihao ")], ["", "你好"], "typed on")
    },
    Case(name: "card") { c in
        c.up()
        c.hands.type("nihao")
        c.view.click(.item(at: 0), right: true)
        check(c.laid.card && c.laid.name.contains("你好"), "a card of \(c.laid.name): \(c.laid.items.map(\.name))")
        c.hands.tap(escape)
        equal([c.window.shown, c.laid.card], [true, false], "Escape shuts it alone")
        equal(c.field.marked, "ni hao", "still composed")
        c.view.click(.item(at: 0), right: true)
        let rows = c.laid.items.map(\.name)
        guard let why = rows.firstIndex(where: { $0.contains("为什么") }) else { return check(false, "no why in \(rows)") }
        c.view.click(.item(at: UInt32(why)))
        check(c.laid.card && c.laid.items.map(\.name) != rows, "why: \(c.laid.name)")
        guard let copies = c.laid.items.map(\.name).firstIndex(where: { $0.contains("复制给开发者") }) else {
            return check(false, "no copying in \(c.laid.items.map(\.name))")
        }
        c.view.click(.item(at: UInt32(copies)))
        check(c.around.copied?.contains("你好") == true, "copied: \(c.around.copied ?? "nothing")")
        c.view.click(.item(at: 0), right: true)
        check(c.laid.card, "a card again")
        c.view.click(nil, right: true)
        equal([c.window.shown, c.laid.card], [true, false], "the other button shuts it")
        equal(c.put(" "), "你好", "and it goes in")
    },
    // the screen's corners, a second screen, and programs that tell of no place
    Case(name: "corners") { c in
        // a Dock below and a menu bar with a notch; a second screen with the Dock at its left; one with it hidden
        let main = Area(x: 0, y: 0, width: 1512, height: 982), second = Area(x: -1920, y: 200, width: 1920, height: 1080)
        let screens = [Display(area: main, room: Area(x: 0, y: 87, width: 1512, height: 862), scale: 2),
                       Display(area: second, room: Area(x: -1840, y: 200, width: 1840, height: 1055), scale: 1)]
        c.around.screens = screens
        c.up()
        for (n, screen) in (screens + [Display(area: main, scale: 2)]).enumerated() {
            c.around.screens = n == 2 ? [screen] : screens
            for a in [screen.area, screen.room] {
                for (x, y) in [(a.x, a.y), (a.x + a.width - 1, a.y), (a.x, a.y + a.height - 18), (a.x + a.width - 1, a.y + a.height - 18), (a.x + 400, a.y + 400)] {
                    c.field.caret = NSRect(x: x, y: y, width: 1, height: 18)
                    c.hands.type("nihao")
                    let own = c.window.panel!.frame
                    let of = NSRect(x: screen.room.x, y: screen.room.y, width: screen.room.width, height: screen.room.height)
                    check(of.insetBy(dx: -1, dy: -1).contains(own), "screen \(n), \(x) \(y): \(own)")
                    check(!own.insetBy(dx: 1, dy: 1).intersects(c.field.caret), "the line is seen: \(own)")
                    if of.contains(c.field.caret) {
                        let gap = max(c.field.caret.minY - own.maxY, own.minY - c.field.caret.maxY)
                        check(gap < 10 && own.minX <= x + 1 && (own.minX > x - 10 || own.maxX > of.maxX - 2), "beside it: \(gap)")
                    }
                    c.hands.tap(escape)
                }
            }
        }
        c.around.screens = screens
        c.field.caret = NSRect(x: 700, y: 500, width: 1, height: 18)
        c.hands.type("n")
        let there = c.window.panel!.frame
        c.field.caret = .zero
        c.hands.type("i")
        equal(c.window.panel!.frame.minX, there.minX, "where it was last")
        c.hands.tap(escape)
        c.field.name += "+"
        c.hands.type("ni")
        let own = c.window.panel!.frame
        check(own.minX > 60 && own.minX < 140, "at the window's corner: \(own)")
    },
    Case(name: "spoken") { c in
        c.up()
        c.said = []
        c.hands.type("nihao")
        equal(c.said.last, "1，你好", "the first")
        c.said = []
        c.hands.tap(121)
        let names = c.laid.items.map(\.name)
        equal(c.said, ["1，\(names[0])"], "the next page's")
        equal((c.view.accessibilitySelectedChildren() as? [CandidateItem])?.first?.accessibilityLabel(), names[0], "the list's")
        let item = (c.view.accessibilityChildren() as! [CandidateItem])[1]
        check(c.window.panel!.frame.contains(item.accessibilityFrame()), "in the window: \(item.accessibilityFrame())")
        _ = item.accessibilityPerformPress()
        check(c.field.marked.hasPrefix(names[1]), "pressed: \(c.field.marked)")
        c.hands.tap(escape)
        c.hands.tap(escape)
        c.hands.tap(backslash, [.control, .shift])
        c.hands.type("s")
        c.said = []
        c.hands.tap(48)
        equal(c.said, ["2，\(c.laid.items[1].name)"], "Tab in quick input")
        c.hands.tap(escape)
        c.hands.tap(escape)
        c.said = []
        c.hands.shift()
        equal(c.said, ["英"], "the mode")
    },
    Case(name: "latency") { c in
        c.up()
        let text = "jintiantianqizhenbucuo womenyiqiqugongyuanzoulu ranhouhuijiachifan mingtianhaiyaoshangban nihao xiexie zaijian "
        for _ in 0 ..< 10 { _ = c.put(text) }
        let all = c.hands.took.sorted()
        func at(_ part: Double) -> String { String(format: "%.1f", all[min(all.count - 1, Int(Double(all.count) * part))]) }
        say("latency of \(all.count) keys, the window laid out: median \(at(0.5)) ms, 99% \(at(0.99)) ms, most \(at(1)) ms")
        check(all[all.count / 2] < 20, "a key is quick")
    },
]
