import XCTest

/// An imported pack that does not open: the app's own types in its place.
final class BrokenPackHarnessTests: HarnessCase {
    // @Uat("SET-25")
    func testTheAppsOwnTypesAndSaysSoOnce() throws {
        try launch()
        h.hide()
        let own = h.home.appendingPathComponent("own.youmopack"), imported = h.home.appendingPathComponent("text.youmopack")
        try FileManager.default.moveItem(at: imported, to: own)
        Shared.testBundledPack = own
        // its head reads, newer than any; nothing opens on it
        try TestPack.make(version: 99_999).write(to: imported)
        XCTAssertEqual(Shared.pack, imported)
        for said in [true, false] {
            h.show()
            XCTAssertTrue(app.buttons["key-n"].waitForExistence(timeout: 5), app.debugDescription)
            XCTAssertEqual(app.staticTexts["notice"].exists, said)
            if said { XCTAssertTrue(app.staticTexts["notice"].label.hasPrefix("导入的文字包打不开")) }
            type("nihao")
            XCTAssertTrue(candidate("你好").waitForExistence(timeout: 5), app.debugDescription)
            app.buttons["key-space"].tap()
            h.hide()
        }
        XCTAssertEqual(Shared.pack, own)
    }
}
