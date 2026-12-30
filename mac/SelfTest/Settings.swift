import AppKit
import InputMethodKit
import WebKit

typealias Json = [String: Any]

/// The settings program's way to this process: its `ask` (desktop/settings/examples), a request a line.
final class Asks {
    private let process = Process(), to = Pipe(), from = Pipe()
    private let queue = DispatchQueue(label: "asks")
    private var rest = Data()

    init(data: String) {
        process.executableURL = URL(fileURLWithPath: arguments[3]).deletingLastPathComponent().appendingPathComponent("ask")
        process.arguments = [data]
        process.standardInput = to
        process.standardOutput = from
        try! process.run()
    }

    func close() {
        try? to.fileHandleForWriting.close()
        process.waitUntilExit()
    }

    /// `file`: the one the user picked for it.
    func ask(_ what: Json, then: @escaping (Json) -> Void) {
        queue.async { [self] in
            let line = try! JSONSerialization.data(withJSONObject: what) + Data("\n".utf8)
            to.fileHandleForWriting.write(line)
            while !rest.contains(10) {
                let some = from.fileHandleForReading.availableData
                if some.isEmpty { return then(["error": "ask ended"]) }
                rest += some
            }
            let end = rest.firstIndex(of: 10)!, answer = rest[..<end]
            rest = Data(rest[(end + 1)...])
            then(try! JSONSerialization.jsonObject(with: answer) as! Json)
        }
    }

    /// The answer, `during` done over and over until it is there.
    func ask(_ what: Json, during: () -> Void = { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.02)) }) -> Json {
        let lock = NSLock()
        var answer: Json?
        ask(what) { a in lock.withLock { answer = a } }
        while lock.withLock({ answer == nil }) { during() }
        return answer!
    }

    func ask(_ what: String, _ more: Json = [:]) -> Json { ask(more.merging(["do": what]) { $1 }) }
}

private func pick(_ title: String) {
    let menu = YoumoController().menu()!, item = menu.items.first { $0.title == title }
    check(item != nil, "\(title) in the menu: \(menu.items.map(\.title))")
    YoumoController().chosen([kIMKCommandMenuItemName: item as Any])
}

private func fault(_ answer: Json) -> String { answer["error"] as? String ?? "none" }

/// `file` with its last byte but some changed, and with its end cut off.
private func spoilt(_ file: URL, in dir: URL) -> [URL] {
    let files = FileManager.default, size = try! files.attributesOfItem(atPath: file.path)[.size] as! UInt64
    return ["changed", "cut"].map { how in
        let to = dir.appendingPathComponent("\(how).\(file.pathExtension)")
        try! files.copyItem(at: file, to: to)
        let handle = try! FileHandle(forUpdating: to)
        if how == "cut" { try! handle.truncate(atOffset: size / 2) } else {
            try! handle.seek(toOffset: size / 2)
            let was = try! handle.read(upToCount: 64)!
            try! handle.seek(toOffset: size / 2)
            handle.write(Data(was.map { ~$0 }))
        }
        try! handle.close()
        return to
    }
}

/// The pages as the window has them, in a web view on no screen, with the policy the program gives them.
final class Pages: NSObject, WKURLSchemeHandler, WKScriptMessageHandlerWithReply {
    /// What the program answers a command.
    typealias Answers = (String, Json, @escaping (Any) -> Void) -> Void
    private(set) var view: WKWebView!
    private let settings = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../desktop/settings").standardized
    private let answers: Answers
    private let policy: String

    init(_ answers: @escaping Answers) {
        self.answers = answers
        let conf = try! JSONSerialization.jsonObject(with: Data(contentsOf: settings.appendingPathComponent("tauri.conf.json"))) as! Json
        policy = ((conf["app"] as! Json)["security"] as! Json)["csp"] as! String
        super.init()
        let with = WKWebViewConfiguration()
        with.websiteDataStore = .nonPersistent()
        with.setURLSchemeHandler(self, forURLScheme: "youmo")
        with.userContentController.addScriptMessageHandler(self, contentWorld: .page, name: "program")
        // a page on no screen says it is hidden, and one that is asks for nothing by itself
        let first = """
        window.wrong = [];
        addEventListener('error', (e) => wrong.push(e.message));
        addEventListener('unhandledrejection', (e) => wrong.push(String(e.reason)));
        addEventListener('securitypolicyviolation', (e) => wrong.push(`${e.violatedDirective} ${e.blockedURI} ${e.sourceFile}:${e.lineNumber}`));
        Object.defineProperty(document, 'hidden', { get: () => false });
        const every = setInterval;
        window.setInterval = (does, ms) => every(window.polled = does, ms);
        window.__TAURI_INTERNALS__ = { invoke: (name, args) => webkit.messageHandlers.program.postMessage({ name, args: args ?? {} }).then((said) => JSON.parse(said)[0]) };
        """
        with.userContentController.addUserScript(WKUserScript(source: first, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        view = WKWebView(frame: CGRect(x: 0, y: 0, width: 980, height: 700), configuration: with)
        view.load(URLRequest(url: URL(string: "youmo://ui/index.html")!))
    }

    func webView(_: WKWebView, start task: WKURLSchemeTask) {
        let url = task.request.url!, file = settings.appendingPathComponent("ui" + url.path)
        let kinds = ["html": "text/html", "js": "text/javascript", "css": "text/css"]
        let headers = ["Content-Type": kinds[file.pathExtension] ?? "application/octet-stream", "Content-Security-Policy": policy]
        task.didReceive(HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: headers)!)
        task.didReceive((try? Data(contentsOf: file)) ?? Data())
        task.didFinish()
    }

    func webView(_: WKWebView, stop _: WKURLSchemeTask) {}

    func userContentController(_: WKUserContentController, didReceive message: WKScriptMessage, replyHandler: @escaping (Any?, String?) -> Void) {
        let said = message.body as! Json
        answers(said["name"] as! String, said["args"] as? Json ?? [:]) { answer in
            // in one order, as the page looks for a change by the text
            let text = String(decoding: try! JSONSerialization.data(withJSONObject: [answer], options: .sortedKeys), as: UTF8.self)
            DispatchQueue.main.async { replyHandler(text, nil) }
        }
    }

    func says(_ script: String) -> Any? {
        var over = false, said: Any?
        view.evaluateJavaScript(script) { value, _ in (said, over) = (value, true) }
        while !over { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
        return said
    }

    var text: String { says("document.getElementById('main')?.innerText") as? String ?? "" }

    func shows(_ text: String, _ most: Double = 10) -> Bool {
        let until = Date(timeIntervalSinceNow: most)
        while !self.text.contains(text) {
            if Date() > until { return false }
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        }
        return true
    }

    /// Into the folder of YOUMO_SHOTS, where there is one.
    func shot(_ name: String) {
        guard let dir = ProcessInfo.processInfo.environment["YOUMO_SHOTS"] else { return }
        var over = false
        view.takeSnapshot(with: nil) { image, _ in
            let bits = image?.tiffRepresentation.flatMap(NSBitmapImageRep.init(data:))
            try? bits?.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: "\(dir)/\(name).png"))
            over = true
        }
        while !over { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
    }
}

let settingsCases: [Case] = [
    // M4 1 and 2: what everybody does first
    Case(name: "importing", bare: true) { c in
        let asks = Asks(data: c.data.path), pack = URL(fileURLWithPath: arguments[4])
        defer { asks.close() }
        while fault(asks.ask("state")) != "none" { c.wait(0.1) }
        let packs = { (try? FileManager.default.contentsOfDirectory(atPath: c.data.appendingPathComponent("packs").path)) ?? [] }
        let before = packs()
        for bad in spoilt(pack, in: c.data) {
            equal(fault(asks.ask("pack.file", ["file": bad.path])), "pack.damaged", bad.lastPathComponent)
            equal(packs(), before, "nothing is left of it")
            try! FileManager.default.removeItem(at: bad)
        }
        // letters go in meanwhile, by whichever way
        var typed = "", waits: [Double] = []
        let types = {
            let letter = ["q", "w", "x"][typed.count % 3], start = Date()
            c.hands.type(letter)
            waits.append(Date().timeIntervalSince(start) * 1000)
            typed += letter
            c.wait(0.03)
        }
        let read = asks.ask(["do": "pack.file", "file": pack.path], during: types)
        equal(fault(read), "none", "the good one")
        let reading = waits.count, held = waits.filter { $0 > 100 }.count
        check(reading > 5 && held <= reading / 50, "\(reading) keys as it is read, \(held) held, at most \(Int(waits.max()!)) ms")
        waits = []
        let used = asks.ask(["do": "pack.use", "token": read["token"]!], during: types)
        equal(fault(used), "none", "in use")
        check(waits.count > 0 && waits.max()! < 450 && waits.filter { $0 > 100 }.count < 5, "\(waits.count) keys as the engine opens, at most \(Int(waits.max()!)) ms")
        let went = c.field.text + c.field.marked.filter(\.isLetter)
        check(went == typed, "typed \(typed.count), in the field \(went.count)")
        c.hands.tap(53)
        c.up()
        equal(c.put("nihao "), "你好", "and then Chinese")
        equal((try? FileManager.default.contentsOfDirectory(atPath: c.data.appendingPathComponent("run/in").path)) ?? [], [], "nothing is left on the way")
        let mark = "com.apple.metadata:com_apple_backup_excludeItem"
        check(getxattr(c.data.appendingPathComponent("packs").path, mark, nil, 0, 0, 0) > 0, "Time Machine leaves the packs out")
    },
    // M4 2 and 3
    Case(name: "backup") { c in
        c.field.program = "com.apple.Notes"
        c.up()
        let asks = Asks(data: c.data.path), dir = c.data.appendingPathComponent("picked")
        defer { asks.close() }
        try! FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let words = { (asks.ask("words", ["list": "added"])["rows"] as? [Json] ?? []).compactMap { $0["text"] as? String }.sorted() }
        let size = { (asks.ask("settings")["settings"] as? Json).flatMap { ($0["PageSize"] as? Json)?["is"] as? Int } }
        let word = teach(c), first = { let put = c.put("yishi "); c.wait(4); return put }
        // so that it is first after any word, not after itself alone
        for _ in 0 ..< 4 { equal(first(), word, "taught") }
        equal(fault(asks.ask("words.put", ["text": "幽默鱼", "pinyin": "you mo yu"])), "none", "a word")
        equal(fault(asks.ask("settings.set", ["values": ["PageSize": 7]])), "none", "a setting")
        let taught = words()
        equal(taught, ["幽默鱼"], "added")
        let file = dir.appendingPathComponent("mac.youmobackup")
        equal(fault(asks.ask("backup.export", ["file": file.path])), "none", "written")
        if let keep = ProcessInfo.processInfo.environment["YOUMO_BACKUP"] {
            try? FileManager.default.removeItem(atPath: keep)
            try! FileManager.default.copyItem(atPath: file.path, toPath: keep)
        }
        equal(fault(asks.ask("words.clear", ["all": true])), "none", "cleared")
        equal(fault(asks.ask("settings.set", ["values": ["PageSize": 5]])), "none", "another setting")
        equal(words(), [], "none left")
        check(first() != word, "none taught")
        for bad in spoilt(file, in: dir) {
            let said = fault(asks.ask("backup.file", ["file": bad.path]))
            check(said.hasPrefix("backup."), "\(bad.lastPathComponent): \(said)")
            check(words().isEmpty && size() == 5, "nothing of it went in")
        }
        let read = asks.ask("backup.file", ["file": file.path])
        equal(read["platform"] as? String, "macos", "read")
        equal(fault(asks.ask("backup.restore", ["token": read["token"] ?? 0])), "none", "restored")
        equal(words(), taught, "the words")
        equal(first(), word, "what was taught")
        equal(size(), 7, "the setting")
    },
    // what the menu asks for is where the settings program looks
    Case(name: "settings-page") { c in
        c.up()
        let at = c.data.appendingPathComponent("run/page")
        let menu = YoumoController().menu()!
        let item = menu.items.first { $0.title.contains("设置") }
        check(item != nil, "in the menu: \(menu.items.map(\.title))")
        YoumoController().chosen([kIMKCommandMenuItemName: item as Any])
        c.wait(1)
        equal(try? String(contentsOf: at, encoding: .utf8), "home", "the page")
    },
    Case(name: "add-word") { c in
        c.up()
        let asks = Asks(data: c.data.path), at = c.data.appendingPathComponent("run/page")
        defer { asks.close() }
        let typed = { asks.ask("words.typed")["text"] as? String }
        let asked = { () -> String? in
            c.wait(0.5)
            defer { try? FileManager.default.removeItem(at: at) }
            return try? String(contentsOf: at, encoding: .utf8)
        }
        let shortcut = { _ = c.hands.tap(0, [.control, .option, .shift]) }
        _ = c.put("nihao ")
        pick("加词…")
        equal(asked(), "add", "the page, from the menu")
        equal(typed(), "你好", "with what was typed")
        equal(typed(), "", "once")
        c.click()
        _ = c.put("nihao ")
        YoumoController().deactivateServer(c.field)
        c.wait(2)
        YoumoController().activateServer(c.field)
        pick("加词…")
        equal(asked(), "add", "the page, the field left and entered again")
        equal(typed(), "你好", "of the same program still")
        _ = c.put("nihao ")
        YoumoController().deactivateServer(c.field)
        c.wait(2)
        c.field.program = "com.apple.mail"
        YoumoController().activateServer(c.field)
        pick("加词…")
        equal(asked(), "add", "the page, in another program")
        equal(typed(), "", "with nothing of the one before")
        c.click()
        _ = c.put("nihao ")
        let last = c.put("hao ")
        // the settings are not started twice at once
        c.wait(2)
        shortcut()
        equal(asked(), "add", "the page, by the shortcut")
        equal(typed(), "你好" + last, "two words typed one after the other")
        // the field says the same text as before: nothing but the click tells of another place
        _ = c.put("nihao ")
        c.click()
        _ = c.put("hao ")
        shortcut()
        c.wait(0.5)
        equal(typed(), last, "one alone after a click elsewhere")
        _ = c.put("nihao ")
        c.click()
        shortcut()
        c.wait(0.5)
        equal(typed(), "", "none right after a click")
    },
    Case(name: "habits") { c in
        c.field.program = "com.apple.Notes"
        c.up()
        let first = c.put("yishi "), word = teach(c), habits = "不用我的输入习惯"
        for _ in 0 ..< 4 { _ = c.put("yishi ") }
        equal(c.put("yishi "), word, "taught")
        check(word != first, "\(word), not \(first)")
        let checked = { YoumoController().menu()!.items.first { $0.title == habits }?.state }
        equal(checked(), .off, "in the menu")
        pick(habits)
        c.wait(1)
        equal(checked(), .on, "checked")
        check(c.put("yishi ") != word, "not what was taught")
        c.wait(4)
        let kept = c.learned()
        for _ in 0 ..< 4 { c.hands.type("yishi2") }
        c.wait(4)
        check(c.learned() == kept, "and nothing learned")
        pick(habits)
        c.wait(1)
        equal(checked(), .off, "taken up again")
        equal(c.put("yishi "), word, "with what was taught")
    },
    Case(name: "pages") { c in
        c.up()
        let asks = Asks(data: c.data.path)
        defer { asks.close() }
        var enabled = false, relogin: String? = "yes", engine = true, missing = "not_installed"
        var page = "home", held: (() -> Void)?, holds = false, asked = 0, consents = 0
        var removal: [String] = [], left: String?
        let picked = c.data.appendingPathComponent("picked.youmobackup")
        let program: Pages.Answers = { name, args, then in
            switch name {
            case "system":
                let say = { then(["installed": engine, "enabled": enabled, "relogin": relogin.map { $0 as Any } ?? NSNull(), "locale": "zh-Hans-CN", "page": page, "build": "0", "diag": false, "platform": "macos", "removable": true] as Json) }
                if holds { held = say } else { say() }
            case "ask" where !engine:
                asked += 1
                if missing != "slow" { then(["error": missing]) }
            case "ask": asks.ask(args["request"] as! Json, then: then)
            case "enable":
                consents += 1
                then(false)
            case "remove":
                removal.append("words stay \(args["wordsStay"] as? Bool ?? false)")
                then(left.map { ["left": $0] } ?? ["cancelled": true])
            case "quit":
                removal.append("quit")
                then(false)
            case "file": asks.ask(["do": args["what"]!, "file": picked.path], then: then)
            default: then(false)
            }
        }
        let pages = Pages(program)
        check(pages.shows("先注销再登录"), "to log in again first: \(pages.text.prefix(200))")
        check(!pages.text.contains("启用输入法") && !pages.text.contains("系统没有问的话"), "and no way to turn it on before")
        pages.shot("relogin")
        relogin = "maybe"
        _ = pages.says("document.querySelector('[data-id=\"nav home\"]').click(), 0")
        check(pages.shows("系统没有问的话"), "how it is turned on: \(pages.text.prefix(200))")
        _ = pages.says("[...document.querySelectorAll('#main button')].find(b => b.innerText == '启用输入法').click(), 0")
        c.wait(0.7)
        equal(consents, 1, "macOS is asked")
        check(pages.text.contains("要是打字什么都不出来"), "it may be that a new login is needed")
        relogin = nil
        let foot = pages.says("document.querySelector('#toast').innerText") as? String ?? ""
        check(foot.contains("就照页面上的几步做"), "what to do about the question: \(foot)")
        pages.shot("home")
        enabled = true
        check(pages.shows("已启用"), "it finds out by itself")
        check(!pages.text.contains("系统没有问的话"), "and says no more how")
        for page in ["methods", "window", "keys", "words", "phrases", "common", "quick", "rare", "backup"] {
            _ = pages.says("document.querySelector('[data-id=\"nav \(page)\"]').click()")
            c.wait(0.7)
            let bad = pages.says("document.querySelector('#main .err')?.innerText ?? ''") as? String ?? "?"
            let wide = pages.says("document.documentElement.scrollWidth - innerWidth") as? Int ?? 1
            check(pages.text.count > 20 && bad.isEmpty && wide <= 0, "\(page): \(pages.text.count) letters, \(bad), \(wide) too wide")
            pages.shot(page)
        }
        _ = pages.says("document.querySelector('[data-id=export]').click()")
        let until = Date(timeIntervalSinceNow: 10)
        while !FileManager.default.fileExists(atPath: picked.path), Date() < until { c.wait(0.1) }
        check(FileManager.default.fileExists(atPath: picked.path), "a backup by the page")
        // WebKit styles the inside of every <select> it makes, and then holds that against the page
        let wrong = (pages.says("wrong") as? [String] ?? ["?"]).filter { !$0.hasPrefix("style-src-attr inline youmo://ui/dom.js") }
        equal(wrong, [], "nothing went wrong in a script")
        let clicks = { (what: String) in
            _ = pages.says("document.querySelector('\(what)').click(), 0")
            c.wait(0.7)
        }
        // the backup's
        clicks("dialog .first")
        clicks("[data-id=\"nav home\"]")
        clicks("[data-id=uninstall]")
        pages.shot("uninstall")
        let danger = "dialog .danger"
        clicks(danger)
        equal(removal, ["words stay true"], "no password given")
        check(pages.shows("已启用"), "and all as it was: \(pages.text.prefix(80))")
        check(pages.says("document.querySelectorAll('dialog').length") as? Int == 0, "with nothing open")
        left = "/x/Youmo"
        clicks("[data-id=uninstall]")
        clicks(danger)
        let kept = pages.says("document.querySelector('dialog')?.innerText") as? String ?? ""
        check(["已卸载", "/x/Youmo", "engine", "host-data"].allSatisfy(kept.contains), "the words kept are not to be deleted: \(kept)")
        check(!kept.contains("自己删除这个文件夹"), "nor the folder they are in")
        pages.shot("uninstall-left")
        clicks("dialog .first")
        clicks("[data-id=uninstall]")
        clicks("dialog input[type=checkbox]")
        clicks(danger)
        let told = pages.says("document.querySelector('dialog')?.innerText") as? String ?? ""
        check(told.contains("已卸载") && told.contains("/x/Youmo") && !told.contains("都删掉了"), "what is left is said: \(told)")
        clicks("dialog .first")
        equal(removal, ["words stay true", "words stay true", "quit", "words stay false", "quit"], "and it ends")
        engine = false
        let none = Pages(program)
        check(none.shows("没有装好"), "no engine: \(none.text.prefix(200))")
        none.shot("none")
        missing = "mute"
        let mute = Pages(program)
        check(mute.shows("重试"), "one that runs without an engine: \(mute.text.prefix(200))")
        (missing, asked) = ("slow", 0)
        // the timer's own time is WebKit's to stretch where nobody sees the page
        _ = mute.says("for (let i = 0; i < 8; i++) polled(); 0")
        c.wait(0.5)
        // one of each page at most, and none behind it; none of one that had no answer, till its window has the focus
        check(asked <= 3, "\(asked) asked meanwhile")
        // the page asked for as the program starts, by either way
        (engine, page) = (true, "quick")
        let current = "document.querySelector('nav [aria-current=page]')?.dataset.id"
        let first = Pages(program)
        _ = first.shows("快速输入")
        equal(first.says(current) as? String, "nav quick", "at the start")
        (page, holds) = ("home", true)
        let late = Pages(program)
        while held == nil { c.wait(0.05) }
        _ = late.says("dispatchEvent(new CustomEvent('page', { detail: 'quick' })), 0")
        c.wait(0.5)
        held!()
        c.wait(1)
        equal(late.says(current) as? String, "nav quick", "before the program has answered")
    },
]
