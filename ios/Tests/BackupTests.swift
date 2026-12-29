import XCTest
@testable import Youmo

/// 备份与恢复 on directories and settings of the tests' own, with no text pack: the files and the settings; the learning
/// with the app's own pack. The rest of it is ffi-ios' restore_door tests' and testBackup's.
final class BackupTests: XCTestCase {
    private struct Phone {
        let dir: URL
        let settings: UserDefaults

        func restores(_ launch: String = Restores.random()) throws -> Restores {
            try Restores(dir: dir, settings: settings, launch: launch, wait: 0, wantStore: {}, pack: { nil })
        }
    }

    private var home: URL!
    private var suites: [String] = []

    override func setUpWithError() throws {
        home = FileManager.default.temporaryDirectory.appendingPathComponent("backups-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    }

    override func tearDown() {
        suites.forEach { UserDefaults.standard.removePersistentDomain(forName: $0) }
        try? FileManager.default.removeItem(at: home)
    }

    private func phone(_ name: String) throws -> Phone {
        let dir = home.appendingPathComponent(name, isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        suites.append("backup-test-\(name)")
        UserDefaults.standard.removePersistentDomain(forName: "backup-test-\(name)")
        return Phone(dir: dir, settings: try XCTUnwrap(PhoneSettings(suiteName: "backup-test-\(name)")))
    }

    private func theme(_ name: String, on p: Phone, font: Data? = nil) throws {
        let dir = p.dir.appendingPathComponent("themes/\(backupThemeId(name: name))", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var text = try XCTUnwrap(builtInThemeText(id: "pixel"))
        let named = try XCTUnwrap(text.range(of: "name=\"[^\"]*\"", options: .regularExpression))
        text.replaceSubrange(named, with: "name=\"\(name)\"")
        if let font {
            let style = try XCTUnwrap(text.range(of: "<style"))
            text.replaceSubrange(style, with: "<font name=\"f\" src=\"f.ttf\"/><style")
            try font.write(to: dir.appendingPathComponent("f.ttf"))
        }
        try text.write(to: dir.appendingPathComponent("theme.xml"), atomically: true, encoding: .utf8)
    }

    /// Where the keyboard reads the base's dictionaries, on [p].
    private func dictionaries(_ p: Phone) -> URL { p.dir.appendingPathComponent(Shared.dictionariesPath, isDirectory: true) }

    /// A dictionary merged into the base, as its page does it.
    private func base(on p: Phone) throws {
        let picked = home.appendingPathComponent("专业.txt"), lines = home.appendingPathComponent("lines")
        try "你好\tni hao\n世界\tshi jie\n测试\tce shi\n".write(to: picked, atomically: true, encoding: .utf8)
        let read = basePrepare(path: picked.path, name: "专业.txt", out: lines.path, pack: nil, work: ImportWork())
        XCTAssertNil(read.refused, read.message)
        XCTAssertNil(baseImport(dir: dictionaries(p).path, lines: lines.path, name: "专业", words: read.words, pack: nil, ims: [], work: ImportWork()))
    }

    private func quickPhrases(_ p: Phone) -> QuickPhrases { QuickPhrases(host: p.dir.appendingPathComponent("host").path) }

    private func clips(_ p: Phone) -> Clips { Clips(dir: p.dir.appendingPathComponent("clipboard").path) }

    private func favorite(_ text: String, on p: Phone) throws {
        XCTAssertTrue(try clips(p).add(text: text, now: 1, limit: 10))
        _ = try clips(p).favorite(id: try XCTUnwrap(try clips(p).list(favorites: false, mask: true).first).id, now: 2)
    }

    /// What [full] backed up of the quick phrases, in their order.
    private var quickBefore: QuickPhraseList?

    /// One with something of each, and its backup.
    private func full(badTheme: Bool = false) throws -> URL {
        let p = try phone("full")
        p.settings.set(false, forKey: "Prediction")
        p.settings.set(450, forKey: "keyboard_long_press_delay")
        p.settings.set(4, forKey: "PageSize")
        // stored as numbers with a point, one of them whole
        p.settings.set(1.0, forKey: "keyboard_button_x")
        p.settings.set(0.1, forKey: "keyboard_button_y")
        p.settings.set("[\"engine-wubi\",\"keyboard-us\"]", forKey: InputMethod.listKey)
        p.settings.set("user:mint#light", forKey: ThemeStore.lightKey)
        try WordText.phrases.write("dz,1=北京\n", in: p.dir)
        let quick = quickPhrases(p)
        for key in ["gh", "addr"] {
            XCTAssertTrue(try quick.put(old: nil, phrase: QuickPhrase(key: key, content: "\(key) 的内容", note: "", folder: "", variables: false), now: 1))
        }
        try quick.setBuiltIn(name: "latex.mb", on: false)
        quickBefore = try quick.list()
        XCTAssertEqual(quickBefore?.off, ["latex.mb"])
        try favorite("公园", on: p)
        try theme("mint", on: p, font: badTheme ? Data("no font".utf8) : nil)
        try base(on: p)
        let out = home.appendingPathComponent("full.youmobackup")
        let made = try p.restores().export(to: out)
        XCTAssertFalse(made.learning, "no pack")
        XCTAssertTrue(BackupTexts.lacks(made).hasPrefix("学到的词没有带上"), BackupTexts.lacks(made))
        return out
    }

    // @Uat("ST-493")
    func testASettingTheBackupCouldNotTakeIsNamedAsItsPageDoes() {
        let lacks = ["key_lists", "scroll_lists", "dark_mode_theme"].map {
            BackupLacks(kind: .settings, why: $0 == "dark_mode_theme" ? .themeMissing : .badValue, what: $0)
        }
        XCTAssertEqual(BackupTexts.lacks(lacks, learning: true, favorites: true),
                       "设置 (长按字符)：取值太长或认不出，没有带上\n设置 (滑动列)：取值太长或认不出，没有带上")
    }

    private func checkRestored(_ p: Phone, _ line: UInt = #line) throws {
        XCTAssertEqual(p.settings.object(forKey: "Prediction") as? Bool, false, line: line)
        XCTAssertEqual(p.settings.integer(forKey: "keyboard_long_press_delay"), 450, line: line)
        XCTAssertEqual(p.settings.integer(forKey: "PageSize"), 4, line: line)
        XCTAssertEqual(p.settings.object(forKey: "keyboard_button_x") as? Double, 1, line: line)
        XCTAssertEqual(p.settings.object(forKey: "keyboard_button_y") as? Double ?? 0, 0.1, accuracy: 1e-6, "kept as an f32", line: line)
        XCTAssertEqual(InputMethod.list(p.settings.string(forKey: InputMethod.listKey)), ["engine-wubi", "keyboard-us"], line: line)
        XCTAssertEqual(try WordText.phrases.read(in: p.dir), "dz,1=北京\n", line: line)
        // back where the keyboard reads them (Shared.dictionariesDir), on
        let back = try baseDictionaries(dir: dictionaries(p).path)
        XCTAssertEqual(back.map(\.name), ["专业"], line: line)
        XCTAssertEqual(back.first?.on, true, line: line)
        XCTAssertEqual(try quickPhrases(p).list(), quickBefore, line: line)
    }

    // @Uat("PR-77", "PR-83", "QU-16")
    func testRestoredThenUndone() throws {
        let file = try full()
        let p = try phone("other")
        p.settings.set(true, forKey: "Prediction")
        p.settings.set("Low", forKey: "ModelLevel")
        try WordText.phrases.write("mine,1=我的\n", in: p.dir)
        XCTAssertTrue(try clips(p).add(text: "散步", now: 3, limit: 10))
        let quick = try quickPhrases(p).list()
        XCTAssertNotEqual(quick, quickBefore)
        let r = try p.restores()
        XCTAssertNil(r.undoInfo())

        let read = try r.inspect(file)
        XCTAssertEqual(try WordText.phrases.read(in: p.dir), "mine,1=我的\n", "asked about, not done")
        XCTAssertEqual(try r.restore(read.id), 0)
        XCTAssertNil(r.pending)
        XCTAssertTrue(r.changed)
        try checkRestored(p)
        // as ClipStore.clips takes them in
        XCTAssertTrue(clips(p).restored())
        try clips(p).takeIn()
        XCTAssertEqual(try clips(p).favorites().map(\.text), ["公园"])
        XCTAssertEqual(try clips(p).list(favorites: false, mask: true).map(\.shown), ["散步"], "最近 as it was")
        XCTAssertEqual(p.settings.string(forKey: ThemeStore.lightKey), "user:mint#light")
        let mint = try XCTUnwrap(Themes(home: p.dir.path).list().first { $0.id == "mint" })
        XCTAssertTrue(mint.drawn, "ready for the keyboard as it is placed")

        XCTAssertNotNil(r.undoInfo())
        try r.undo()
        XCTAssertNil(r.pending)
        XCTAssertEqual(p.settings.object(forKey: "Prediction") as? Bool, true)
        XCTAssertEqual(p.settings.string(forKey: "ModelLevel"), "Low")
        for key in ["keyboard_long_press_delay", InputMethod.listKey, ThemeStore.lightKey] { XCTAssertNil(p.settings.object(forKey: key), key) }
        XCTAssertEqual(try WordText.phrases.read(in: p.dir), "mine,1=我的\n")
        XCTAssertEqual(try quickPhrases(p).list(), quick)
        XCTAssertTrue(try Themes(home: p.dir.path).list().isEmpty)
        let left = (try? FileManager.default.contentsOfDirectory(atPath: dictionaries(p).path)) ?? []
        XCTAssertFalse(left.contains { $0.hasPrefix("专业") }, "\(left)")
        XCTAssertNil(r.undoInfo())
    }

    // @Uat("PR-153")
    func testTheInputMethodsInUseStay() throws {
        let file = try full()
        let p = try phone("typed")
        let mine = #"["engine-pinyin","engine-shuangpin","keyboard-us"]"#
        p.settings.set(mine, forKey: InputMethod.listKey)
        let r = try p.restores()
        func list() -> [String] { InputMethod.list(p.settings.string(forKey: InputMethod.listKey)) }
        let merged = ["engine-wubi", "keyboard-us", "engine-pinyin", "engine-shuangpin"]
        XCTAssertEqual(try r.restore(r.inspect(file).id), 0)
        XCTAssertEqual(list(), merged)
        try r.undo()
        XCTAssertEqual(p.settings.string(forKey: InputMethod.listKey), mine)
        for _ in 1...2 { XCTAssertEqual(try r.restore(r.inspect(file).id), 0) }
        XCTAssertEqual(list(), merged, "the same file again")

        let new = try phone("new")
        let again = try new.restores()
        for _ in 1...2 {
            XCTAssertEqual(try again.restore(again.inspect(file).id), 0)
            XCTAssertEqual(InputMethod.list(new.settings.string(forKey: InputMethod.listKey)), ["engine-wubi", "keyboard-us"], "拼音 as installed gave way")
        }
    }

    private func folders(_ p: Phone, _ names: [String], _ kept: [(String, String)]) throws -> Clips {
        let clips = clips(p)
        for f in names { XCTAssertEqual(try clips.newFolder(name: f, keep: nil, now: 1).said, "made") }
        for (text, folder) in kept {
            XCTAssertTrue(try clips.add(text: text, now: 1, limit: 10))
            let id = try XCTUnwrap(clips.list(favorites: false, mask: true).first { $0.shown == text }).id
            XCTAssertEqual(try clips.favoriteTo(id: id, folder: folder, now: 2), "added")
        }
        return clips
    }

    /// 收藏's folders join this phone's, once; those of a phone with nothing kept too, and a backup of none leaves them.
    // @Uat("PR-150", "PR-151")
    func testARestoresFoldersJoinThePhones() throws {
        let from = try phone("folders")
        _ = try folders(from, ["工作", "空的"], [("甲", "工作"), ("乙", "工作"), ("丙", "")])
        let file = home.appendingPathComponent("folders.youmobackup")
        _ = try from.restores().export(to: file)
        let to = try phone("joined"), clips = try folders(to, ["家", "工作"], [("甲", "家"), ("乙", "")])
        func restore(_ file: URL) throws {
            let r = try to.restores()
            _ = try r.restore(r.inspect(file).id)
            if clips.restored() { try clips.takeIn() }
        }
        for _ in 0..<2 {
            try restore(file)
            XCTAssertEqual(try clips.folders(), ["家", "工作", "空的"])
            XCTAssertEqual(try Dictionary(uniqueKeysWithValues: clips.favorites().map { ($0.text, $0.folder) }), ["甲": "家", "乙": "工作", "丙": ""])
        }

        let bare = try phone("bare")
        _ = try folders(bare, ["只有分类"], [])
        let alone = home.appendingPathComponent("bare.youmobackup")
        _ = try bare.restores().export(to: alone)
        try restore(alone)
        XCTAssertEqual(try clips.folders(), ["家", "工作", "空的", "只有分类"])
        XCTAssertEqual(try clips.favorites().count, 3)
        // a backup with none
        try restore(full())
        XCTAssertEqual(try clips.folders().count, 4)
        XCTAssertEqual(try clips.favorites().filter { !$0.folder.isEmpty }.count, 2)
    }

    // @Uat("PR-147")
    func testWhatTheBackupHasNoneOfIsClearedAndSaidAndBackWithUndo() throws {
        let a = try phone("bare")
        a.settings.set(false, forKey: "Prediction")
        let file = home.appendingPathComponent("bare.youmobackup")
        _ = try a.restores().export(to: file)
        let p = try phone("other")
        try WordText.phrases.write("mine,1=我的\n", in: p.dir)
        try WordText.commonWords.write("公司=幽默公司\n", in: p.dir)
        let writing = p.dir.appendingPathComponent("\(WordText.home)/voice/writing.txt")
        try FileManager.default.createDirectory(at: writing.deletingLastPathComponent(), withIntermediateDirectories: true)
        try "幽默=莫猴\n".write(to: writing, atomically: true, encoding: .utf8)
        let r = try p.restores()
        let read = try r.inspect(file)
        let asked = BackupTexts.confirm(read.preview)
        XCTAssertTrue(asked.contains("备份里没有、iPhone 上的会清空：自定义短语、常用词"), asked)
        _ = try r.restore(read.id)
        XCTAssertEqual(try WordText.phrases.read(in: p.dir), "")
        XCTAssertEqual(try WordText.commonWords.read(in: p.dir), "")
        XCTAssertEqual(try String(contentsOf: writing, encoding: .utf8), "幽默=莫猴\n", "no page here: only carried")
        try r.undo()
        XCTAssertEqual(try WordText.phrases.read(in: p.dir), "mine,1=我的\n")
        XCTAssertEqual(try WordText.commonWords.read(in: p.dir), "公司=幽默公司\n")
    }

    /// The keys of 乱序17 and 笔画 are apart from the 26 and the nine keys' here: a backup says so to Android, which copies them.
    // @Uat("ST-610")
    func testABackupSaysThatNoKeysWereCopied() throws {
        let p = try phone("keys")
        p.settings.set("@2\nfull/h\tset\t*\t好\nt9/2\tset\t*\t啊", forKey: "key_lists")
        p.settings.set("@1\tfirst-up\nfull/h.up\tcopy\nt9/2.up\tpaste", forKey: "key_swipes")
        let file = home.appendingPathComponent("keys.youmobackup")
        _ = try p.restores().export(to: file)
        let to = try phone("keys again"), r = try to.restores()
        let read = try r.inspect(file)
        _ = try r.restore(read.id, from: read.preview.platform)
        for key in ["key_lists", "key_swipes"] {
            let text = try XCTUnwrap(to.settings.string(forKey: key))
            for mark in ["luan17", "stroke", "stroke0"] { XCTAssertTrue(text.contains("#copied\t\(mark)\n"), "\(key): \(text)") }
            XCTAssertTrue(text.contains("full/h") && text.contains("t9/2"), text)
            XCTAssertFalse(text.contains("luan17/") || text.contains("stroke/"), text)
        }
        #if DEBUG
        // the file Android's PortableRestoreTest restores: TEST_RUNNER_YOUMO_KEEP_BACKUP=<directory>
        if let dir = ProcessInfo.processInfo.environment["YOUMO_KEEP_BACKUP"] {
            try FileManager.default.copyItem(atPath: file.path, toPath: dir + "/keys.youmobackup")
        }
        #endif
    }

    // @Uat("PR-143")
    func testWhatThisKeyboardDoesNotDoIsSaidAndKept() throws {
        let kept = [
            // marked, as Android's start leaves it
            "key_swipes": "@1\tfirst-up\n#copied\tluan17\n#copied\tstroke\n#copied\tstroke0\n"
                + "full/q.up\tselect_to_start\nfull/w.up\tselect_to_end\nfull/e.up\tswipe_select",
            "scroll_lists": "@1\nnine\tt|，\tc|undo", "two_finger_gestures": "on;up=floating;down=panel;left=none;right=none",
            "pet_actions": "@1\ntap\tselect_all", "toolbar_buttons": "undo,redo,globe,theme,|,emoji,handwriting,voice,hide",
            "space_long_press_behavior": "Voice",
        ]
        let android = home.appendingPathComponent("android", isDirectory: true), file = home.appendingPathComponent("android.youmobackup")
        try FileManager.default.createDirectory(at: android, withIntermediateDirectories: true)
        let p = try phone("commands"), r = try p.restores()
        var caps = r.caps()
        (caps.platform, caps.free) = (.android, [BackupRoom(volume: android.path, free: 1 << 40, disk: 0)])
        let settings = String(decoding: try JSONSerialization.data(withJSONObject: ["v": 1, "values": kept]), as: UTF8.self)
        let own = BackupOwn(build: 1, package: nil, created: 7, settingsJson: settings, inputMethodsJson: r.local().inputMethodsJson,
                            favorites: [], clipFolders: [], customThemes: [], android: [])
        _ = try Backups(roots: .inGroup(android), launch: "android").export(caps: caps, own: own, learning: nil, out: file.path)

        let read = try r.inspect(file)
        XCTAssertNil(r.undone(), "asked about, not done")
        _ = try r.restore(read.id, from: read.preview.platform)
        let undone = r.undone()
        XCTAssertNil(r.undone(), "said once")
        XCTAssertEqual(BackupTexts.restored(tooMany: 0, undone: undone), """
            已恢复，键盘下次打开时生效
            有 7 个命令这台手机用不了：全选、撤销、选中至文首、选中至文尾、滑选、悬浮键盘、主题按钮。都留着，换回原来的手机照常。
            """)
        // and that what 0.8.0's layouts wrote was looked for: SettingsMigration.moveLayoutGestures
        for (key, value) in kept {
            XCTAssertEqual(p.settings.string(forKey: key)?.replacingOccurrences(of: "#copied\tlayouts\n", with: ""), value, key)
        }

        // nothing set by the user: nothing is said, whatever stands at its default
        let own2 = home.appendingPathComponent("iphone.youmobackup")
        _ = try phone("plain").restores().export(to: own2)
        let mine = try r.inspect(own2)
        _ = try r.restore(mine.id, from: "android")
        XCTAssertNil(r.undone())

        let ohos = RestoredUndone(commands: ["select_all", "voice"], worksOn: "ohos")
        XCTAssertTrue(BackupTexts.restored(tooMany: 0, undone: (ohos, from: "ohos")).hasSuffix("全选、语音输入。都留着，换回原来的手机照常。"))
        let android2 = RestoredUndone(commands: ["undo"], worksOn: "android")
        XCTAssertTrue(BackupTexts.restored(tooMany: 0, undone: (android2, from: "ohos")).hasSuffix("撤销。都留着，换到能用它们的手机照常。"))
    }

    private func learned(_ p: Phone) throws -> Set<String> {
        let e = try Keyboard.onStore(data: home.appendingPathComponent("own.youmopack").path, userDir: p.dir.appendingPathComponent("engine").path,
                                     offsetMs: 0, lockWaitMs: 2000, clearing: false)
        defer { _ = try? e.close(timeoutMs: 5000) }
        return Set(try e.userWords(kind: .learned).map(\.text) + e.userWords(kind: .added).map(\.text))
    }

    /// As from the App Store, nothing imported: the words go into the backup, come back on another phone, and go again
    /// as the restore is undone. The same with an imported pack that does not open.
    func testTheLearningWithTheAppsOwnPackAlone() throws {
        let own = home.appendingPathComponent("own.youmopack")
        try TestPack.real(at: own)
        addTeardownBlock {
            Shared.testContainer = nil
            Shared.resetForTests()
        }
        for broken in [false, true] {
            let a = try phone("a\(broken)"), b = try phone("b\(broken)")
            // the pack as the app asks for it (Shared.pack)
            func on(_ p: Phone) throws -> Restores {
                Shared.testContainer = p.dir
                Shared.testBundledPack = own
                return try Restores(dir: p.dir, settings: p.settings, wait: 2000, wantStore: {})
            }
            if broken {
                for p in [a, b] { try TestPack.make(version: 99_999).write(to: p.dir.appendingPathComponent("text.youmopack")) }
            }
            let file = home.appendingPathComponent("learning-\(broken).youmobackup")
            let from = try on(a)
            if broken { XCTAssertEqual(Shared.pack, Shared.importedPack) }
            try FileManager.default.createDirectory(at: a.dir.appendingPathComponent("engine"), withIntermediateDirectories: true)
            let engine = try Keyboard.onStore(data: own.path, userDir: a.dir.appendingPathComponent("engine").path, offsetMs: 0,
                                              lockWaitMs: 2000, clearing: false)
            XCTAssertEqual(try engine.putWord(text: "莫猴键", pinyin: "", block: false), .done)
            // 莫猴 typed a character at a time, then whole: no word of the dictionary's, the user's own once committed twice
            var shown: KeyReply?
            for text in ["莫", "猴", "莫猴"] {
                if text != "猴" { shown = try "mohou".map { try engine.key(key: String($0), learning: true) }.last }
                for _ in 0..<40 where shown?.candidates.contains(text) == false { shown = try engine.key(key: "pageDown", learning: true) }
                let at = try XCTUnwrap(shown?.candidates.firstIndex(of: text), text)
                shown = try engine.pick(index: Int32(at), text: text, learning: true)
            }
            XCTAssertTrue(try engine.close(timeoutMs: 5000))
            let typed = try learned(a)
            XCTAssertTrue(typed.isSuperset(of: ["莫猴键", "莫猴"]), "\(typed)")

            let made = try from.export(to: file)
            XCTAssertTrue(made.learning)
            XCTAssertFalse(BackupTexts.lacks(made).contains("学到的词没有带上"), BackupTexts.lacks(made))

            let to = try on(b)
            let read = try to.inspect(file)
            XCTAssertTrue(read.preview.restore.contains { $0.kind == .learning })
            KeptAside.shared.found = true
            XCTAssertEqual(try to.restore(read.id), 0)
            let told = expectation(description: "after what the restore tells the pages")
            DispatchQueue.main.async { told.fulfill() }
            wait(for: [told], timeout: 5)
            XCTAssertFalse(KeptAside.shared.found, "restored: nothing more to restore")
            let waiting = b.dir.appendingPathComponent("engine/learn.restore").path
            XCTAssertEqual((try? FileManager.default.contentsOfDirectory(atPath: waiting)) ?? [], [], "merged in the app, not left to the keyboard")
            let there = try learned(b)
            XCTAssertTrue(there.isSuperset(of: ["莫猴键", "莫猴"]), "\(there)")

            // the keyboard merged it first: its note is looked at once; one that cannot be (a disk that refuses) is said
            let note = b.dir.appendingPathComponent("engine/learn.restored")
            try "9\n".write(to: note, atomically: true, encoding: .utf8)
            KeptAside.shared.found = true
            XCTAssertEqual(to.merge(), 0)
            let kept = expectation(description: "after what the look tells the pages")
            DispatchQueue.main.async { kept.fulfill() }
            wait(for: [kept], timeout: 5)
            XCTAssertTrue(KeptAside.shared.found, "the keyboard's merge is not this one's to end the notice")
            KeptAside.shared.found = false
            XCTAssertFalse(FileManager.default.fileExists(atPath: note.path))
            try FileManager.default.createDirectory(at: note, withIntermediateDirectories: false)
            XCTAssertNil(to.merge())
            XCTAssertTrue(BackupTexts.restored(tooMany: nil).contains("没能撤掉"))
            try FileManager.default.removeItem(at: note)

            XCTAssertNotNil(to.undoInfo())
            try to.undo()
            XCTAssertNil(to.pending)
            XCTAssertTrue(try learned(b).isDisjoint(with: ["莫猴键", "莫猴"]))

            // its settings not written: not over, so nothing is merged or told of till it is
            let c = try phone("c\(broken)")
            _ = try on(c)
            if broken { try TestPack.make(version: 99_999).write(to: c.dir.appendingPathComponent("text.youmopack")) }
            let settings = try XCTUnwrap(StuckSettings(suiteName: "backup-test-c\(broken)"))
            let stuck = try Restores(dir: c.dir, settings: settings, wait: 2000, wantStore: {})
            XCTAssertEqual(try stuck.restore(try stuck.inspect(file).id), 0)
            XCTAssertNotNil(stuck.pending)
            let before = c.dir.appendingPathComponent("engine/learn.restored")
            try FileManager.default.createDirectory(at: before.deletingLastPathComponent(), withIntermediateDirectories: true)
            try "9\n".write(to: before, atomically: true, encoding: .utf8)
            XCTAssertEqual(stuck.merge(), 0)
            XCTAssertTrue(FileManager.default.fileExists(atPath: before.path), "looked at before the restore was over")
            settings.stuck = false
            stuck.recover()
            XCTAssertNil(stuck.pending)
            XCTAssertEqual(stuck.merge(), 0)
            XCTAssertFalse(FileManager.default.fileExists(atPath: before.path))
            XCTAssertTrue(try learned(c).isSuperset(of: ["莫猴键", "莫猴"]))
        }
    }

    /// Settings that keep nothing for now; [synchronize] says false throughout, as a phone's.
    private final class StuckSettings: UserDefaults {
        var stuck = true
        override func set(_ value: Any?, forKey key: String) { if !stuck { super.set(value, forKey: key) } }
        override func set(_ value: Bool, forKey key: String) { if !stuck { super.set(value, forKey: key) } }
        override func set(_ value: Int, forKey key: String) { if !stuck { super.set(value, forKey: key) } }
        override func set(_ value: Double, forKey key: String) { if !stuck { super.set(value, forKey: key) } }
        override func synchronize() -> Bool {
            super.synchronize()
            return false
        }
    }

    // @Uat("PR-143")
    func testWhatThisKeyboardDoesNotDoIsSaidOfARestoreGoneOnWithInTheSameRun() throws {
        let from = try phone("theirs")
        from.settings.set("@1\ntap\tselect_all", forKey: "pet_actions")
        let file = home.appendingPathComponent("theirs.youmobackup")
        _ = try from.restores().export(to: file)
        let p = try phone("stuck")
        let settings = try XCTUnwrap(StuckSettings(suiteName: "backup-test-stuck"))
        let r = try Restores(dir: p.dir, settings: settings, wait: 0, wantStore: {}, pack: { nil })
        let read = try r.inspect(file)
        _ = try r.restore(read.id, from: "android")
        XCTAssertNotNil(r.pending)
        XCTAssertNil(r.undone(), "not over")
        settings.stuck = false
        r.recover()
        XCTAssertNil(r.pending)
        XCTAssertEqual(r.undone()?.0.commands, ["select_all"])
        try r.undo()
        XCTAssertNil(r.undone(), "an undo brings nothing")
    }

    /// The app ended right after the commit: its next start writes what was left, and it can still be undone.
    func testGoneOnWithAtTheNextStart() throws {
        let file = try full()
        let p = try phone("ended")
        let ended = try p.restores("ended")
        let read = try ended.inspect(file)
        try ended.backups.prepare(owner: read.id, local: ended.local(), extra: [])
        XCTAssertTrue(try ended.backups.commit(owner: read.id).stillPending)
        XCTAssertNil(p.settings.object(forKey: "Prediction"))

        let next = try p.restores("next")
        // a word page or the keyboard is at the learning: later, and no backup of half of it meanwhile
        let hold = try StoreHold(dir: p.dir.appendingPathComponent("engine").path, waitMs: 0)
        next.recover()
        XCTAssertEqual(next.pending?.stillPending, true)
        XCTAssertThrowsError(try next.export(to: home.appendingPathComponent("half")))
        hold.release()
        next.recover()
        XCTAssertNil(next.pending)
        try checkRestored(p)
        try next.undo()
        XCTAssertNil(p.settings.object(forKey: "Prediction"))
    }

    /// An App Group's settings on a phone: [synchronize] says false whatever was kept.
    private final class PhoneSettings: UserDefaults {
        /// what is set for it is lost
        var lost: String?
        /// set by the keyboard as a restore writes, once
        var meanwhile: (key: String, value: Any)?

        override func set(_ value: Any?, forKey key: String) { if key != lost { super.set(value, forKey: key) } }
        override func set(_ value: Bool, forKey key: String) { if key != lost { super.set(value, forKey: key) } }
        override func set(_ value: Int, forKey key: String) { if key != lost { super.set(value, forKey: key) } }
        override func set(_ value: Double, forKey key: String) { if key != lost { super.set(value, forKey: key) } }
        override func removeObject(forKey key: String) { if key != lost { super.removeObject(forKey: key) } }

        @discardableResult
        override func synchronize() -> Bool {
            super.synchronize()
            if let (key, value) = meanwhile { super.set(value, forKey: key) }
            meanwhile = nil
            return false
        }
    }

    private func onPhone(_ name: String) throws -> (Phone, PhoneSettings) {
        let p = try phone(name)
        let settings = try XCTUnwrap(PhoneSettings(suiteName: "backup-test-\(name)"))
        return (Phone(dir: p.dir, settings: settings), settings)
    }

    // @Uat("PR-154")
    func testDoneWhereThePhoneSaysTheSettingsWereNotWritten() throws {
        let file = try full()
        let (p, settings) = try onPhone("says-no")
        settings.set(true, forKey: "Prediction")
        settings.meanwhile = ("Prediction", true)
        let r = try p.restores()
        XCTAssertEqual(try r.restore(r.inspect(file).id), 0)
        XCTAssertNil(r.pending)
        try checkRestored(p)
        try r.undo()
        XCTAssertNil(r.pending)
        XCTAssertEqual(settings.object(forKey: "Prediction") as? Bool, true)
        XCTAssertNil(settings.object(forKey: InputMethod.listKey))
    }

    // @Uat("PR-154")
    func testASettingNotKeptIsNotDone() throws {
        let file = try full()
        for (key, name) in [("keyboard_long_press_delay", "lost"), (InputMethod.listKey, "lost-methods")] {
            let (p, settings) = try onPhone(name)
            settings.set(true, forKey: "Prediction")
            settings.lost = key
            let r = try p.restores()
            _ = try r.restore(r.inspect(file).id)
            XCTAssertEqual(r.pending?.stillPending, true, key)
            XCTAssertThrowsError(try r.export(to: home.appendingPathComponent("half")), key)

            settings.lost = nil
            let next = try p.restores()
            next.recover()
            XCTAssertNil(next.pending, key)
            try checkRestored(p)

            settings.lost = key
            try next.undo()
            XCTAssertEqual(next.pending?.stillPending, true, "\(key) not taken away")
            settings.lost = nil
            next.recover()
            XCTAssertNil(next.pending, key)
            XCTAssertNil(settings.object(forKey: key))
        }
    }

    /// 放弃 with a restore's settings half written.
    // @Uat("PR-154")
    func testGivenUpOnAPhone() throws {
        let file = try full()
        let (p, settings) = try onPhone("given-up")
        settings.set(true, forKey: "Prediction")
        settings.lost = InputMethod.listKey
        let r = try p.restores()
        _ = try r.restore(r.inspect(file).id)
        XCTAssertEqual(r.pending?.canAbandon, false)
        XCTAssertEqual(settings.object(forKey: "Prediction") as? Bool, false)
        // offered once three starts did not get it done
        try p.restores().recover()
        let third = try p.restores()
        third.recover()
        XCTAssertEqual(third.pending?.canAbandon, true)
        settings.lost = nil
        _ = try third.abandon()
        XCTAssertNil(third.pending)
        XCTAssertEqual(settings.object(forKey: "Prediction") as? Bool, true)
        XCTAssertNil(settings.object(forKey: "keyboard_long_press_delay"))
    }

    /// On a full phone the settings are there and their file may never be written.
    // @Uat("PR-154")
    func testWithNoRoomTheSettingsFileIsWaitedFor() throws {
        let file = try full()
        let (p, settings) = try onPhone("no-room")
        let kept = home.appendingPathComponent("settings.plist")
        try (["Prediction": true] as NSDictionary).write(to: kept)
        func on() throws -> Restores {
            try Restores(dir: p.dir, settings: settings, wait: 0, wantStore: {}, pack: { nil },
                         settingsFile: kept, settingsFileWait: 0.3, room: { 0 })
        }
        let r = try on()
        _ = try r.restore(r.inspect(file).id)
        XCTAssertEqual(r.pending?.stillPending, true)
        XCTAssertEqual(r.pending?.reason, "NoRoom")

        try write(settings, to: kept)
        let next = try on()
        next.recover()
        XCTAssertEqual(next.pending?.stillPending, true, "the input methods, not in the file yet")
        try write(settings, to: kept)
        next.recover()
        XCTAssertNil(next.pending)
        try checkRestored(p)
    }

    private func write(_ settings: UserDefaults, to file: URL) throws {
        let keys = settingKeys(engine: false) + [InputMethod.listKey]
        try (settings.dictionaryRepresentation().filter { keys.contains($0.key) } as NSDictionary).write(to: file)
    }

    /// Room again is no sign that the settings an attempt without it left behind got into the file.
    // @Uat("PR-154")
    func testSpaceFreedAndTheFileStillOld() throws {
        let file = try full()
        let (p, settings) = try onPhone("freed")
        settings.set(true, forKey: "Prediction")
        let kept = home.appendingPathComponent("settings.plist")
        try write(settings, to: kept)
        var left: Int64 = 0
        func on() throws -> Restores {
            try Restores(dir: p.dir, settings: settings, wait: 0, wantStore: {}, pack: { nil },
                         settingsFile: kept, settingsFileWait: 0.3, room: { left })
        }
        _ = try on().restore(on().inspect(file).id)
        left = 1 << 30
        // not the next attempt alone
        for n in 1...2 {
            let next = try on()
            next.recover()
            XCTAssertEqual(next.pending?.reason, "NoRoom", "attempt \(n)")
        }
        // given up: the settings from before are to be in the file too
        try write(settings, to: kept)
        let last = try on()
        _ = try last.abandon()
        XCTAssertEqual(last.pending?.abandoning, true)
        XCTAssertEqual(settings.object(forKey: "Prediction") as? Bool, true)
        for _ in 0..<2 where last.pending != nil {
            try write(settings, to: kept)
            last.recover()
        }
        XCTAssertNil(last.pending)
        XCTAssertNil(settings.object(forKey: InputMethod.listKey))
    }

    /// A phone with no settings yet has no file, and may never have one: given up, there is nothing to wait for in it.
    // @Uat("PR-154")
    func testGivenUpWithNoSettingsFile() throws {
        let file = try full()
        let (p, settings) = try onPhone("no-file")
        let kept = home.appendingPathComponent("settings.plist")
        var left: Int64 = 0
        func on() throws -> Restores {
            try Restores(dir: p.dir, settings: settings, wait: 0, wantStore: {}, pack: { nil },
                         settingsFile: kept, settingsFileWait: 0.3, room: { left })
        }
        _ = try on().restore(on().inspect(file).id)
        left = 1 << 30
        for _ in 1...2 {
            let next = try on()
            next.recover()
            XCTAssertEqual(next.pending?.reason, "NoRoom", "settings to be in it")
        }
        // there and not to be read is not none
        try Data("no plist".utf8).write(to: kept)
        let last = try on()
        _ = try last.abandon()
        XCTAssertEqual(last.pending?.abandoning, true)
        try FileManager.default.removeItem(at: kept)
        last.recover()
        XCTAssertNil(last.pending)
        XCTAssertNil(settings.object(forKey: "Prediction"))
    }

    /// One the user turns while the file is waited for is no want of room.
    func testASettingTurnedDuringTheWait() throws {
        let file = try full()
        let (p, settings) = try onPhone("turned")
        let kept = home.appendingPathComponent("settings.plist")
        let r = try Restores(dir: p.dir, settings: settings, wait: 0, wantStore: {}, pack: { nil },
                             settingsFile: kept, settingsFileWait: 6, room: { 0 })
        let read = try r.inspect(file)
        let stop = DispatchSemaphore(value: 0), stopped = expectation(description: "stopped")
        DispatchQueue.global().async {
            sleep(1)
            settings.set(true, forKey: "Prediction")
            while stop.wait(timeout: .now() + 0.2) == .timedOut { try? self.write(settings, to: kept) }
            stopped.fulfill()
        }
        _ = try r.restore(read.id)
        stop.signal()
        wait(for: [stopped], timeout: 5)
        XCTAssertNil(r.pending)
        XCTAssertEqual(settings.object(forKey: "Prediction") as? Bool, true)
        XCTAssertEqual(settings.integer(forKey: "keyboard_long_press_delay"), 450)
    }

    func testOneWaitServesBothSteps() throws {
        let file = try full()
        let (p, settings) = try onPhone("one-wait")
        let kept = home.appendingPathComponent("settings.plist")
        let r = try Restores(dir: p.dir, settings: settings, wait: 0, wantStore: {}, pack: { nil },
                             settingsFile: kept, settingsFileWait: 3, room: { 0 })
        let read = try r.inspect(file)
        // the first step's settings in the file late, the second's never
        DispatchQueue.global().asyncAfter(deadline: .now() + 2) {
            let first = settings.dictionaryRepresentation().filter { settingKeys(engine: false).contains($0.key) }
            (first as NSDictionary).write(to: kept, atomically: true)
        }
        let start = Date()
        _ = try r.restore(read.id)
        XCTAssertEqual(r.pending?.steps, ["input-methods"])
        XCTAssertLessThan(Date().timeIntervalSince(start), 4.5, "not 3 s more for the second")
    }

    func testNothingIsChangedWhileTheKeyboardHoldsTheLearning() throws {
        let file = try full()
        let p = try phone("busy")
        let r = try p.restores()
        let read = try r.inspect(file)
        let hold = try StoreHold(dir: p.dir.appendingPathComponent("engine").path, waitMs: 0)
        XCTAssertThrowsError(try r.restore(read.id)) { XCTAssertTrue(BackupTexts.failed($0).hasPrefix("键盘还在用学到的词"), "\($0)") }
        hold.release()
        XCTAssertNil(p.settings.object(forKey: "Prediction"))
        XCTAssertEqual(try WordText.phrases.read(in: p.dir), "")
        XCTAssertNil(r.undoInfo())
    }

    func testAThemeThatDoesNotOpenIsLeftOutWithTheSettingThatChoosesIt() throws {
        let file = try full(badTheme: true)
        let p = try phone("font")
        p.settings.set("pixel", forKey: ThemeStore.lightKey)
        let r = try p.restores()
        let read = try r.inspect(file)
        XCTAssertFalse(read.preview.restore.contains { $0.kind == .theme })
        let said = BackupTexts.skipped(read.preview.skip)
        XCTAssertTrue(said.contains("主题：读不出来") && said.contains("(mint)") && said.contains("1 项主题设置"), said)
        XCTAssertEqual(try r.restore(read.id), 0)
        try checkRestored(p)
        XCTAssertEqual(p.settings.string(forKey: ThemeStore.lightKey), "pixel")
        XCTAssertTrue(try Themes(home: p.dir.path).list().isEmpty)
    }

    func testTheBuildIsTheVersionCode() {
        XCTAssertEqual(Restores.build("712.0"), 712)
        XCTAssertEqual(Restores.build("712.3"), 712)
        XCTAssertEqual(Restores.build("712"), 712)
        XCTAssertEqual(Restores.build(nil), 0)
    }

    func testAnotherFileIsRefused() throws {
        let file = home.appendingPathComponent("old.zip")
        try Data("PK no backup".utf8).write(to: file)
        XCTAssertThrowsError(try phone("none").restores().inspect(file)) {
            XCTAssertTrue(BackupTexts.failed($0).contains("其他手机上 0.7.1 及以前"), "\($0)")
        }
        // the learned words' own backup is sent to its page
        for magic in ["FXLB", "FXLR"] {
            try (Data(magic.utf8) + Data([0, 0, 0, 1, 9])).write(to: file)
            XCTAssertThrowsError(try phone("none").restores().inspect(file)) {
                XCTAssertTrue(BackupTexts.failed($0).contains("导入和导出词库"), "\($0)")
            }
        }
    }

    // its way out told, not the generic one: else only clearing the clipboard ends it
    func testAClipboardThatDoesNotReadSaysTheWayOut() {
        XCTAssertTrue(BackupTexts.failed(RestoreFailure.clipboardUnread).hasPrefix("上次恢复的剪贴板收藏还没放进剪贴板"))
    }

    // the last one's favourites are taken in before this one's go over them
    // @Uat("PR-152")
    func testRestoresInARowWithNoKeyboardBetween() throws {
        let to = try phone("row"), r = try to.restores()
        for name in ["一", "二"] {
            let from = try phone("row-\(name)")
            try favorite("收藏\(name)", on: from)
            try WordText.phrases.write("mine,1=\(name)\n", in: from.dir)
            let file = home.appendingPathComponent("\(name).youmobackup")
            _ = try from.restores().export(to: file)
            XCTAssertEqual(try r.restore(try r.inspect(file).id), 0)
            XCTAssertTrue(clips(to).restored(), "not read since")
        }
        try r.undo()
        XCTAssertEqual(try WordText.phrases.read(in: to.dir), "mine,1=一\n")
        XCTAssertNil(r.undoInfo())
        try clips(to).takeIn()
        XCTAssertEqual(try clips(to).favorites().map(\.text).sorted(), ["收藏一", "收藏二"].sorted(), "kept by the undo, read since or not")
    }

    // its favourites are whole: told to clear it, the user would lose them
    // @Uat("PR-152")
    func testAClipboardOnlyBusyIsNotToBeCleared() throws {
        let file = home.appendingPathComponent("two.youmobackup")
        let from = try phone("from")
        _ = try clips(from).newFolder(name: "工作", keep: nil, now: 1)
        _ = try from.restores().export(to: file)
        let p = try phone("busy")
        let r = try p.restores()
        XCTAssertEqual(try r.restore(try r.inspect(file).id), 0)
        let dir = p.dir.appendingPathComponent("clipboard")
        let waiting = dir.appendingPathComponent("favorites-to-merge.json")
        if !FileManager.default.fileExists(atPath: waiting.path) {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            try Data(#"{"v":1,"items":[]}"#.utf8).write(to: waiting)
        }
        let lock = open(dir.appendingPathComponent(".lock").path, O_CREAT | O_RDWR, 0o600)
        XCTAssertEqual(flock(lock, LOCK_EX | LOCK_NB), 0)
        let read = try r.inspect(file)
        XCTAssertThrowsError(try r.restore(read.id)) {
            XCTAssertEqual($0 as? RestoreFailure, .clipboardBusy)
            XCTAssertFalse(BackupTexts.failed($0).contains("清空"), BackupTexts.failed($0))
        }
        XCTAssertTrue(FileManager.default.fileExists(atPath: waiting.path))
        close(lock)
        XCTAssertEqual(try r.restore(try r.inspect(file).id), 0)
        // 快速输入's lock, waited for once the learning is held: told as what it is
        let quick = p.dir.appendingPathComponent("host/data/quickphrase.d")
        try FileManager.default.createDirectory(at: quick, withIntermediateDirectories: true)
        let other = open(quick.appendingPathComponent(".lock").path, O_CREAT | O_RDWR, 0o600)
        XCTAssertEqual(flock(other, LOCK_EX | LOCK_NB), 0)
        XCTAssertThrowsError(try r.restore(try r.inspect(file).id)) { XCTAssertEqual($0 as? RestoreFailure, .clipboardBusy) }
        // the page of its own says so too, not the engine's Busy
        XCTAssertThrowsError(try quickPhrases(p).addFolder(name: "家")) {
            XCTAssertEqual(panelError($0), "正忙，过一会儿再试")
            XCTAssertEqual(LearnedWords.describe($0), "正忙，过一会儿再试")
        }
        close(other)
    }

    /// The clipboard not reading: the undo goes on, and what the restore brought waits, no later restore's to take.
    // @Uat("PR-152")
    func testAnUndoKeepsTheFavouritesOfAClipboardThatDoesNotRead() throws {
        let from = try phone("undo-from"), to = try phone("undo-to"), r = try to.restores()
        try favorite("公园", on: from)
        try WordText.phrases.write("dz,1=北京\n", in: from.dir)
        let file = home.appendingPathComponent("undo.youmobackup")
        _ = try from.restores().export(to: file)
        XCTAssertEqual(try r.restore(try r.inspect(file).id), 0)
        let dir = to.dir.appendingPathComponent("clipboard"), store = dir.appendingPathComponent("clips.json")
        try Data("{".utf8).write(to: store)
        try r.undo()
        XCTAssertNil(r.undoInfo())
        XCTAssertFalse(FileManager.default.fileExists(atPath: dir.appendingPathComponent("favorites-to-merge.json").path))
        XCTAssertThrowsError(try r.restore(try r.inspect(file).id)) { XCTAssertEqual($0 as? RestoreFailure, .clipboardUnread) }
        try FileManager.default.removeItem(at: store)
        XCTAssertNil(ClipStore.restored(clips(to)))
        XCTAssertEqual(try clips(to).favorites().map(\.text), ["公园"])
        // those that do not read themselves: said once, and nothing of clearing
        try Data("{".utf8).write(to: dir.appendingPathComponent("favorites-to-merge.json"))
        XCTAssertEqual(ClipStore.restored(clips(to)), "上次恢复的收藏读不出，没有放进来，可以把那份备份再恢复一次")
        XCTAssertNil(ClipStore.restored(clips(to)))
        XCTAssertEqual(try clips(to).favorites().map(\.text), ["公园"])
    }

    // each kind of failure in each place's words; on a full disk: LowStorageTests
    // @Uat("PR-152")
    func testOnlyAClipboardThatDoesNotReadIsToBeCleared() throws {
        let kinds: [(Error, RestoreFailure)] = [
            (TypingError.Kept(trouble: .full), .clipboardFull), (TypingError.Kept(trouble: .busy), .clipboardBusy),
            (CocoaError(.fileLocking), .clipboardBusy), (TypingError.Failed(message: "os"), .clipboardFailed),
            (TypingError.Kept(trouble: .unread), .clipboardUnread),
        ]
        for (e, why) in kinds {
            XCTAssertEqual(RestoreFailure(kept: e), why)
            XCTAssertEqual(BackupTexts.failed(why).contains("清空"), why == .clipboardUnread, BackupTexts.failed(why))
            XCTAssertEqual(ClipStore.words(e).hint.contains("清空"), why == .clipboardUnread, ClipStore.words(e).hint)
        }
        XCTAssertEqual(panelError(TypingError.Kept(trouble: .full)), "存储空间不够，腾出一些空间再试")
        // a file broken, and one the system does not give
        let p = try phone("broken"), dir = p.dir.appendingPathComponent("clipboard"), file = dir.appendingPathComponent("clips.json")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try Data("{".utf8).write(to: file)
        XCTAssertThrowsError(try clips(p).page(favorites: true, mask: true)) { XCTAssertEqual(ClipStore.trouble($0), .unread) }
        try FileManager.default.removeItem(at: file)
        try FileManager.default.createDirectory(at: file, withIntermediateDirectories: true)
        XCTAssertThrowsError(try clips(p).page(favorites: true, mask: true)) { XCTAssertEqual(ClipStore.trouble($0), .unread) }
    }

    func testASettingLeftOutIsToldByItsTitle() {
        let skip = BackupSkip(kind: .settings, reason: .settingHidden, count: 16, examples: ["enter_sends", "handwriting_open"])
        XCTAssertEqual(BackupTexts.skipped([skip]), "16 项设置：这个平台没有这一项 (回车键直接发送…)")
    }

    func testTheQuestionSaysWhatGoesWhere() {
        func item(_ kind: BackupKind, _ how: BackupHow) -> BackupRestore { BackupRestore(kind: kind, count: 1, how: how) }
        let skip = [BackupSkip(kind: .favorites, reason: .notOnThisPlatform, count: 1, examples: [])]
        let p = BackupPreview(platform: "android", version: "0.7.2", created: 0, androidSame: false,
                              restore: [item(.settings, .merge), item(.customPhrase, .replace), item(.commonWords, .clear), item(.voiceWriting, .clear),
                                        item(.learning, .merge)],
                              skip: skip)
        let said = BackupTexts.confirm(p)
        for part in ["其他手机上的幽默输入法 0.7.2", "会换成备份里的：设置、自定义短语。", "iPhone 上的会清空：常用词。", "合并：学到的词。", "有 1 项"] {
            XCTAssertTrue(said.contains(part), "\(part): \(said)")
        }
        XCTAssertEqual(BackupTexts.skipped(skip), "剪贴板收藏：这个平台没有")
        for (platform, name) in [("ios", "iPhone"), ("windows", "电脑"), ("macos", "Mac"), ("linux", "Linux 电脑")] {
            var other = p
            other.platform = platform
            XCTAssertTrue(BackupTexts.confirm(other).contains("\(name)上的幽默输入法 0.7.2"), BackupTexts.confirm(other))
        }
        XCTAssertEqual(BackupTexts.fileName(Date(timeIntervalSince1970: 0)), "youmo_1970-01-01T00-00-00Z.youmobackup")
    }
}
