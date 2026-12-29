import XCTest

/// uat/tools/uat.py's hands on iOS (`uat.py run --platform ios`): a command loop over the directory `UAT_DIR`
/// (TEST_RUNNER_UAT_DIR from xcodebuild). Command n is `<n>.cmd`, json `{"op": …}`; its answer `<n>.out`,
/// `{"value": …}` or `{"error": …}`. Elements by accessibility id alone: which ids mean what is uat.py's.
/// Skipped without UAT_DIR, so a plain `xcodebuild test` passes over it.
final class UatLoop: XCTestCase {
    private var app = XCUIApplication()
    private var env: [String: String] { ProcessInfo.processInfo.environment }

    func testLoop() throws {
        guard let dir = env["UAT_DIR"], !dir.isEmpty else { throw XCTSkip("no UAT_DIR: run by uat.py") }
        let base = URL(fileURLWithPath: dir)
        var n = 0
        while true {
            n += 1
            let cmd = base.appendingPathComponent("\(n).cmd")
            // a uat.py gone does not leave the runner up for good
            let idleUntil = Date().addingTimeInterval(900)
            while !FileManager.default.fileExists(atPath: cmd.path) {
                if Date() > idleUntil { return }
                Thread.sleep(forTimeInterval: 0.05)
            }
            var answer: [String: Any]
            var op = ""
            do {
                let c = try JSONSerialization.jsonObject(with: Data(contentsOf: cmd)) as? [String: Any] ?? [:]
                op = c["op"] as? String ?? ""
                answer = ["value": try run(op, c)]
            } catch {
                answer = ["error": "\(op)：\(error)"]
            }
            let out = try JSONSerialization.data(withJSONObject: answer)
            try out.write(to: base.appendingPathComponent("\(n).out"), options: .atomic)
            if op == "quit" { return }
        }
    }

    private struct Failed: Error, CustomStringConvertible {
        let description: String
    }

    private func run(_ op: String, _ c: [String: Any]) throws -> Any {
        let id = c["id"] as? String ?? ""
        switch op {
        case "ready", "quit":
            return true
        case "terminate":
            app.terminate()
            return true
        case "launch":
            try launch(c["args"] as? [String] ?? [])
            return true
        case "tap":
            let e = element(id)
            guard e.waitForExistence(timeout: c["wait"] as? Double ?? 3) else { throw Failed(description: "no element \(id)") }
            e.tap()
            return true
        case "taps":
            // all found first, then tapped in a row: a word's letters as close together as a hand's
            let keys = (c["ids"] as? [String] ?? []).map(element)
            for (e, id) in zip(keys, c["ids"] as? [String] ?? []) where !e.waitForExistence(timeout: c["wait"] as? Double ?? 3) {
                throw Failed(description: "no element \(id)")
            }
            for e in keys { e.tap() }
            return true
        case "hold":
            let e = element(id)
            guard e.waitForExistence(timeout: c["wait"] as? Double ?? 3) else { throw Failed(description: "no element \(id)") }
            e.press(forDuration: c["secs"] as? Double ?? 0.8)
            return true
        case "tapAt":
            let e = element(id)
            guard e.waitForExistence(timeout: c["wait"] as? Double ?? 3) else { throw Failed(description: "no element \(id)") }
            e.coordinate(withNormalizedOffset: CGVector(dx: c["x"] as? Double ?? 0.5, dy: c["y"] as? Double ?? 0.5)).tap()
            return true
        case "drag":
            // so many letter widths across and down, quick as a swipe: a slow drag is a hold first
            let e = element(id)
            guard e.waitForExistence(timeout: c["wait"] as? Double ?? 3) else { throw Failed(description: "no element \(id)") }
            let q = element("key-q")
            let unit = q.exists ? q.frame.width : e.frame.width
            let from = e.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
            let to = from.withOffset(CGVector(dx: (c["x"] as? Double ?? 0) * unit, dy: (c["y"] as? Double ?? 0) * unit))
            from.press(forDuration: 0.05, thenDragTo: to, withVelocity: XCUIGestureVelocity(600), thenHoldForDuration: 0)
            return true
        case "list":
            let prefix = c["prefix"] as? String ?? ""
            return app.descendants(matching: .any)
                .matching(NSPredicate(format: "identifier BEGINSWITH %@", prefix)).allElementsBoundByIndex
                .map { [$0.identifier, $0.label] }
        case "label":
            let e = element(id)
            return e.exists ? e.label : ""
        case "value":
            let e = element(id)
            return e.exists ? (e.value as? String ?? "") : ""
        case "tree":
            return app.debugDescription
        default:
            throw Failed(description: "unknown op")
        }
    }

    /// The element of [id]: a field's or key's own kind first, as a container may carry its child's id.
    private func element(_ id: String) -> XCUIElement {
        let kinds: [XCUIElement.ElementType] = [.textView, .textField, .button, .staticText]
        for k in kinds {
            let e = app.descendants(matching: k).matching(identifier: id).firstMatch
            if e.exists { return e }
        }
        return app.descendants(matching: .any).matching(identifier: id).firstMatch
    }

    /// The app with the text pack in (imported from PACK_PATH when not), its field focused, our keyboard up.
    private func launch(_ args: [String]) throws {
        app = XCUIApplication()
        app.launchArguments = ["-focusField", "-guide", "NO", "-setup_tried", "YES"] + args
        app.launch()
        let status = app.staticTexts["packStatus"]
        guard status.waitForExistence(timeout: 10) else { throw Failed(description: "no packStatus") }
        if !status.label.hasPrefix("已导入") {
            guard let pack = env["PACK_PATH"], !pack.isEmpty else { throw Failed(description: "no pack, no PACK_PATH") }
            app.terminate()
            app.launchArguments = ["-focusField", "-guide", "NO", "-setup_tried", "YES", "-importPack", pack] + args
            app.launch()
            let until = Date().addingTimeInterval(180)
            while !app.staticTexts["packStatus"].label.hasPrefix("已导入") {
                if Date() > until { throw Failed(description: "pack not imported: \(app.staticTexts["packStatus"].label)") }
                Thread.sleep(forTimeInterval: 0.5)
            }
        }
        let field = element("field")
        guard field.waitForExistence(timeout: 10) else { throw Failed(description: "no field") }
        field.tap()
        let key = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'key-'")).firstMatch
        // ours, else the globe until it comes (the system's keyboards may be before it)
        for _ in 0..<4 where !key.waitForExistence(timeout: 3) {
            ["Next keyboard", "下一个键盘"].map { app.buttons[$0] }.first { $0.exists }?.tap()
        }
        guard key.exists else { throw Failed(description: "the keyboard did not show") }
    }
}
