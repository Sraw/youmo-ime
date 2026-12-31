import Foundation

/// A folder that stands for the disk, with the two apps where the installer (mac/Installer) puts them. The input method's
/// program is the self-test itself, so that the case runs from the file the installer replaces.
struct Disk {
    let root: URL
    var method: URL { root.appendingPathComponent("Library/Input Methods/幽默输入法.app") }
    var settings: URL { root.appendingPathComponent("Applications/幽默输入法设置.app") }
    /// The logins the input method first came in, as the installer wrote them.
    var first: String? {
        var at = [UInt8](repeating: 0, count: 24)
        let long = getxattr(method.path, "io.github.sraw.youmo.first", &at, at.count, 0, 0)
        return long < 0 ? nil : String(decoding: at.prefix(long), as: UTF8.self)
    }
    var ours: URL { root.appendingPathComponent("Library/Application Support/Youmo") }
    var program: URL { method.appendingPathComponent("Contents/MacOS/Youmo") }

    init(_ path: String) { root = URL(fileURLWithPath: path) }

    private static func lay(_ app: URL, _ build: String) {
        let files = FileManager.default, contents = app.appendingPathComponent("Contents")
        for folder in ["MacOS", "Resources"] {
            try! files.createDirectory(at: contents.appendingPathComponent(folder), withIntermediateDirectories: true)
        }
        try! files.copyItem(atPath: CommandLine.arguments[0], toPath: contents.appendingPathComponent("MacOS/Youmo").path)
        try! Data(build.utf8).write(to: contents.appendingPathComponent("Resources/build"))
        // the settings program tells the installer who is logged in
        files.createFile(atPath: contents.appendingPathComponent("MacOS/youmo-settings").path,
                         contents: Data("#!/bin/sh\n[ $1 = logins ] && case $0 in */Youmo/new/*) echo 501:\(build);; esac\n".utf8), attributes: [.posixPermissions: 0o755])
    }

    func install(_ build: String) { [method, settings].forEach { Self.lay($0, build) } }

    /// As the package lays them; `both`: the input method's too.
    func bring(_ build: String, both: Bool = true) {
        for app in both ? [method, settings] : [settings] { Self.lay(ours.appendingPathComponent("new/\(app.lastPathComponent)"), build) }
    }

    private static var scripts: URL { URL(fileURLWithPath: arguments[3]).deletingLastPathComponent().appendingPathComponent("scripts") }

    static func place(_ paths: String...) -> Int32 { ends(scripts.appendingPathComponent("place"), paths) }

    private static func ends(_ program: URL, _ arguments: [String]) -> Int32 {
        let p = Process()
        p.executableURL = program
        p.arguments = arguments
        try! p.run()
        p.waitUntilExit()
        return p.terminationStatus
    }

    /// One of the installer's scripts, as macOS runs it. `writes`: false for a disk that does not take what is written.
    func runs(_ script: String, writes: Bool = true) -> Int32 {
        var from = Self.scripts
        if !writes {
            let files = FileManager.default, real = from.appendingPathComponent("place").path
            from = root.appendingPathComponent("scripts")
            try! files.createDirectory(at: from, withIntermediateDirectories: true)
            try! files.copyItem(at: Self.scripts.appendingPathComponent(script), to: from.appendingPathComponent(script))
            let stub = "#!/bin/bash\n[ $# != 1 ] || exit 1\nexec '\(real)' \"$@\"\n"
            files.createFile(atPath: from.appendingPathComponent("place").path, contents: Data(stub.utf8), attributes: [.posixPermissions: 0o755])
        }
        return Self.ends(from.appendingPathComponent(script), ["youmo.pkg", "/Library/Application Support/Youmo/new", root.path + "/", "/"])
    }

    /// Launch Services keeps any app a program was started from.
    func forget() {
        try! FileManager.default.createDirectory(at: method, withIntermediateDirectories: true)
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister")
        p.arguments = ["-u", method.path]
        try! p.run()
        p.waitUntilExit()
    }

    static func build(_ app: URL) -> String { (try? String(contentsOf: app.appendingPathComponent("Contents/Resources/build"), encoding: .utf8)) ?? "none" }
    var builds: [String] { [method, settings].map(Self.build) }
}

private func names(_ dir: URL) -> [String] { ((try? FileManager.default.contentsOfDirectory(atPath: dir.path)) ?? []).sorted() }

/// The word taught, for whoever looks once this process has ended.
private func taught(_ data: URL) -> URL { URL(fileURLWithPath: data.path + ".word") }

private func teaches(_ c: Child) -> Disk {
    c.field.program = "com.apple.Notes"
    c.up()
    let first = c.put("yishi "), word = teach(c)
    for _ in 0 ..< 4 { _ = c.put("yishi ") }
    equal(c.put("yishi "), word, "taught")
    check(word != first, "\(word), not \(first)")
    try! Data(word.utf8).write(to: taught(c.data))
    c.field.onInsert = { say("put \($0)") }
    return Disk(arguments[5])
}

/// It left by itself with a word half typed, all of it put in, within ten seconds of `gone` said.
private func left(_ code: Int32, _ lines: [(Double, String)], _ ended: Double) -> Bool {
    guard code == 0, lines.last?.1 == "put ni", let gone = lines.first(where: { $0.1 == "gone" }) else { return false }
    say("it left after \(String(format: "%.1f", ended - gone.0)) s")
    return !lines.contains { $0.1.hasPrefix("BAD") } && ended - gone.0 < 10
}

private func knows(_ parent: Parent, _ data: URL, _ program: URL) {
    let (_, lines, _) = parent.child("first", data, program: program)
    let word = (try? String(contentsOf: taught(data), encoding: .utf8)) ?? "?"
    check(lines.contains { $0.1 == "first \(word)" }, "the next one knows \(word): \(lines.map(\.1))")
}

let installedCases: [Case] = [
    Case(name: "update", installed: true, ends: left, after: { parent, data, disk in
        equal(disk.builds, ["new", "new"], "the new ones")
        equal(disk.first, nil, "an update of one that was there needs no new login")
        knows(parent, data, disk.program)
    }) { c in
        let disk = teaches(c)
        equal(disk.builds, ["old", "old"], "before")
        // what an installer that was cut short left
        disk.bring("half")
        equal(disk.runs("preinstall"), 0, "first")
        check(!FileManager.default.fileExists(atPath: disk.ours.path), "nothing is left of one before")
        disk.bring("new")
        c.hands.type("ni")
        // macOS drops an input method whose app is gone for a moment
        let lock = NSLock()
        var over = false, looks = 0, seen: Set<String> = []
        let looker = DispatchQueue(label: "looks")
        looker.async {
            while !lock.withLock({ over }) {
                let there = access(disk.program.path, X_OK) == 0
                seen.insert(there ? Disk.build(disk.method) : "no program")
                looks += 1
            }
        }
        equal(disk.runs("postinstall"), 0, "then")
        say("gone")
        lock.withLock { over = true }
        looker.sync {}
        check(seen.isSubset(of: ["old", "new"]) && looks > 20, "\(looks) looks meanwhile found \(seen.sorted())")
        check(!FileManager.default.fileExists(atPath: disk.ours.path), "nothing is left beside them")
        equal(c.field.marked, "ni", "still being typed")
        c.wait(30)
        check(false, "it goes on")
    },
    Case(name: "update-fails", installed: true) { c in
        let disk = Disk(arguments[5])
        c.up()
        disk.bring("new")
        check(disk.runs("postinstall", writes: false) != 0, "nothing goes in that a power cut would halve")
        equal(disk.builds, ["old", "old"], "all as it was")
        // the input method cannot take its place, once the settings program has
        disk.bring("new", both: false)
        check(disk.runs("postinstall") != 0, "it says so")
        equal(disk.builds, ["old", "old"], "all as it was")
        check(!FileManager.default.fileExists(atPath: disk.ours.path), "nothing is left beside them")
        c.wait(5)
        equal(c.put("nihao "), "你好", "typed with as before")
    },
    Case(name: "install") { c in
        let whole = Disk(arguments[5] + "/whole"), half = Disk(arguments[5] + "/half")
        for disk in [whole, half] {
            try! FileManager.default.createDirectory(at: disk.settings.deletingLastPathComponent(), withIntermediateDirectories: true)
        }
        whole.bring("new")
        equal(Disk.place(whole.ours.path), 0, "written")
        check(Disk.place(whole.root.path + "/none") != 0, "what is not written is said")
        equal(whole.runs("postinstall"), 0, "where neither was")
        equal(whole.builds, ["new", "new"], "both")
        let first = whole.first
        equal(first, "501:new", "the logins it first came in")
        whole.bring("newer")
        equal(whole.runs("postinstall"), 0, "over it")
        equal(whole.first, first, "kept by the next")
        half.bring("new", both: false)
        check(half.runs("postinstall") != 0, "without the input method it says so")
        equal(half.builds, ["none", "none"], "and leaves nothing")
        for disk in [whole, half] { check(!FileManager.default.fileExists(atPath: disk.ours.path), "nothing beside them") }
    },
    // by hand, file by file, as no installer does it
    Case(name: "half-there", installed: true, ends: left) { c in
        let disk = teaches(c)
        c.hands.type("ni")
        try! FileManager.default.removeItem(at: disk.program)
        say("gone")
        c.wait(30)
        check(false, "it goes on")
    },
    Case(name: "remove", installed: true, ends: left, after: { parent, data, disk in
        let files = FileManager.default, until = Date(timeIntervalSinceNow: 20)
        while files.fileExists(atPath: data.appendingPathComponent("data.lock").path), Date() < until { usleep(100_000) }
        equal(names(data), ["engine", "host-data"], "the words alone")
        equal(names(disk.method.deletingLastPathComponent()) + names(disk.settings.deletingLastPathComponent()), [], "neither app")
        check(!files.fileExists(atPath: disk.ours.path), "nothing beside them")
        try! files.createDirectory(at: data.appendingPathComponent("packs"), withIntermediateDirectories: true)
        parent.copy(URL(fileURLWithPath: parent.pack), data.appendingPathComponent("packs/text.youmopack"))
        knows(parent, data, URL(fileURLWithPath: CommandLine.arguments[0]))
        removes(data, disk, "all").waitUntilExit()
        check(!files.fileExists(atPath: data.path), "nothing where the words go too")
    }) { c in
        let disk = teaches(c)
        _ = Asks(data: c.data.path).ask("settings.set", ["values": ["PageSize": 7]])
        check(names(c.data).contains("settings.json"), "\(names(c.data))")
        c.hands.type("ni")
        _ = removes(c.data, disk, "words")
        while FileManager.default.fileExists(atPath: disk.program.path) { c.wait(0.02) }
        say("gone")
        c.wait(30)
        check(false, "it goes on")
    },
]

/// What the settings program does once the password is given. `stay`: words, or all goes.
private func removes(_ data: URL, _ disk: Disk, _ stay: String) -> Process {
    let p = Process()
    let lent = arguments[0] == "--child" ? arguments[3] : arguments[1]
    p.executableURL = URL(fileURLWithPath: lent).deletingLastPathComponent().appendingPathComponent("ask")
    p.arguments = [data.path, "remove", disk.root.path, stay]
    p.standardOutput = FileHandle.nullDevice
    try! p.run()
    return p
}
