@testable import Youmo
import XCTest

/// The commands' picker of 按键字符和快捷键 and 手势: which tab it opens on, and every tab and command named.
final class CommandPickerTests: XCTestCase {
    func testItOpensOnTheChosenCommandsTab() {
        let groups = twoFingerOffered()
        XCTAssertEqual(CommandPicker.tab(of: "tone_4", in: groups), "stroke")
        XCTAssertEqual(CommandPicker.tab(of: "toolbar", in: groups), "keyboard")
        XCTAssertNil(CommandPicker.tab(of: "none", in: groups), "nothing chosen: the first tab")
        XCTAssertNil(CommandPicker.tab(of: "", in: scrollCommandGroups()))
    }

    func testAPetsTabsHoldAllItRuns() {
        for stored in [nil, "undo"] {
            XCTAssertEqual(Set(PetActionsCard.groups(stored: stored).flatMap(\.commands)), Set(petCommands(stored: stored)))
        }
    }

    func testEveryTabAndCommandHasAName() {
        for g in twoFingerOffered() + swipeCommandGroups(stored: "undo") + scrollCommandGroups() {
            XCTAssertNotNil(CommandNames.groups[g.group], g.group)
            XCTAssertFalse(g.commands.isEmpty, "\(g.group): a group with nothing offered has no tab")
            g.commands.forEach { XCTAssertNotNil(CommandNames.all[$0], $0) }
        }
    }
}
