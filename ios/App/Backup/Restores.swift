import Foundation

/// A failure of the app's own, beside the backup crate's: thrown, nothing was changed.
enum RestoreFailure: Error {
    /// picked was a backup of the learned words alone
    case learningBackup
    /// the keyboard, or a word page, did not let go of the learning
    case keyboardBusy
    /// the learning is there and does not read: a backup without it would pass for a whole one
    case wordsUnread
    /// the engine's part of an undo wants the text pack
    case noPack
    /// an earlier restore's favourites wait to go into a clipboard that does not read
    case clipboardUnread
    /// the clipboard's lock was not come by, the clipboard being whole
    case clipboardBusy
    /// no space to take them in, or to write a lock
    case clipboardFull
    /// the clipboard did not do as asked for some other reason of the system's
    case clipboardFailed

    /// Of [e], a failure of the clipboard's or the quick phrases' files.
    init(kept e: Error) {
        switch ClipStore.trouble(e) {
        case .busy: self = .clipboardBusy
        case .full: self = .clipboardFull
        case .unread: self = .clipboardUnread
        case nil: self = .clipboardFailed
        }
    }
}

/// The app's side of 备份与恢复, as Android's PhoneBackup and Restores: what is here is told to youmo-backup, which makes
/// the file and puts a restore's in place; the settings and the engine's part are done here as it asks. All but [init]
/// on LearnedWords' queue, so no word page is at the learning meanwhile.
final class Restores {
    /// A backup read, to be confirmed.
    struct Read: Identifiable {
        let id: String
        var preview: BackupPreview
    }

    struct Exported {
        let summary: BackupSummary
        /// false: without the learned words, there being no text pack to read them with
        let learning: Bool
        /// false: without the clipboard's favourites, which did not read
        let favorites: Bool
    }

    /// The App Group's container, or a test's.
    let dir: URL
    private let settings: UserDefaults
    private let wantStore: () -> Void
    private let wait: UInt32
    private let pack: () -> URL?
    private let settingsFile: URL?
    private let settingsFileWait: TimeInterval
    private let room: () -> Int64
    /// When this turn stops waiting for [settingsFile]: one for all its steps, the keyboard kept off the learning meanwhile.
    private var fileEnd: Date?
    /// The last step's settings did not get into [settingsFile].
    private var fileLate = false
    let backups: Backups
    /// A restore or an undo committed and not over: neither can be made, nor a backup.
    private(set) var pending: BackupPending?
    /// Files or settings were put in place since last looked.
    var changed = false
    /// The last restore's settings, as its step gave them, and its backup's platform: kept till told, a restore gone on
    /// with later in this run told too. A start after it knows neither.
    private var brought: String?
    private var from: String?

    #if DEBUG
    /// How many steps from the start fail after their settings are written (`-testSettingsFail 1`: at three starts, and
    /// 放弃 is offered).
    private static var testFails = UserDefaults.standard.integer(forKey: "testSettingsFail")
    #endif

    // settings not written with less left were for want of it
    private static let noRoom = 1 << 20
    private static let restores: [BackupKind] = [
        .settings, .inputMethods, .learning, .englishBlocked, .customPhrase, .commonWords, .rareChars, .voiceWriting, .auxCode,
        .shuangpin,
        .quickPhrase, .quickPhraseState, .dictionary, .fcitxConfig, .theme, .layout, .favorites,
    ]
    /// What there is a page or a button for here: a restore of a backup without one empties it. Not 语音写法, which is only carried.
    private static let owns: [BackupKind] = [.customPhrase, .commonWords, .rareChars, .quickPhrase, .fcitxConfig]
    // in a restore's directory, and where the clipboard takes them in (youmo-kept's clips::TO_MERGE)
    private static let favoritesFile = "staging/clipboard/favorites.json", favoritesToMerge = "favorites-to-merge.json"

    /// [launch]: this process's own name, another each start. [pack]: the text pack in force. [settingsFile]: where the
    /// system keeps [settings], waited for that long in a turn where there is little [room]; nil: not looked at. Two steps
    /// come to 20 s, each written some 10 s after the last; the system leaves an app put away about 30.
    init(dir: URL, settings: UserDefaults, launch: String = Restores.random(), wait: UInt32 = Shared.appLockWaitMs,
         wantStore: @escaping () -> Void = Shared.wantStore, pack: @escaping () -> URL? = { Shared.pack },
         settingsFile: URL? = nil, settingsFileWait: TimeInterval = 22, room: (() -> Int64)? = nil) throws {
        (self.dir, self.settings, self.wait, self.wantStore, self.pack) = (dir, settings, wait, wantStore, pack)
        (self.settingsFile, self.settingsFileWait) = (settingsFile, settingsFileWait)
        self.room = room ?? { Self.roomNow(at: dir) }
        backups = try Backups(roots: .inGroup(dir), launch: launch)
    }

    static func random() -> String { UUID().uuidString.lowercased() }

    /// The version code in CFBundleVersion's "<code>.<upload>", the number Android's backups carry.
    static func build(_ bundleVersion: String?) -> Int64 {
        bundleVersion?.split(separator: ".").first.flatMap { Int64($0) } ?? 0
    }

    private var engine: URL { dir.appendingPathComponent("engine", isDirectory: true) }
    private var clips: Clips { Clips(dir: dir.appendingPathComponent("clipboard").path) }

    private func there(_ name: String) -> Bool {
        FileManager.default.fileExists(atPath: dir.appendingPathComponent(name).path)
    }

    private var free: Int64 { Self.capacity(at: dir)?.volumeAvailableCapacityForImportantUsage ?? 0 }

    private static func capacity(at dir: URL) -> URLResourceValues? {
        var dir = dir
        // a URL keeps what it read
        dir.removeAllCachedResourceValues()
        return try? dir.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey, .volumeAvailableCapacityKey])
    }

    /// What the system's own writes find: [free] counts what it would purge for the app.
    private static func roomNow(at dir: URL) -> Int64 {
        let v = capacity(at: dir)
        return min(v?.volumeAvailableCapacityForImportantUsage ?? 0, Int64(v?.volumeAvailableCapacity ?? 0))
    }

    func local() -> BackupLocal {
        let methods = settings.string(forKey: InputMethod.listKey)
        return BackupLocal(settingsJson: backupSettings(stored: SettingValues.stored(in: settings)),
                           inputMethodsJson: backupMethods(stored: methods, enabled: InputMethod.list(methods),
                                                           offered: InputMethod.all.map(\.id)))
    }

    func caps() -> BackupCaps {
        BackupCaps(platform: .ios, appVersion: readsAppVersion(), restores: Self.restores, owns: Self.owns,
                   themes: builtInThemes().map { BackupBuiltIn(id: $0.id, here: $0.id, light: $0.light, dark: $0.dark) },
                   inputMethods: InputMethod.all.map(\.id), free: [BackupRoom(volume: dir.path, free: free, disk: 0)])
    }

    // MARK: the learning

    private var usable: URL? {
        pack().flatMap { FileManager.default.fileExists(atPath: $0.path) && packGate(path: $0.path) == nil ? $0 : nil }
    }

    /// [use] on an engine of the app's on the learning, which merges a restore waiting there as it opens or is told the
    /// settings; nil without a text pack that opens.
    private func onStore<T>(_ use: (Keyboard) throws -> T) throws -> T? {
        guard let pack = usable else { return nil }
        wantStore()
        try FileManager.default.createDirectory(at: engine, withIntermediateDirectories: true)
        AddressBackups.register(learning: engine, container: dir)
        let file = Shared.stamp(pack)
        let opened: Keyboard
        do {
            opened = try Keyboard.onStore(data: pack.path, userDir: engine.path, offsetMs: Shared.offsetMs, lockWaitMs: wait,
                                         clearing: false)
        } catch TypingError.Busy {
            throw RestoreFailure.keyboardBusy
        } catch {
            if PackImport.gaveWay(pack, file) { return try onStore(use) }
            if !PackImport.opens(pack) { return nil }
            throw RestoreFailure.wordsUnread
        }
        defer {
            KeptAside.shared.ask(opened)
            if (try? opened.close(timeoutMs: 5000)) != true { _ = opened.letGo(timeoutMs: 10000) }
        }
        try opened.tellStored(in: settings)
        return try use(opened)
    }

    /// No engine on the learning while [work] puts files in place.
    private func held<T>(_ work: () throws -> T) throws -> T {
        wantStore()
        // the App Group's locks held: a process suspended with them is killed
        return try ClipStore.change {
            let hold: StoreHold
            do { hold = try StoreHold(dir: engine.path, waitMs: wait) } catch {
                if case TypingError.Kept = error { throw RestoreFailure(kept: error) }
                throw RestoreFailure.keyboardBusy
            }
            defer { hold.release() }
            return try work()
        }
    }

    /// The restored learning merged here, where there is memory for it, not in the keyboard; one the keyboard merged
    /// first is looked at too (the engine's note of it, learn.restored). How many of its imported words were let go for
    /// the keyboard's memory; nil: the disk refused that, tried again at the app's next start. Without a pack it waits
    /// for one. One not over waits for its [recover]: what it is told then says how many.
    func merge() -> UInt64? {
        guard pending == nil else { return 0 }
        let note = engine.appendingPathComponent("learn.restored").path
        let waits = !listed(engine.appendingPathComponent("learn.restore")).isEmpty
        guard waits || FileManager.default.fileExists(atPath: note) else { return 0 }
        do {
            let left = try onStore { e in Result { try e.trimRestored(userDir: engine.path) } }
            guard let left else { return 0 }
            // one the keyboard merged is no news of what this engine found
            if waits { KeptAside.shared.over() }
            do { return try left.get() } catch {
                Shared.log.error("restore: imported words past the limit stay: \(String(describing: error), privacy: .private)")
                Journal.error("restore: imported words past the limit stay", error)
                return nil
            }
        } catch {
            Shared.log.error("restore: the learning waits: \(String(describing: error), privacy: .private)")
            Journal.error("restore: the learning waits", error)
            return 0
        }
    }

    // MARK: a backup made

    /// The backup made into [out], the caller's to delete.
    func export(to out: URL, now: Date = Date()) throws -> Exported {
        try refuseWhilePending()
        let words = out.appendingPathExtension("words")
        defer { try? FileManager.default.removeItem(at: words) }
        let learning = try onStore { e -> Data in
            _ = try e.exportWords(to: words.path)
            return try Data(contentsOf: words)
        }
        let local = local()
        let favorites = try self.favorites()
        let build = Self.build(Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String)
        let own = BackupOwn(build: build, package: nil, created: Int64(now.timeIntervalSince1970 * 1000), settingsJson: local.settingsJson,
                            inputMethodsJson: local.inputMethodsJson, favorites: favorites?.all ?? [], clipFolders: favorites?.folders ?? [], customThemes: [], android: [])
        return Exported(summary: try backups.export(caps: caps(), own: own, learning: learning, out: out.path), learning: learning != nil,
                        favorites: favorites != nil)
    }

    /// nil where they do not read, which is not none.
    private func favorites() throws -> (all: [BackupFavorite], folders: [String])? {
        do {
            // a read here takes no restore's in: they would be in no backup made before the clipboard next changes
            if clips.restored() { try ClipStore.change { try clips.takeIn() } }
            let kept = try clips.forBackup()
            return (kept.all.map { BackupFavorite(text: $0.text, time: $0.time, sensitive: $0.sensitive, folder: $0.folder) }, kept.folders)
        } catch {
            let why = RestoreFailure(kept: error)
            if why == .clipboardBusy || why == .clipboardFull { throw why }
            log("favourites not read for a backup", error)
            return nil
        }
    }

    // MARK: a restore

    private func refuseWhilePending() throws {
        if committed { recover() }
        if pending != nil { throw BackupFailure.Busy }
    }

    /// [file] read and checked, with what it would do; the phone's data as it was.
    func inspect(_ file: URL) throws -> Read {
        try refuseWhilePending()
        let owner = Self.random()
        let preview: BackupPreview
        do { preview = try backups.inspect(file: file.path, caps: caps(), owner: owner) } catch BackupFailure.NotABackup
            where isLearningBackup(path: file.path) { throw RestoreFailure.learningBackup }
        var read = Read(id: owner, preview: preview)
        do { try prepareThemes(&read) } catch {
            discard(owner)
            throw error
        }
        return read
    }

    /// Each theme made ready for the keyboard where it was read to, before it is placed; one that cannot be is left out,
    /// and the settings that choose it.
    private func prepareThemes(_ read: inout Read) throws {
        guard let staged = try backups.tokenDirs(owner: read.id).first?.map({ URL(fileURLWithPath: $0) })?
            .appendingPathComponent("staging/themes", isDirectory: true), FileManager.default.fileExists(atPath: staged.path) else { return }
        var bad: [String] = [], unset: [String] = []
        for id in try FileManager.default.contentsOfDirectory(atPath: staged.path).sorted() {
            do {
                try autoreleasepool { try ThemePrep.run(staged.appendingPathComponent(id, isDirectory: true)) }
            } catch is ThemeRefused {
                unset += try backups.leaveTheme(owner: read.id, id: id)
                bad.append(id)
            }
        }
        read.preview.leave(themes: bad, settings: unset)
    }

    func discard(_ owner: String) {
        do { try backups.discard(owner: owner) } catch { log("discard", error) }
    }

    /// Thrown, nothing was changed; else it is done, or [pending] says what is left. How many imported words there was no
    /// room for.
    func restore(_ owner: String, from: String? = nil) throws -> UInt64? {
        do {
            try refuseWhilePending()
            let staged = (try backups.tokenDirs(owner: owner).first ?? nil).map {
                URL(fileURLWithPath: $0).appendingPathComponent(Self.favoritesFile)
            }
            let extra = staged.map { FileManager.default.fileExists(atPath: $0.path) } == true
                ? [BackupStep(src: Self.favoritesFile, root: "clipboard", rel: Self.favoritesToMerge)] : []
            try takeIn()
            (brought, self.from) = (nil, from)
            try committing {
                try backups.prepare(owner: owner, local: local(), extra: extra)
                return try backups.commit(owner: owner)
            }
        } catch {
            (brought, self.from) = (nil, nil)
            discard(owner)
            throw error
        }
        return merge()
    }

    /// The favourites of the last restore, which a new one's would go over. Told by its cause where they cannot be, else
    /// every restore fails alike, and of a clipboard that does not read only a clear ends it.
    private func takeIn() throws { try ofRestored { try $0.takeIn() } }

    private func ofRestored(_ work: (Clips) throws -> Void) throws {
        let clips = clips
        guard clips.restored() else { return }
        do { try ClipStore.change { try work(clips) } } catch { throw RestoreFailure(kept: error) }
    }

    /// The commands a restore now over brought that this keyboard does not do, once; nil for none.
    func undone() -> (RestoredUndone, from: String)? {
        guard pending == nil, let brought, let from else { return nil }
        (self.brought, self.from) = (nil, nil)
        let layouts = dir.appendingPathComponent("layouts", isDirectory: true).path
        let u = restoredUndone(json: brought, from: from, layouts: layouts, buttons: ToolbarWorks.names.map(\.key))
        return u.commands.isEmpty ? nil : (u, from: from)
    }

    func undoInfo() -> BackupUndoInfo? {
        pending == nil && there(".youmo-undo") ? backups.undoInfo() : nil
    }

    func undo() throws {
        try refuseWhilePending()
        // asked for now, not left half done till there is a pack
        if backups.undoInfo()?.learning == .latest, usable == nil { throw RestoreFailure.noPack }
        // the favourites it brought stay, whether or not anything read them since
        try ofRestored { try $0.keepRestored() }
        (brought, from) = (nil, nil)
        try committing { try backups.undo(owner: Self.random(), local: local()) }
    }

    /// What was given up, with what could not be put back.
    func abandon() throws -> BackupPending {
        (brought, from) = (nil, nil)
        return try committing { try backups.abandon() }
    }

    /// Thrown, nothing was changed; else [pending] is what is left.
    @discardableResult
    private func committing(_ commit: () throws -> BackupPending) throws -> BackupPending {
        let turn = RestoreTurn(
            committed: { self.committed }, held: { try self.held($0) }, begins: { try self.backups.platformStepBegins(turn: $0, step: $1) },
            write: write, revert: { try self.onStore { try $0.revertLearning() } != nil },
            done: { try self.backups.platformStepDone(turn: $0, step: $1) },
            failed: { self.backups.platformStepFailed(turn: $0, noRoom: self.fileLate || self.room() < Self.noRoom) }, recover: { self.backups.recover() }, warn: log)
        fileEnd = nil
        let p = try turn.run(before: pending, commit)
        pending = p.stillPending ? p : nil
        if p.abandoning { (brought, from) = (nil, nil) }
        changed = true
        if pending == nil { SettingsMigration.moveLayoutGestures(settings, home: dir, restored: true) }
        // a backup has the base's dictionaries without their compiled file: the keyboard has them once compiled here
        let dictionaries = dir.appendingPathComponent(Shared.dictionariesPath, isDirectory: true)
        if FileManager.default.fileExists(atPath: dictionaries.path) {
            BaseShelf.change(in: dictionaries, pack: usable?.path, nil) { _, _ in }
        }
        return p
    }

    /// Thrown where the settings do not hold what the step asks for.
    private func write(_ step: String, _ p: BackupPending) throws {
        fileLate = false
        var puts: [String: SettingValue] = [:], removes: [String] = []
        if step == "settings" {
            if from != nil { brought = p.settingsJson }
            let change = try restoredSettings(json: p.settingsJson ?? "")
            (puts, removes) = (change.puts, change.removes)
        } else if let list = try restoredMethods(json: p.inputMethodsJson ?? "") {
            puts = [InputMethod.listKey: .text(text: list)]
        } else {
            removes = [InputMethod.listKey]
        }
        let held = { (stored: (String) -> Any?) in
            removes.allSatisfy { stored($0) == nil } && puts.allSatisfy { stored($0).flatMap(SettingValues.value) == $1 }
        }
        // again where the keyboard set one of them meanwhile
        for _ in 0..<2 {
            removes.forEach(settings.removeObject)
            puts.forEach { SettingValues.put($0, $1, in: settings) }
            // Its answer is no use: on a phone it is false for any App Group, for the any-user part an app may not have
            // (iOS 26.4; a simulator lets it), and true for a value too large or a file that cannot be written.
            settings.synchronize()
            if held(settings.object) { break }
        }
        #if DEBUG
        if Self.testFails > 0 {
            Self.testFails -= 1
            throw CocoaError(.fileWriteUnknown)
        }
        #endif
        guard held(settings.object) else { throw CocoaError(.fileWriteUnknown) }
        // The system's cfprefsd has them now, which outlives this process, and writes the file up to 10 s later: waited
        // for only where that may fail, on a full phone, and after it did, till it is seen there: set again, they are
        // written again.
        guard let settingsFile, p.reason == "NoRoom" || room() < Self.noRoom else { return }
        let end = fileEnd ?? Date(timeIntervalSinceNow: settingsFileWait)
        fileEnd = end
        while !filed(removes + puts.keys, in: settingsFile) {
            guard Date() < end else {
                fileLate = true
                throw CocoaError(.fileWriteOutOfSpace)
            }
            Thread.sleep(forTimeInterval: 0.25)
        }
    }

    /// [file] has [keys] as they are set now, which one changed since the step wrote it is too.
    private func filed(_ keys: [String], in file: URL) -> Bool {
        // none till the first setting is written, and there may be only ones to take away
        let there: NSDictionary
        do { there = try NSDictionary(contentsOf: file, error: ()) } catch {
            guard (error as? CocoaError)?.code == .fileReadNoSuchFile else { return false }
            there = [:]
        }
        return keys.allSatisfy { there[$0] as? NSObject == settings.object(forKey: $0) as? NSObject }
    }

    /// The crate's `Stage::ALL`: past its steps too, one is not over.
    private static let stages: Set = ["COMMITTED.json", "DONE.json", "ROLLBACK.json", "ROLLED_BACK.json"]

    private var committed: Bool {
        let all = dir.appendingPathComponent(".youmo-restore")
        return listed(all).contains { !Self.stages.isDisjoint(with: listed(all.appendingPathComponent($0))) }
    }

    private func listed(_ dir: URL) -> [String] { (try? FileManager.default.contentsOfDirectory(atPath: dir.path)) ?? [] }

    /// At the app's start, and before anything else is done: what was committed is gone on with, what is past its days
    /// deleted.
    func recover() {
        if committed {
            // thrown, nothing is committed any more
            do { try committing { backups.recover() } } catch {
                pending = nil
                (brought, from) = (nil, nil)
                log("recover", error)
            }
        } else {
            let p = there(".youmo-restore") || there(".youmo-undo") ? backups.recover() : nil
            pending = p?.stillPending == true ? p : nil
        }
    }

    /// The learning cleared: no undo brings it back.
    func dropUndo() {
        guard there(".youmo-undo") || there(".youmo-restore") else { return }
        do { try backups.dropUndo() } catch { log("undo not dropped", error) }
    }

    /// The old files of restores given up unread.
    var kept: URL? { backups.keptAside().isEmpty ? nil : dir.appendingPathComponent(".youmo-kept", isDirectory: true) }

    func dropKept() throws { try backups.dropKept() }

    /// [kept] as a zip at [out].
    func exportKept(to out: URL) throws {
        guard let kept else { return }
        var coordination: NSError?
        var copied: Result<Void, Error>?
        // the system's zip of a directory
        NSFileCoordinator().coordinate(readingItemAt: kept, options: .forUploading, error: &coordination) { zip in
            copied = Result { try FileManager.default.copyItem(at: zip, to: out) }
        }
        guard let copied else { throw coordination ?? CocoaError(.fileReadUnknown) }
        try copied.get()
    }

    // an error's own words may hold a setting's value
    private func log(_ what: String, _ e: Error) {
        Shared.log.error("restore: \(what, privacy: .public): \(String(describing: e), privacy: .private)")
        Journal.error("restore: a part not done", e)
    }
}
