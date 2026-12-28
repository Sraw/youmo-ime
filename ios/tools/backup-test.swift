// The turn of lib/engine-rs/ffi-ohos/tests/backup.rs and engine-binding's RustBackupsTest, through Swift's binding on
// this Mac. Arguments: the sample backup, the youmo-backup command line, an empty directory (backup-test.sh).
import Foundation

let sample = CommandLine.arguments[1], cli = CommandLine.arguments[2]
let dir = URL(fileURLWithPath: CommandLine.arguments[3])
let files = FileManager.default
let empty = #"{"v":1,"values":{}}"#
let ims = #"{"v":1,"enabled":[],"offered":["pinyin","en"]}"#

func check(_ ok: Bool, _ what: @autoclosure () -> String, line: Int = #line) {
    if !ok {
        print("backup-test.swift:\(line): \(what())")
        exit(1)
    }
}

/// The same turn by the backup crate's own calls: what this binding is held to.
func again(_ platform: String, phone: URL, out: URL) throws {
    let p = try Process.run(URL(fileURLWithPath: cli), arguments: ["again", platform, sample, phone.path, out.path])
    p.waitUntilExit()
    check(p.terminationStatus == 0, "again \(platform)")
}

func roots(_ phone: URL) throws -> BackupRoots {
    func root(_ name: String) throws -> BackupRoot {
        let at = phone.appendingPathComponent(name)
        try files.createDirectory(at: at, withIntermediateDirectories: true)
        return BackupRoot(path: at.path, volume: 0)
    }
    return try BackupRoots(engine: root("engine"), hostData: root("host-data"), hostConfig: root("host-config"),
                           themes: root("themes"), layouts: root("layouts"), extra: [], volumes: [phone.path])
}

func caps(_ platform: BackupPlatform, _ phone: URL) -> BackupCaps {
    let android = platform == .android
    var owns: [BackupKind] = [.customPhrase, .commonWords, .rareChars, .voiceWriting, .quickPhrase, .fcitxConfig]
    var restores = owns
    if platform == .ios { owns.removeAll { $0 == .voiceWriting } }
    restores += [.settings, .inputMethods, .learning, .englishBlocked, .dictionary, .theme, .layout]
    if android { restores += [.favorites, .android] }
    func builtIn(_ id: String, light: Bool = true) -> BackupBuiltIn {
        BackupBuiltIn(id: id, here: id, light: light, dark: true)
    }
    let themes = [builtIn("pixel"), builtIn("material"), builtIn("amoled-black", light: false)]
    return BackupCaps(platform: platform, appVersion: "0.7.2", restores: restores, owns: owns,
                      themes: android ? themes + [builtIn("monet")] : themes, inputMethods: ["pinyin", "en"],
                      free: [BackupRoom(volume: phone.path, free: 1 << 40, disk: 0)])
}

/// The platform's steps done; its settings and input methods after them.
func finish(_ backups: Backups, _ committed: BackupPending, _ before: BackupLocal) throws -> BackupLocal {
    var pending = committed, now = before
    while let step = pending.steps.first {
        check(try backups.platformStepBegins(turn: pending.turn, step: step), step)
        switch step {
        case "settings": now.settingsJson = pending.settingsJson!
        case "input-methods": now.inputMethodsJson = pending.inputMethodsJson!
        default: break
        }
        pending = try backups.platformStepDone(turn: pending.turn, step: step)
    }
    check(!pending.stillPending, "\(pending)")
    return now
}

let platforms: [(String, BackupPlatform)] = [("android", .android), ("ios", .ios), ("ohos", .ohos)]
for (name, platform) in platforms {
    let here = dir.appendingPathComponent(name)
    try files.createDirectory(at: here, withIntermediateDirectories: false)
    let phone = here.appendingPathComponent("phone")
    let theirs = here.appendingPathComponent("theirs.zip"), ours = here.appendingPathComponent("ours.zip")
    try again(name, phone: here.appendingPathComponent("their-phone"), out: theirs)
    let before = BackupLocal(settingsJson: empty, inputMethodsJson: ims)

    let first = try Backups(roots: roots(phone), launch: "first")
    let preview = try first.inspect(file: sample, caps: caps(platform, phone), owner: "owner")
    check(preview.platform == "android" && preview.created == 7 && !preview.androidSame, "\(preview)")
    let staged = try first.tokenDirs(owner: "owner")[0]! + "/staging/clipboard/favorites.json"
    check(files.fileExists(atPath: staged) == (platform == .android), staged)
    try first.heartbeat(owner: "owner")
    try first.prepare(owner: "owner", local: before, extra: [])
    // killed here: what it answers is lost
    _ = try first.commit(owner: "owner")

    let backups = try Backups(roots: roots(phone), launch: "second")
    let pending = backups.recover()
    check(pending.stillPending && pending.steps == ["settings", "input-methods"], "\(pending)")
    let now = try finish(backups, pending, before)

    // what the engine would merge into none of its own
    let engine = phone.appendingPathComponent("engine")
    let stashes = engine.appendingPathComponent("learn.restore")
    let stash = try files.contentsOfDirectory(at: stashes, includingPropertiesForKeys: nil)[0]
    let learning = try Data(contentsOf: stash.appendingPathComponent("learning.fxlb"))
    try files.moveItem(at: stash.appendingPathComponent("words.en.blocked"),
                       to: engine.appendingPathComponent("words.en.blocked"))
    try files.removeItem(at: stashes)
    let favorites = platform == .android ? [BackupFavorite(text: "收藏", time: 1, sensitive: false, folder: "")] : []
    let own = BackupOwn(build: 1, package: nil, created: 7, settingsJson: now.settingsJson,
                        inputMethodsJson: now.inputMethodsJson, favorites: favorites, clipFolders: [], customThemes: [], android: [])
    let summary = try backups.export(caps: caps(platform, phone), own: own, learning: learning, out: ours.path)
    check(summary.lacks.isEmpty, "\(summary)")
    check(try Data(contentsOf: ours) == Data(contentsOf: theirs), "\(name): not the same backup")

    check(backups.undoInfo() != nil, "no undo")
    let undone = try finish(backups, backups.undo(owner: "undo", local: now), now)
    check(undone.settingsJson == empty && backups.undoInfo() == nil, "\(undone)")
    check(!files.fileExists(atPath: phone.path + "/host-data/pinyin/customphrase"), "not undone")
}

let bad = dir.appendingPathComponent("bad.zip")
try Data("no backup".utf8).write(to: bad)
do {
    let backups = try Backups(roots: roots(dir), launch: "launch")
    _ = try backups.inspect(file: bad.path, caps: caps(.ios, dir), owner: "owner")
    check(false, "not refused")
} catch BackupFailure.NotABackup {}
print("backup-test: ok")
