import AppKit
import CryptoKit
import OSLog

/// The machine as far as a test says it: one screen, and who has secure input on.
final class Machine: Around {
    var held = Holder.nobody
    var quits = 0
    var screens = [Display(area: Area(x: 0, y: 0, width: 1512, height: 982), scale: 2)]

    // the user's own clipboard is left alone
    private(set) var copied: String?
    override func copy(_ text: String) -> Bool {
        copied = text
        return true
    }

    override func name(_ client: Client) -> String { super.name(client) + ((client as? FakeField)?.name ?? "") }
    var click: Int64 = -1
    override func clickedAt() -> Int64 { click }
    override func wheeledAt() -> Int64 { -1 }
    var modifiers: UInt64 = 0
    override func flags() -> UInt64 { modifiers }
    override func quit() { quits += 1 }
    override func displays() -> [Display] { screens }
    override func holder() -> Holder { held }
    override func frontWindow() -> Area? { Area(x: 100, y: 90, width: 800, height: 600) }
}

/// The input method's process, as [main.swift] starts the app's.
final class Child {
    let data: URL
    let around = Machine()
    let window = CandidateWindow()
    let hands: Hands
    /// What was said to a screen reader.
    var said: [String] = []
    var view: CandidateView { window.panel!.contentView as! CandidateView }
    var picture: PictureView { window.picture!.contentView as! PictureView }
    var laid: MacWindow { view.laid! }
    var field: FakeField { hands.field }

    init(data: String, app: String) {
        self.data = URL(fileURLWithPath: data)
        window.order = { _, _ in }
        hands = Hands(FakeField(), Layout("US"))
        YoumoController.shell = Shell(around: around, window: window)
        window.say = { [unowned self] in said.append($0) }
        Host.start(YoumoController.shell, data: data, app: app)
    }

    func wait(_ seconds: Double) { RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds)) }

    func click() {
        let event = NSEvent.mouseEvent(with: .leftMouseDown, location: .zero, modifierFlags: [], timestamp: 1, windowNumber: 0, context: nil,
                                       eventNumber: 0, clickCount: 1, pressure: 1)
        check(!YoumoController().handle(event, client: field), "a click is the program's")
    }

    /// Until the engine composes what is typed in [field].
    func up(_ most: Double = 30) {
        let start = Date()
        while Date().timeIntervalSince(start) < most {
            YoumoController().activateServer(field)
            hands.type("a")
            let there = !field.marked.isEmpty
            hands.tap(51)
            if there { return hands.took.removeAll() }
            wait(0.1)
        }
        check(false, "no engine after \(most) s")
    }

    /// Typed, what went into the field.
    func put(_ type: () -> Void) -> String {
        let was = field.text
        type()
        return field.text.hasPrefix(was) ? String(field.text.dropFirst(was.count)) : field.text
    }
    /// A folder like this one's, but for what is this process's.
    func copied() -> URL {
        let files = FileManager.default, to = URL(fileURLWithPath: data.path + "2")
        try! files.createDirectory(at: to, withIntermediateDirectories: true)
        for name in try! files.contentsOfDirectory(atPath: data.path) where name != "run" {
            try! files.copyItem(at: data.appendingPathComponent(name), to: to.appendingPathComponent(name))
        }
        return to
    }

    /// What the case says in a process started anew on what this one has kept.
    func again(_ name: String) -> [String] {
        // a copy, as this engine has the folder
        let data = copied()
        defer { try? FileManager.default.removeItem(at: data) }
        let other = Process(), out = Pipe()
        other.executableURL = URL(fileURLWithPath: CommandLine.arguments[0])
        other.arguments = ["--child", name, data.path, arguments[3], arguments[4]]
        other.standardOutput = out
        try! other.run()
        let said = String(decoding: out.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        return said.split(separator: "\n").map(String.init)
    }

    /// Every file but the packs, by its place.
    func kept() -> [(String, Data)] {
        let all = FileManager.default.enumerator(atPath: data.path)!.allObjects as! [String]
        return all.filter { !$0.hasPrefix("packs") }.compactMap { name in
            (try? Data(contentsOf: data.appendingPathComponent(name))).map { (name, $0) }
        }
    }

    func put(_ text: String) -> String { put { hands.type(text) } }

    /// The candidates on show, the first one's text first.
    func candidates() -> [String] {
        let line = Spot(display: 0, left: 600, top: 900, right: 602, bottom: 936)
        guard let laid = YoumoController.shell.engine?.window(line: line, width: 3024, height: 1964, scale: 2, over: false, measure: PainterMeasure()),
              case let .scene(scene) = try? SceneBytes.read(laid.scene) else { return [] }
        let texts = scene.base.compactMap { op -> String? in if case let .text(t) = op { t.text } else { nil } }
        // each after its number
        return zip(texts, texts.dropFirst()).compactMap { number, text in Int(number.trimmingCharacters(in: ["."])) == nil ? nil : text }
    }

    /// What this process has told the system's log as an input method.
    func log() -> [String] {
        let store = try! OSLogStore(scope: .currentProcessIdentifier)
        return try! store.getEntries().compactMap { $0 as? OSLogEntryLog }.filter { $0.subsystem == Host.log }.map(\.composedMessage)
    }

    /// Every file of what is learned, by its content.
    func learned() -> [String: String] { Self.files(data.appendingPathComponent("engine")) }

    static func files(_ dir: URL) -> [String: String] {
        var all: [String: String] = [:]
        for case let file as URL in FileManager.default.enumerator(at: dir, includingPropertiesForKeys: nil)! {
            guard let content = try? Data(contentsOf: file) else { continue }
            all[file.lastPathComponent] = SHA256.hash(data: content).map { String(format: "%02x", $0) }.joined()
        }
        return all
    }

    /// settings.json, as the settings program would write it.
    func settings(_ json: String) {
        try! Data(json.utf8).write(to: data.appendingPathComponent("settings.json"))
        // looked at every three seconds while nobody types
        wait(4)
    }
}

/// Starts the cases, each on a copy of a folder with the pack in it.
final class Parent {
    // a socket's path has 104 bytes, and macOS's own temporary folder half of them
    private let root = URL(fileURLWithPath: "/tmp/youmo-\(getpid())")
    let pack: String
    private let app: String

    init(pack: String, app: String) {
        (self.pack, self.app) = (pack, app)
    }

    /// Its exit code, what it said and when, and when it ended.
    func child(_ name: String, _ data: URL, program: URL? = nil) -> (Int32, [(Double, String)], Double) {
        let p = Process(), out = Pipe(), lock = NSLock(), start = Date()
        p.executableURL = program ?? URL(fileURLWithPath: CommandLine.arguments[0])
        p.arguments = ["--child", name, data.path, app, pack, disk(data).root.path]
        p.standardOutput = out
        var lines: [(Double, String)] = [], rest = ""
        let over = DispatchSemaphore(value: 0)
        out.fileHandleForReading.readabilityHandler = { h in
            let some = h.availableData
            if some.isEmpty {
                h.readabilityHandler = nil
                _ = over.signal()
                return
            }
            lock.withLock {
                rest += String(decoding: some, as: UTF8.self)
                let parts = rest.components(separatedBy: "\n")
                rest = parts.last!
                lines += parts.dropLast().map { (Date().timeIntervalSince(start), $0) }
            }
        }
        try! p.run()
        let late = DispatchWorkItem { p.terminate() }
        DispatchQueue.global().asyncAfter(deadline: .now() + 180, execute: late)
        p.waitUntilExit()
        late.cancel()
        let ended = Date().timeIntervalSince(start)
        over.wait()
        return (p.terminationStatus, lock.withLock { lines }, ended)
    }

    private func disk(_ data: URL) -> Disk { Disk(data.path + ".disk") }

    func copy(_ from: URL, _ to: URL) {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/bin/cp")
        // a clone: the pack is hundreds of megabytes
        p.arguments = ["-cR", from.path, to.path]
        try! p.run()
        p.waitUntilExit()
        precondition(p.terminationStatus == 0, "not copied")
    }

    func run(_ names: [String]) -> Int32 {
        let files = FileManager.default
        defer { try? files.removeItem(at: root) }
        let first = root.appendingPathComponent("pack")
        try! files.createDirectory(at: first.appendingPathComponent("packs"), withIntermediateDirectories: true)
        copy(URL(fileURLWithPath: pack), first.appendingPathComponent("packs/text.youmopack"))
        let (code, said, took) = child("import", first)
        say("import: \(code == 0 ? "ok" : "FAILED \(said.map(\.1))"), \(Int(took)) s")
        guard code == 0 else { return 1 }
        // its sockets
        try? files.removeItem(at: first.appendingPathComponent("run"))
        var failed: [String] = []
        for one in cases where one.name != "import" && (names.isEmpty || names.contains(one.name)) {
            let data = root.appendingPathComponent(one.name)
            if one.bare { try! files.createDirectory(at: data, withIntermediateDirectories: true) } else { copy(first, data) }
            let disk = disk(data)
            if one.installed { disk.install("old") }
            let (code, lines, ended) = child(one.name, data, program: one.installed ? disk.program : nil)
            var good = one.ends.map { $0(code, lines, ended) } ?? (code == 0 && lines.last?.1 == "passed")
            wrong = 0
            one.after?(self, data, disk)
            good = good && wrong == 0
            if !good { failed.append(one.name) }
            say("\(good ? "passed" : "FAILED") \(one.name) (exit \(code), \(String(format: "%.1f", ended)) s)")
            lines.forEach { say("    \($0.1)") }
            if one.installed { disk.forget() }
            [data, disk.root].forEach { try? files.removeItem(at: $0) }
        }
        say(failed.isEmpty ? "all passed" : "failed: \(failed.joined(separator: " "))")
        return failed.isEmpty ? 0 : 1
    }
}
