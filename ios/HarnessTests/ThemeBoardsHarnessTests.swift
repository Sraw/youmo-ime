import UIKit
import XCTest

/// The boards a theme brings, and its menus and bubbles, as the keyboard draws them.
final class ThemeBoardsHarnessTests: HarnessCase {
    // the app's boards with keys of another width, in a theme of the app's light and dark looks
    private func boards() throws {
        try harness()
        let dir = h.home.appendingPathComponent("test-themes/boards", isDirectory: true)
        try FileManager.default.createDirectory(at: dir.appendingPathComponent("layouts"), withIntermediateDirectories: true)
        let pixel = try XCTUnwrap(ThemeSource.builtIn("pixel", dark: false, packs: nil))
        try pixel.text.write(to: dir.appendingPathComponent("theme.xml"), atomically: true, encoding: .utf8)
        let wider = [("stroke", "width=\"22\"", "width=\"19\""), ("stroke", "width=\"16\"", "width=\"25\""),
                     ("emoji", "id=\"back\" role=\"back\" kind=\"function\" width=\"15\"", "id=\"back\" role=\"back\" kind=\"function\" width=\"30\""),
                     ("expanded-side", "<row>", "<row height=\"2\">"), ("number-row", "id=\"1\"", "id=\"1\" width=\"25\"")]
        for (board, was, now) in wider {
            let file = dir.appendingPathComponent("layouts/\(board).xml")
            let text = try (try? String(contentsOf: file, encoding: .utf8)) ?? XCTUnwrap(builtInLayoutText(id: board))
            XCTAssertTrue(text.contains(was), board)
            try text.replacingOccurrences(of: was, with: now).write(to: file, atomically: true, encoding: .utf8)
        }
        h.settings.set("boards", forKey: Shared.testThemeKey)
    }

    private func width(_ key: String) -> CGFloat { app.buttons["key-" + key].frame.width }

    private func shot(_ name: String) throws {
        guard let to = ProcessInfo.processInfo.environment["SHOTS_DIR"], !to.isEmpty else { return }
        let w = try XCTUnwrap(h.window)
        let png = UIGraphicsImageRenderer(bounds: w.bounds).pngData { _ in w.drawHierarchy(in: w.bounds, afterScreenUpdates: true) }
        try png.write(to: URL(fileURLWithPath: to).appendingPathComponent("\(name).png"))
    }

    private func inBothLooks(_ body: (String) throws -> Void) rethrows {
        for (style, name) in [(UIUserInterfaceStyle.light, "light"), (.dark, "dark")] {
            h.window.overrideUserInterfaceStyle = style
            h.settle()
            try body(name)
        }
    }

    // @Uat("ST-682")
    func testAThemesOwnBoardsAreDrawn() throws {
        func shown(_ from: String) throws -> [String: CGFloat] {
            var out: [String: CGFloat] = [:]
            try launch(methods: "engine-stroke,engine-pinyin", key: "key-h")
            out["stroke"] = width("h")
            try inBothLooks { try shot("ios-\(from)-stroke-\($0)") }
            h.controller.keys.board = "Emoji"
            h.settle()
            out["emoji"] = width("back")
            try inBothLooks { try shot("ios-\(from)-emoji-\($0)") }
            h.otherField { $0.textContentType = .password }
            app.buttons["bar-number_row"].tap()
            out["row"] = width("1")
            return out
        }
        let own = try shown("app")
        try boards()
        let theirs = try shown("theme")
        XCTAssertLessThan(try XCTUnwrap(theirs["stroke"]), try XCTUnwrap(own["stroke"]) - 5)
        XCTAssertGreaterThan(try XCTUnwrap(theirs["emoji"]), try XCTUnwrap(own["emoji"]) + 30)
        XCTAssertGreaterThan(try XCTUnwrap(theirs["row"]), try XCTUnwrap(own["row"]) + 30)
    }

    /// Keys other than digits in a theme's own number row do what they do on the keyboard.
    // @Uat("ST-682")
    func testAThemesNumberRowHasKeysOfOtherKinds() throws {
        try harness()
        try boards()
        let file = h.home.appendingPathComponent("test-themes/boards/layouts/number-row.xml")
        let row = try String(contentsOf: file, encoding: .utf8), last = "<key id=\"0\" label=\"0\" send=\"sym:0\"/>"
        XCTAssertTrue(row.contains(last), row)
        try row.replacingOccurrences(of: last, with: last + """
        <key id="gone" label="⌫" send="sym:BackSpace"/><key id="mail" label="@" send="commit:@a.com"/><key id="pad" label="5" send="sym:KP_5"/>
        """).write(to: file, atomically: true, encoding: .utf8)
        try launch()
        h.otherField { $0.textContentType = .password }
        app.buttons["bar-number_row"].tap()
        for (key, now) in [("0", "0"), ("pad", "05"), ("mail", "05@a.com"), ("backspace", "05@a.co"), ("1", "05@a.co1")] {
            // the keyboard has a ⌫ too
            let shown = h.elements().filter { $0.id == "key-" + key }.map(\.object)
            h.tap(try XCTUnwrap(shown.min { h.frame(of: $0).minY < h.frame(of: $1).minY }, key))
            h.advance(0.3)
            XCTAssertEqual(h.proxy.text, now, key)
        }
        XCTAssertTrue(app.buttons["key-pad"].exists, "the row stays")
    }

    // a theme of the user's, chosen by the settings and so one the draw guard marks
    private func users(_ id: String, stroke: (was: String, now: String)) throws {
        let new = h.home.appendingPathComponent("themes/\(id)-new", isDirectory: true)
        try FileManager.default.createDirectory(at: new.appendingPathComponent("layouts"), withIntermediateDirectories: true)
        let pixel = try XCTUnwrap(ThemeSource.builtIn("pixel", dark: false, packs: nil)).text
        try pixel.replacingOccurrences(of: "name=\"pixel\"", with: "name=\"\(id)\"")
            .write(to: new.appendingPathComponent("theme.xml"), atomically: true, encoding: .utf8)
        let text = try XCTUnwrap(builtInLayoutText(id: "stroke"))
        XCTAssertTrue(text.contains(stroke.was))
        for (board, text) in [("stroke", text.replacingOccurrences(of: stroke.was, with: stroke.now)),
                              ("emoji", try XCTUnwrap(builtInLayoutText(id: "emoji")))] {
            try text.write(to: new.appendingPathComponent("layouts/\(board).xml"), atomically: true, encoding: .utf8)
        }
        let dir = h.home.appendingPathComponent("themes/\(id)", isDirectory: true)
        try? FileManager.default.removeItem(at: dir)
        try FileManager.default.moveItem(at: new, to: dir)
        try themeReady(dir: dir.path, light: true, dark: true, copies: [])
    }

    private func pick(light: String, dark: String) {
        h.settings.removeObject(forKey: Shared.testThemeKey)
        h.settings.set(true, forKey: ThemeStore.followKey)
        h.settings.set("user:\(light)", forKey: ThemeStore.lightKey)
        h.settings.set("user:\(dark)", forKey: ThemeStore.darkKey)
    }

    private static let narrow = (was: "width=\"22\"", now: "width=\"19\"")
    private static let same = (was: "width=\"22\"", now: "width=\"22\"")
    // a row with nothing on it on a phone: it reads, and no scene can be made of it
    private static let empty = (was: "</keyboard>", now: "<row><gap width=\"1\" when=\"floating\"/></row></keyboard>")

    /// A board is read when it is shown, and the theme is marked by then: an end while reading counts against it.
    // @Uat("ST-682")
    func testAThemesBoardIsReadOnceShownAndUnderTheGuard() throws {
        try harness()
        try users("narrow", stroke: Self.narrow)
        pick(light: "narrow", dark: "narrow")
        let mark = h.home.appendingPathComponent("theme-drawing")
        var read: [String] = [], marked: [Bool] = []
        SceneSources.reading = { board in
            read.append(board)
            marked.append(((try? String(contentsOf: mark, encoding: .utf8)) ?? "").contains("narrow"))
        }
        defer { SceneSources.reading = nil }
        try launch(methods: "engine-stroke,engine-pinyin", key: "key-h")
        XCTAssertEqual(marked.first, true, "\(read)")
        XCTAssertFalse(read.contains("Emoji"), "\(read)")
        XCTAssertEqual(read.filter { $0 == "Stroke" }.count, 1, "\(read)")
        h.controller.keys.board = "Emoji"
        h.settle()
        XCTAssertEqual(read.last, "Emoji")
    }

    /// Imported again under its name while no keyboard is up to be told: the next showing in this process has its new keys.
    // @Uat("ST-682")
    func testAThemeImportedAgainIsDrawnWithItsNewBoards() throws {
        try harness()
        try users("again", stroke: Self.narrow)
        pick(light: "again", dark: "again")
        try launch(methods: "engine-stroke,engine-pinyin", key: "key-h")
        let was = width("h")
        h.hide()
        try users("again", stroke: Self.same)
        h.show()
        h.settle()
        XCTAssertGreaterThan(width("h"), was + 5)
    }

    /// The light theme's board that makes no scene leaves the dark theme's alone.
    // @Uat("ST-682")
    func testABoardRefusedInOneLookIsDrawnInTheOther() throws {
        try launch(methods: "engine-stroke,engine-pinyin", key: "key-h")
        let own = width("h")
        try users("empty", stroke: Self.empty)
        try users("narrow", stroke: Self.narrow)
        pick(light: "empty", dark: "narrow")
        try launch(methods: "engine-stroke,engine-pinyin", key: "key-h")
        h.window.overrideUserInterfaceStyle = .light
        h.settle()
        let light = width("h")
        h.window.overrideUserInterfaceStyle = .dark
        h.settle()
        XCTAssertEqual(light, own, accuracy: 0.5, "the app's own")
        XCTAssertLessThan(width("h"), own - 5)
    }

    private var popped: CGRect {
        func all(_ l: CALayer, _ at: CGPoint) -> CGRect {
            let o = CGPoint(x: at.x + l.frame.minX, y: at.y + l.frame.minY)
            return (l.sublayers ?? []).reduce(CGRect(origin: o, size: l.frame.size)) { $0.union(all($1, o)) }
        }
        return (h.controller.keys.popLayer.sublayers ?? []).filter { !$0.frame.isEmpty || $0.sublayers != nil }
            .map { all($0, .zero) }.filter { $0.width > 0 }.reduce(CGRect.null) { $0.union($1) }
    }

    /// What a key's swipe gives, a sentence of the user's: cut to fit over the keyboard.
    // @Uat("KB-531")
    func testALongWordsBubbleIsNoWiderThanTheKeyboard() throws {
        let long = String(repeating: "谢谢大家的支持与厚爱", count: 6)
        try launch(options: "key_swipes=@1\\nfull/a.up\ttext:\(long)")
        try inBothLooks { look in
            let a = self.at("a")
            var up = CGRect.null
            _ = KeyClock.after(0.5) {
                up = self.popped
                try? self.shot("ios-bubble-\(look)")
            }
            h.drag(from: a, to: CGPoint(x: a.x, y: a.y - 40), hold: 0.02, move: 0.1, after: 0.8)
            XCTAssertGreaterThan(up.width, 60, "not the text's bubble")
            XCTAssertLessThan(up.width, h.controller.keys.bounds.width / 2)
        }
    }

    /// The cells over the space, by the theme's menu keys, each its icon.
    // @Uat("KB-531")
    func testTheEditMenuIsTheThemes() throws {
        try launch(["-text", "ok"])
        try inBothLooks { look in
            let s = self.at("space")
            var up = CGRect.null, labels: [String] = [], cell: Double?
            _ = KeyClock.after(0.5) {
                up = self.popped
                cell = self.h.controller.keys.touches.shownCell
                labels = self.h.controller.keys.touches.shownPopup?.labels ?? []
                try? self.shot("ios-menu-\(look)")
            }
            h.drag(from: s, to: CGPoint(x: s.x, y: s.y - 40), hold: 0.02, move: 0.1, after: 0.8)
            XCTAssertEqual(labels, ["剪切", "复制", "粘贴"], "what a keyboard extension can do")
            XCTAssertGreaterThanOrEqual(s.y - h.frame(of: h.controller.keys).minY, up.maxY, "over the keyboard's space")
XCTAssertEqual(try XCTUnwrap(cell), 48 * Double(h.window.screen.scale), accuracy: 1, "a cell is an icon's")
        }
    }

    /// 按键边框 无边框: the space a strip and Return a circle, the letters with no face, light and dark.
    // @Uat("KB-531")
    func testNoBordersKeepTheSpaceAndReturn() throws {
        try launch(options: "key_border_choice=Off")
        try inBothLooks { look in
            try shot("ios-borderless-\(look)")
            let scene = try XCTUnwrap(h.controller.keys.scene)
            let faced = { (id: String) in
                scene.keys.first { $0.id == id }?.faces.values.contains { ops in
                    ops.contains { if case .fill = $0 { return true } else { return false } }
                }
            }
            XCTAssertEqual(faced("space"), true)
            XCTAssertEqual(faced("enter"), true)
        }
    }
}
