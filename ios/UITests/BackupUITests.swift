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
            XCTAssertTrue(said.label.hasSuffix("都留着，换回安卓照常。"), said.label)
            step("47-restored-commands\(size)")
            XCTAssertTrue(app.alerts.buttons["好"].isHittable, "no room for its button")
            app.alerts.buttons["好"].tap()
            back()
        }
        step("48-text-normal")
    }

    /// A backup made, the phone wiped, the backup restored, the restore undone.
    // @Uat("PR-10", "PR-77", "PR-83")
    func testBackup() {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("\(UUID().uuidString).youmobackup")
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
        app.buttons["backup-export"].tap()
        let share = app.otherElements["ActivityListView"].firstMatch
        XCTAssertTrue(share.waitForExistence(timeout: 60), app.debugDescription)
        XCTAssertTrue(FileManager.default.fileExists(atPath: file.path))
        // the cross-platform samples' iOS one (app/src/test/resources/backups/xplat), where the script asks for it
        if let keep = ProcessInfo.processInfo.environment["BACKUP_SAMPLE"], !keep.isEmpty {
            try? FileManager.default.removeItem(atPath: keep)
            XCTAssertNoThrow(try FileManager.default.copyItem(atPath: file.path, toPath: keep))
        }
        step("44-backup-share")
        app.buttons.matching(NSPredicate(format: "identifier == 'header.closeButton' OR label IN {'关闭', 'Close'}")).firstMatch.tap()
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
        back()
        back()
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
