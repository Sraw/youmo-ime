import XCTest

/// The theme's key sounds, key effects and pet (uat MN-62–MN-66): the test themes fx-corner and fx-above of
/// ios/tools/fx-theme.py, magenta effects of 600 ms and a pet of one colour a state.
extension TypingUITests {
    private func fxLaunch(_ theme: String, _ options: [String]) {
        launch(["-testTheme", theme], options: (["keyboard_motion=true", "disable_animation=false", "sound_on_keypress=Enabled",
                                                  "key_sound_source=FollowTheme"] + options).joined(separator: ","))
    }

    private var pet: XCUIElement { app.descendants(matching: .any)["pet"].firstMatch }

    private func petSays(_ part: String, within s: TimeInterval = 5) -> Bool {
        let until = Date().addingTimeInterval(s)
        repeat {
            if (pet.value as? String ?? "").contains(part) { return true }
            Thread.sleep(forTimeInterval: 0.1)
        } while Date() < until
        return false
    }

    // magenta px on the screen around [key] now: an effect playing
    private func magenta(_ key: XCUIElement, by more: CGFloat = 60) -> Int {
        let shot = XCUIScreen.main.screenshot().image
        guard let cg = shot.cgImage, let data = cg.dataProvider?.data, let p = CFDataGetBytePtr(data) else { return 0 }
        let s = CGFloat(cg.width) / shot.size.width
        let r = key.frame.insetBy(dx: -more, dy: -more)
        let row = cg.bytesPerRow, bpp = cg.bitsPerPixel / 8
        var n = 0
        for y in stride(from: max(0, Int(r.minY * s)), to: min(cg.height, Int(r.maxY * s)), by: 2) {
            for x in stride(from: max(0, Int(r.minX * s)), to: min(cg.width, Int(r.maxX * s)), by: 2) {
                let i = y * row + x * bpp
                // BGRA or RGBA alike: red and blue high, green well under them (magenta fading into the keys)
                let g = Int(p[i + 1])
                if p[i] > 180, p[i + 2] > 180, g + 60 < Int(p[i]), g + 60 < Int(p[i + 2]) { n += 1 }
            }
        }
        return n
    }

    // the magenta px's bounds around [key] now, in points
    private func magentaBounds(_ key: XCUIElement) -> CGRect? {
        let shot = XCUIScreen.main.screenshot().image
        guard let cg = shot.cgImage, let data = cg.dataProvider?.data, let p = CFDataGetBytePtr(data) else { return nil }
        let s = CGFloat(cg.width) / shot.size.width
        let r = key.frame.insetBy(dx: -20, dy: -20)
        let row = cg.bytesPerRow, bpp = cg.bitsPerPixel / 8
        var out: CGRect?
        for y in max(0, Int(r.minY * s))..<min(cg.height, Int(r.maxY * s)) {
            for x in max(0, Int(r.minX * s))..<min(cg.width, Int(r.maxX * s)) {
                let i = y * row + x * bpp
                let g = Int(p[i + 1])
                guard p[i] > 160, p[i + 2] > 160, g + 60 < Int(p[i]), g + 60 < Int(p[i + 2]) else { continue }
                let px = CGRect(x: CGFloat(x) / s, y: CGFloat(y) / s, width: 1 / s, height: 1 / s)
                out = out.map { $0.union(px) } ?? px
            }
        }
        return out
    }

    /// MN-70: W pressed is smaller and sunk; let go, it fades out going back (10 times slower here); with 键盘动效 off
    /// neither.
    // @Uat("ST-73")
    func testThemePressMotion() {
        fxLaunch("fx-corner", ["pet_actions=@1", "testEffectsSlower=10"])
        let w = app.buttons["key-w"]
        XCTAssertTrue(w.waitForExistence(timeout: 10))
        // the first letter turns 自动大写 off: a board drawn anew takes the fade with it
        w.tap()
        Thread.sleep(forTimeInterval: 7)
        w.tap()
        let fading = magentaBounds(w)
        step("63-press-motion")
        app.terminate()
        fxLaunch("fx-corner", ["keyboard_motion=false", "testEffectsSlower=1"])
        w.tap()
        let off = magentaBounds(w)
        guard let fading else { return XCTFail("no pressed face fading out") }
        // the face is the key's frame less its 3 pt insets each side; 85% of it, sunk 4 pt, early in the fade
        XCTAssertLessThan(fading.width, (w.frame.width - 6) * 0.95, "not smaller: \(fading) in \(w.frame)")
        XCTAssertGreaterThan(fading.midY - w.frame.midY, 1.5, "not sunk: \(fading) in \(w.frame)")
        XCTAssertNil(off, "a fade with 键盘动效 off")
    }

    /// MN-62, MN-63: a ripple on Space and particles round ⌫, none with 键盘动效 off.
    func testThemeEffects() {
        // the effects drawn 10 times slower: a screenshot comes later than 600 ms
        fxLaunch("fx-corner", ["pet_actions=@1", "testEffectsSlower=10"])
        let space = app.buttons["key-space"], back = app.buttons["key-backspace"]
        space.tap()
        let ripple = magenta(space, by: 0)
        step("60-fx-ripple")
        Thread.sleep(forTimeInterval: 6.5)
        back.tap()
        let particles = magenta(back)
        Thread.sleep(forTimeInterval: 6.5)
        app.terminate()
        fxLaunch("fx-corner", ["keyboard_motion=false", "testEffectsSlower=1"])
        space.tap()
        let off = magenta(space, by: 0)
        XCTAssertGreaterThan(ripple, 50, "no ripple on Space")
        XCTAssertGreaterThan(particles, 20, "no particles round ⌫")
        XCTAssertLessThan(off, 10, "an effect with 键盘动效 off")
    }

    /// MN-64, MN-65: the pet in its corner follows the keys, runs its tap's command, and stands still with 键盘动效 off.
    // @Uat("MN-28", "MN-29", "MN-35")
    func testThemePet() {
        fxLaunch("fx-corner", ["pet_actions=@1\\ntap\temoji", "pet_spots=@1"])
        XCTAssertTrue(pet.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertTrue(petSays("keyboard idle"), "\(pet.value ?? "")")
        let corner = pet.frame
        let keys = app.buttons["key-q"].frame.union(app.buttons["key-backspace"].frame)
        XCTAssertGreaterThan(corner.midX, keys.midX, "not on the keys' end corner")
        app.buttons["key-n"].tap()
        XCTAssertTrue(petSays("typing", within: 1), "\(pet.value ?? "")")
        app.buttons["key-backspace"].tap()
        XCTAssertTrue(petSays("delete", within: 1), "\(pet.value ?? "")")
        step("61-pet-corner")
        // a tap just after a key is typing that brushed it
        Thread.sleep(forTimeInterval: 1)
        pet.tap()
        XCTAssertTrue(app.descendants(matching: .any)["emoji-list"].waitForExistence(timeout: 5), "the pet's tap ran nothing")
        app.terminate()
        fxLaunch("fx-corner", ["keyboard_motion=false", "pet_actions=@1"])
        XCTAssertTrue(petSays("keyboard idle"))
        app.buttons["key-n"].tap()
        Thread.sleep(forTimeInterval: 0.3)
        XCTAssertTrue(petSays("idle", within: 0.5), "it moved with 键盘动效 off: \(pet.value ?? "")")
    }

    /// MN-66: standing above, an iPhone's keyboard has no room over the app: at the bar's end, dragged to its other end
    /// and kept there.
    // @Uat("MN-36")
    func testThemePetAbove() {
        fxLaunch("fx-above", ["pet_actions=@1", "pet_spots=@1"])
        XCTAssertTrue(pet.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertTrue(petSays("above idle"), "\(pet.value ?? "")")
        let width = app.windows.firstMatch.frame.width
        XCTAssertGreaterThan(pet.frame.midX, width / 2, "not at the theme's end")
        XCTAssertLessThan(pet.frame.maxY, app.buttons["key-q"].frame.minY, "not in the bar")
        let from = pet.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        let to = app.windows.firstMatch.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 40, dy: pet.frame.midY))
        from.press(forDuration: 0.8, thenDragTo: to)
        let until = Date().addingTimeInterval(3)
        while pet.frame.midX > width / 2, Date() < until { Thread.sleep(forTimeInterval: 0.1) }
        XCTAssertLessThan(pet.frame.midX, width / 2, "not dropped at the other end: \(pet.frame)")
        step("62-pet-above-dragged")
        app.terminate()
        fxLaunch("fx-above", ["pet_actions=@1"])
        XCTAssertTrue(petSays("above idle"))
        XCTAssertLessThan(pet.frame.midX, width / 2, "where it was dropped was not kept")
    }

    /// MN-76: 按键字符和快捷键's 宠物 card: greyed where the theme in use has no pet; with one, 轻点 set to 表情 is
    /// counted on its tab and opens the emoji panel from the pet; 宠物位置恢复默认 forgets where it was dragged.
    func testPetCard() {
        launch()
        open("settings-keys")
        open("setting-key_swipes")
        app.buttons["swipeTab-pet"].tap()
        let tap = app.buttons["petGesture-tap"]
        XCTAssertTrue(tap.waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertFalse(tap.isEnabled, "taken where the theme has no pet")
        app.terminate()
        fxLaunch("fx-above", ["pet_actions=@1", "pet_spots=@1\\nport-docked\t0\t0"])
        open("settings-keys")
        open("setting-key_swipes")
        app.buttons["swipeTab-pet"].tap()
        XCTAssertTrue(tap.waitForExistence(timeout: 10))
        XCTAssertTrue(tap.isEnabled)
        tap.tap()
        app.buttons["commandTab-panel"].tap()
        app.buttons["command-emoji"].tap()
        let counted = NSPredicate(format: "label CONTAINS '设了 1 个'")
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: counted, object: app.buttons["swipeTab-pet"])],
                                      timeout: 5), .completed, app.buttons["swipeTab-pet"].label)
        let reset = app.buttons["petSpotsReset"]
        XCTAssertTrue(reset.isEnabled, "nothing dragged said")
        reset.tap()
        XCTAssertTrue(app.staticTexts["宠物回到主题定的位置了"].waitForExistence(timeout: 5))
        XCTAssertFalse(reset.isEnabled)
        step("64-pet-card")
    }
}
