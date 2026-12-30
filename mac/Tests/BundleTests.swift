import InputMethodKit
import XCTest

final class BundleTests: XCTestCase {
    func testMacOSFindsTheControllerAndTakesTheProgramForAnInputMethod() throws {
        let file = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "Info", withExtension: "plist"))
        let info = try XCTUnwrap(PropertyListSerialization.propertyList(from: Data(contentsOf: file), format: nil) as? [String: Any])
        let id = try XCTUnwrap(info["CFBundleIdentifier"] as? String)
        XCTAssertTrue(id.contains(".inputmethod."), id)
        XCTAssertEqual(info["InputMethodConnectionName"] as? String, id + "_Connection")
        let name = try XCTUnwrap(info["InputMethodServerControllerClass"] as? String)
        XCTAssertTrue(NSClassFromString(name) is IMKInputController.Type, name)
    }
}
