import XCTest
@testable import Youmo

/// Which notice the keyboard shows instead of its keys, in what order, and that nothing in the App Group is
/// asked without 完全访问.
final class KeyboardGateTests: XCTestCase {
    private func never() -> Bool {
        XCTFail("asked without 完全访问")
        return true
    }

    func testNoFullAccessFirst() {
        XCTAssertEqual(KeyboardGate.of(fullAccess: false, packThere: never, packRefused: { _ = never(); return nil }), .fullAccess)
    }

    func testNoPack() {
        var opened = false
        XCTAssertEqual(KeyboardGate.of(fullAccess: true, packThere: { false }, packRefused: { opened = true; return nil }),
                       .noPack)
        XCTAssertFalse(opened, "no engine tried without a pack")
    }

    func testPackThatDoesNotOpen() {
        XCTAssertEqual(KeyboardGate.of(fullAccess: true, packThere: { true }, packRefused: { .badPack }), .badPack)
    }

    func testKeys() {
        XCTAssertNil(KeyboardGate.of(fullAccess: true, packThere: { true }, packRefused: { nil }))
    }

    /// As Android's gate: an untrusted pack as none, too old or too new told apart from damaged.
    func testRefusedAsAndroidSaysIt() {
        XCTAssertEqual(KeyboardGate.refused(.unsigned), .noPack)
        XCTAssertEqual(KeyboardGate.refused(.needsUpdate(version: 3)), .needsUpdate(3))
        XCTAssertEqual(KeyboardGate.refused(.needsNewerApp(version: 5)), .needsNewerApp(5))
        XCTAssertEqual(KeyboardGate.refused(.damaged), .badPack)
        XCTAssertEqual(KeyboardGate.refused(nil), .badPack, "the head fine, the engine still not opening")
    }

    /// Android's strings (pack_text_needed, pack_text_damaged, pack_text_needed_update, pack_text_needed_app,
    /// pack_gate_switch) where it has them.
    func testTexts() {
        XCTAssertEqual(KeyboardGate.noPack.title, "需要导入文字包才能打字")
        XCTAssertEqual(KeyboardGate.badPack.title, "文字包已损坏，请重新导入")
        XCTAssertEqual(KeyboardGate.needsUpdate(2).title, "文字包需要更新到 v2")
        XCTAssertEqual(KeyboardGate.needsNewerApp(4).title, "文字包 v4 是给更新版应用的：请更新幽默输入法")
        XCTAssertEqual(KeyboardGate.switchLabel, "切换输入法")
        XCTAssertTrue(KeyboardGate.fullAccess.title.contains("允许完全访问"))
        XCTAssertTrue(KeyboardGate.fullAccess.hint.contains("允许完全访问"))
        XCTAssertTrue(KeyboardGate.noPack.hint.contains("导入文字包"))
    }
}
