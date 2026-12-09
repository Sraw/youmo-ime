import XCTest
@testable import Youmo

final class InputMethodsTests: XCTestCase {
    private let installed = ["engine-pinyin", "keyboard-us"]

    func testTheListIsTheUsersOrAsInstalled() {
        for none in [nil, "", "[]", "{", "[\"engine-none\"]"] { XCTAssertEqual(InputMethod.list(none), installed, none ?? "nil") }
        let mine = ["keyboard-us", "engine-wubi"]
        XCTAssertEqual(InputMethod.list(InputMethod.json(mine)), mine)
        XCTAssertEqual(InputMethod.list("[\"engine-wubi\",\"engine-later\",\"engine-wubi\"]"), ["engine-wubi"])
    }

    func testWubiIsTheFirstToAdd() {
        XCTAssertEqual(InputMethod.addable(installed).prefix(2), ["engine-wubi", "engine-shuangpin"])
        XCTAssertEqual(InputMethod.addable(InputMethod.all.map(\.id)), [])
    }

    func testTheEngineTakesOnlyWhatIsSet() throws {
        let name = "InputMethodsTests"
        let settings = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { settings.removePersistentDomain(forName: name) }
        settings.set("MS", forKey: "ShuangpinProfile")
        settings.set(false, forKey: "EnglishSuggest")
        settings.set(3, forKey: "Count")
        let keys = ["ShuangpinProfile", "EnglishSuggest", "Count", "Wubi/KeyLabels"]
        XCTAssertEqual(EngineOptions.set(keys, in: settings), ["ShuangpinProfile": "MS", "EnglishSuggest": "False", "Count": "3"])
    }
}
