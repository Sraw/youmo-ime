import UIKit

/// What was just copied, offered on the idle bar (Android's ClipboardSuggestionUi). iOS tells the user of every read, so
/// till the offer is tapped only what it answers without a word is asked: the count of copies, their types and what the
/// text looks like. The offer says that and not the text.
final class ClipOffer {
    private(set) var kind: ClipTake.Kind?
    /// The change [kind] is of.
    private(set) var count: Int?
    private let board: Pasteboard
    private let away: (@escaping () -> Void) -> Void
    private let back: (@escaping () -> Void) -> Void
    // the change last looked at; nil where none may be offered, or a look is on its way
    private var looked: Int?
    // a look's answers are not for a field started since
    private var looks = 0

    init(_ board: Pasteboard, away: @escaping (@escaping () -> Void) -> Void = { OffMain.run(.utility, $0) },
         back: @escaping (@escaping () -> Void) -> Void = { f in DispatchQueue.main.async(execute: f) }) {
        (self.board, self.away, self.back) = (board, away, back)
    }

    /// Off the main thread, as each question goes to another process. [found]: something to offer, first seen [ago] ms
    /// before; nil: nothing. [allowed]: neither a password's field nor one not learned from, the hint on.
    func look(allowed: Bool, masks: Bool, found: @escaping (_ ago: Int64?) -> Void) {
        looks += 1
        looked = nil
        guard allowed else {
            forget()
            return found(nil)
        }
        let n = looks
        away { [weak self, board, back] in
            let count = board.changeCount
            let told = { (kind: ClipTake.Kind?, ago: Int64) in
                back {
                    guard let self, n == self.looks else { return }
                    self.looked = count
                    (self.kind, self.count) = (kind, kind == nil ? nil : count)
                    found(kind == nil ? nil : ago)
                }
            }
            let types = board.types
            guard let ago = Self.ago(count), ClipTake.isText(types) else { return told(nil, 0) }
            if ClipTake.isSecret(types), masks { return told(.hidden, ago) }
            board.looks { told($0, ago) }
        }
    }

    /// The system tells the keyboard of its own copies alone, so another app's is asked after as the bar comes to
    /// rest and as the field tells of anything: [changed] where there is one.
    func ask(_ changed: @escaping () -> Void) {
        guard let was = looked else { return }
        looked = nil
        away { [weak self, board, back] in
            let count = board.changeCount
            back {
                guard let self, self.looked == nil else { return }
                self.looked = was
                if count != was { changed() }
            }
        }
    }

    /// How long since this copy was first seen, which is all that is known of when it was made; nil for one the panel read
    /// before, or made while the history was off.
    private static func ago(_ count: Int) -> Int64? {
        guard count != PasteMarks.seen else { return nil }
        if let was = PasteMarks.offered, was.count == count { return ClipStore.now - was.at }
        PasteMarks.offered = (count, ClipStore.now)
        return 0
    }

    /// Used or put away: not offered again by any keyboard.
    func done() {
        if let count { PasteMarks.offered = (count, 0) }
        forget()
    }

    /// Its time up, or the field left.
    func forget() {
        looks += 1
        (kind, count) = (nil, nil)
    }

    /// On the bar, as Android's: the clipboard's icon and a line, in the middle.
    static func button(_ tapped: @escaping () -> Void) -> UIButton {
        let b = UIButton(type: .custom, primaryAction: UIAction { _ in tapped() })
        b.titleLabel?.font = .systemFont(ofSize: 15)
        b.titleLabel?.lineBreakMode = .byTruncatingTail
        b.titleEdgeInsets = UIEdgeInsets(top: 0, left: 6, bottom: 0, right: -6)
        b.contentEdgeInsets = UIEdgeInsets(top: 0, left: 12, bottom: 0, right: 18)
        b.accessibilityIdentifier = "clip-offer"
        return b
    }

    static func dress(_ b: UIButton, _ kind: ClipTake.Kind, _ look: PanelLook) {
        b.setImage(look.theme.icon("clipboard", tint: look.quiet), for: .normal)
        b.tintColor = look.quiet
        b.setTitleColor(look.quiet, for: .normal)
        b.setTitle(kind.said, for: .normal)
        b.accessibilityLabel = "粘贴" + (kind == .hidden ? "，" + ClipWords.hidden : kind.said)
    }
}
