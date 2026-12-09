import XCTest
@testable import Youmo

/// The settings as the pages store them and the keyboard's engine is told them.
final class SettingValuesTests: XCTestCase {
    private let suite = "SettingValuesTests"
    private var settings: UserDefaults!

    override func setUp() {
        settings = UserDefaults(suiteName: suite)
        settings.removePersistentDomain(forName: suite)
    }

    override func tearDown() {
        settings.removePersistentDomain(forName: suite)
    }

    func testStoredAsTheirKinds() {
        SettingValues.put("Prediction", .bool(on: false), in: settings)
        SettingValues.put("keyboard_long_press_delay", .int(number: 1), in: settings)
        SettingValues.put("ModelLevel", .text(text: "Low"), in: settings)
        // a number 1 and a true are told apart
        XCTAssertEqual(SettingValues.stored(in: settings), [
            "Prediction": .bool(on: false), "keyboard_long_press_delay": .int(number: 1), "ModelLevel": .text(text: "Low"),
        ])
        XCTAssertEqual(engineOptions(stored: SettingValues.stored(engine: true, in: settings)), ["Prediction": "False"])
    }

    func testEveryRowIsASettingOfIos() {
        let rows = settingRows(stored: [:], facts: [])
        for item in (SettingTexts.shared + SettingTexts.keys).flatMap(\.items) {
            switch item.look {
            case .flags(_, let flags):
                for f in flags { XCTAssertEqual(rows[f.key]?.kind, .switch, f.key) }
            case .levels(let levels):
                XCTAssertTrue(levels.contains { .int(number: $0.number) == rows[item.id]?.value }, item.id)
            case .plain(let names):
                switch rows[item.id]?.kind {
                case .switch: XCTAssertTrue(names.isEmpty, item.id)
                case .choice(let values):
                    XCTAssertTrue(names.allSatisfy { values.contains($0.value) }, item.id)
                    XCTAssertTrue(names.contains { .text(text: $0.value) == rows[item.id]?.value }, item.id)
                default: XCTFail("\(item.id) is no row")
                }
            }
        }
    }
}
