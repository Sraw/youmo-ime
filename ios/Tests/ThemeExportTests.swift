import XCTest
@testable import Youmo

/// A theme's export file is named by the theme, in one path part, and imports again.
final class ThemeExportTests: XCTestCase {
    private var dir: URL!
    private let suite = "theme-export-test"

    override func setUpWithError() throws {
        dir = FileManager.default.temporaryDirectory.appendingPathComponent("theme-export-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        UserDefaults.standard.removePersistentDomain(forName: suite)
    }

    override func tearDown() {
        UserDefaults.standard.removePersistentDomain(forName: suite)
        try? FileManager.default.removeItem(at: dir)
    }

    private func wait(_ what: String, _ f: @escaping () -> Bool) {
        let there = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in f() }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [there], timeout: 20), .completed, what)
    }

    /// The pixel theme named [name], as a `.theme` file.
    private func file(named name: String) throws -> URL {
        let made = dir.appendingPathComponent("made")
        let at = made.appendingPathComponent("themes/one")
        try FileManager.default.createDirectory(at: at, withIntermediateDirectories: true)
        var text = try XCTUnwrap(builtInThemeText(id: "pixel"))
        let named = try XCTUnwrap(text.range(of: "name=\"[^\"]*\"", options: .regularExpression))
        text.replaceSubrange(named, with: "name=\"\(name)\"")
        try text.write(to: at.appendingPathComponent("theme.xml"), atomically: true, encoding: .utf8)
        let out = dir.appendingPathComponent("given.theme")
        try Themes(home: made.path).export(id: "one", out: out.path)
        return out
    }

    /// Imported into a home of its own: the model and its card named [name].
    private func imported(_ url: URL, home: String, name: String) throws -> (ThemeModel, ThemeModel.Card) {
        let m = ThemeModel(themes: Themes(home: dir.appendingPathComponent(home).path),
                           settings: try XCTUnwrap(UserDefaults(suiteName: suite)))
        m.open(url)
        wait("asked") { m.opened != nil || m.message != nil }
        XCTAssertNil(m.message)
        m.place(try XCTUnwrap(m.opened))
        wait("placed") { !m.reading && m.cards.contains { $0.name == name } }
        return (m, try XCTUnwrap(m.cards.first { $0.name == name }, "\(m.cards)"))
    }

    // a name with / or \ in it is not imported at all (themes' Refused::ThemeName)
    // @Uat("ST-347")
    func testAColonInTheNameBecomesAnUnderscoreAndTheFileImportsAgain() throws {
        let (m, card) = try imported(try file(named: "a:b"), home: "phone", name: "a:b")
        m.export(card)
        wait("exported") { m.exported != nil || m.message != nil }
        let out = try XCTUnwrap(m.exported, m.message ?? "")
        XCTAssertEqual(out.lastPathComponent, "a_b.theme")
        _ = try imported(out, home: "other", name: "a:b")
    }

    func testDotsAtTheNamesEndAreNotInTheFiles() throws {
        let (m, card) = try imported(try file(named: "x:z.."), home: "phone", name: "x:z..")
        m.export(card)
        wait("exported") { m.exported != nil || m.message != nil }
        XCTAssertEqual(try XCTUnwrap(m.exported, m.message ?? "").lastPathComponent, "x_z.theme")
    }
}
