import XCTest

/// The pages of 按键, 声音与振动, 剪贴板与表情, 外观's 大小与样式 and 工具栏按钮, and the fields iOS gives only a keyboard
/// that types ASCII.
extension TypingUITests {
    private func row(_ id: String) -> XCUIElement { app.descendants(matching: .any)["setting-\(id)"].firstMatch }

    /// [id]'s list opened and [name] taken; back on its page, the row says it.
    private func choose(_ id: String, _ name: String, says: String? = nil) {
        open("setting-\(id)")
        let option = app.buttons[name].firstMatch
        XCTAssertTrue(option.waitForExistence(timeout: 5), "\(id): no \(name)\n\(app.debugDescription)")
        option.tap()
        if app.buttons[name].firstMatch.waitForExistence(timeout: 1), !row(id).exists { back() }
        rowSays(id, says ?? name)
    }

    /// A list row's choice is its value, not in its label.
    private func rowSays(_ id: String, _ text: String) {
        let said = { "\(self.row(id).label) \(self.row(id).value as? String ?? "")" }
        for _ in 0..<10 where !said().contains(text) { usleep(500_000) }
        XCTAssertTrue(said().contains(text), "\(id): no \(text): \(row(id).exists ? said() : "not there")")
    }

    /// Our keyboard comes in an email, a URL and an ASCII field, and types there.
    func testAsciiFields() {
        launch(["-nativeFields", "YES"])
        for id in ["emailField", "urlField", "asciiField"] {
            let f = app.textFields[id]
            for _ in 0..<4 where !(f.waitForExistence(timeout: 1) && f.isHittable) { app.swipeUp() }
            f.tap()
            for _ in 0..<4 where !app.buttons["key-space"].waitForExistence(timeout: 3) {
                ["Next keyboard", "下一个键盘"].map { app.buttons[$0] }.first { $0.exists }?.tap()
            }
            XCTAssertTrue(app.buttons["key-space"].exists, "\(id): not our keyboard\n\(app.debugDescription)")
            app.buttons["key-space"].tap()
            XCTAssertEqual(f.value as? String, " ", id)
            step("90-\(id)")
        }
    }

    /// 工具栏按钮: 快速输入 put on the toolbar by its menu is on the bar at the next showing, 恢复默认 takes it off again, a
    /// drag puts it at the left, a hold let go where it was does nothing; 按键's rows are there.
    // @Uat("TB-390")
    func testToolbarPage() {
        launch()
        open("settings-keys")
        for id in ["popup_on_key_press", "letter_case", "keyboard_long_press_delay_level", "swipe_ways"] {
            XCTAssertTrue(row(id).waitForExistence(timeout: 5), id)
        }
        choose("keyboard_long_press_delay_level", "长")
        open("setting-toolbar_buttons")
        let quick = app.buttons["toolbar-quick_input"]
        XCTAssertTrue(quick.waitForExistence(timeout: 5), app.debugDescription)
        quick.tap()
        app.buttons["toolbar-to-toolbar"].tap()
        XCTAssertTrue(quick.label.contains("展开后显示"), quick.label)
        step("91-toolbar-page")
        back()
        back()
        typeAgain()
        if !app.buttons["bar-more"].waitForExistence(timeout: 3), app.buttons["bar-menu"].exists { app.buttons["bar-menu"].tap() }
        XCTAssertTrue(app.buttons["bar-quick_input"].waitForExistence(timeout: 5), app.debugDescription)
        step("92-toolbar-quick")
        open("settings-keys")
        open("setting-toolbar_buttons")
        open("toolbar-default")
        XCTAssertTrue(quick.label.contains("在面板里"), quick.label)
        quick.press(forDuration: 0.8)
        XCTAssertFalse(app.descendants(matching: .any)["toolbar-menu-away"].waitForExistence(timeout: 1), "let go of where it was")
        XCTAssertTrue(quick.label.contains("在面板里"), quick.label)
        quick.press(forDuration: 0.8, thenDragTo: app.buttons["toolbar-shown-menu"].firstMatch)
        XCTAssertTrue(quick.label.contains("左边"), quick.label)
        quick.tap()
        let away = app.descendants(matching: .any)["toolbar-menu-away"].firstMatch
        XCTAssertTrue(away.waitForExistence(timeout: 5), "a tap after a hold opens the menu")
        // under the bars, clear of the menu
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.97)).tap()
        XCTAssertTrue(away.waitForNonExistence(timeout: 5), app.debugDescription)
        // 展开后's row shows it too, for its place alone; VoiceOver has no such button, so by its place
        let arrow = app.buttons.matching(identifier: "toolbar-shown-menu").element(boundBy: 1).frame
        app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: arrow.maxX + arrow.width / 2, dy: arrow.midY)).tap()
        XCTAssertFalse(app.descendants(matching: .any)["toolbar-menu-away"].waitForExistence(timeout: 1), "no menu from there")
        open("toolbar-default")
        back()
        reveal(row("keyboard_long_press_delay_level"), up: true)
        choose("keyboard_long_press_delay_level", "中")
        back()
    }

    /// 滑动图标位置 greys the place another way on has, and says which.
    func testSwipePlacesPage() {
        launch()
        open("settings-keys")
        // further down, drawn once on screen
        open("setting-swipe_places")
        let held = app.descendants(matching: .any)["place-TopLeft"].firstMatch
        XCTAssertTrue(held.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(held.value as? String, "下滑在这里")
        XCTAssertFalse(held.isEnabled, "down's place is not up's to take")
        XCTAssertEqual(app.descendants(matching: .any)["place-TopRight"].firstMatch.value as? String, "已选")
        step("92-swipe-places")
        back()
        // the page's last row, made once scrolled to
        reveal(row("space_swipe_move_cursor"))
        XCTAssertTrue(row("space_swipe_move_cursor").exists)
        back()
    }

    /// 声音与振动's strength greyed while vibration is off; 剪贴板与表情's skin tone; 通用输入's 在键上划 showing its
    /// sensitivity only for 笔画筛选; 候选词注音.
    func testSoundAndSharedPages() {
        launch(methods: "engine-pinyin,keyboard-us,engine-stroke")
        open("settings-sound")
        choose("vibration_strength_level", "强")
        choose("haptic_on_keypress", "禁用")
        XCTAssertFalse(row("vibration_strength_level").isEnabled, "greyed while it does not vibrate")
        step("93-sound")
        choose("haptic_on_keypress", "跟随系统设置")
        choose("vibration_strength_level", "系统默认")
        back()
        open("settings-clipboard")
        // the row's value spells the tone apart from its swatch
        choose("default_emoji_skin_tone", "🏽 中等肤色 (Type-4)", says: "Type-4")
        XCTAssertTrue(row("clipboardPage").exists)
        step("94-clipboard-emoji")
        choose("default_emoji_skin_tone", "无")
        back()
        open("settings-shared")
        XCTAssertFalse(row("stroke_lift").exists, "hidden but for 笔画筛选")
        XCTAssertTrue(row("StrokeMode").waitForExistence(timeout: 5), "always: 展开候选's bar filters by strokes too")
        choose("ToneMode", "任意字")
        choose("ToneMode", "逐字")
        XCTAssertTrue(row("StrokeSingles").exists, "always: 展开候选's bar orders by it too")
        choose("key_drawing", "笔画/声调筛选")
        XCTAssertTrue(row("stroke_lift").waitForExistence(timeout: 5))
        XCTAssertTrue(row("StrokeSingles").exists)
        XCTAssertTrue(row("StrokeMode").exists)
        step("95-key-drawing")
        choose("key_drawing", "关")
        XCTAssertFalse(row("stroke_lift").waitForExistence(timeout: 2))
        choose("CandidateReading", "拼音")
        choose("CandidateReading", "关闭")
        back()
        open("inputMethods")
        open("method-engine-pinyin")
        XCTAssertFalse(app.staticTexts["连按选字母"].exists, "the nine keys' alone")
        open("setting-pinyin_keyboard")
        app.buttons["九键"].firstMatch.tap()
        XCTAssertTrue(app.staticTexts["连按选字母"].waitForExistence(timeout: 5), "九键's section")
        step("98-nine-keys")
        // every input method's page ends at 通用输入's
        open("method-shared")
        XCTAssertTrue(row("StrokeMode").waitForExistence(timeout: 5))
        back()
        reveal(row("pinyin_keyboard"), up: true)
        open("setting-pinyin_keyboard")
        app.buttons["全键盘"].firstMatch.tap()
        back()
        open("method-engine-stroke")
        XCTAssertTrue(app.descendants(matching: .any)["method-shared"].waitForExistence(timeout: 5), "笔画 has none of its own")
        step("99-stroke")
        back()
        back()
    }

    /// 大小与样式: the levels kept as picked and back to 跟随主题; 编码行's two.
    // @Uat("ST-10", "ST-11", "ST-140", "ST-402")
    func testLookPage() {
        launch()
        open("themes")
        open("settings-look")
        rowSays("keyboard_height_level", "跟随主题")
        choose("keyboard_height_level", "很高")
        choose("keyboard_side_padding_level", "窄")
        choose("keyboard_bottom_padding_level", "自己调")
        let preview = app.descendants(matching: .any)["sizePreview"]
        XCTAssertTrue(preview.exists, app.debugDescription)
        app.sliders["bottom-portrait"].adjust(toNormalizedSliderPosition: 0.95)
        step("97-look-bottom")
        step("97-look-bottom-dark")
        step("97-look-bottom-light")
        rowSays("code_row_style", "矮一点")
        choose("code_row_style", "高一点")
        choose("code_row_style", "矮一点")
        choose("keyboard_style_portrait_list", "单手")
        choose("keyboard_style_landscape_list", "普通")
        step("97-look-style")
        choose("keyboard_style_landscape_list", "分体")
        choose("keyboard_style_portrait_list", "普通")
        choose("key_radius_choice", "大圆角")
        step("97-look")
        back()
        open("settings-look")
        rowSays("keyboard_height_level", "很高")
        for id in ["keyboard_height_level", "keyboard_side_padding_level", "keyboard_bottom_padding_level"] { choose(id, "跟随主题") }
        choose("key_radius_choice", "跟随主题")
        back()
        back()
    }

    /// 分体和单手: 分体 is there for both ways up, sideways from the first; the two rows of what is beside a split go by it
    /// and by 每个键盘单独设置, whose page has each keyboard with its own rows.
    // @Uat("LS-23", "LS-84", "LS-88", "ST-140")
    func testEachKeyboardsOwnStyle() {
        launch()
        open("themes")
        open("settings-look")
        reveal(row("wide_side"))
        rowSays("keyboard_style_portrait_list", "普通")
        rowSays("keyboard_style_landscape_list", "分体")
        XCTAssertTrue(row("split_dock").isEnabled, "sideways it splits: there is a side to choose")
        choose("wide_side", "两侧符号栏（键盘居中）")
        choose("split_dock", "铺满")
        XCTAssertFalse(row("wide_side").isEnabled, "铺满 leaves nothing beside")
        choose("split_dock", "靠左")
        choose("keyboard_style_landscape_list", "普通")
        XCTAssertFalse(row("split_dock").isEnabled, "nothing splits")
        open("setting-board_styles_page")
        XCTAssertTrue(app.staticTexts["26 键（在用）"].waitForExistence(timeout: 5), app.debugDescription)
        let nine = app.descendants(matching: .any)["board-nine-landscape"].firstMatch
        XCTAssertTrue("\(nine.label) \(nine.value as? String ?? "")".contains("跟着总的设置（普通）"), app.debugDescription)
        step("97-board-styles")
        nine.tap()
        app.buttons["分体"].firstMatch.tap()
        XCTAssertTrue(app.staticTexts["26 键（在用）"].waitForExistence(timeout: 5))
        XCTAssertTrue("\(nine.label) \(nine.value as? String ?? "")".contains("分体"), app.debugDescription)
        back()
        XCTAssertTrue(row("split_dock").waitForExistence(timeout: 5))
        XCTAssertTrue(row("split_dock").isEnabled, "one keyboard's own split is enough")
        rowSays("split_dock", "靠左")
        back()
    }
}
