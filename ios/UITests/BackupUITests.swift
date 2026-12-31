import XCTest

/// 备份与恢复, with the keyboard's own learning.
extension TypingUITests {
    private func tell(_ text: String) {
        let alert = app.alerts.staticTexts.matching(NSPredicate(format: "label BEGINSWITH %@", text)).firstMatch
        XCTAssertTrue(alert.waitForExistence(timeout: 60), "no \(text)\n\(app.debugDescription)")
        app.alerts.buttons["好"].tap()
    }

    /// Whether the word added, the phrase and the words predicted are the keyboard's at its next showing.
    private func checkTyped(_ there: Bool, _ note: String) {
        typeAgain()
        for (keys, text) in [("mohoujian", "莫猴键"), ("qzx", "一段话 1")] {
            type(keys)
            XCTAssertTrue(app.buttons["cand-0"].waitForExistence(timeout: 10), note)
            XCTAssertEqual(candidate(text).waitForExistence(timeout: there ? 5 : 1), there, "\(note): \(text)")
            for _ in keys { app.buttons["key-backspace"].tap() }
        }
    }

    private func checkPrediction(_ on: Bool, _ note: String) {
        // the home page is left at its end, 备份与恢复's
        reveal(app.descendants(matching: .any)["settings-shared"].firstMatch, up: true)
        open("settings-shared")
        let row = app.switches["setting-Prediction"].firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 5))
        XCTAssertEqual(row.value as? String, on ? "1" : "0", note)
        back()
    }

    /// An Android phone's backup with every kind of command this keyboard has not, at the text sizes on either end.
    // @Uat("PR-143")
    func testRestoredFromAndroid() {
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("uat/fixtures/backups/android-commands.youmobackup")
        launch(["-testBackup", file.path])
        for size in ["", "-text-huge"] {
            open("settings-backup")
            app.buttons["backup-import"].tap()
            XCTAssertTrue(app.staticTexts["backup-question"].waitForExistence(timeout: 30), app.debugDescription)
            app.buttons["backup-restore"].tap()
            let said = app.alerts.staticTexts.matching(NSPredicate(format: "label BEGINSWITH '已恢复'")).firstMatch
            XCTAssertTrue(said.waitForExistence(timeout: 60), app.debugDescription)
            XCTAssertTrue(said.label.contains("个命令这台手机用不了：全选、撤销、选中至文首、"), said.label)
            XCTAssertTrue(said.label.hasSuffix("都留着，换回原来的手机照常。"), said.label)
            step("47-restored-commands\(size)")
            XCTAssertTrue(app.alerts.buttons["好"].isHittable, "no room for its button")
            app.alerts.buttons["好"].tap()
            back()
        }
        step("48-text-normal")
    }

    /// Where the app writes the backup made, and whether it is here to be looked at.
    private func backupFile() -> (file: URL, here: Bool) {
        // on a phone an app writes to its own folder alone, which the Mac tells in answer to the step
        // (the run's first launch installs the app, which moves the folder)
        #if !targetEnvironment(simulator)
        start([])
        #endif
        let home = answer("app-home").map { URL(fileURLWithPath: $0).appendingPathComponent("tmp") }
        return ((home ?? FileManager.default.temporaryDirectory).appendingPathComponent("\(UUID().uuidString).youmobackup"), home == nil)
    }

    /// The share sheet up, and closed by the caller.
    private func export() {
        app.buttons["backup-export"].tap()
        XCTAssertTrue(app.otherElements["ActivityListView"].firstMatch.waitForExistence(timeout: 60), app.debugDescription)
    }

    private func closeShare() {
        let share = app.otherElements["ActivityListView"].firstMatch
        let close = app.buttons.matching(NSPredicate(format: "identifier == 'header.closeButton' OR label IN {'关闭', 'Close'}")).firstMatch
        // a tap while it still slides in is lost
        for _ in 0..<3 where share.exists {
            close.tap()
            _ = share.waitForNonExistence(timeout: 5)
        }
        XCTAssertFalse(share.exists, app.debugDescription)
    }

    /// The page as it is with no restore left to finish.
    private func checkOver(_ note: String) {
        XCTAssertTrue(app.buttons["backup-import"].waitForExistence(timeout: 5), note)
        XCTAssertTrue(app.descendants(matching: .any)["backup-busy"].firstMatch.waitForNonExistence(timeout: 60), note)
        XCTAssertTrue(app.buttons["backup-import"].label.hasPrefix("从备份恢复"), "\(note): \(app.buttons["backup-import"].label)")
        XCTAssertTrue(app.buttons["backup-export"].isEnabled, note)
        XCTAssertFalse(app.buttons["backup-abandon"].exists, note)
    }

    private func restore() {
        app.buttons["backup-import"].tap()
        XCTAssertTrue(app.staticTexts["backup-question"].waitForExistence(timeout: 30), app.debugDescription)
        app.buttons["backup-restore"].tap()
    }

    /// A restore whose settings fail again and again, given up; the next is done.
    // @Uat("PR-154")
    func testRestoreGivenUp() {
        let file = backupFile().file
        start(["-testBackup", file.path, "-testSettingsFail", "1"])
        open("settings-shared")
        turn("setting-Prediction", false)
        back()
        open("settings-backup")
        export()
        closeShare()
        back()
        reveal(app.descendants(matching: .any)["settings-shared"].firstMatch, up: true)
        open("settings-shared")
        turn("setting-Prediction", true)
        back()

        open("settings-backup")
        restore()
        tell("上次恢复还没做完")
        XCTAssertTrue(app.buttons["backup-import"].label.hasPrefix("接着做上次恢复"), app.buttons["backup-import"].label)
        XCTAssertFalse(app.buttons["backup-export"].isEnabled)
        // offered once three starts did not get it done
        for n in 2...3 {
            XCTAssertFalse(app.buttons["backup-abandon"].exists, "start \(n - 1)")
            start(["-testBackup", file.path, "-testSettingsFail", "1"])
            open("settings-backup")
        }
        XCTAssertTrue(app.buttons["backup-abandon"].waitForExistence(timeout: 15), app.debugDescription)
        app.buttons["backup-abandon"].tap()
        app.alerts.buttons["放弃"].tap()
        tell("已退回恢复前")
        checkOver("given up")
        back()
        checkPrediction(true, "given up")

        open("settings-backup")
        restore()
        tell("已恢复")
        checkOver("restored")
        back()
        checkPrediction(false, "restored")
        // nothing left for a start to go on with
        start([])
        open("settings-backup")
        checkOver("the next start")
        app.buttons["backup-undo"].tap()
        app.alerts.buttons["撤销"].tap()
        tell("已撤销")
        back()
        checkPrediction(true, "undone")
    }

    #if !targetEnvironment(simulator)
    /// The phone as it is backed up to RESTORE_FILE in the app's tmp/, for [testDeviceRestore] to put back after tests
    /// that clear the words.
    func testDeviceExport() throws {
        let name = try XCTUnwrap(ProcessInfo.processInfo.environment["RESTORE_FILE"])
        start([])
        let home = try XCTUnwrap(answer("app-home"))
        start(["-testBackup", "\(home)/tmp/\(name)"])
        open("settings-backup")
        checkOver("the start")
        export()
        closeShare()
    }

    /// A start with a restore left unfinished gets out of it by itself; RESTORE_FILE, a backup in the app's tmp/, is
    /// restored, undone and, RESTORE_KEEP set, restored for good.
    func testDeviceRestore() {
        start([])
        open("settings-backup")
        checkOver("the start")
        let env = ProcessInfo.processInfo.environment
        guard let name = env["RESTORE_FILE"], !name.isEmpty, let home = answer("app-home") else { return }
        start(["-testBackup", "\(home)/tmp/\(name)"])
        open("settings-backup")
        restore()
        tell("已恢复")
        checkOver("restored")
        app.buttons["backup-undo"].tap()
        app.alerts.buttons["撤销"].tap()
        tell("已撤销")
        checkOver("undone")
        XCTAssertFalse(app.buttons["backup-undo"].isEnabled)
        guard env["RESTORE_KEEP"] == "1" else { return }
        restore()
        tell("已恢复")
        start([])
        open("settings-backup")
        checkOver("the next start")
    }
    #endif

    /// A backup made, the phone wiped, the backup restored, the restore undone.
    // @Uat("PR-10", "PR-77", "PR-83", "PR-154")
    func testBackup() {
        let (file, here) = backupFile()
        launch(["-testBackup", file.path])
        open("settings-words")
        open("addedWords")
        app.buttons["addWord"].tap()
        fill("wordText", "莫猴键")
        pinyinFilled()
        done()
        XCTAssertTrue(app.descendants(matching: .any)["word-莫猴键"].waitForExistence(timeout: 10))
        back()
        open("customPhrases")
        // a run cut short leaves its own
        while app.buttons["phrase-qzx"].firstMatch.waitForExistence(timeout: 2) {
            app.buttons["phrase-qzx"].firstMatch.swipeLeft()
            app.buttons["删除"].firstMatch.tap()
        }
        app.buttons["addPhrase"].tap()
        fill("phraseKey", "qzx")
        fill("phraseValue", "一段话 1")
        done()
        back()
        back()
        open("settings-shared")
        turn("setting-Prediction", false)
        back()
        checkTyped(true, "before")

        open("settings-backup")
        export()
        if here { XCTAssertTrue(FileManager.default.fileExists(atPath: file.path)) }
        // the cross-platform samples' iOS one (app/src/test/resources/backups/xplat), where the script asks for it
        if let keep = ProcessInfo.processInfo.environment["BACKUP_SAMPLE"], !keep.isEmpty {
            try? FileManager.default.removeItem(atPath: keep)
            XCTAssertNoThrow(try FileManager.default.copyItem(atPath: file.path, toPath: keep))
        }
        step("44-backup-share")
        closeShare()
        back()

        open("settings-words")
        open("customPhrases")
        app.buttons["phrase-qzx"].swipeLeft()
        app.buttons["删除"].firstMatch.tap()
        back()
        open("clearLearned")
        turn("clearAll", true)
        app.buttons["clearNow"].tap()
        XCTAssertTrue(app.staticTexts["已清掉"].waitForExistence(timeout: 15), app.debugDescription)
        // the sheet closes itself, sooner or later than the tap: over it, or on the page under it
        for _ in 0..<2 where !app.descendants(matching: .any)["settings-shared"].firstMatch.waitForExistence(timeout: 2) { back() }
        open("settings-shared")
        turn("setting-Prediction", true)
        back()
        checkTyped(false, "wiped")

        open("settings-backup")
        XCTAssertFalse(app.buttons["backup-undo"].isEnabled)
        step("45-backup")
        app.buttons["backup-import"].tap()
        let question = app.staticTexts["backup-question"]
        XCTAssertTrue(question.waitForExistence(timeout: 30), app.debugDescription)
        XCTAssertTrue(question.label.contains("与 iPhone 上现有的合并：输入法列表、学到的词"), question.label)
        step("46-backup-question")
        app.buttons["backup-restore"].tap()
        tell("已恢复")
        back()
        checkPrediction(false, "restored")
        checkTyped(true, "restored")

        open("settings-backup")
        app.buttons["backup-undo"].tap()
        app.alerts.buttons["撤销"].tap()
        tell("已撤销")
        XCTAssertFalse(app.buttons["backup-undo"].isEnabled)
        back()
        checkPrediction(true, "undone")
        checkTyped(false, "undone")
    }
}
