import UIKit

/// What UIKit tells a keyboard of its field, measured on the simulator: testFieldNews asserts every cell there, and the
/// harness's FakeProxy tells what the table says, no more. A new iOS that tells otherwise fails testFieldNews first.
enum FieldNewsTable {
    enum Kind: String, CaseIterable {
        case swiftui, uitextfield, uitextview
    }

    enum Act: String, CaseIterable {
        /// The app sets the field's text (a chat's send clearing it).
        case appText
        /// A tap in the field moves the cursor.
        case tapCursor
        /// A word selected (a double tap).
        case appSelection
        /// The keyboard's own insertText, deleteBackward, adjustTextPosition.
        case keyboardInsert, keyboardDelete, keyboardMove
        /// Another field of the same kind tapped, the keyboard up (the controller stays: LifecycleTable.otherField).
        case otherField
    }

    /// textWillChange, textDidChange, selectionDidChange, each counted once the act has settled: from one run to the next
    /// a tap's and a selection's counts differ, so each is the range seen, and FakeProxy tells its most.
    static let news: [Kind: [Act: [ClosedRange<Int>]]] = {
        let quiet = [0...0, 0...0, 0...0], told = [1...1, 1...1, 0...0]
        let tap = [1...2, 1...2, 0...0], selected = [2...3, 2...3, 0...0], switched = [3...3, 3...3, 0...0]
        let kind: [Act: [ClosedRange<Int>]] = [.appText: told, .tapCursor: tap, .appSelection: selected,
                                               .keyboardInsert: quiet, .keyboardDelete: quiet, .keyboardMove: told,
                                               .otherField: switched]
        return [.swiftui: kind, .uitextfield: kind, .uitextview: kind]
    }()

    /// How many UTF-16 units of the text before and after the cursor the keyboard is shown; nil: all of it.
    static let reach: [Kind: (before: Int?, after: Int?)] = [
        .swiftui: (499, 300), .uitextfield: (499, 300), .uitextview: (499, 300),
    ]

    /// What each kind says of itself, as the test app's fields are made (FieldTraits' raw values).
    struct Traits: Equatable {
        var content: String?
        var keyboard = 0
        var returnKey = 0
        var capitals = 2
        var corrects = true
        var secret: Bool? = false
    }

    static let traits: [Kind: Traits] = [
        .swiftui: Traits(), .uitextfield: Traits(), .uitextview: Traits(),
    ]
}
